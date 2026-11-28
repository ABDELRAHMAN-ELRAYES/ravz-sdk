//! Phase 3 Conformance Target Adapter (`area: "render"`, `§14.4`–`§14.5`).
//!
//! Executes language-neutral `contracts/vectors/render/**/*.json` conformance vectors against
//! `ravz-render` and `ReferenceRenderer`, and independently cross-checks `"provenance": "oracle"`
//! vectors against the naive reference oracles (`naive_list_ordinals`, `naive_per_scalar_segments`,
//! `naive_selection_fragments`, `naive_semantics_role_for_kind`, and `diff_trees`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use ravz_doc::kernel::{Bias, Selection, SelectionDirection, TextPosition};
use ravz_doc::richtext::{
    InlineAttrValue, InlineAttrs, InlineSegment, Mark, MarkKind, MarkSet, RichText,
};
use ravz_doc::{
    builtin, decode_document, encode_document, parse_json_bounded, BlockDefinition, BlockId,
    BlockRegistry, BlockTypeId, CancellationHook, ChildConstraint, ChildConversionPolicy,
    CodecLimits, Document, JsonValue, Meter, NewBlock, PropertyMap, PropertyValidator,
    SeededIdGenerator, TextCapability, UnknownBlockPolicy,
};
use ravz_editor::history::Clock;
use ravz_editor::plugins::{Decoration, DecorationId, DecorationSet, DecorationTarget};
use ravz_editor::{Command, DeleteUnit, EditorConfig, EditorEngine, EditorMode, InputIntent};

use ravz_render::testing::{
    naive_list_ordinals, naive_per_scalar_segments, naive_selection_fragments,
    naive_semantics_role_for_kind, run_random_editor_render_session, FakeLayout, FakeLayoutConfig,
};
use ravz_render::{
    apply_patches, build_full, build_projection, diff_trees, encode_projection_canonical,
    encode_render_tree_canonical, encode_reset_update_canonical, encode_update_canonical,
    format_marker_ascii, project_decorations, project_selection, resolve_role, segments_for_block,
    A11yRole, AttrKey, AttrMapping, AttrTransform, BlockMetricsCache, BlockMetricsReport,
    BlockRole, CaretAffinity, CaretRectQuery, ChildrenLayoutHint, Content, ContentMapping, FixedPx,
    GeometryPort, HitTestQuery, IslandFallback, IslandInteraction, IslandSpec, OffsetUnit, PatchOp,
    PlatformCapabilities, ReferenceRenderer, RenderConfig, RenderEpoch, RenderError, RenderInput,
    RenderSession, RoleSelector, Run, ScrollPolicy, ScrollRequest, ScrollTarget, SelectionEndpoint,
    SelectionRectsQuery, SelectionView, SiblingAnchor, SizePolicy, StyleSet, ThemeMode,
    ToggleExpansionMap, ViewClass, ViewRegistry, ViewRegistryBuilder, ViewSpec,
};

use crate::conformance::{
    json_to_prop_map, load_json, parse_opt_block_id, parse_parent_field, parse_req_block_id,
};

#[derive(Debug)]
struct ZeroClock;
impl Clock for ZeroClock {
    fn now_millis(&self) -> u64 {
        0
    }
}

#[derive(Debug)]
struct AnyPropsValidator;
impl PropertyValidator for AnyPropsValidator {
    fn default_properties(&self) -> PropertyMap {
        PropertyMap::new()
    }
    fn validate(&self, _props: &PropertyMap) -> Result<(), ravz_doc::DocumentError> {
        Ok(())
    }
}

struct StepCancelHook {
    remaining: AtomicUsize,
}
impl CancellationHook for StepCancelHook {
    fn is_cancelled(&self) -> bool {
        let prev = self.remaining.load(Ordering::SeqCst);
        if prev == 0 {
            true
        } else {
            self.remaining.store(prev - 1, Ordering::SeqCst);
            false
        }
    }
}

/// Runs a single `vector.schema.json` file (`area == "render"`) and returns `1`.
pub fn run_render_vector_file(path: &Path) -> usize {
    let root = load_json(path);
    let vec_obj = root.as_object().expect("render vector file must be object");
    let id = vec_obj
        .get("id")
        .and_then(JsonValue::as_str)
        .expect("vector id");
    let area = vec_obj
        .get("area")
        .and_then(JsonValue::as_str)
        .expect("vector area");
    assert_eq!(area, "render", "vector {id}: expected area 'render'");

    let provenance = vec_obj
        .get("provenance")
        .and_then(JsonValue::as_str)
        .expect("vector provenance");
    let is_oracle = provenance == "oracle";

    let input = vec_obj
        .get("input")
        .and_then(JsonValue::as_object)
        .expect("vector input object");
    let call = input
        .get("call")
        .and_then(JsonValue::as_str)
        .unwrap_or_else(|| panic!("vector {id}: missing input.call"));

    let outcome = execute_call(id, call, input, is_oracle);

    if let Some(expected_err) = vec_obj.get("expected_error").and_then(JsonValue::as_str) {
        match outcome {
            Ok(val) => {
                panic!("vector {id} ({call}): expected error '{expected_err}', got Ok({val:?})")
            }
            Err(err) => {
                let primary = err.code().as_str();
                let inv = err.invariant_code().as_str();
                assert!(
                    primary == expected_err || inv == expected_err,
                    "vector {id} ({call}): expected error '{expected_err}', got primary='{primary}' invariant='{inv}' ({err})"
                );
            }
        }
    } else {
        let expected = vec_obj
            .get("expected")
            .unwrap_or_else(|| panic!("vector {id}: missing expected or expected_error"));
        let actual = outcome.unwrap_or_else(|e| {
            panic!(
                "vector {id} ({call}): expected Ok, got Err({e}) [code={}]",
                e.code()
            )
        });
        assert_json_subset(&actual, expected, &format!("{id} ({call})"));
    }

    1
}

fn execute_call(
    id: &str,
    call: &str,
    input: &BTreeMap<String, JsonValue>,
    is_oracle: bool,
) -> Result<JsonValue, RenderError> {
    match call {
        "build" => exec_build(id, input, is_oracle),
        "update" => exec_update(id, input, is_oracle),
        "apply" => exec_apply(input),
        "project" => exec_project(id, input, is_oracle),
        "derive.list" => exec_derive_list(id, input, is_oracle),
        "derive.table" => exec_derive_table(input),
        "decorations.merge" => exec_decorations_merge(id, input, is_oracle),
        "selection.fragments" => exec_selection_fragments(id, input, is_oracle),
        "style.resolve" => exec_style_resolve(input),
        "semantics" => exec_semantics(id, input, is_oracle),
        "units.convert" => exec_units_convert(input),
        "views.registry" => exec_views_registry(input),
        "geometry.fake" => exec_geometry_fake(input),
        other => panic!("vector {id}: unknown render call '{other}'"),
    }
}

struct EnvFixture {
    doc: Document,
    schema: BlockRegistry,
    views: Arc<ViewRegistry>,
    cfg: RenderConfig,
    selection: Selection,
    editor_mode: EditorMode,
    theme_mode: ThemeMode,
    decorations: DecorationSet,
    toggle_states: ToggleExpansionMap,
    unknown_marks: BTreeMap<(BlockId, usize), Vec<String>>,
}

fn parse_theme_mode(raw: &str) -> Result<ThemeMode, RenderError> {
    match raw {
        "light" => Ok(ThemeMode::Light),
        "dark" => Ok(ThemeMode::Dark),
        "high-contrast" => Ok(ThemeMode::HighContrast),
        other => Err(RenderError::InvalidArgument {
            detail: format!("unknown themeMode {other:?}"),
        }),
    }
}

