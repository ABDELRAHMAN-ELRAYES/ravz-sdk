//! Unit & property tests for `RenderTree`, identity, canonical runs, locality (`build_subtree` /
//! `build_children_range`), derived list/table semantics, style role/token parity, accessibility
//! semantics matrix & state-parity, `ViewRegistry`, islands, and unknown content (`§6`, `§7`, `§10`, `§11`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ravz_doc::kernel::Selection;
use ravz_doc::richtext::{
    InlineAttrValue, InlineAttrs, InlineSegment, Mark, MarkSet, RichText, INLINE_NODE_UTF16_LEN,
    INLINE_NODE_UTF8_LEN,
};
use ravz_doc::{
    builtin, codes, parse_json_bounded, BlockDefinition, BlockRegistry, BlockTypeId,
    ChildConstraint, CodecLimits, Document, Meter, NewBlock, ParentId, PropertyMap,
    PropertyValidator, PropertyValue, SeededIdGenerator, TextCapability, UnknownBlockPolicy,
};
use ravz_editor::plugins::DecorationSet;
use ravz_editor::EditorMode;

use ravz_render::testing::{naive_list_ordinals, naive_semantics_role_for_kind};
use ravz_render::{
    build_children_range, build_full, build_projection, build_subtree, encode_block_node_canonical,
    encode_render_tree_canonical, resolve_role, A11yRole, AttrKey, AttrMapping, AttrTransform,
    AttrValue, BlockRole, ChildrenLayoutHint, ContentMapping, IslandFallback, IslandInteraction,
    IslandSpec, LinkClassification, MarkerStyle, OffsetUnit, PlatformCapabilities, RenderConfig,
    RenderInput, RoleSelector, SelectionView, SizePolicy, StyleRef, ThemeMode, ToggleExpansionMap,
    UnknownReason, ViewClass, ViewRegistry, ViewRegistryBuilder, ViewSpec, ALL_ROLE_SPECS,
};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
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