fn parse_config(input: &BTreeMap<String, JsonValue>) -> Result<RenderConfig, RenderError> {
    let mut cfg = RenderConfig::default();
    if let Some(u) = input.get("offsetUnit").and_then(JsonValue::as_str) {
        cfg = cfg.with_offset_unit(OffsetUnit::from_wire_str(u)?);
    }
    if let Some(lim_obj) = input.get("limits").and_then(JsonValue::as_object) {
        if let Some(v) = lim_obj.get("maxNodes").and_then(JsonValue::as_i64) {
            cfg.limits.max_nodes = usize::try_from(v).unwrap_or(0);
        }
        if let Some(v) = lim_obj.get("maxDepth").and_then(JsonValue::as_i64) {
            cfg.limits.max_depth = usize::try_from(v).unwrap_or(0);
        }
        if let Some(v) = lim_obj.get("maxRunsPerBlock").and_then(JsonValue::as_i64) {
            cfg.limits.max_runs_per_block = usize::try_from(v).unwrap_or(0);
        }
        if let Some(v) = lim_obj
            .get("maxDecorationsPerSet")
            .and_then(JsonValue::as_i64)
        {
            cfg.limits.max_decorations_per_set = usize::try_from(v).unwrap_or(0);
        }
        if let Some(v) = lim_obj
            .get("maxDecorationsPerBlock")
            .and_then(JsonValue::as_i64)
        {
            cfg.limits.max_decorations_per_block = usize::try_from(v).unwrap_or(0);
        }
        if let Some(v) = lim_obj
            .get("maxSegmentsPerBlock")
            .and_then(JsonValue::as_i64)
        {
            cfg.limits.max_segments_per_block = usize::try_from(v).unwrap_or(0);
        }
        if let Some(v) = lim_obj.get("maxOpsPerUpdate").and_then(JsonValue::as_i64) {
            cfg.limits.max_ops_per_update = usize::try_from(v).unwrap_or(0);
        }
        if let Some(v) = lim_obj.get("maxUpdateBytes").and_then(JsonValue::as_i64) {
            cfg.limits.max_update_bytes = usize::try_from(v).unwrap_or(0);
        }
        if let Some(v) = lim_obj.get("maxAttrBytes").and_then(JsonValue::as_i64) {
            cfg.limits.max_attr_bytes = usize::try_from(v).unwrap_or(0);
        }
        if let Some(v) = lim_obj
            .get("maxIslandPropBytes")
            .and_then(JsonValue::as_i64)
        {
            cfg.limits.max_island_prop_bytes = usize::try_from(v).unwrap_or(0);
        }
        if let Some(v) = lim_obj.get("maxDiagnostics").and_then(JsonValue::as_i64) {
            cfg.limits.max_diagnostics = usize::try_from(v).unwrap_or(0);
        }
        if let Some(v) = lim_obj.get("maxFragments").and_then(JsonValue::as_i64) {
            cfg.limits.max_fragments = usize::try_from(v).unwrap_or(0);
        }
    }
    if let Some(lp) = input.get("linkPolicy").and_then(JsonValue::as_object) {
        if let Some(arr) = lp.get("allowedSchemes").and_then(JsonValue::as_array) {
            cfg.link_policy.allowed_schemes = arr
                .iter()
                .map(|v| v.as_str().expect("scheme str").to_owned())
                .collect();
        }
        if let Some(rel) = lp.get("allowRelative").and_then(JsonValue::as_bool) {
            cfg.link_policy.allow_relative = rel;
        }
    }
    if let Some(caps) = input.get("capabilities").and_then(JsonValue::as_object) {
        if let Some(arr) = caps.get("supportedIslands").and_then(JsonValue::as_array) {
            cfg.capabilities.supported_islands = arr
                .iter()
                .map(|v| v.as_str().expect("island str").to_owned())
                .collect();
        }
        if let Some(lb) = caps.get("supportsLineBoxes").and_then(JsonValue::as_bool) {
            cfg.capabilities.supports_line_boxes = lb;
        }
        if let Some(tm) = caps
            .get("supportsTextMeasurement")
            .and_then(JsonValue::as_bool)
        {
            cfg.capabilities.supports_text_measurement = tm;
        }
    }
    Ok(cfg)
}

fn build_env_fixture(input: &BTreeMap<String, JsonValue>) -> Result<EnvFixture, RenderError> {
    let cfg = parse_config(input)?;
    let preserve_unknown = input
        .get("preserveUnknownBlocks")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false);

    let mut reader_schema = BlockRegistry::with_builtins();
    if preserve_unknown {
        reader_schema.set_unknown_block_policy(UnknownBlockPolicy::PreserveInert);
    }
    let mut writer_schema = BlockRegistry::with_builtins();

    if let Some(custom_arr) = input
        .get("customSchemaBlocks")
        .and_then(JsonValue::as_array)
    {
        for item in custom_arr {
            let obj = item.as_object().expect("customSchemaBlocks item");
            let type_str = obj.get("type").and_then(JsonValue::as_str).expect("type");
            let text_cap = match obj
                .get("textCapability")
                .and_then(JsonValue::as_str)
                .unwrap_or("None")
            {
                "None" => TextCapability::None,
                "PlainText" => TextCapability::PlainText,
                "RichText" => TextCapability::RichText,
                other => panic!("unexpected textCapability {other}"),
            };
            let allow_children = obj
                .get("allowChildren")
                .and_then(JsonValue::as_bool)
                .unwrap_or(true);
            let writer_only = obj
                .get("writerOnly")
                .and_then(JsonValue::as_bool)
                .unwrap_or(false);
            let def_fn = || BlockDefinition {
                type_id: BlockTypeId::new(type_str).expect("valid custom BlockTypeId"),
                text_capability: text_cap,
                child_constraint: if allow_children {
                    ChildConstraint::AnyRegistered
                } else {
                    ChildConstraint::Disallowed
                },
                convertible_to: Vec::new(),
                validator: Box::new(AnyPropsValidator),
            };
            writer_schema.register(def_fn());
            if !writer_only {
                reader_schema.register(def_fn());
            }
        }
    }

    let mut vbuilder = ViewRegistryBuilder::with_builtins()?;
    if let Some(views_arr) = input.get("customViews").and_then(JsonValue::as_array) {
        for item in views_arr {
            vbuilder.register(parse_view_spec(item.as_object().expect("view spec obj")))?;
        }
    }
    let views = Arc::new(vbuilder.build(&reader_schema)?);

    let doc = if let Some(raw_doc_json) = input.get("rawDocumentJson").and_then(JsonValue::as_str) {
        decode_document(raw_doc_json, &reader_schema).expect("decode rawDocumentJson")
    } else {
        let mut ids = SeededIdGenerator::new(100, 200);
        let mut authoring_doc = Document::with_generator(&mut ids);
        if let Some(blocks_arr) = input.get("blocks").and_then(JsonValue::as_array) {
            for b_val in blocks_arr {
                let b_obj = b_val.as_object().expect("block obj");
                let bid = b_obj.get("id").map(|v| parse_req_block_id(Some(v)));
                let parent = parse_parent_field(b_obj.get("parent"));
                let after = parse_opt_block_id(b_obj.get("after"));
                let kind = b_obj
                    .get("kind")
                    .and_then(JsonValue::as_str)
                    .unwrap_or(builtin::PARAGRAPH);
                let content = parse_rich_text_field(b_obj);
                let props = b_obj.get("props").map(json_to_prop_map);
                authoring_doc
                    .insert_block(
                        parent,
                        after,
                        NewBlock {
                            id: bid,
                            block_type: BlockTypeId::new(kind).expect("block kind"),
                            content,
                            properties: props,
                        },
                        &writer_schema,
                        &mut ids,
                    )
                    .expect("insert_block in vector fixture");
            }
        }
        if preserve_unknown {
            let encoded = encode_document(&authoring_doc).expect("encode authoring doc");
            decode_document(&encoded, &reader_schema).expect("decode with reader schema")
        } else {
            authoring_doc
        }
    };

    let selection = match input.get("selection") {
        None | Some(JsonValue::Null) => Selection::None,
        Some(sel_val) => parse_editor_selection(sel_val.as_object().expect("selection obj")),
    };
    let editor_mode = match input.get("editorMode").and_then(JsonValue::as_str) {
        Some("readOnly") => EditorMode::ReadOnly,
        _ => EditorMode::Editable,
    };
    let theme_mode = match input.get("themeMode").and_then(JsonValue::as_str) {
        Some(s) => parse_theme_mode(s)?,
        None => ThemeMode::Light,
    };

    let mut decorations = DecorationSet::new();
    if let Some(dec_arr) = input.get("decorations").and_then(JsonValue::as_array) {
        for d_val in dec_arr {
            decorations.insert(parse_decoration(d_val.as_object().expect("dec obj")));
        }
    }

    let mut toggle_states = ToggleExpansionMap::new();
    if let Some(ts_obj) = input.get("toggleStates").and_then(JsonValue::as_object) {
        for (k, v) in ts_obj {
            let bid = BlockId::from_wire_str(k).expect("toggle block id");
            let exp = v.as_bool().expect("toggle bool");
            toggle_states.insert(bid, exp);
        }
    }

    let mut unknown_marks = BTreeMap::new();
    if let Some(um_obj) = input.get("unknownMarks").and_then(JsonValue::as_object) {
        for (k, v) in um_obj {
            let bid = BlockId::from_wire_str(k).expect("unknownMarks block id");
            let list = v
                .as_array()
                .expect("unknownMarks array")
                .iter()
                .map(|s| s.as_str().expect("mark str").to_owned())
                .collect();
            unknown_marks.insert((bid, 0), list);
        }
    }

    Ok(EnvFixture {
        doc,
        schema: reader_schema,
        views,
        cfg,
        selection,
        editor_mode,
        theme_mode,
        decorations,
        toggle_states,
        unknown_marks,
    })
}

fn parse_rich_text_field(b_obj: &BTreeMap<String, JsonValue>) -> RichText {
    if let Some(segs) = b_obj.get("segments").and_then(JsonValue::as_array) {
        let mut out = Vec::new();
        for s_val in segs {
            let s_obj = s_val.as_object().expect("segment obj");
            let kind = s_obj
                .get("kind")
                .and_then(JsonValue::as_str)
                .unwrap_or("text");
            let marks = parse_mark_set(s_obj.get("marks"));
            match kind {
                "text" => {
                    let t = s_obj
                        .get("text")
                        .and_then(JsonValue::as_str)
                        .expect("segment text");
                    out.push(InlineSegment::Text {
                        text: t.to_owned(),
                        marks,
                    });
                }
                "hardBreak" => out.push(InlineSegment::HardBreak),
                "mention" => {
                    let mut attrs = InlineAttrs::new();
                    let uid = s_obj
                        .get("userId")
                        .and_then(JsonValue::as_str)
                        .unwrap_or("u1");
                    let label = s_obj
                        .get("label")
                        .and_then(JsonValue::as_str)
                        .unwrap_or("@user");
                    attrs.insert("id".to_owned(), InlineAttrValue::String(uid.to_owned()));
                    attrs.insert(
                        "label".to_owned(),
                        InlineAttrValue::String(label.to_owned()),
                    );
                    out.push(InlineSegment::InlineNode {
                        kind: builtin::INLINE_MENTION.to_owned(),
                        attrs,
                        marks,
                    });
                }
                "unknownInline" => {
                    let node_kind = s_obj
                        .get("inlineKind")
                        .and_then(JsonValue::as_str)
                        .unwrap_or("ext.math");
                    out.push(InlineSegment::InlineNode {
                        kind: node_kind.to_owned(),
                        attrs: InlineAttrs::new(),
                        marks,
                    });
                }
                other => panic!("unexpected segment kind {other}"),
            }
        }
        RichText::from_segments(out).expect("valid RichText segments")
    } else if let Some(text) = b_obj.get("text").and_then(JsonValue::as_str) {
        RichText::plain(text)
    } else {
        RichText::empty()
    }
}

fn parse_mark_set(val: Option<&JsonValue>) -> MarkSet {
    let Some(arr) = val.and_then(JsonValue::as_array) else {
        return MarkSet::new();
    };
    let mut marks = Vec::new();
    for m_val in arr {
        match m_val {
            JsonValue::String(s) => match s.as_str() {
                "bold" => marks.push(Mark::Bold),
                "italic" => marks.push(Mark::Italic),
                "underline" => marks.push(Mark::Underline),
                "strikethrough" => marks.push(Mark::Strikethrough),
                "code" => marks.push(Mark::InlineCode),
                other => panic!("unknown string mark {other}"),
            },
            JsonValue::Object(o) => {
                let kind = o
                    .get("kind")
                    .and_then(JsonValue::as_str)
                    .expect("mark kind");
                match kind {
                    "link" => {
                        let href = o.get("href").and_then(JsonValue::as_str).expect("href");
                        let title = o
                            .get("title")
                            .and_then(JsonValue::as_str)
                            .map(str::to_owned);
                        marks.push(Mark::Link {
                            href: href.to_owned(),
                            title,
                        });
                    }
                    other => panic!("unknown object mark {other}"),
                }
            }
            other => panic!("invalid mark {other:?}"),
        }
    }
    MarkSet::from_vec_normalized(marks)
}

fn parse_editor_selection(obj: &BTreeMap<String, JsonValue>) -> Selection {
    match obj
        .get("kind")
        .and_then(JsonValue::as_str)
        .expect("sel kind")
    {
        "none" => Selection::None,
        "collapsed" => Selection::Collapsed(TextPosition::new(
            parse_req_block_id(obj.get("blockId")),
            obj.get("offset")
                .and_then(JsonValue::as_i64)
                .expect("offset") as usize,
        )),
        "range" => {
            let dir = match obj.get("direction").and_then(JsonValue::as_str) {
                Some("backward") => SelectionDirection::Backward,
                _ => SelectionDirection::Forward,
            };
            Selection::TextRange {
                anchor: TextPosition::new(
                    parse_req_block_id(obj.get("anchorBlockId")),
                    obj.get("anchorOffset")
                        .and_then(JsonValue::as_i64)
                        .expect("anchorOffset") as usize,
                ),
                focus: TextPosition::new(
                    parse_req_block_id(obj.get("focusBlockId")),
                    obj.get("focusOffset")
                        .and_then(JsonValue::as_i64)
                        .expect("focusOffset") as usize,
                ),
                direction: dir,
            }
        }
        "blocks" => {
            let ids = obj
                .get("blockIds")
                .and_then(JsonValue::as_array)
                .expect("blockIds")
                .iter()
                .map(|v| parse_req_block_id(Some(v)))
                .collect();
            Selection::Block(ids)
        }
        other => panic!("unknown selection kind {other}"),
    }
}

fn parse_decoration(obj: &BTreeMap<String, JsonValue>) -> Decoration {
    let id = DecorationId(obj.get("id").and_then(JsonValue::as_i64).expect("dec id") as u64);
    let kind = obj
        .get("kind")
        .and_then(JsonValue::as_str)
        .unwrap_or("search:match")
        .to_owned();
    let priority = obj.get("priority").and_then(JsonValue::as_i64).unwrap_or(0) as i32;
    let target_obj = obj
        .get("target")
        .and_then(JsonValue::as_object)
        .expect("dec target");
    let block_id = parse_req_block_id(target_obj.get("blockId"));
    let target = match target_obj
        .get("kind")
        .and_then(JsonValue::as_str)
        .expect("target kind")
    {
        "inline" => DecorationTarget::InlineRange {
            block_id,
            start: target_obj
                .get("start")
                .and_then(JsonValue::as_i64)
                .expect("start") as usize,
            end: target_obj
                .get("end")
                .and_then(JsonValue::as_i64)
                .expect("end") as usize,
            start_bias: Bias::After,
            end_bias: Bias::Before,
        },
        "block" => DecorationTarget::Block { block_id },
        "widget" => DecorationTarget::Widget {
            block_id,
            offset: target_obj
                .get("offset")
                .and_then(JsonValue::as_i64)
                .expect("offset") as usize,
            bias: Bias::After,
        },
        other => panic!("unknown decoration target kind {other}"),
    };
    let attributes = obj
        .get("attributes")
        .map(json_to_prop_map)
        .unwrap_or_default();
    Decoration {
        id,
        kind,
        target,
        priority,
        attributes,
    }
}

fn parse_view_spec(obj: &BTreeMap<String, JsonValue>) -> ViewSpec {
    let kind_str = obj.get("kind").and_then(JsonValue::as_str).expect("kind");
    let view_class = match obj
        .get("viewClass")
        .and_then(JsonValue::as_str)
        .unwrap_or("island")
    {
        "text" => ViewClass::Text,
        "container" => ViewClass::Container,
        "leaf" => ViewClass::Leaf,
        "island" => ViewClass::Island,
        "placeholder" => ViewClass::Placeholder,
        other => panic!("unknown viewClass {other}"),
    };
    let role_str = obj
        .get("role")
        .and_then(JsonValue::as_str)
        .unwrap_or("block.island_frame");
    let role = BlockRole::from_wire_str(role_str).unwrap_or(BlockRole::GenericBlock);
    let content_mapping = match obj
        .get("contentMapping")
        .and_then(JsonValue::as_str)
        .unwrap_or("none")
    {
        "none" => ContentMapping::None,
        "plainText" => ContentMapping::PlainText,
        "richText" => ContentMapping::RichText,
        other => panic!("unknown contentMapping {other}"),
    };
    let mut attr_mappings = Vec::new();
    if let Some(arr) = obj.get("attrMappings").and_then(JsonValue::as_array) {
        for m in arr {
            let mo = m.as_object().expect("attrMapping obj");
            let prop = mo.get("prop").and_then(JsonValue::as_str).expect("prop");
            let transform = match mo
                .get("transform")
                .and_then(JsonValue::as_str)
                .expect("transform")
            {
                "copyBool" => AttrTransform::CopyBool { default: None },
                "boundedString" => AttrTransform::BoundedString {
                    max_bytes: mo
                        .get("maxBytes")
                        .and_then(JsonValue::as_i64)
                        .unwrap_or(256) as usize,
                },
                "clampInt" => AttrTransform::ClampInt {
                    min: mo.get("min").and_then(JsonValue::as_i64).unwrap_or(1),
                    max: mo.get("max").and_then(JsonValue::as_i64).unwrap_or(6),
                    default: None,
                },
                "classifiedUrl" => AttrTransform::ClassifiedUrl,
                other => panic!("unknown transform {other}"),
            };
            attr_mappings.push(AttrMapping {
                property_key: prop.to_owned(),
                attr_key: AttrKey::Title,
                transform,
            });
        }
    }
    let island = obj.get("island").map(|iv| {
        let io = iv.as_object().expect("island obj");
        let placeholder_text = io
            .get("fallbackText")
            .and_then(JsonValue::as_str)
            .unwrap_or("Unsupported island")
            .to_owned();
        let size_policy = match io
            .get("sizePolicy")
            .and_then(JsonValue::as_str)
            .unwrap_or("intrinsic")
        {
            "intrinsic" => SizePolicy::Intrinsic,
            "zeroFixed" => SizePolicy::Fixed {
                width_px: 0,
                height_px: 10,
            },
            _ => SizePolicy::Intrinsic,
        };
        IslandSpec {
            size_policy,
            interaction: IslandInteraction {
                focusable: true,
                selectable_as_node: true,
                has_rich_text_slots: false,
            },
            accessible_label_prop: io
                .get("labelProp")
                .and_then(JsonValue::as_str)
                .map(str::to_owned),
            fallback: IslandFallback {
                placeholder_text,
                role: BlockRole::UnsupportedPlaceholder,
            },
        }
    });

    ViewSpec {
        kind: BlockTypeId::new(kind_str).expect("BlockTypeId"),
        view_class,
        role_selector: RoleSelector::Fixed(role),
        semantics_role: A11yRole::Island,
        content_mapping,
        children_layout: ChildrenLayoutHint::None,
        attr_mappings,
        list_family: None,
        table_semantics: None,
        name_attr: None,
        description_attr: None,
        editable_content: content_mapping != ContentMapping::None,
        island,
    }
}

fn parse_json_str(raw: &str) -> JsonValue {
    parse_json_bounded(raw, &CodecLimits::default())
        .expect("canonical JSON output must parse cleanly")
}