#[test]
fn full_build_coverage_order_identity_lossless_text_and_locality() {
    let schema = BlockRegistry::with_builtins();
    let views = ViewRegistry::with_builtins(&schema).unwrap();
    let mut ids = SeededIdGenerator::new(42, 1);
    let mut doc = Document::with_generator(&mut ids);

    let mut mention_attrs = InlineAttrs::new();
    mention_attrs.insert("id".to_owned(), InlineAttrValue::String("u_1".to_owned()));
    mention_attrs.insert(
        "label".to_owned(),
        InlineAttrValue::String("@alice".to_owned()),
    );
    let rt = RichText::from_segments(vec![
        InlineSegment::Text {
            text: "Hello ".to_owned(),
            marks: MarkSet::from_marks([Mark::Italic, Mark::Bold]).unwrap(),
        },
        InlineSegment::InlineNode {
            kind: builtin::INLINE_MENTION.to_owned(),
            attrs: mention_attrs,
            marks: MarkSet::new(),
        },
        InlineSegment::HardBreak,
        InlineSegment::Text {
            text: "world 👨‍👩‍👧‍👦".to_owned(),
            marks: MarkSet::from_marks([
                Mark::link("https://ravz.dev", Some("Ravz".to_owned())).unwrap()
            ])
            .unwrap(),
        },
    ])
    .unwrap();

    let p1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
                content: rt.clone(),
                properties: None,
            },
            &schema,
            &mut ids,
        )
        .unwrap();

    let mut toggle_props = PropertyMap::new();
    toggle_props.insert("collapsed_default".to_owned(), PropertyValue::Bool(true));
    let tog = doc
        .insert_block(
            ParentId::Root,
            Some(p1),
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::TOGGLE),
                content: RichText::plain("Details"),
                properties: Some(toggle_props),
            },
            &schema,
            &mut ids,
        )
        .unwrap();

    let child1 = doc
        .insert_block(
            ParentId::Block(tog),
            None,
            NewBlock::paragraph("Nested 1"),
            &schema,
            &mut ids,
        )
        .unwrap();
    let child2 = doc
        .insert_block(
            ParentId::Block(tog),
            Some(child1),
            NewBlock::paragraph("Nested 2"),
            &schema,
            &mut ids,
        )
        .unwrap();

    let cfg = RenderConfig::default().with_offset_unit(OffsetUnit::Utf16);
    let decs = DecorationSet::new();
    let input = RenderInput {
        doc: &doc,
        schema: &schema,
        views: &views,
        selection: &Selection::None,
        editor_mode: EditorMode::Editable,
        composition: None,
        decorations: &decs,
        theme_mode: ThemeMode::Light,
        toggle_states: None,
        unknown_marks: None,
        cancel: None,
    };

    let mut meter = Meter::new(cfg.limits.to_doc_limits());
    let (tree, diags) = build_full(&input, &cfg, &mut meter).unwrap();
    assert!(diags.is_empty());

    // REN-001 & REN-002: exact coverage & pre-order
    let pre_ids: Vec<_> = tree.preorder_nodes().into_iter().map(|n| n.id).collect();
    assert_eq!(pre_ids, vec![p1, tog, child1, child2]);

    // REN-003: unique deterministic RenderIds
    let render_ids = tree.all_render_ids();
    let unique: BTreeSet<_> = render_ids.iter().copied().collect();
    assert_eq!(render_ids.len(), unique.len());

    // REN-007 & REN-008: canonical runs & lossless text/length
    let p1_node = tree.find_block(p1).unwrap();
    assert!(p1_node.content.is_canonical());
    assert_eq!(p1_node.content.to_canonical_text(), rt.to_plain_text());
    assert_eq!(p1_node.content.len_utf8(), rt.len_utf8());
    assert_eq!(INLINE_NODE_UTF8_LEN, 3);
    assert_eq!(INLINE_NODE_UTF16_LEN, 1);

    // Locality (`§13.2`): `build_subtree` and `build_children_range` match `build_full` byte-for-byte!
    for &bid in &[p1, tog, child1, child2] {
        let mut sm = Meter::new(cfg.limits.to_doc_limits());
        let (sub_node, _) = build_subtree(&input, bid, &cfg, &mut sm).unwrap();
        let full_node = tree.find_block(bid).unwrap();
        assert_eq!(
            encode_block_node_canonical(sub_node.as_ref()),
            encode_block_node_canonical(full_node.as_ref())
        );
    }

    let mut rm = Meter::new(cfg.limits.to_doc_limits());
    let (range_nodes, _) =
        build_children_range(&input, ParentId::Block(tog), 1, 2, &cfg, &mut rm).unwrap();
    assert_eq!(range_nodes.len(), 1);
    assert_eq!(
        encode_block_node_canonical(range_nodes[0].as_ref()),
        encode_block_node_canonical(tree.find_block(child2).unwrap().as_ref())
    );

    // Determinism across repeated builds
    let mut m2 = Meter::new(cfg.limits.to_doc_limits());
    let (tree2, _) = build_full(&input, &cfg, &mut m2).unwrap();
    assert_eq!(
        encode_render_tree_canonical(&tree),
        encode_render_tree_canonical(&tree2)
    );
}