fn exec_build(
    id: &str,
    input: &BTreeMap<String, JsonValue>,
    is_oracle: bool,
) -> Result<JsonValue, RenderError> {
    let env = build_env_fixture(input)?;
    let cancel_hook = input
        .get("cancelAfterPolls")
        .and_then(JsonValue::as_i64)
        .map(|n| StepCancelHook {
            remaining: AtomicUsize::new(usize::try_from(n).unwrap_or(0)),
        });

    let r_input = RenderInput {
        doc: &env.doc,
        schema: &env.schema,
        views: &env.views,
        selection: &env.selection,
        editor_mode: env.editor_mode,
        composition: None,
        decorations: &env.decorations,
        theme_mode: env.theme_mode,
        toggle_states: if env.toggle_states.is_empty() {
            None
        } else {
            Some(&env.toggle_states)
        },
        unknown_marks: if env.unknown_marks.is_empty() {
            None
        } else {
            Some(&env.unknown_marks)
        },
        cancel: cancel_hook.as_ref().map(|h| h as &dyn CancellationHook),
    };
    let mut meter = Meter::new(env.cfg.limits.to_doc_limits());
    let (tree, diagnostics) = build_full(&r_input, &env.cfg, &mut meter)?;

    if is_oracle {
        let list_oracle = naive_list_ordinals(&env.doc, &env.views);
        for node in tree.preorder_nodes() {
            assert_eq!(
                node.marker,
                list_oracle.get(&node.id).map(|l| l.marker),
                "vector {id}: build marker vs naive_list_ordinals mismatch on {}",
                node.id
            );
            if node.placeholder.is_none()
                && env
                    .schema
                    .contains(&BlockTypeId::new(&node.kind).expect("kind"))
            {
                let expected_role = naive_semantics_role_for_kind(&node.kind);
                if expected_role != A11yRole::Unsupported {
                    assert_eq!(
                        node.semantics.role, expected_role,
                        "vector {id}: semantics role mismatch on {}",
                        node.id
                    );
                }
            }
        }
    }

    let tree_json = parse_json_str(&encode_render_tree_canonical(&tree));
    let preorder_ids: Vec<JsonValue> = tree
        .preorder_nodes()
        .into_iter()
        .map(|n| JsonValue::Int(n.id.as_u128() as i64))
        .collect();
    let diag_codes: Vec<JsonValue> = diagnostics
        .iter()
        .map(|d| JsonValue::String(d.code.to_owned()))
        .collect();

    let mut out = BTreeMap::new();
    out.insert(
        "nodeCount".to_owned(),
        JsonValue::Int(tree.node_count() as i64),
    );
    out.insert("preorderIds".to_owned(), JsonValue::Array(preorder_ids));
    out.insert("diagnosticCodes".to_owned(), JsonValue::Array(diag_codes));
    out.insert("tree".to_owned(), tree_json);
    Ok(JsonValue::Object(out))
}

fn exec_update(
    id: &str,
    input: &BTreeMap<String, JsonValue>,
    is_oracle: bool,
) -> Result<JsonValue, RenderError> {
    if let Some(seed_obj) = input.get("seedSession").and_then(JsonValue::as_object) {
        let seed = seed_obj
            .get("seed")
            .and_then(JsonValue::as_i64)
            .expect("seed") as u64;
        let steps = seed_obj
            .get("steps")
            .and_then(JsonValue::as_i64)
            .expect("steps") as usize;
        let unit = OffsetUnit::from_wire_str(
            input
                .get("offsetUnit")
                .and_then(JsonValue::as_str)
                .unwrap_or("utf8"),
        )?;
        let summary = run_random_editor_render_session(seed, steps, unit)
            .unwrap_or_else(|e| panic!("vector {id}: seedSession failed: {e}"));
        let mut out = BTreeMap::new();
        out.insert(
            "stepsExecuted".to_owned(),
            JsonValue::Int(summary.steps_executed as i64),
        );
        out.insert("parityVerified".to_owned(), JsonValue::Bool(true));
        return Ok(JsonValue::Object(out));
    }

    let env = build_env_fixture(input)?;
    let mut engine = EditorEngine::new(
        env.doc,
        env.schema,
        SeededIdGenerator::new(500, 600),
        ZeroClock,
        EditorConfig::default(),
    )
    .expect("EditorEngine::new");
    engine.set_mode(env.editor_mode);
    if env.selection != Selection::None {
        let _ = engine.set_selection(env.selection.clone());
    }

    let mut theme = env.theme_mode;
    let mut toggle_states = env.toggle_states;
    let mut decs = env.decorations;

    let mut session = RenderSession::new(env.cfg.clone(), Arc::clone(&env.views));
    let mut renderer = ReferenceRenderer::new(env.cfg.capabilities.clone());

    fn mk_input<'a>(
        st: &'a ravz_editor::EditorState,
        views: &'a ViewRegistry,
        theme: ThemeMode,
        decs: &'a DecorationSet,
        toggles: &'a ToggleExpansionMap,
    ) -> RenderInput<'a> {
        RenderInput {
            doc: &st.doc,
            schema: &st.registry,
            views,
            selection: &st.selection,
            editor_mode: st.mode,
            composition: st.composition.as_ref(),
            decorations: decs,
            theme_mode: theme,
            toggle_states: if toggles.is_empty() {
                None
            } else {
                Some(toggles)
            },
            unknown_marks: None,
            cancel: None,
        }
    }

    if input
        .get("skipInitialReset")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false)
    {
        let upd = session.update(
            &mk_input(engine.state(), &env.views, theme, &decs, &toggle_states),
            &[],
        )?;
        let _ = upd;
    }

    let r0 = session.reset(&mk_input(
        engine.state(),
        &env.views,
        theme,
        &decs,
        &toggle_states,
    ))?;
    renderer.apply_reset(&r0);
    let _ = encode_reset_update_canonical(&r0);

    let mut step_summaries = Vec::new();
    if let Some(steps) = input.get("steps").and_then(JsonValue::as_array) {
        for s_val in steps {
            let s_obj = s_val.as_object().expect("step obj");
            let action = s_obj
                .get("action")
                .and_then(JsonValue::as_str)
                .expect("action");
            let mut cs_vec: Vec<ravz_doc::kernel::ChangeSet> = Vec::new();

            match action {
                "insertText" => {
                    let t = s_obj.get("text").and_then(JsonValue::as_str).expect("text");
                    let cs = engine
                        .dispatch_intent(InputIntent::InsertText { text: t.to_owned() })
                        .expect("InsertText");
                    cs_vec.push(cs);
                }
                "deleteBackward" => {
                    let cs = engine
                        .dispatch_intent(InputIntent::DeleteBackward {
                            unit: DeleteUnit::Grapheme,
                        })
                        .expect("DeleteBackward");
                    cs_vec.push(cs);
                }
                "setSelection" => {
                    let sel = parse_editor_selection(
                        s_obj
                            .get("selection")
                            .and_then(JsonValue::as_object)
                            .expect("sel"),
                    );
                    let cs = engine.set_selection(sel).expect("set_selection");
                    cs_vec.push(cs);
                }
                "insertBlockAfterTarget" => {
                    let target = parse_req_block_id(s_obj.get("targetBlockId"));
                    let kind = s_obj
                        .get("kind")
                        .and_then(JsonValue::as_str)
                        .unwrap_or(builtin::PARAGRAPH);
                    let cs = engine
                        .dispatch_command(Command::InsertBlockAfterTarget {
                            target_block_id: target,
                            block_type: BlockTypeId::new(kind).expect("kind"),
                            properties: s_obj.get("props").map(json_to_prop_map),
                        })
                        .expect("InsertBlockAfterTarget");
                    cs_vec.push(cs);
                }
                "deleteBlock" => {
                    let bid = parse_req_block_id(s_obj.get("blockId"));
                    let cs = engine
                        .dispatch_command(Command::DeleteBlocks {
                            block_ids: vec![bid],
                        })
                        .expect("DeleteBlocks");
                    cs_vec.push(cs);
                }
                "changeBlockType" => {
                    let bid = parse_req_block_id(s_obj.get("blockId"));
                    let target_kind = s_obj
                        .get("targetKind")
                        .and_then(JsonValue::as_str)
                        .expect("targetKind");
                    let cs = engine
                        .dispatch_command(Command::ChangeBlockType {
                            block_id: bid,
                            new_type: BlockTypeId::new(target_kind).expect("BlockTypeId"),
                            new_properties: s_obj.get("props").map(json_to_prop_map),
                            child_policy: ChildConversionPolicy::LiftToParent,
                        })
                        .expect("ChangeBlockType");
                    cs_vec.push(cs);
                }
                "toggleBold" => {
                    let cs = engine
                        .dispatch_command(Command::ToggleMark {
                            mark: MarkKind::Bold,
                        })
                        .expect("ToggleMark");
                    cs_vec.push(cs);
                }
                "insertAndDeleteSameTurn" => {
                    let target = parse_req_block_id(s_obj.get("targetBlockId"));
                    let cs_ins = engine
                        .dispatch_command(Command::InsertBlockAfterTarget {
                            target_block_id: target,
                            block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
                            properties: None,
                        })
                        .expect("InsertBlock temp");
                    let created_id = cs_ins.inserted_blocks[0];
                    let cs_del = engine
                        .dispatch_command(Command::DeleteBlocks {
                            block_ids: vec![created_id],
                        })
                        .expect("DeleteBlocks temp");
                    cs_vec.push(cs_ins);
                    cs_vec.push(cs_del);
                }
                "setTheme" => {
                    theme = parse_theme_mode(
                        s_obj
                            .get("themeMode")
                            .and_then(JsonValue::as_str)
                            .expect("themeMode"),
                    )?;
                }
                "setEditorMode" => {
                    let m = match s_obj
                        .get("editorMode")
                        .and_then(JsonValue::as_str)
                        .expect("mode")
                    {
                        "readOnly" => EditorMode::ReadOnly,
                        _ => EditorMode::Editable,
                    };
                    engine.set_mode(m);
                }
                "setDecorations" => {
                    decs = DecorationSet::new();
                    for d_val in s_obj
                        .get("decorations")
                        .and_then(JsonValue::as_array)
                        .expect("decorations")
                    {
                        decs.insert(parse_decoration(d_val.as_object().expect("dec")));
                    }
                }
                "setToggleExpanded" => {
                    let bid = parse_req_block_id(s_obj.get("blockId"));
                    let exp = s_obj
                        .get("expanded")
                        .and_then(JsonValue::as_bool)
                        .expect("expanded");
                    toggle_states.insert(bid, exp);
                }
                "rendererDesyncApplyNextUpdate" => {
                    let _u_skipped = session.update(
                        &mk_input(engine.state(), &env.views, theme, &decs, &toggle_states),
                        &[],
                    )?;
                    let u_second = session.update(
                        &mk_input(engine.state(), &env.views, theme, &decs, &toggle_states),
                        &[],
                    )?;
                    renderer.apply_update(&u_second)?;
                    continue;
                }
                other => panic!("vector {id}: unknown update action {other}"),
            }

            let cs_refs: Vec<&ravz_doc::kernel::ChangeSet> = cs_vec.iter().collect();
            let prev_tree_before = session.current_tree().cloned().expect("session tree");
            let upd = session.update(
                &mk_input(engine.state(), &env.views, theme, &decs, &toggle_states),
                &cs_refs,
            )?;
            renderer.apply_update(&upd)?;

            if is_oracle {
                let mut meter = Meter::new(env.cfg.limits.to_doc_limits());
                let cur_in = mk_input(engine.state(), &env.views, theme, &decs, &toggle_states);
                let (fresh_tree, _) = build_full(&cur_in, &env.cfg, &mut meter)?;
                let (fresh_decs, _) = project_decorations(&engine.state().doc, &decs, &env.cfg)?;
                let fresh_sel = project_selection(
                    &engine.state().doc,
                    &env.views,
                    &engine.state().selection,
                    env.cfg.offset_unit,
                    CaretAffinity::Downstream,
                )?;
                let fresh_proj =
                    build_projection(&fresh_tree, &fresh_decs, &fresh_sel, &env.cfg.capabilities)?;
                let inc_proj = renderer.project()?;
                let mut norm_fresh_proj = fresh_proj;
                norm_fresh_proj.epoch = inc_proj.epoch;
                assert_eq!(
                    encode_projection_canonical(&inc_proj),
                    encode_projection_canonical(&norm_fresh_proj),
                    "vector {id}: REN-005 incremental vs full rebuild projection mismatch"
                );

                // Cross-check `diff_trees` + `apply_patches` (`REN-004`, `REN-005`).
                let diff_ops = diff_trees(&prev_tree_before, &fresh_tree);
                let diff_applied = apply_patches(
                    &prev_tree_before,
                    &diff_ops,
                    fresh_tree.epoch,
                    Some(fresh_tree.context.clone()),
                )?;
                assert_eq!(
                    encode_render_tree_canonical(&diff_applied),
                    encode_render_tree_canonical(&fresh_tree),
                    "vector {id}: diff_trees + apply_patches mismatch"
                );
            }

            let upd_json = parse_json_str(&encode_update_canonical(&upd));
            step_summaries.push(upd_json);
        }
    }

    let final_proj = renderer.project()?;
    let proj_json = parse_json_str(&encode_projection_canonical(&final_proj));
    let mut out = BTreeMap::new();
    out.insert("updates".to_owned(), JsonValue::Array(step_summaries));
    out.insert("finalProjection".to_owned(), proj_json);
    Ok(JsonValue::Object(out))
}

fn exec_apply(input: &BTreeMap<String, JsonValue>) -> Result<JsonValue, RenderError> {
    let env = build_env_fixture(input)?;
    let r_input = RenderInput {
        doc: &env.doc,
        schema: &env.schema,
        views: &env.views,
        selection: &env.selection,
        editor_mode: env.editor_mode,
        composition: None,
        decorations: &env.decorations,
        theme_mode: env.theme_mode,
        toggle_states: None,
        unknown_marks: None,
        cancel: None,
    };
    let mut meter = Meter::new(env.cfg.limits.to_doc_limits());
    let (initial_tree, _) = build_full(&r_input, &env.cfg, &mut meter)?;
    let before_json = encode_render_tree_canonical(&initial_tree);

    let mut ops = Vec::new();
    for op_val in input.get("ops").and_then(JsonValue::as_array).expect("ops") {
        ops.push(parse_patch_op_fixture(
            op_val.as_object().expect("patch op"),
            &initial_tree,
            env.cfg.offset_unit,
        ));
    }

    let next_epoch = initial_tree
        .epoch
        .next()
        .unwrap_or_else(|| RenderEpoch::new(2));
    match apply_patches(&initial_tree, &ops, next_epoch, None) {
        Ok(next_tree) => {
            let preorder: Vec<JsonValue> = next_tree
                .preorder_nodes()
                .into_iter()
                .map(|n| JsonValue::Int(n.id.as_u128() as i64))
                .collect();
            let mut out = BTreeMap::new();
            out.insert(
                "nodeCount".to_owned(),
                JsonValue::Int(next_tree.node_count() as i64),
            );
            out.insert("preorderIds".to_owned(), JsonValue::Array(preorder));
            out.insert(
                "tree".to_owned(),
                parse_json_str(&encode_render_tree_canonical(&next_tree)),
            );
            Ok(JsonValue::Object(out))
        }
        Err(err) => {
            // Verify atomicity (`REN-004`): `initial_tree` must remain byte-for-byte identical!
            assert_eq!(
                encode_render_tree_canonical(&initial_tree),
                before_json,
                "REN-004 violated: initial_tree mutated on failed apply_patches"
            );
            Err(err)
        }
    }
}

fn parse_patch_op_fixture(
    obj: &BTreeMap<String, JsonValue>,
    ref_tree: &ravz_render::RenderTree,
    default_unit: OffsetUnit,
) -> PatchOp {
    let op = obj.get("op").and_then(JsonValue::as_str).expect("op");
    match op {
        "block.remove" => PatchOp::BlockRemove {
            block_id: parse_req_block_id(obj.get("blockId")),
        },
        "block.move" => PatchOp::BlockMove {
            block_id: parse_req_block_id(obj.get("blockId")),
            new_parent: parse_parent_field(obj.get("newParent")),
            anchor: parse_anchor_fixture(obj.get("anchor")),
        },
        "block.insertCloneOf" => {
            let template_id = parse_req_block_id(obj.get("templateBlockId"));
            let new_id = parse_req_block_id(obj.get("newId"));
            let template = ref_tree
                .preorder_nodes()
                .into_iter()
                .find(|n| n.id == template_id)
                .expect("templateBlockId")
                .clone();
            let mut node = template;
            node.id = new_id;
            node.children.clear();
            if let Some(txt) = obj.get("text").and_then(JsonValue::as_str) {
                node.content = Content::Rich(vec![Run {
                    text: Arc::from(txt),
                    styles: StyleSet::new(),
                    link: None,
                    atom: None,
                    is_hard_break: false,
                }]);
            }
            PatchOp::BlockInsert {
                parent: parse_parent_field(obj.get("parent")),
                anchor: parse_anchor_fixture(obj.get("anchor")),
                subtree: Arc::new(node),
            }
        }
        "text.edit" => {
            let unit = obj
                .get("unit")
                .and_then(JsonValue::as_str)
                .map(|s| OffsetUnit::from_wire_str(s).expect("unit"))
                .unwrap_or(default_unit);
            let ins_txt = obj
                .get("insertText")
                .and_then(JsonValue::as_str)
                .unwrap_or("");
            let runs = if ins_txt.is_empty() {
                Vec::new()
            } else {
                vec![Run {
                    text: Arc::from(ins_txt),
                    styles: StyleSet::new(),
                    link: None,
                    atom: None,
                    is_hard_break: false,
                }]
            };
            PatchOp::TextEdit {
                block_id: parse_req_block_id(obj.get("blockId")),
                offset: obj
                    .get("offset")
                    .and_then(JsonValue::as_i64)
                    .expect("offset") as u32,
                deleted_len: obj
                    .get("deletedLen")
                    .and_then(JsonValue::as_i64)
                    .unwrap_or(0) as u32,
                inserted_runs: runs,
                unit,
            }
        }
        other => panic!("unsupported patch fixture op {other}"),
    }
}

fn parse_anchor_fixture(val: Option<&JsonValue>) -> SiblingAnchor {
    let Some(obj) = val.and_then(JsonValue::as_object) else {
        return SiblingAnchor::FirstChild;
    };
    match obj
        .get("pos")
        .and_then(JsonValue::as_str)
        .unwrap_or("firstChild")
    {
        "firstChild" => SiblingAnchor::FirstChild,
        "afterSibling" => SiblingAnchor::AfterSibling(parse_req_block_id(obj.get("siblingId"))),
        other => panic!("unknown anchor pos {other}"),
    }
}