#[test]
fn list_ordinals_start_interruption_depth_and_table_fallback_match_oracles() {
    let schema = BlockRegistry::with_builtins();
    let views = ViewRegistry::with_builtins(&schema).unwrap();
    let mut ids = SeededIdGenerator::new(7, 7);
    let mut doc = Document::with_generator(&mut ids);

    // Numbered run starting at 5, followed by another numbered item (-> 6), interrupted by bullet, then numbered (-> 1)!
    let mut start5 = PropertyMap::new();
    start5.insert("start".to_owned(), PropertyValue::Int(5));
    let n1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::NUMBERED_LIST_ITEM),
                content: RichText::plain("Five"),
                properties: Some(start5),
            },
            &schema,
            &mut ids,
        )
        .unwrap();
    let n2 = doc
        .insert_block(
            ParentId::Root,
            Some(n1),
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::NUMBERED_LIST_ITEM),
                content: RichText::plain("Six"),
                properties: None,
            },
            &schema,
            &mut ids,
        )
        .unwrap();
    // Nested numbered items under `n2` -> depth 2 (`LowerAlpha`), depth 3 (`LowerRoman`)
    let n2_sub = doc
        .insert_block(
            ParentId::Block(n2),
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::NUMBERED_LIST_ITEM),
                content: RichText::plain("Nested alpha"),
                properties: None,
            },
            &schema,
            &mut ids,
        )
        .unwrap();
    let n2_sub2 = doc
        .insert_block(
            ParentId::Block(n2_sub),
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::NUMBERED_LIST_ITEM),
                content: RichText::plain("Nested roman"),
                properties: None,
            },
            &schema,
            &mut ids,
        )
        .unwrap();

    // Interrupter: bullet list item
    let bul = doc
        .insert_block(
            ParentId::Root,
            Some(n2),
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::BULLET_LIST_ITEM),
                content: RichText::plain("Bullet interrupter"),
                properties: None,
            },
            &schema,
            &mut ids,
        )
        .unwrap();
    // Fresh numbered run -> resets to ordinal 1
    let n3 = doc
        .insert_block(
            ParentId::Root,
            Some(bul),
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::NUMBERED_LIST_ITEM),
                content: RichText::plain("Restarted one"),
                properties: None,
            },
            &schema,
            &mut ids,
        )
        .unwrap();

    // Valid rectangular 2x2 table with header row
    let tbl_defaults = schema
        .get(&BlockTypeId::from_static(builtin::TABLE))
        .unwrap()
        .validator
        .default_properties();
    let tbl = doc
        .insert_block(
            ParentId::Root,
            Some(n3),
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::TABLE),
                content: RichText::empty(),
                properties: Some(tbl_defaults),
            },
            &schema,
            &mut ids,
        )
        .unwrap();

    let cfg = RenderConfig::default();
    let decs = DecorationSet::new();
    let input = RenderInput {
        doc: &doc,
        schema: &schema,
        views: &views,
        selection: &Selection::None,
        editor_mode: EditorMode::Editable,
        composition: None,
        decorations: &decs,
        theme_mode: ThemeMode::Light,
        toggle_states: None,
        unknown_marks: None,
        cancel: None,
    };
    let mut meter = Meter::new(cfg.limits.to_doc_limits());
    let (tree, diags) = build_full(&input, &cfg, &mut meter).unwrap();
    assert!(diags.is_empty());

    let oracle = naive_list_ordinals(&doc, &views);
    for node in tree.preorder_nodes() {
        assert_eq!(node.marker, oracle.get(&node.id).map(|l| l.marker));
    }

    assert_eq!(tree.find_block(n1).unwrap().marker.unwrap().ordinal, 5);
    assert_eq!(tree.find_block(n2).unwrap().marker.unwrap().ordinal, 6);
    assert_eq!(
        tree.find_block(n2_sub).unwrap().marker.unwrap().style,
        MarkerStyle::LowerAlpha
    );
    assert_eq!(
        tree.find_block(n2_sub2).unwrap().marker.unwrap().style,
        MarkerStyle::LowerRoman
    );
    assert_eq!(tree.find_block(n3).unwrap().marker.unwrap().ordinal, 1);

    let grid = tree.find_block(tbl).unwrap().table_grid.as_ref().unwrap();
    assert_eq!((grid.row_count, grid.col_count), (2, 2));
    assert!(!grid.degraded_fallback);
    assert!(grid.rows[0].is_header_row);
    assert!(!grid.rows[1].is_header_row);

    // Malformed table fallback test (`§7.3`: ragged rows degrade with REN-013 diagnostic without panic)
    let mut ragged_block = doc.block(tbl).unwrap().clone();
    ragged_block.properties.insert(
        "rows".to_owned(),
        PropertyValue::List(vec![PropertyValue::List(vec![PropertyValue::String(
            "only-one-cell".to_owned(),
        )])]),
    );
    let (fallback_grid, diag) = ravz_render::derive_property_matrix_table(&ragged_block);
    assert!(fallback_grid.degraded_fallback);
    assert_eq!(diag.unwrap().code, codes::REN_013.as_str());
}