fn exec_project(
    id: &str,
    input: &BTreeMap<String, JsonValue>,
    is_oracle: bool,
) -> Result<JsonValue, RenderError> {
    let env = build_env_fixture(input)?;
    let mut session = RenderSession::new(env.cfg.clone(), Arc::clone(&env.views));
    let r_input = RenderInput {
        doc: &env.doc,
        schema: &env.schema,
        views: &env.views,
        selection: &env.selection,
        editor_mode: env.editor_mode,
        composition: None,
        decorations: &env.decorations,
        theme_mode: env.theme_mode,
        toggle_states: if env.toggle_states.is_empty() {
            None
        } else {
            Some(&env.toggle_states)
        },
        unknown_marks: if env.unknown_marks.is_empty() {
            None
        } else {
            Some(&env.unknown_marks)
        },
        cancel: None,
    };
    let r0 = session.reset(&r_input)?;
    let mut full_renderer = ReferenceRenderer::new(env.cfg.capabilities.clone());
    full_renderer.apply_reset(&r0);
    let full_proj = full_renderer.project()?;

    if let Some(win_arr) = input.get("partialWindow").and_then(JsonValue::as_array) {
        let mut win: BTreeSet<BlockId> = win_arr
            .iter()
            .map(|v| parse_req_block_id(Some(v)))
            .collect();
        let mut partial = ReferenceRenderer::new_partial(env.cfg.capabilities.clone(), win.clone());
        partial.apply_reset(&r0);
        if let Some(pull_arr) = input.get("pullBlocks").and_then(JsonValue::as_array) {
            for pv in pull_arr {
                win.insert(parse_req_block_id(Some(pv)));
            }
            partial.set_partial_window_and_pull(win.clone(), &session)?;
        }
        let mut partial_blocks = Vec::new();
        for &bid in &win {
            let pb = partial.project_partial_block(bid)?;
            if is_oracle {
                let fb = full_proj
                    .blocks
                    .iter()
                    .find(|b| b.id == bid)
                    .expect("block in full_proj");
                let mut fb_no_parent = fb.clone();
                fb_no_parent.parent_id = None;
                assert_eq!(
                    pb, fb_no_parent,
                    "vector {id}: partial mirror block mismatch on {bid}"
                );
            }
            let mut bo = BTreeMap::new();
            bo.insert("id".to_owned(), JsonValue::Int(pb.id.as_u128() as i64));
            bo.insert("text".to_owned(), JsonValue::String(pb.text));
            bo.insert(
                "role".to_owned(),
                JsonValue::String(pb.role.as_str().to_owned()),
            );
            partial_blocks.push(JsonValue::Object(bo));
        }
        let mut out = BTreeMap::new();
        out.insert("windowBlocks".to_owned(), JsonValue::Array(partial_blocks));
        return Ok(JsonValue::Object(out));
    }

    Ok(parse_json_str(&encode_projection_canonical(&full_proj)))
}

fn exec_derive_list(
    id: &str,
    input: &BTreeMap<String, JsonValue>,
    is_oracle: bool,
) -> Result<JsonValue, RenderError> {
    let env = build_env_fixture(input)?;
    let r_input = RenderInput {
        doc: &env.doc,
        schema: &env.schema,
        views: &env.views,
        selection: &env.selection,
        editor_mode: env.editor_mode,
        composition: None,
        decorations: &env.decorations,
        theme_mode: env.theme_mode,
        toggle_states: None,
        unknown_marks: None,
        cancel: None,
    };
    let mut meter = Meter::new(env.cfg.limits.to_doc_limits());
    let (tree, _) = build_full(&r_input, &env.cfg, &mut meter)?;

    if is_oracle {
        let oracle = naive_list_ordinals(&env.doc, &env.views);
        for node in tree.preorder_nodes() {
            assert_eq!(
                node.marker,
                oracle.get(&node.id).map(|l| l.marker),
                "vector {id}: derive.list oracle mismatch on {}",
                node.id
            );
        }
    }

    let mut items = Vec::new();
    for node in tree.preorder_nodes() {
        if let Some(m) = node.marker {
            let mut o = BTreeMap::new();
            o.insert("id".to_owned(), JsonValue::Int(node.id.as_u128() as i64));
            o.insert(
                "family".to_owned(),
                JsonValue::String(m.family.as_str().to_owned()),
            );
            o.insert(
                "style".to_owned(),
                JsonValue::String(m.style.as_str().to_owned()),
            );
            o.insert("ordinal".to_owned(), JsonValue::Int(i64::from(m.ordinal)));
            o.insert("depth".to_owned(), JsonValue::Int(i64::from(m.depth)));
            o.insert(
                "asciiMarker".to_owned(),
                JsonValue::String(format_marker_ascii(m, node.semantics.state.checked)),
            );
            o.insert(
                "posInSet".to_owned(),
                JsonValue::Int(i64::from(node.semantics.pos_in_set.unwrap_or(0))),
            );
            o.insert(
                "setSize".to_owned(),
                JsonValue::Int(i64::from(node.semantics.set_size.unwrap_or(0))),
            );
            items.push(JsonValue::Object(o));
        }
    }
    let mut out = BTreeMap::new();
    out.insert("items".to_owned(), JsonValue::Array(items));
    Ok(JsonValue::Object(out))
}

fn exec_derive_table(input: &BTreeMap<String, JsonValue>) -> Result<JsonValue, RenderError> {
    let env = build_env_fixture(input)?;
    let r_input = RenderInput {
        doc: &env.doc,
        schema: &env.schema,
        views: &env.views,
        selection: &env.selection,
        editor_mode: env.editor_mode,
        composition: None,
        decorations: &env.decorations,
        theme_mode: env.theme_mode,
        toggle_states: None,
        unknown_marks: None,
        cancel: None,
    };
    let mut meter = Meter::new(env.cfg.limits.to_doc_limits());
    let (tree, diags) = build_full(&r_input, &env.cfg, &mut meter)?;

    let target_id = parse_req_block_id(input.get("tableBlockId"));
    let node = tree
        .preorder_nodes()
        .into_iter()
        .find(|n| n.id == target_id)
        .expect("tableBlockId in tree");

    let mut out = BTreeMap::new();
    if let Some(grid) = &node.table_grid {
        out.insert(
            "columnCount".to_owned(),
            JsonValue::Int(i64::from(grid.col_count)),
        );
        out.insert(
            "rowCount".to_owned(),
            JsonValue::Int(i64::from(grid.row_count)),
        );
        out.insert(
            "hasHeaderRow".to_owned(),
            JsonValue::Bool(grid.has_header_row),
        );
        out.insert(
            "degradedFallback".to_owned(),
            JsonValue::Bool(grid.degraded_fallback),
        );
    }
    let diag_codes: Vec<JsonValue> = diags
        .iter()
        .map(|d| JsonValue::String(d.code.to_owned()))
        .collect();
    out.insert("diagnosticCodes".to_owned(), JsonValue::Array(diag_codes));
    Ok(JsonValue::Object(out))
}

fn exec_decorations_merge(
    id: &str,
    input: &BTreeMap<String, JsonValue>,
    is_oracle: bool,
) -> Result<JsonValue, RenderError> {
    let env = build_env_fixture(input)?;
    let r_input = RenderInput {
        doc: &env.doc,
        schema: &env.schema,
        views: &env.views,
        selection: &env.selection,
        editor_mode: env.editor_mode,
        composition: None,
        decorations: &env.decorations,
        theme_mode: env.theme_mode,
        toggle_states: None,
        unknown_marks: None,
        cancel: None,
    };
    let mut meter = Meter::new(env.cfg.limits.to_doc_limits());
    let (tree, _) = build_full(&r_input, &env.cfg, &mut meter)?;
    let (proj_decs, diags) = project_decorations(&env.doc, &env.decorations, &env.cfg)?;

    let target_id = parse_req_block_id(input.get("blockId"));
    let node = tree
        .preorder_nodes()
        .into_iter()
        .find(|n| n.id == target_id)
        .expect("blockId in tree");
    let block_decs = proj_decs.for_block(target_id);
    let segs = segments_for_block(node, block_decs, env.cfg.offset_unit, &env.cfg.limits)?;

    if is_oracle {
        let oracle_segs = naive_per_scalar_segments(node, block_decs, env.cfg.offset_unit)?;
        assert_eq!(
            segs, oracle_segs,
            "vector {id}: sweep-line segments_for_block vs naive_per_scalar_segments mismatch"
        );
    }

    let seg_json: Vec<JsonValue> = segs
        .iter()
        .map(|s| {
            let mut m = BTreeMap::new();
            m.insert("start".to_owned(), JsonValue::Int(i64::from(s.start)));
            m.insert("end".to_owned(), JsonValue::Int(i64::from(s.end)));
            m.insert("text".to_owned(), JsonValue::String(s.text.clone()));
            m.insert(
                "decorationIds".to_owned(),
                JsonValue::Array(
                    s.decoration_ids
                        .iter()
                        .map(|d| JsonValue::Int(d.0 as i64))
                        .collect(),
                ),
            );
            JsonValue::Object(m)
        })
        .collect();

    let diag_codes: Vec<JsonValue> = diags
        .iter()
        .map(|d| JsonValue::String(d.code.to_owned()))
        .collect();
    let mut out = BTreeMap::new();
    out.insert(
        "projectedCount".to_owned(),
        JsonValue::Int(proj_decs.total_count() as i64),
    );
    out.insert("segments".to_owned(), JsonValue::Array(seg_json));
    out.insert("diagnosticCodes".to_owned(), JsonValue::Array(diag_codes));
    Ok(JsonValue::Object(out))
}

fn exec_selection_fragments(
    id: &str,
    input: &BTreeMap<String, JsonValue>,
    is_oracle: bool,
) -> Result<JsonValue, RenderError> {
    let env = build_env_fixture(input)?;
    let sel_view =
        if let Some(raw_sv) = input.get("rawSelectionView").and_then(JsonValue::as_object) {
            parse_raw_selection_view(raw_sv)
        } else {
            project_selection(
                &env.doc,
                &env.views,
                &env.selection,
                env.cfg.offset_unit,
                CaretAffinity::Downstream,
            )?
        };

    let frags: Vec<_> = sel_view
        .fragments(&env.doc, &env.views, env.cfg.offset_unit, &env.cfg.limits)?
        .collect::<Result<Vec<_>, _>>()?;

    if is_oracle {
        let oracle_frags =
            naive_selection_fragments(&env.doc, &env.views, &sel_view, env.cfg.offset_unit)?;
        assert_eq!(
            frags, oracle_frags,
            "vector {id}: SelectionView::fragments vs naive_selection_fragments mismatch"
        );
    }

    let frag_json: Vec<JsonValue> = frags
        .iter()
        .map(|f| {
            let mut m = BTreeMap::new();
            m.insert(
                "blockId".to_owned(),
                JsonValue::Int(f.block_id.as_u128() as i64),
            );
            m.insert("start".to_owned(), JsonValue::Int(i64::from(f.start)));
            m.insert("end".to_owned(), JsonValue::Int(i64::from(f.end)));
            m.insert(
                "isNodeSelected".to_owned(),
                JsonValue::Bool(f.is_node_selected),
            );
            JsonValue::Object(m)
        })
        .collect();

    let mut out = BTreeMap::new();
    out.insert(
        "fragmentCount".to_owned(),
        JsonValue::Int(frag_json.len() as i64),
    );
    out.insert("fragments".to_owned(), JsonValue::Array(frag_json));
    Ok(JsonValue::Object(out))
}

fn parse_raw_selection_view(obj: &BTreeMap<String, JsonValue>) -> SelectionView {
    match obj.get("kind").and_then(JsonValue::as_str).expect("kind") {
        "none" => SelectionView::None,
        "caret" => SelectionView::Caret {
            block_id: parse_req_block_id(obj.get("blockId")),
            offset: obj
                .get("offset")
                .and_then(JsonValue::as_i64)
                .expect("offset") as u32,
            affinity: CaretAffinity::Downstream,
        },
        "node" => SelectionView::Node {
            block_id: parse_req_block_id(obj.get("blockId")),
        },
        "range" => SelectionView::Range {
            anchor: SelectionEndpoint {
                block_id: parse_req_block_id(obj.get("anchorBlockId")),
                offset: obj
                    .get("anchorOffset")
                    .and_then(JsonValue::as_i64)
                    .expect("anchorOffset") as u32,
            },
            focus: SelectionEndpoint {
                block_id: parse_req_block_id(obj.get("focusBlockId")),
                offset: obj
                    .get("focusOffset")
                    .and_then(JsonValue::as_i64)
                    .expect("focusOffset") as u32,
            },
            direction: SelectionDirection::Forward,
        },
        other => panic!("unsupported rawSelectionView kind {other}"),
    }
}

fn exec_style_resolve(input: &BTreeMap<String, JsonValue>) -> Result<JsonValue, RenderError> {
    let cfg = parse_config(input)?;
    let theme = match input.get("themeMode").and_then(JsonValue::as_str) {
        Some(s) => parse_theme_mode(s)?,
        None => ThemeMode::Light,
    };

    let mut out = BTreeMap::new();
    if let Some(role_id) = input.get("role").and_then(JsonValue::as_str) {
        let (resolved, diag) = resolve_role(role_id, theme);
        out.insert(
            "requestedRole".to_owned(),
            JsonValue::String(resolved.requested_role),
        );
        out.insert(
            "resolvedRole".to_owned(),
            JsonValue::String(resolved.resolved_role.to_owned()),
        );
        out.insert(
            "themeMode".to_owned(),
            JsonValue::String(resolved.mode.as_str().to_owned()),
        );
        out.insert(
            "usedFallback".to_owned(),
            JsonValue::Bool(resolved.used_fallback),
        );
        out.insert(
            "textColor".to_owned(),
            JsonValue::String(resolved.text_color),
        );
        out.insert(
            "surfaceColor".to_owned(),
            JsonValue::String(resolved.surface_color),
        );
        out.insert(
            "fontSize64".to_owned(),
            JsonValue::Int(i64::from(resolved.font_size.raw_64ths())),
        );
        out.insert(
            "lineHeight64".to_owned(),
            JsonValue::Int(i64::from(resolved.line_height.raw_64ths())),
        );
        out.insert(
            "diagnosticCode".to_owned(),
            diag.map_or(JsonValue::Null, |d| JsonValue::String(d.code.to_owned())),
        );
    }

    if let Some(urls) = input.get("classifyUrls").and_then(JsonValue::as_array) {
        let mut classified = BTreeMap::new();
        for u in urls {
            let s = u.as_str().expect("url string");
            let c = cfg.link_policy.classify(s);
            classified.insert(s.to_owned(), JsonValue::String(c.as_str().to_owned()));
        }
        out.insert(
            "urlClassifications".to_owned(),
            JsonValue::Object(classified),
        );
    }

    Ok(JsonValue::Object(out))
}

fn exec_semantics(
    id: &str,
    input: &BTreeMap<String, JsonValue>,
    is_oracle: bool,
) -> Result<JsonValue, RenderError> {
    let env = build_env_fixture(input)?;
    let r_input = RenderInput {
        doc: &env.doc,
        schema: &env.schema,
        views: &env.views,
        selection: &env.selection,
        editor_mode: env.editor_mode,
        composition: None,
        decorations: &env.decorations,
        theme_mode: env.theme_mode,
        toggle_states: if env.toggle_states.is_empty() {
            None
        } else {
            Some(&env.toggle_states)
        },
        unknown_marks: None,
        cancel: None,
    };
    let mut meter = Meter::new(env.cfg.limits.to_doc_limits());
    let (tree, _) = build_full(&r_input, &env.cfg, &mut meter)?;

    let mut nodes_map = BTreeMap::new();
    for node in tree.preorder_nodes() {
        if is_oracle && node.placeholder.is_none() {
            let exp = naive_semantics_role_for_kind(&node.kind);
            if exp != A11yRole::Unsupported {
                assert_eq!(
                    node.semantics.role, exp,
                    "vector {id}: semantics role oracle mismatch on {}",
                    node.id
                );
            }
        }
        let mut s = BTreeMap::new();
        s.insert(
            "role".to_owned(),
            JsonValue::String(node.semantics.role.as_str().to_owned()),
        );
        s.insert("editable".to_owned(), JsonValue::Bool(node.editable));
        s.insert(
            "readOnly".to_owned(),
            JsonValue::Bool(node.semantics.state.read_only),
        );
        if let Some(lvl) = node.semantics.level {
            s.insert("level".to_owned(), JsonValue::Int(i64::from(lvl)));
        }
        if let Some(chk) = node.semantics.state.checked {
            s.insert("checked".to_owned(), JsonValue::Bool(chk));
        }
        if let Some(exp) = node.semantics.state.expanded {
            s.insert("expanded".to_owned(), JsonValue::Bool(exp));
        }
        if let Some(nm) = &node.semantics.name {
            s.insert("name".to_owned(), JsonValue::String(nm.clone()));
        }
        let acts: Vec<JsonValue> = node
            .semantics
            .actions
            .iter()
            .map(|a| JsonValue::String(a.as_str().to_owned()))
            .collect();
        s.insert("actions".to_owned(), JsonValue::Array(acts));
        nodes_map.insert(node.id.as_u128().to_string(), JsonValue::Object(s));
    }

    let mut out = BTreeMap::new();
    out.insert("nodes".to_owned(), JsonValue::Object(nodes_map));
    Ok(JsonValue::Object(out))
}

fn exec_units_convert(input: &BTreeMap<String, JsonValue>) -> Result<JsonValue, RenderError> {
    let text = input.get("text").and_then(JsonValue::as_str).expect("text");
    let src = OffsetUnit::from_wire_str(
        input
            .get("fromUnit")
            .and_then(JsonValue::as_str)
            .expect("fromUnit"),
    )?;
    let dst = OffsetUnit::from_wire_str(
        input
            .get("toUnit")
            .and_then(JsonValue::as_str)
            .expect("toUnit"),
    )?;
    let offset = input
        .get("offset")
        .and_then(JsonValue::as_i64)
        .expect("offset") as u32;
    let u8_off = src.to_utf8(text, offset)?;
    let converted = dst.from_utf8(text, u8_off)?;

    let mut out = BTreeMap::new();
    out.insert(
        "convertedOffset".to_owned(),
        JsonValue::Int(i64::from(converted)),
    );
    out.insert(
        "utf8Len".to_owned(),
        JsonValue::Int(i64::from(OffsetUnit::Utf8.measure_text(text)?)),
    );
    out.insert(
        "utf16Len".to_owned(),
        JsonValue::Int(i64::from(OffsetUnit::Utf16.measure_text(text)?)),
    );
    out.insert(
        "scalarLen".to_owned(),
        JsonValue::Int(i64::from(OffsetUnit::Scalar.measure_text(text)?)),
    );
    Ok(JsonValue::Object(out))
}