#[test]
fn style_roles_and_a11y_semantics_contracts_match_rust_and_satisfy_coverage_and_state_parity() {
    let root = workspace_root();

    // 1. Verify 1-to-1 parity between `contracts/style/roles.json` and `ALL_ROLE_SPECS`.
    let roles_raw = std::fs::read_to_string(root.join("contracts/style/roles.json")).unwrap();
    let roles_json = parse_json_bounded(&roles_raw, &CodecLimits::default()).unwrap();
    let roles_arr = roles_json
        .as_object()
        .unwrap()
        .get("roles")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(roles_arr.len(), ALL_ROLE_SPECS.len());

    for (item, spec) in roles_arr.iter().zip(ALL_ROLE_SPECS.iter()) {
        let obj = item.as_object().unwrap();
        assert_eq!(obj.get("key").unwrap().as_str().unwrap(), spec.key);
        assert_eq!(
            obj.get("category").unwrap().as_str().unwrap(),
            spec.category
        );
        // State parity (`REN-006`): nonStyleStateCarrier must never be empty!
        let carrier = obj.get("nonStyleStateCarrier").unwrap().as_str().unwrap();
        assert!(!carrier.trim().is_empty());
        assert_eq!(carrier, spec.non_style_state_carrier);

        // Resolver works in all 3 modes without fallback diagnostic!
        for mode in [ThemeMode::Light, ThemeMode::Dark, ThemeMode::HighContrast] {
            let (resolved, diag) = resolve_role(spec.key, mode);
            assert!(diag.is_none(), "unexpected diag for {}", spec.key);
            assert!(!resolved.used_fallback);
            assert!(resolved.font_size.raw_64ths() > 0);
        }
    }

    // Unknown role falls back deterministically with REN-012 diagnostic!
    let (fb, diag) = resolve_role("vendor.nonexistent_role", ThemeMode::Dark);
    assert!(fb.used_fallback);
    assert_eq!(fb.resolved_role, "block.generic");
    assert_eq!(diag.unwrap().code, codes::REN_012.as_str());

    // 2. Verify `contracts/a11y/semantics.json` covers every `A11yRole` and has dated platform mappings.
    let sem_raw = std::fs::read_to_string(root.join("contracts/a11y/semantics.json")).unwrap();
    let sem_json = parse_json_bounded(&sem_raw, &CodecLimits::default()).unwrap();
    let sem_roles = sem_json
        .as_object()
        .unwrap()
        .get("roles")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(sem_roles.len(), A11yRole::ALL.len());
    for (entry, &expected_role) in sem_roles.iter().zip(A11yRole::ALL.iter()) {
        let obj = entry.as_object().unwrap();
        assert_eq!(
            obj.get("role").unwrap().as_str().unwrap(),
            expected_role.as_str()
        );
        let carrier = obj.get("stateCarrier").unwrap().as_str().unwrap();
        assert!(!carrier.is_empty());
        let mappings = obj.get("informativeMappings").unwrap().as_object().unwrap();
        for platform in ["web", "ios", "android", "flutter"] {
            assert!(
                mappings
                    .get(platform)
                    .and_then(|v| v.as_str())
                    .is_some_and(|s| !s.is_empty()),
                "missing mapping for {platform} on {}",
                expected_role.as_str()
            );
        }
    }

    // 3. Kind-by-role matrix check across all 14 built-in kinds + toggle override!
    let schema = BlockRegistry::with_builtins();
    let views = ViewRegistry::with_builtins(&schema).unwrap();
    let mut ids = SeededIdGenerator::new(500, 1);
    let mut doc = Document::with_generator(&mut ids);
    let mut toggle_id = None;

    for &kind_str in builtin::ALL {
        let btype = BlockTypeId::from_static(kind_str);
        let def = schema.get(&btype).unwrap();
        let props = def.validator.default_properties();
        let content = if def.text_capability == TextCapability::None {
            RichText::empty()
        } else {
            RichText::plain("Sample")
        };
        let bid = doc
            .insert_block(
                ParentId::Root,
                None,
                NewBlock {
                    id: None,
                    block_type: btype,
                    content,
                    properties: Some(props),
                },
                &schema,
                &mut ids,
            )
            .unwrap();
        if kind_str == builtin::TOGGLE {
            toggle_id = Some(bid);
        }
    }

    let mut toggles = ToggleExpansionMap::new();
    toggles.insert(toggle_id.unwrap(), false); // Collapse via transient UI state!
    let cfg = RenderConfig::default();
    let decs = DecorationSet::new();
    let input = RenderInput {
        doc: &doc,
        schema: &schema,
        views: &views,
        selection: &Selection::None,
        editor_mode: EditorMode::ReadOnly,
        composition: None,
        decorations: &decs,
        theme_mode: ThemeMode::HighContrast,
        toggle_states: Some(&toggles),
        unknown_marks: None,
        cancel: None,
    };
    let mut meter = Meter::new(cfg.limits.to_doc_limits());
    let (tree, _) = build_full(&input, &cfg, &mut meter).unwrap();
    assert_eq!(tree.node_count(), builtin::ALL.len());
    for node in tree.preorder_nodes() {
        assert_eq!(
            node.semantics.role,
            naive_semantics_role_for_kind(&node.kind)
        );
        assert!(node.semantics.state.read_only);
        if node.kind == builtin::TOGGLE {
            assert_eq!(node.semantics.state.expanded, Some(false));
        }
        if node.kind == builtin::TODO_ITEM {
            assert_eq!(node.semantics.state.checked, Some(false));
        }
    }
}

#[test]
fn view_registry_validation_islands_capability_independence_and_unknown_content() {
    let mut schema = BlockRegistry::with_builtins();
    schema.set_unknown_block_policy(UnknownBlockPolicy::PreserveInert);

    let embed_type = BlockTypeId::new("tally.embed").unwrap();
    let missing_spec_type = BlockTypeId::new("tally.no_view").unwrap();
    schema
        .register_custom(BlockDefinition {
            type_id: embed_type.clone(),
            text_capability: TextCapability::None,
            child_constraint: ChildConstraint::Disallowed,
            convertible_to: Vec::new(),
            validator: Box::new(AnyPropsValidator),
        })
        .unwrap();
    schema
        .register_custom(BlockDefinition {
            type_id: missing_spec_type.clone(),
            text_capability: TextCapability::RichText,
            child_constraint: ChildConstraint::Disallowed,
            convertible_to: Vec::new(),
            validator: Box::new(AnyPropsValidator),
        })
        .unwrap();

    // Reject unregistered kind -> REN-016
    let mut bad_unreg = ViewRegistryBuilder::with_builtins().unwrap();
    bad_unreg
        .register(ViewRegistry::island_spec_for_custom(
            BlockTypeId::new("tally.not_in_schema").unwrap(),
            "Fallback",
            None,
            SizePolicy::Intrinsic,
        ))
        .unwrap();
    assert_eq!(bad_unreg.build(&schema).unwrap_err().code(), codes::REN_016);

    // Reject island with empty fallback -> REN-016
    let mut bad_island = ViewRegistryBuilder::with_builtins().unwrap();
    bad_island
        .register(ViewSpec {
            kind: embed_type.clone(),
            view_class: ViewClass::Island,
            role_selector: RoleSelector::Fixed(BlockRole::Island),
            semantics_role: A11yRole::Island,
            content_mapping: ContentMapping::None,
            children_layout: ChildrenLayoutHint::None,
            attr_mappings: Vec::new(),
            list_family: None,
            table_semantics: None,
            name_attr: None,
            description_attr: None,
            editable_content: false,
            island: Some(IslandSpec {
                size_policy: SizePolicy::Fixed {
                    width_px: 320,
                    height_px: 180,
                },
                interaction: IslandInteraction::default(),
                accessible_label_prop: None,
                fallback: IslandFallback {
                    placeholder_text: "   ".to_owned(),
                    role: BlockRole::UnsupportedPlaceholder,
                },
            }),
        })
        .unwrap();
    assert_eq!(
        bad_island.build(&schema).unwrap_err().code(),
        codes::REN_016
    );

    // Reject conflicting duplicate ViewSpec -> REN-016, while identical registration is idempotent!
    let mut builder = ViewRegistryBuilder::with_builtins().unwrap();
    let valid_island = ViewRegistry::island_spec_for_custom(
        embed_type.clone(),
        "Unsupported Tally Embed",
        Some("title".to_owned()),
        SizePolicy::AspectRatio { num: 16, den: 9 },
    );
    builder.register(valid_island.clone()).unwrap();
    builder.register(valid_island).unwrap(); // Idempotent!

    let mut conflicting = ViewRegistry::island_spec_for_custom(
        embed_type.clone(),
        "Different Fallback",
        None,
        SizePolicy::Intrinsic,
    );
    conflicting.attr_mappings.push(AttrMapping {
        property_key: "x".to_owned(),
        attr_key: AttrKey::Label,
        transform: AttrTransform::BoundedString { max_bytes: 16 },
    });
    assert_eq!(
        builder.register(conflicting).unwrap_err().code(),
        codes::REN_016
    );

    let views = builder.build(&schema).unwrap();

    // Create `doc` using a writer schema that knows `future_ext.timeline`, then decode under `schema` (`PreserveInert`)!
    let mut writer_schema = BlockRegistry::with_builtins();
    writer_schema
        .register_custom(BlockDefinition {
            type_id: embed_type.clone(),
            text_capability: TextCapability::None,
            child_constraint: ChildConstraint::Disallowed,
            convertible_to: Vec::new(),
            validator: Box::new(AnyPropsValidator),
        })
        .unwrap();
    writer_schema
        .register_custom(BlockDefinition {
            type_id: missing_spec_type.clone(),
            text_capability: TextCapability::RichText,
            child_constraint: ChildConstraint::Disallowed,
            convertible_to: Vec::new(),
            validator: Box::new(AnyPropsValidator),
        })
        .unwrap();
    writer_schema
        .register_custom(BlockDefinition {
            type_id: BlockTypeId::new("future_ext.timeline").unwrap(),
            text_capability: TextCapability::RichText,
            child_constraint: ChildConstraint::Disallowed,
            convertible_to: Vec::new(),
            validator: Box::new(AnyPropsValidator),
        })
        .unwrap();

    let mut ids = SeededIdGenerator::new(900, 1);
    let mut writer_doc = Document::with_generator(&mut ids);

    let mut isl_props = PropertyMap::new();
    isl_props.insert(
        "title".to_owned(),
        PropertyValue::String("Q4 Revenue Chart".to_owned()),
    );
    isl_props.insert(
        "rawHtml".to_owned(),
        PropertyValue::String("<iframe src=javascript:alert(1)>".to_owned()),
    );
    let isl_id = writer_doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: embed_type.clone(),
                content: RichText::empty(),
                properties: Some(isl_props),
            },
            &writer_schema,
            &mut ids,
        )
        .unwrap();

    let missing_view_id = writer_doc
        .insert_block(
            ParentId::Root,
            Some(isl_id),
            NewBlock {
                id: None,
                block_type: missing_spec_type,
                content: RichText::plain("Custom without view"),
                properties: None,
            },
            &writer_schema,
            &mut ids,
        )
        .unwrap();

    let unreg_id = writer_doc
        .insert_block(
            ParentId::Root,
            Some(missing_view_id),
            NewBlock {
                id: None,
                block_type: BlockTypeId::new("future_ext.timeline").unwrap(),
                content: RichText::from_segments(vec![
                    InlineSegment::Text {
                        text: "Before ".to_owned(),
                        marks: MarkSet::new(),
                    },
                    InlineSegment::InlineNode {
                        kind: "future_ext.badge".to_owned(),
                        attrs: InlineAttrs::new(),
                        marks: MarkSet::new(),
                    },
                    InlineSegment::Text {
                        text: " After".to_owned(),
                        marks: MarkSet::new(),
                    },
                ])
                .unwrap(),
                properties: None,
            },
            &writer_schema,
            &mut ids,
        )
        .unwrap();

    let encoded_json = ravz_doc::encode_document(&writer_doc).unwrap();
    let doc = ravz_doc::decode_document(&encoded_json, &schema).unwrap();

    let mut unknown_marks = BTreeMap::new();
    unknown_marks.insert((unreg_id, 0usize), vec!["future_ext.glow".to_owned()]);

    // Capability independence (`§10.5`): RenderTree is byte-identical regardless of `supported_islands`!
    let mut caps_yes = PlatformCapabilities::default();
    caps_yes.supported_islands.insert("tally.embed".to_owned());
    let caps_no = PlatformCapabilities::default();

    let cfg_yes = RenderConfig {
        capabilities: caps_yes.clone(),
        ..RenderConfig::default()
    };
    let cfg_no = RenderConfig {
        capabilities: caps_no.clone(),
        ..RenderConfig::default()
    };

    let decs = DecorationSet::new();
    let input = RenderInput {
        doc: &doc,
        schema: &schema,
        views: &views,
        selection: &Selection::None,
        editor_mode: EditorMode::Editable,
        composition: None,
        decorations: &decs,
        theme_mode: ThemeMode::Light,
        toggle_states: None,
        unknown_marks: Some(&unknown_marks),
        cancel: None,
    };

    let mut m_yes = Meter::new(cfg_yes.limits.to_doc_limits());
    let (tree_yes, diags) = build_full(&input, &cfg_yes, &mut m_yes).unwrap();
    let mut m_no = Meter::new(cfg_no.limits.to_doc_limits());
    let (tree_no, _) = build_full(&input, &cfg_no, &mut m_no).unwrap();
    assert_eq!(
        encode_render_tree_canonical(&tree_yes),
        encode_render_tree_canonical(&tree_no)
    );
    assert!(diags.iter().any(|d| d.code == codes::REN_009.as_str()));

    // Island properties are tagged untrusted; projection switches fallback based on capability!
    let isl_node = tree_yes.find_block(isl_id).unwrap();
    assert!(isl_node.island.as_ref().unwrap().untrusted);
    let proj_yes = build_projection(
        &tree_yes,
        &ravz_render::ProjectedDecorationSet::new(OffsetUnit::Utf16),
        &SelectionView::None,
        &caps_yes,
    )
    .unwrap();
    let proj_no = build_projection(
        &tree_no,
        &ravz_render::ProjectedDecorationSet::new(OffsetUnit::Utf16),
        &SelectionView::None,
        &caps_no,
    )
    .unwrap();
    assert!(
        proj_yes.blocks[0]
            .island
            .as_ref()
            .unwrap()
            .supported_by_platform
    );
    assert!(proj_yes.blocks[0]
        .island
        .as_ref()
        .unwrap()
        .active_fallback
        .is_none());
    assert!(
        !proj_no.blocks[0]
            .island
            .as_ref()
            .unwrap()
            .supported_by_platform
    );
    assert!(proj_no.blocks[0]
        .island
        .as_ref()
        .unwrap()
        .active_fallback
        .is_some());

    // Placeholder reasons and exact offset preservation (`REN-008`, `REN-009`)
    assert_eq!(
        tree_yes
            .find_block(missing_view_id)
            .unwrap()
            .placeholder
            .as_ref()
            .unwrap()
            .reason,
        UnknownReason::MissingViewSpec
    );
    let unreg_node = tree_yes.find_block(unreg_id).unwrap();
    assert!(!unreg_node.editable);
    assert_eq!(
        unreg_node.placeholder.as_ref().unwrap().reason,
        UnknownReason::UnregisteredBlockKind
    );
    assert_eq!(
        unreg_node.content.len_utf8(),
        doc.block(unreg_id).unwrap().content.len_utf8()
    );
    if let ravz_render::Content::Rich(runs) = &unreg_node.content {
        assert!(runs[0].styles.as_slice().contains(&StyleRef::UnknownMark {
            key: "future_ext.glow".to_owned()
        }));
        assert!(!runs[1].atom.as_ref().unwrap().is_known);
    } else {
        panic!("expected rich content on placeholder");
    }

    // Link classification (`REN-015`)
    let policy = cfg_yes.link_policy;
    assert_eq!(
        policy.classify("https://ravz.dev"),
        LinkClassification::Safe
    );
    assert_eq!(policy.classify("#section-2"), LinkClassification::Safe);
    assert_eq!(
        policy.classify("javascript:alert(1)"),
        LinkClassification::Unsafe
    );
    assert_eq!(
        policy.classify("customapp://page/123"),
        LinkClassification::Unknown
    );
    assert_eq!(
        AttrValue::ClassifiedUrl {
            href: "javascript:void(0)".to_owned(),
            safety: LinkClassification::Unsafe
        },
        AttrValue::ClassifiedUrl {
            href: "javascript:void(0)".to_owned(),
            safety: LinkClassification::Unsafe
        }
    );
}