fn exec_views_registry(input: &BTreeMap<String, JsonValue>) -> Result<JsonValue, RenderError> {
    let env = build_env_fixture(input)?;
    let r_input = RenderInput {
        doc: &env.doc,
        schema: &env.schema,
        views: &env.views,
        selection: &env.selection,
        editor_mode: env.editor_mode,
        composition: None,
        decorations: &env.decorations,
        theme_mode: env.theme_mode,
        toggle_states: None,
        unknown_marks: None,
        cancel: None,
    };
    let mut meter = Meter::new(env.cfg.limits.to_doc_limits());
    let (tree_a, _) = build_full(&r_input, &env.cfg, &mut meter)?;

    let mut alt_cfg = env.cfg.clone();
    alt_cfg.capabilities = PlatformCapabilities {
        supported_islands: BTreeSet::from(["alt.island".to_owned()]),
        offset_unit: env.cfg.offset_unit,
        supports_line_boxes: !env.cfg.capabilities.supports_line_boxes,
        supports_text_measurement: !env.cfg.capabilities.supports_text_measurement,
    };
    let mut meter_b = Meter::new(alt_cfg.limits.to_doc_limits());
    let (tree_b, _) = build_full(&r_input, &alt_cfg, &mut meter_b)?;
    let capability_independent =
        encode_render_tree_canonical(&tree_a) == encode_render_tree_canonical(&tree_b);

    let mut out = BTreeMap::new();
    out.insert(
        "capabilityIndependent".to_owned(),
        JsonValue::Bool(capability_independent),
    );
    out.insert(
        "registeredCount".to_owned(),
        JsonValue::Int(env.views.len() as i64),
    );
    out.insert(
        "tree".to_owned(),
        parse_json_str(&encode_render_tree_canonical(&tree_a)),
    );
    Ok(JsonValue::Object(out))
}

fn exec_geometry_fake(input: &BTreeMap<String, JsonValue>) -> Result<JsonValue, RenderError> {
    let env = build_env_fixture(input)?;
    let r_input = RenderInput {
        doc: &env.doc,
        schema: &env.schema,
        views: &env.views,
        selection: &env.selection,
        editor_mode: env.editor_mode,
        composition: None,
        decorations: &env.decorations,
        theme_mode: env.theme_mode,
        toggle_states: None,
        unknown_marks: None,
        cancel: None,
    };
    let mut meter = Meter::new(env.cfg.limits.to_doc_limits());
    let (tree, _) = build_full(&r_input, &env.cfg, &mut meter)?;

    let mut fcfg = FakeLayoutConfig::default();
    if let Some(cols) = input.get("columnsPerLine").and_then(JsonValue::as_i64) {
        fcfg.columns_per_line = cols as u32;
    }
    let mut rtl = BTreeSet::new();
    if let Some(arr) = input.get("rtlBlocks").and_then(JsonValue::as_array) {
        for v in arr {
            rtl.insert(parse_req_block_id(Some(v)));
        }
    }
    let mut unavail = BTreeSet::new();
    if let Some(arr) = input.get("unavailableBlocks").and_then(JsonValue::as_array) {
        for v in arr {
            unavail.insert(parse_req_block_id(Some(v)));
        }
    }

    let layout = FakeLayout::from_tree(&env.doc, &env.views, &tree, fcfg, rtl, unavail);
    let query_epoch = input
        .get("queryEpoch")
        .and_then(JsonValue::as_i64)
        .map(|n| RenderEpoch::new(n as u64))
        .unwrap_or(tree.epoch);

    let mut out = BTreeMap::new();
    if let Some(cr) = input.get("caretQuery").and_then(JsonValue::as_object) {
        let bid = parse_req_block_id(cr.get("blockId"));
        let offset = cr
            .get("offset")
            .and_then(JsonValue::as_i64)
            .expect("offset") as u32;
        let affinity = match cr
            .get("affinity")
            .and_then(JsonValue::as_str)
            .unwrap_or("downstream")
        {
            "upstream" => CaretAffinity::Upstream,
            _ => CaretAffinity::Downstream,
        };
        let rect = layout.caret_rect(&CaretRectQuery {
            epoch: query_epoch,
            block_id: bid,
            offset,
            unit: env.cfg.offset_unit,
            affinity,
        })?;
        let (cx, cy) = rect.center();
        let hit = layout.hit_test(&HitTestQuery {
            epoch: query_epoch,
            x: cx,
            y: cy,
            unit: env.cfg.offset_unit,
        })?;
        hit.validate(tree.epoch, &env.doc)?;

        let mut r_obj = BTreeMap::new();
        r_obj.insert(
            "x64".to_owned(),
            JsonValue::Int(i64::from(rect.x.raw_64ths())),
        );
        r_obj.insert(
            "y64".to_owned(),
            JsonValue::Int(i64::from(rect.y.raw_64ths())),
        );
        r_obj.insert(
            "width64".to_owned(),
            JsonValue::Int(i64::from(rect.width.raw_64ths())),
        );
        r_obj.insert(
            "height64".to_owned(),
            JsonValue::Int(i64::from(rect.height.raw_64ths())),
        );
        out.insert("caretRect".to_owned(), JsonValue::Object(r_obj));
        out.insert(
            "roundTripOffset".to_owned(),
            JsonValue::Int(i64::from(hit.offset)),
        );
        out.insert(
            "roundTripBlockId".to_owned(),
            JsonValue::Int(hit.block_id.as_u128() as i64),
        );
    }

    if let Some(sr) = input.get("selectionQuery").and_then(JsonValue::as_object) {
        let anchor = SelectionEndpoint {
            block_id: parse_req_block_id(sr.get("anchorBlockId")),
            offset: sr
                .get("anchorOffset")
                .and_then(JsonValue::as_i64)
                .expect("anchorOffset") as u32,
        };
        let focus = SelectionEndpoint {
            block_id: parse_req_block_id(sr.get("focusBlockId")),
            offset: sr
                .get("focusOffset")
                .and_then(JsonValue::as_i64)
                .expect("focusOffset") as u32,
        };
        let rects = layout.selection_rects(&SelectionRectsQuery {
            epoch: query_epoch,
            anchor,
            focus,
            unit: env.cfg.offset_unit,
        })?;
        out.insert(
            "selectionRectCount".to_owned(),
            JsonValue::Int(rects.len() as i64),
        );
    }

    if let Some(rep) = input.get("metricsReport").and_then(JsonValue::as_object) {
        let mut cache = BlockMetricsCache::new(tree.epoch);
        let r_epoch = rep
            .get("epoch")
            .and_then(JsonValue::as_i64)
            .map(|n| RenderEpoch::new(n as u64))
            .unwrap_or(tree.epoch);
        let bid = parse_req_block_id(rep.get("blockId"));
        let w64 = rep
            .get("contentWidth64")
            .and_then(JsonValue::as_i64)
            .unwrap_or(6400) as i32;
        let h64 = rep
            .get("blockHeight64")
            .and_then(JsonValue::as_i64)
            .unwrap_or(1280) as i32;
        cache.record_report(BlockMetricsReport {
            epoch: r_epoch,
            block_id: bid,
            content_width: FixedPx::from_raw_64ths(w64),
            block_height: FixedPx::from_raw_64ths(h64),
        })?;
        let stored = cache.height_of(bid)?;
        out.insert(
            "cachedHeight64".to_owned(),
            JsonValue::Int(i64::from(stored.raw_64ths())),
        );
    }

    if let Some(lookup_uncached) = input.get("lookupUncachedBlockId") {
        let cache = BlockMetricsCache::new(tree.epoch);
        let bid = parse_req_block_id(Some(lookup_uncached));
        let _ = cache.height_of(bid)?;
    }

    if let Some(scroll_bid) = input.get("scrollBlockId") {
        let bid = parse_req_block_id(Some(scroll_bid));
        let req = ScrollRequest {
            epoch: query_epoch,
            target: ScrollTarget::Block { block_id: bid },
            unit: env.cfg.offset_unit,
            policy: ScrollPolicy::Nearest,
            margin: FixedPx::from_raw_64ths(64 * 8),
        };
        let scroll_y =
            layout.resolve_scroll_offset(&req, FixedPx::ZERO, FixedPx::from_raw_64ths(64 * 100))?;
        out.insert(
            "resolvedScrollY64".to_owned(),
            JsonValue::Int(i64::from(scroll_y.raw_64ths())),
        );
    }

    Ok(JsonValue::Object(out))
}

fn assert_json_subset(actual: &JsonValue, expected: &JsonValue, ctx: &str) {
    match (actual, expected) {
        (JsonValue::Object(a_map), JsonValue::Object(e_map)) => {
            for (k, e_val) in e_map {
                let a_val = a_map
                    .get(k)
                    .unwrap_or_else(|| panic!("{ctx}: missing expected key '{k}' in {a_map:?}"));
                assert_json_subset(a_val, e_val, &format!("{ctx}.{k}"));
            }
        }
        (JsonValue::Array(a_arr), JsonValue::Array(e_arr)) => {
            assert_eq!(
                a_arr.len(),
                e_arr.len(),
                "{ctx}: array length mismatch (actual {}, expected {}): actual={a_arr:?}",
                a_arr.len(),
                e_arr.len()
            );
            for (i, (a_el, e_el)) in a_arr.iter().zip(e_arr.iter()).enumerate() {
                assert_json_subset(a_el, e_el, &format!("{ctx}[{i}]"));
            }
        }
        _ => {
            assert_eq!(actual, expected, "{ctx}: value mismatch");
        }
    }
}
