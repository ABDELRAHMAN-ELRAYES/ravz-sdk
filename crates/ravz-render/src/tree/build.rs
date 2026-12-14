//! Iterative, metered, cancellable render-tree builders (`build_full`, `build_subtree`,
//! `build_children_range`) and deterministic canonical JSON writer (`§6.4`, `§6.5`, `ADR R07`).

use std::collections::BTreeMap;
use std::sync::Arc;

use ravz_doc::kernel::Selection;
use ravz_doc::richtext::{InlineAttrValue, InlineSegment, RichText, INLINE_NODE_REPLACEMENT_STR};
use ravz_doc::{
    codes, Block, BlockId, BlockRegistry, CancellationHook, Diagnostic, DiagnosticSeverity,
    Document, Meter, ParentId,
};
use ravz_editor::input::composition::CompositionState;
use ravz_editor::plugins::DecorationSet;
use ravz_editor::{EditorMode, EditorSnapshot, EditorState};

use crate::config::{
    compute_block_editable, LinkPolicy, OffsetUnit, RenderConfig, RenderMeter, ThemeMode,
    ToggleExpansionMap,
};
use crate::derive::{
    compute_depths_for_block, derive_container_table_pos, derive_list_item_local,
    derive_list_runs_for_siblings, derive_property_matrix_table, ListItemDerived, TablePos,
};
use crate::error::RenderError;
use crate::ports::a11y::{derive_block_semantics, derive_placeholder_semantics};
use crate::session::RenderEpoch;
use crate::style::{BlockRole, StyleRef, StyleSet, TOKEN_CONTRACT_VERSION};
use crate::tree::node::{
    AtomRef, BlockNode, BlockNodeHandle, CompositionAnnotation, Content, LinkRef, RenderTree, Run,
    TreeContext,
};
use crate::views::island::{push_escaped_json_str, IslandDescriptor};
use crate::views::{
    AttrKey, AttrValue, Attrs, ChildrenLayoutHint, ContentMapping, PlaceholderDescriptor,
    TableSemanticsKind, UnknownReason, ViewClass, ViewRegistry,
};

// Ensure unused import warning doesn't fire; we use Document directly from ravz_doc.
#[allow(dead_code)]
type _DocAlias = Document;

/// Input bundle for building or updating a [`RenderTree`] (`§6.4`).
pub struct RenderInput<'a> {
    pub doc: &'a Document,
    pub schema: &'a BlockRegistry,
    pub views: &'a ViewRegistry,
    pub selection: &'a Selection,
    pub editor_mode: EditorMode,
    pub composition: Option<&'a CompositionState>,
    pub decorations: &'a DecorationSet,
    pub theme_mode: ThemeMode,
    pub toggle_states: Option<&'a ToggleExpansionMap>,
    /// Optional unknown marks keyed by `(BlockId, segment_index, mark_keys)` for preservarion vectors.
    pub unknown_marks: Option<&'a BTreeMap<(BlockId, usize), Vec<String>>>,
    pub cancel: Option<&'a dyn CancellationHook>,
}

impl std::fmt::Debug for RenderInput<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenderInput")
            .field("doc_id", &self.doc.id)
            .field("block_count", &self.doc.block_count())
            .field("editor_mode", &self.editor_mode)
            .field("theme_mode", &self.theme_mode)
            .field("has_cancel_hook", &self.cancel.is_some())
            .finish()
    }
}

impl<'a> RenderInput<'a> {
    #[must_use]
    pub fn from_editor_state(
        state: &'a EditorState,
        views: &'a ViewRegistry,
        theme_mode: ThemeMode,
    ) -> Self {
        Self {
            doc: &state.doc,
            schema: &state.registry,
            views,
            selection: &state.selection,
            editor_mode: state.mode,
            composition: state.composition.as_ref(),
            decorations: &state.decorations,
            theme_mode,
            toggle_states: None,
            unknown_marks: None,
            cancel: None,
        }
    }

    #[must_use]
    pub fn from_editor_snapshot(
        snapshot: &'a EditorSnapshot,
        schema: &'a BlockRegistry,
        views: &'a ViewRegistry,
        theme_mode: ThemeMode,
    ) -> Self {
        Self {
            doc: snapshot.document().as_document(),
            schema,
            views,
            selection: snapshot.selection(),
            editor_mode: snapshot.mode(),
            composition: snapshot.composition(),
            decorations: snapshot.decorations(),
            theme_mode,
            toggle_states: None,
            unknown_marks: None,
            cancel: None,
        }
    }

    #[must_use]
    pub fn with_toggle_states(mut self, toggles: &'a ToggleExpansionMap) -> Self {
        self.toggle_states = Some(toggles);
        self
    }

    #[must_use]
    pub fn with_cancellation(mut self, cancel: &'a dyn CancellationHook) -> Self {
        self.cancel = Some(cancel);
        self
    }
}

/// Builds a complete [`RenderTree`] iteratively with zero call-stack recursion (`§6.4`, `REN-001`..`REN-003`).
pub fn build_full(
    input: &RenderInput<'_>,
    cfg: &RenderConfig,
    meter: &mut Meter,
) -> Result<(RenderTree, Vec<Diagnostic>), RenderError> {
    build_full_at_epoch(input, cfg, RenderEpoch::ZERO, None, meter)
}

/// Internal epoch-aware full builder supporting optional structural-sharing reuse from `reuse_pool`.
pub(crate) fn build_full_at_epoch(
    input: &RenderInput<'_>,
    cfg: &RenderConfig,
    epoch: RenderEpoch,
    reuse_pool: Option<&BTreeMap<BlockId, BlockNodeHandle>>,
    meter: &mut Meter,
) -> Result<(RenderTree, Vec<Diagnostic>), RenderError> {
    let mut rmeter = RenderMeter::new(meter, cfg.limits)?;
    let root = build_forest_iterative(
        input,
        cfg,
        ParentId::Root,
        input.doc.root_block_ids(),
        1,
        0,
        reuse_pool,
        &mut rmeter,
    )?;
    let composition = project_composition_annotation(input, cfg.offset_unit);
    let context = TreeContext {
        theme_mode: input.theme_mode,
        token_contract_version: TOKEN_CONTRACT_VERSION,
        editor_mode: input.editor_mode,
        editable: matches!(input.editor_mode, EditorMode::Editable),
        offset_unit: cfg.offset_unit,
        view_registry_fingerprint: input.views.fingerprint().to_owned(),
        composition,
    };
    Ok((
        RenderTree {
            epoch,
            root,
            context,
        },
        rmeter.into_diagnostics(),
    ))
}

/// Builds the subtree rooted at `block_id` in isolation (`§6.4`, `§13.2` locality property).
///
/// Produces a [`BlockNodeHandle`] byte-identical to the corresponding node in [`build_full`].
pub fn build_subtree(
    input: &RenderInput<'_>,
    block_id: BlockId,
    cfg: &RenderConfig,
    meter: &mut Meter,
) -> Result<(BlockNodeHandle, Vec<Diagnostic>), RenderError> {
    build_subtree_with_reuse(input, block_id, cfg, None, meter)
}

pub(crate) fn build_subtree_with_reuse(
    input: &RenderInput<'_>,
    block_id: BlockId,
    cfg: &RenderConfig,
    reuse_pool: Option<&BTreeMap<BlockId, BlockNodeHandle>>,
    meter: &mut Meter,
) -> Result<(BlockNodeHandle, Vec<Diagnostic>), RenderError> {
    let mut rmeter = RenderMeter::new(meter, cfg.limits)?;
    let Some(block) = input.doc.block(block_id) else {
        return Err(RenderError::InvalidArgument {
            detail: format!("block {} does not exist in document", block_id),
        });
    };
    let (nesting_depth, list_anc) =
        compute_depths_for_block(input.doc, input.views, block_id, cfg.limits.max_depth)?;
    let mut nodes = build_forest_iterative(
        input,
        cfg,
        block.parent_id,
        &[block_id],
        nesting_depth,
        list_anc,
        reuse_pool,
        &mut rmeter,
    )?;
    let Some(handle) = nodes.pop() else {
        return Err(RenderError::InternalInvariant {
            detail: "build_forest_iterative returned empty slice for existing block".to_owned(),
        });
    };
    Ok((handle, rmeter.into_diagnostics()))
}

/// Builds a contiguous slice `[first_index .. last_index_exclusive]` of `parent`'s children (`§6.4`, `§13.2`).
///
/// Every returned node is identical to its counterpart inside [`build_full`].
pub fn build_children_range(
    input: &RenderInput<'_>,
    parent: ParentId,
    first_index: usize,
    last_index_exclusive: usize,
    cfg: &RenderConfig,
    meter: &mut Meter,
) -> Result<(Vec<BlockNodeHandle>, Vec<Diagnostic>), RenderError> {
    let mut rmeter = RenderMeter::new(meter, cfg.limits)?;
    let all_children = input.doc.children_of(parent);
    if first_index > last_index_exclusive || last_index_exclusive > all_children.len() {
        return Err(RenderError::InvalidArgument {
            detail: format!(
                "invalid sibling range {}..{} for parent with {} children",
                first_index,
                last_index_exclusive,
                all_children.len()
            ),
        });
    }
    let (child_depth, list_anc) = match parent {
        ParentId::Root => (1u16, 0u16),
        ParentId::Block(pid) => {
            if input.doc.block(pid).is_none() {
                return Err(RenderError::InvalidArgument {
                    detail: format!("parent block {pid} does not exist"),
                });
            }
            let (pd, lanc) =
                compute_depths_for_block(input.doc, input.views, pid, cfg.limits.max_depth)?;
            let self_list = input
                .doc
                .block(pid)
                .and_then(|b| input.views.get(&b.block_type))
                .and_then(|s| s.list_family)
                .is_some();
            (
                pd.saturating_add(1),
                if self_list {
                    lanc.saturating_add(1)
                } else {
                    lanc
                },
            )
        }
    };
    let slice = &all_children[first_index..last_index_exclusive];
    let out = build_forest_iterative(
        input,
        cfg,
        parent,
        slice,
        child_depth,
        list_anc,
        None,
        &mut rmeter,
    )?;
    Ok((out, rmeter.into_diagnostics()))
}

struct StackFrame {
    block_id: BlockId,
    nesting_depth: u16,
    list_anc_depth: u16,
    list_derived: Option<ListItemDerived>,
    expanded: bool,
}

#[allow(clippy::too_many_arguments)]
fn build_forest_iterative(
    input: &RenderInput<'_>,
    cfg: &RenderConfig,
    root_parent: ParentId,
    target_siblings: &[BlockId],
    start_depth: u16,
    start_list_anc: u16,
    reuse_pool: Option<&BTreeMap<BlockId, BlockNodeHandle>>,
    rmeter: &mut RenderMeter<'_>,
) -> Result<Vec<BlockNodeHandle>, RenderError> {
    if target_siblings.is_empty() {
        return Ok(Vec::new());
    }

    // Derive list ordinals for root_parent: single pass if full sibling slice, local scan if sub-slice.
    let full_siblings = input.doc.children_of(root_parent);
    let root_list_map = if target_siblings.len() == full_siblings.len() {
        Some(derive_list_runs_for_siblings(
            input.doc,
            input.views,
            root_parent,
            start_list_anc,
        ))
    } else {
        None
    };

    let mut stack: Vec<StackFrame> = Vec::with_capacity(target_siblings.len());
    for &bid in target_siblings.iter().rev() {
        if let Some(reused) = reuse_pool.and_then(|p| p.get(&bid)) {
            let _ = reused;
        }
        let ld = match &root_list_map {
            Some(m) => m.get(&bid).copied(),
            None => derive_list_item_local(input.doc, input.views, bid, start_list_anc),
        };
        stack.push(StackFrame {
            block_id: bid,
            nesting_depth: start_depth,
            list_anc_depth: start_list_anc,
            list_derived: ld,
            expanded: false,
        });
    }

    let mut built_children: BTreeMap<BlockId, Vec<BlockNodeHandle>> = BTreeMap::new();
    let mut completed_roots: BTreeMap<BlockId, BlockNodeHandle> = BTreeMap::new();
    let mut visited_count = 0usize;

    while let Some(mut frame) = stack.pop() {
        visited_count = visited_count.saturating_add(1);
        if visited_count == 1 || visited_count % 64 == 0 {
            if let Some(cancel) = input.cancel {
                if cancel.is_cancelled() {
                    return Err(RenderError::Cancelled);
                }
            }
        }

        if let Some(reused) = reuse_pool.and_then(|pool| pool.get(&frame.block_id)) {
            // Reused handle was already verified clean by RenderSession! Charge node count for subtree.
            charge_reused_subtree(reused, rmeter)?;
            attach_completed(
                input.doc,
                root_parent,
                target_siblings,
                frame.block_id,
                Arc::clone(reused),
                &mut built_children,
                &mut completed_roots,
            );
            continue;
        }

        if !frame.expanded {
            rmeter.charge_node()?;
            rmeter.check_depth(usize::from(frame.nesting_depth))?;

            let children_ids = input.doc.children_of(ParentId::Block(frame.block_id));
            if !children_ids.is_empty() {
                let child_depth = frame.nesting_depth.saturating_add(1);
                rmeter.check_depth(usize::from(child_depth))?;
                let self_is_list = input
                    .doc
                    .block(frame.block_id)
                    .and_then(|b| input.views.get(&b.block_type))
                    .and_then(|s| s.list_family)
                    .is_some();
                let child_list_anc = if self_is_list {
                    frame.list_anc_depth.saturating_add(1)
                } else {
                    frame.list_anc_depth
                };
                let child_list_map = derive_list_runs_for_siblings(
                    input.doc,
                    input.views,
                    ParentId::Block(frame.block_id),
                    child_list_anc,
                );

                frame.expanded = true;
                stack.push(frame);
                for &cid in children_ids.iter().rev() {
                    let ld = child_list_map.get(&cid).copied();
                    stack.push(StackFrame {
                        block_id: cid,
                        nesting_depth: child_depth,
                        list_anc_depth: child_list_anc,
                        list_derived: ld,
                        expanded: false,
                    });
                }
                continue;
            }
        }

        let Some(block) = input.doc.block(frame.block_id) else {
            return Err(RenderError::InternalInvariant {
                detail: format!(
                    "block {} disappeared during iterative build",
                    frame.block_id
                ),
            });
        };

        let children = built_children.remove(&frame.block_id).unwrap_or_default();
        let node = build_single_block_node(
            input,
            cfg,
            block,
            frame.nesting_depth,
            frame.list_derived,
            children,
            rmeter,
        )?;
        let handle = Arc::new(node);
        attach_completed(
            input.doc,
            root_parent,
            target_siblings,
            frame.block_id,
            handle,
            &mut built_children,
            &mut completed_roots,
        );
    }

    let mut out = Vec::with_capacity(target_siblings.len());
    for &bid in target_siblings {
        if let Some(h) = completed_roots.remove(&bid) {
            out.push(h);
        }
    }
    Ok(out)
}

fn charge_reused_subtree(
    root: &BlockNodeHandle,
    rmeter: &mut RenderMeter<'_>,
) -> Result<(), RenderError> {
    let mut stack = vec![root];
    while let Some(h) = stack.pop() {
        rmeter.charge_node()?;
        rmeter.check_depth(usize::from(h.nesting_depth))?;
        for ch in &h.children {
            stack.push(ch);
        }
    }
    Ok(())
}

fn attach_completed(
    doc: &Document,
    root_parent: ParentId,
    target_siblings: &[BlockId],
    block_id: BlockId,
    handle: BlockNodeHandle,
    built_children: &mut BTreeMap<BlockId, Vec<BlockNodeHandle>>,
    completed_roots: &mut BTreeMap<BlockId, BlockNodeHandle>,
) {
    if let Some(b) = doc.block(block_id) {
        if b.parent_id == root_parent && target_siblings.contains(&block_id) {
            completed_roots.insert(block_id, handle);
            return;
        }
        if let ParentId::Block(pid) = b.parent_id {
            built_children.entry(pid).or_default().push(handle);
        }
    }
}

fn build_single_block_node(
    input: &RenderInput<'_>,
    cfg: &RenderConfig,
    block: &Block,
    nesting_depth: u16,
    list_derived: Option<ListItemDerived>,
    children: Vec<BlockNodeHandle>,
    rmeter: &mut RenderMeter<'_>,
) -> Result<BlockNode, RenderError> {
    let kind_str = block.block_type.as_str().to_owned();
    let in_schema = input.schema.contains(&block.block_type);
    let view_spec_opt = input.views.get(&block.block_type);

    let Some(spec) = view_spec_opt else {
        // Placeholder treatment (`§10.4`, `REN-009`): preserves text, offsets, and children!
        let reason = if in_schema {
            UnknownReason::MissingViewSpec
        } else {
            UnknownReason::UnregisteredBlockKind
        };
        let bounded_label = truncate_utf8(&kind_str, 128);
        rmeter.push_diagnostic(
            codes::REN_009.as_str(),
            DiagnosticSeverity::Warning,
            Some(block.id),
            format!(
                "block kind {:?} rendered as placeholder ({})",
                kind_str,
                reason.as_str()
            ),
        )?;

        let mut attrs = Attrs::new();
        attrs.insert(
            AttrKey::UnsupportedKind,
            AttrValue::BoundedText(bounded_label.clone()),
        );
        let content = if block.content.is_empty() {
            Content::None
        } else {
            build_rich_content(input, block.id, &block.content, &cfg.link_policy, rmeter)?
        };
        let semantics = derive_placeholder_semantics(block, &bounded_label, nesting_depth);
        return Ok(BlockNode {
            id: block.id,
            kind: kind_str,
            class: ViewClass::Placeholder,
            role: BlockRole::UnsupportedPlaceholder,
            children_layout: if children.is_empty() {
                ChildrenLayoutHint::None
            } else {
                ChildrenLayoutHint::Stack
            },
            nesting_depth,
            attrs,
            content,
            marker: None,
            table: None,
            table_grid: None,
            island: None,
            placeholder: Some(PlaceholderDescriptor {
                bounded_kind_label: bounded_label,
                reason,
            }),
            semantics,
            editable: false,
            children,
        });
    };

    let role = spec.role_selector.resolve(&block.properties);
    let mut attrs = Attrs::new();
    for mapping in &spec.attr_mappings {
        let raw_val = block.properties.get(&mapping.property_key);
        if let Some(val) = mapping.transform.apply(raw_val, &cfg.link_policy, rmeter)? {
            if let AttrValue::ClassifiedUrl { href, safety } = &val {
                if safety.is_inert() {
                    rmeter.push_diagnostic(
                        codes::REN_015.as_str(),
                        DiagnosticSeverity::Warning,
                        Some(block.id),
                        format!(
                            "non-safe URL {:?} classified as {} (inert)",
                            href,
                            safety.as_str()
                        ),
                    )?;
                }
            }
            attrs.insert(mapping.attr_key, val);
        }
    }
    if let Some(ravz_doc::PropertyValue::String(tc)) = block.properties.get("text_color") {
        if !tc.is_empty() {
            attrs.insert(
                AttrKey::BlockTextColor,
                AttrValue::BoundedText(truncate_utf8(tc, 32)),
            );
        }
    }
    if let Some(ravz_doc::PropertyValue::String(bg)) = block.properties.get("background_color") {
        if !bg.is_empty() {
            attrs.insert(
                AttrKey::BlockBackgroundColor,
                AttrValue::BoundedText(truncate_utf8(bg, 32)),
            );
        }
    }

    let content = match spec.content_mapping {
        ContentMapping::None => Content::None,
        ContentMapping::PlainText => {
            let plain = block.content.to_plain_text();
            rmeter.check_runs(usize::from(!plain.is_empty()))?;
            Content::Plain(Arc::from(plain.as_str()))
        }
        ContentMapping::RichText => {
            build_rich_content(input, block.id, &block.content, &cfg.link_policy, rmeter)?
        }
    };

    let (container_table_pos, tbl_diag) =
        derive_container_table_pos(input.doc, input.views, block.id);
    if let Some(d) = tbl_diag {
        rmeter.push_diagnostic(d.code, d.severity, d.block_id, d.detail)?;
    }

    let table_grid = if spec.table_semantics == Some(TableSemanticsKind::PropertyMatrix) {
        let (grid, diag) = derive_property_matrix_table(block);
        if let Some(d) = diag {
            rmeter.push_diagnostic(d.code, d.severity, d.block_id, d.detail)?;
        }
        Some(grid)
    } else {
        None
    };

    let island = match (&spec.view_class, &spec.island) {
        (ViewClass::Island, Some(island_spec)) => Some(IslandDescriptor::from_block(
            &kind_str,
            &block.properties,
            island_spec,
            rmeter,
        )?),
        _ => None,
    };

    let editable = compute_block_editable(input.editor_mode, spec.editable_content);
    let toggle_override = input.toggle_states.and_then(|m| m.get(&block.id).copied());
    let island_label = island
        .as_ref()
        .and_then(|isl| isl.accessible_label.as_deref())
        .or_else(|| {
            island
                .as_ref()
                .map(|isl| isl.fallback.placeholder_text.as_str())
        });

    let semantics = derive_block_semantics(
        block,
        spec,
        &attrs,
        nesting_depth,
        list_derived,
        container_table_pos,
        table_grid.as_ref(),
        toggle_override,
        editable,
        island_label,
    );

    Ok(BlockNode {
        id: block.id,
        kind: kind_str,
        class: spec.view_class,
        role,
        children_layout: spec.children_layout,
        nesting_depth,
        attrs,
        content,
        marker: list_derived.map(|ld| ld.marker),
        table: container_table_pos,
        table_grid,
        island,
        placeholder: None,
        semantics,
        editable,
        children,
    })
}

fn build_rich_content(
    input: &RenderInput<'_>,
    block_id: BlockId,
    rt: &RichText,
    link_policy: &LinkPolicy,
    rmeter: &mut RenderMeter<'_>,
) -> Result<Content, RenderError> {
    let segs = rt.segments();
    let mut runs: Vec<Run> = Vec::with_capacity(segs.len());

    for (seg_idx, seg) in segs.iter().enumerate() {
        let extra_unknown = input
            .unknown_marks
            .and_then(|m| m.get(&(block_id, seg_idx)));

        match seg {
            InlineSegment::Text { text, marks } => {
                if text.is_empty() {
                    continue;
                }
                let (styles, link) =
                    build_styles_and_link(block_id, marks, extra_unknown, link_policy, rmeter)?;
                let candidate = Run {
                    text: Arc::from(text.as_str()),
                    styles,
                    link,
                    atom: None,
                    is_hard_break: false,
                };
                if let Some(prev) = runs.last_mut() {
                    if prev.can_merge_with(&candidate) {
                        let mut combined =
                            String::with_capacity(prev.text.len() + candidate.text.len());
                        combined.push_str(&prev.text);
                        combined.push_str(&candidate.text);
                        prev.text = Arc::from(combined.as_str());
                        continue;
                    }
                }
                runs.push(candidate);
            }
            InlineSegment::HardBreak => {
                runs.push(Run {
                    text: Arc::from("\n"),
                    styles: StyleSet::new(),
                    link: None,
                    atom: None,
                    is_hard_break: true,
                });
            }
            InlineSegment::InlineNode { kind, attrs, marks } => {
                let (styles, link) =
                    build_styles_and_link(block_id, marks, extra_unknown, link_policy, rmeter)?;
                let (is_known, label) = match input.views.inline_atom_label_key(kind) {
                    Some(label_key) => {
                        let lbl = match attrs.get(label_key) {
                            Some(InlineAttrValue::String(s)) => truncate_utf8(s, 256),
                            _ => truncate_utf8(kind, 128),
                        };
                        (true, lbl)
                    }
                    None => {
                        let bounded_k = truncate_utf8(kind, 128);
                        rmeter.push_diagnostic(
                            codes::REN_009.as_str(),
                            DiagnosticSeverity::Warning,
                            Some(block_id),
                            format!(
                                "unknown inline atom {:?} rendered as opaque placeholder",
                                kind
                            ),
                        )?;
                        (false, format!("[{bounded_k}]"))
                    }
                };
                runs.push(Run {
                    text: Arc::from(INLINE_NODE_REPLACEMENT_STR),
                    styles,
                    link,
                    atom: Some(AtomRef {
                        kind: kind.clone(),
                        is_known,
                        label,
                        attrs: attrs.clone(),
                    }),
                    is_hard_break: false,
                });
            }
        }
    }

    rmeter.check_runs(runs.len())?;
    Ok(Content::Rich(runs))
}

fn build_styles_and_link(
    block_id: BlockId,
    marks: &ravz_doc::richtext::MarkSet,
    extra_unknown: Option<&Vec<String>>,
    link_policy: &LinkPolicy,
    rmeter: &mut RenderMeter<'_>,
) -> Result<(StyleSet, Option<LinkRef>), RenderError> {
    let mut styles = StyleSet::from_mark_set(marks);
    if let Some(unknowns) = extra_unknown {
        for key in unknowns {
            let bounded = truncate_utf8(key, 64);
            rmeter.push_diagnostic(
                codes::REN_009.as_str(),
                DiagnosticSeverity::Warning,
                Some(block_id),
                format!(
                    "unknown inline mark {:?} preserved as unknown-mark",
                    bounded
                ),
            )?;
            styles.insert(StyleRef::UnknownMark { key: bounded });
        }
    }

    let link = if let Some((href, title)) = marks.link() {
        let classification = link_policy.classify(href);
        if classification.is_inert() {
            rmeter.push_diagnostic(
                codes::REN_015.as_str(),
                DiagnosticSeverity::Warning,
                Some(block_id),
                format!(
                    "inline link {:?} classified as {} (inert)",
                    href,
                    classification.as_str()
                ),
            )?;
        }
        Some(LinkRef {
            href: href.to_owned(),
            title: title.map(|t| truncate_utf8(t, 512)),
            classification,
        })
    } else {
        None
    };

    Ok((styles, link))
}

pub(crate) fn project_composition_annotation(
    input: &RenderInput<'_>,
    unit: OffsetUnit,
) -> Option<CompositionAnnotation> {
    let comp = input.composition.filter(|c| c.active)?;
    let block = input.doc.block(comp.block_id)?;
    let plain = block.content.to_plain_text();
    let start_u8 = comp.range_start.min(plain.len());
    let end_u8 = comp.initial_replaced_end.min(plain.len()).max(start_u8);
    let range_start = unit.from_utf8(&plain, start_u8).unwrap_or(0);
    let range_end = unit.from_utf8(&plain, end_u8).unwrap_or(range_start);
    Some(CompositionAnnotation {
        block_id: comp.block_id,
        range_start,
        range_end,
        composing_text: comp.composing_text.clone(),
        unit,
    })
}

fn truncate_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_owned()
}

// ─── Canonical JSON Serialization (`§6.5`: UTF-8, zero whitespace, fixed ASCII key order, zero floats) ───

const MAX_JS_SAFE_U64: u64 = 9_007_199_254_740_991;
const MAX_JS_SAFE_I64: i64 = 9_007_199_254_740_991;
const MIN_JS_SAFE_I64: i64 = -9_007_199_254_740_991;

pub(crate) fn push_u64_js_safe(out: &mut String, v: u64) {
    if v > MAX_JS_SAFE_U64 {
        push_escaped_json_str(out, &v.to_string());
    } else {
        out.push_str(&v.to_string());
    }
}

pub(crate) fn push_i64_js_safe(out: &mut String, v: i64) {
    if !(MIN_JS_SAFE_I64..=MAX_JS_SAFE_I64).contains(&v) {
        push_escaped_json_str(out, &v.to_string());
    } else {
        out.push_str(&v.to_string());
    }
}

pub(crate) fn push_block_id_json(out: &mut String, id: BlockId) {
    let raw = id.as_u128();
    if let Ok(small) = u64::try_from(raw) {
        if small <= MAX_JS_SAFE_U64 {
            out.push_str(&small.to_string());
            return;
        }
    }
    push_escaped_json_str(out, &raw.to_string());
}

/// Encodes [`RenderTree`] to canonical JSON iteratively (zero call-stack recursion; `§6.5`).
#[must_use]
pub fn encode_render_tree_canonical(tree: &RenderTree) -> String {
    let mut out = String::from("{\"epoch\":");
    push_u64_js_safe(&mut out, tree.epoch.as_u64());
    out.push_str(",\"context\":");
    encode_tree_context(&mut out, &tree.context);
    out.push_str(",\"root\":[");
    for (i, handle) in tree.root.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        encode_block_node_into(&mut out, handle);
    }
    out.push_str("]}");
    out
}

/// Encodes a single [`BlockNode`] subtree to canonical JSON iteratively.
#[must_use]
pub fn encode_block_node_canonical(node: &BlockNode) -> String {
    let mut out = String::new();
    encode_block_node_ref_into(&mut out, node);
    out
}

pub(crate) fn encode_tree_context(out: &mut String, ctx: &TreeContext) {
    out.push_str("{\"themeMode\":");
    push_escaped_json_str(out, ctx.theme_mode.as_str());
    out.push_str(",\"tokenContractVersion\":");
    out.push_str(&ctx.token_contract_version.to_string());
    out.push_str(",\"editorMode\":");
    push_escaped_json_str(
        out,
        match ctx.editor_mode {
            EditorMode::Editable => "editable",
            EditorMode::ReadOnly => "readOnly",
        },
    );
    out.push_str(",\"editable\":");
    out.push_str(if ctx.editable { "true" } else { "false" });
    out.push_str(",\"offsetUnit\":");
    push_escaped_json_str(out, ctx.offset_unit.as_str());
    out.push_str(",\"viewRegistryFingerprint\":");
    push_escaped_json_str(out, &ctx.view_registry_fingerprint);
    out.push_str(",\"composition\":");
    match &ctx.composition {
        None => out.push_str("null"),
        Some(c) => {
            out.push_str("{\"blockId\":");
            push_block_id_json(out, c.block_id);
            out.push_str(",\"rangeStart\":");
            out.push_str(&c.range_start.to_string());
            out.push_str(",\"rangeEnd\":");
            out.push_str(&c.range_end.to_string());
            out.push_str(",\"composingText\":");
            push_escaped_json_str(out, &c.composing_text);
            out.push_str(",\"unit\":");
            push_escaped_json_str(out, c.unit.as_str());
            out.push('}');
        }
    }
    out.push('}');
}

enum EncodeTask<'a> {
    Enter(&'a BlockNode),
    Comma,
    CloseChildren,
}

fn encode_block_node_into(out: &mut String, root: &BlockNodeHandle) {
    encode_block_node_ref_into(out, root.as_ref());
}

pub(crate) fn encode_block_node_ref_into(out: &mut String, root: &BlockNode) {
    let mut stack = vec![EncodeTask::Enter(root)];
    while let Some(task) = stack.pop() {
        match task {
            EncodeTask::Comma => out.push(','),
            EncodeTask::CloseChildren => out.push_str("]}"),
            EncodeTask::Enter(node) => {
                encode_block_node_header(out, node);
                out.push_str(",\"children\":[");
                stack.push(EncodeTask::CloseChildren);
                for (i, ch) in node.children.iter().enumerate().rev() {
                    stack.push(EncodeTask::Enter(ch.as_ref()));
                    if i > 0 {
                        stack.push(EncodeTask::Comma);
                    }
                }
            }
        }
    }
}

pub(crate) fn encode_block_node_header(out: &mut String, node: &BlockNode) {
    out.push_str("{\"id\":");
    push_block_id_json(out, node.id);
    out.push_str(",\"kind\":");
    push_escaped_json_str(out, &node.kind);
    out.push_str(",\"class\":");
    push_escaped_json_str(out, node.class.as_str());
    out.push_str(",\"role\":");
    push_escaped_json_str(out, node.role.as_str());
    out.push_str(",\"childrenLayout\":");
    push_escaped_json_str(out, node.children_layout.as_str());
    out.push_str(",\"nestingDepth\":");
    out.push_str(&node.nesting_depth.to_string());
    out.push_str(",\"editable\":");
    out.push_str(if node.editable { "true" } else { "false" });
    out.push_str(",\"attrs\":");
    encode_attrs_json(out, &node.attrs);
    out.push_str(",\"content\":");
    encode_content_json(out, &node.content);
    out.push_str(",\"marker\":");
    match &node.marker {
        None => out.push_str("null"),
        Some(m) => {
            out.push_str("{\"family\":");
            push_escaped_json_str(out, m.family.as_str());
            out.push_str(",\"style\":");
            push_escaped_json_str(out, m.style.as_str());
            out.push_str(",\"ordinal\":");
            out.push_str(&m.ordinal.to_string());
            out.push_str(",\"depth\":");
            out.push_str(&m.depth.to_string());
            out.push('}');
        }
    }
    out.push_str(",\"table\":");
    match &node.table {
        None => out.push_str("null"),
        Some(tp) => encode_table_pos_json(out, tp),
    }
    out.push_str(",\"tableGrid\":");
    encode_table_grid_json(out, node.table_grid.as_ref());
    out.push_str(",\"island\":");
    match &node.island {
        None => out.push_str("null"),
        Some(isl) => {
            out.push_str("{\"kind\":");
            push_escaped_json_str(out, &isl.kind);
            out.push_str(",\"untrusted\":true,\"props\":");
            out.push_str(&isl.untrusted_props_json);
            out.push_str(",\"sizePolicy\":");
            match isl.size_policy {
                crate::views::SizePolicy::Intrinsic => out.push_str("{\"mode\":\"intrinsic\"}"),
                crate::views::SizePolicy::Fixed {
                    width_px,
                    height_px,
                } => {
                    use std::fmt::Write;
                    let _ = write!(
                        out,
                        "{{\"mode\":\"fixed\",\"widthPx\":{width_px},\"heightPx\":{height_px}}}"
                    );
                }
                crate::views::SizePolicy::AspectRatio { num, den } => {
                    use std::fmt::Write;
                    let _ = write!(
                        out,
                        "{{\"mode\":\"aspectRatio\",\"num\":{num},\"den\":{den}}}"
                    );
                }
                crate::views::SizePolicy::Fill { min_height_px } => {
                    use std::fmt::Write;
                    let _ = write!(out, "{{\"mode\":\"fill\",\"minHeightPx\":{min_height_px}}}");
                }
            }
            out.push_str(",\"interaction\":{\"focusable\":");
            out.push_str(if isl.interaction.focusable {
                "true"
            } else {
                "false"
            });
            out.push_str(",\"selectableAsNode\":");
            out.push_str(if isl.interaction.selectable_as_node {
                "true"
            } else {
                "false"
            });
            out.push_str(",\"hasRichTextSlots\":");
            out.push_str(if isl.interaction.has_rich_text_slots {
                "true"
            } else {
                "false"
            });
            out.push_str("},\"accessibleLabel\":");
            match &isl.accessible_label {
                None => out.push_str("null"),
                Some(s) => push_escaped_json_str(out, s),
            }
            out.push_str(",\"fallback\":{\"placeholderText\":");
            push_escaped_json_str(out, &isl.fallback.placeholder_text);
            out.push_str(",\"role\":");
            push_escaped_json_str(out, isl.fallback.role.as_str());
            out.push_str("}}");
        }
    }
    out.push_str(",\"placeholder\":");
    match &node.placeholder {
        None => out.push_str("null"),
        Some(ph) => {
            out.push_str("{\"kindLabel\":");
            push_escaped_json_str(out, &ph.bounded_kind_label);
            out.push_str(",\"reason\":");
            push_escaped_json_str(out, ph.reason.as_str());
            out.push('}');
        }
    }
    out.push_str(",\"semantics\":");
    encode_semantics_json(out, &node.semantics);
}

pub(crate) fn encode_attrs_json(out: &mut String, attrs: &Attrs) {
    out.push('{');
    for (i, (k, v)) in attrs.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_escaped_json_str(out, k.as_str());
        out.push(':');
        match v {
            AttrValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            AttrValue::Int(n) => push_i64_js_safe(out, *n),
            AttrValue::Ratio { num, den } => {
                use std::fmt::Write;
                let _ = write!(out, "{{\"num\":{num},\"den\":{den}}}");
            }
            AttrValue::Enum(s) | AttrValue::BoundedText(s) | AttrValue::AssetRef(s) => {
                push_escaped_json_str(out, s);
            }
            AttrValue::ClassifiedUrl { href, safety } => {
                out.push_str("{\"href\":");
                push_escaped_json_str(out, href);
                out.push_str(",\"classification\":");
                push_escaped_json_str(out, safety.as_str());
                out.push('}');
            }
        }
    }
    out.push('}');
}

pub(crate) fn encode_content_json(out: &mut String, content: &Content) {
    match content {
        Content::None => out.push_str("{\"mode\":\"none\"}"),
        Content::Plain(s) => {
            out.push_str("{\"mode\":\"plain\",\"text\":");
            push_escaped_json_str(out, s);
            out.push('}');
        }
        Content::Rich(runs) => {
            out.push_str("{\"mode\":\"rich\",\"runs\":[");
            for (i, run) in runs.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                encode_run_json(out, run);
            }
            out.push_str("]}");
        }
    }
}

pub(crate) fn encode_run_json(out: &mut String, run: &Run) {
    out.push_str("{\"text\":");
    push_escaped_json_str(out, &run.text);
    out.push_str(",\"styles\":");
    encode_style_set_json(out, &run.styles);
    out.push_str(",\"link\":");
    match &run.link {
        None => out.push_str("null"),
        Some(lnk) => {
            out.push_str("{\"href\":");
            push_escaped_json_str(out, &lnk.href);
            out.push_str(",\"title\":");
            match &lnk.title {
                None => out.push_str("null"),
                Some(t) => push_escaped_json_str(out, t),
            }
            out.push_str(",\"classification\":");
            push_escaped_json_str(out, lnk.classification.as_str());
            out.push('}');
        }
    }
    out.push_str(",\"atom\":");
    match &run.atom {
        None => out.push_str("null"),
        Some(atom) => {
            out.push_str("{\"kind\":");
            push_escaped_json_str(out, &atom.kind);
            out.push_str(",\"isKnown\":");
            out.push_str(if atom.is_known { "true" } else { "false" });
            out.push_str(",\"label\":");
            push_escaped_json_str(out, &atom.label);
            out.push('}');
        }
    }
    out.push_str(",\"hardBreak\":");
    out.push_str(if run.is_hard_break { "true" } else { "false" });
    out.push('}');
}

pub(crate) fn encode_style_set_json(out: &mut String, styles: &StyleSet) {
    out.push('[');
    for (i, s) in styles.as_slice().iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        match s {
            StyleRef::TextColor { color_token } => {
                out.push_str("{\"role\":\"inline.textColor\",\"token\":");
                push_escaped_json_str(out, color_token);
                out.push('}');
            }
            StyleRef::Highlight { color_token } => {
                out.push_str("{\"role\":\"inline.highlight\",\"token\":");
                push_escaped_json_str(out, color_token);
                out.push('}');
            }
            StyleRef::UnknownMark { key } => {
                out.push_str("{\"role\":\"inline.unknown\",\"key\":");
                push_escaped_json_str(out, key);
                out.push('}');
            }
            other => push_escaped_json_str(out, other.role().as_str()),
        }
    }
    out.push(']');
}

pub(crate) fn encode_table_pos_json(out: &mut String, tp: &TablePos) {
    use std::fmt::Write;
    let _ = write!(
        out,
        "{{\"rowIndex\":{},\"colIndex\":{},\"rowCount\":{},\"colCount\":{},\"rowSpan\":{},\"colSpan\":{},\"isHeaderRow\":{},\"isHeaderCol\":{}}}",
        tp.row_index,
        tp.col_index,
        tp.row_count,
        tp.col_count,
        tp.row_span,
        tp.col_span,
        tp.is_header_row,
        tp.is_header_col
    );
}

pub(crate) fn encode_semantics_json(out: &mut String, sem: &crate::ports::a11y::Semantics) {
    out.push_str("{\"role\":");
    push_escaped_json_str(out, sem.role.as_str());
    out.push_str(",\"name\":");
    match &sem.name {
        None => out.push_str("null"),
        Some(s) => push_escaped_json_str(out, s),
    }
    out.push_str(",\"description\":");
    match &sem.description {
        None => out.push_str("null"),
        Some(s) => push_escaped_json_str(out, s),
    }
    out.push_str(",\"state\":{\"checked\":");
    match sem.state.checked {
        None => out.push_str("null"),
        Some(b) => out.push_str(if b { "true" } else { "false" }),
    }
    out.push_str(",\"expanded\":");
    match sem.state.expanded {
        None => out.push_str("null"),
        Some(b) => out.push_str(if b { "true" } else { "false" }),
    }
    out.push_str(",\"readOnly\":");
    out.push_str(if sem.state.read_only { "true" } else { "false" });
    out.push_str(",\"selected\":");
    out.push_str(if sem.state.selected { "true" } else { "false" });
    out.push_str(",\"disabled\":");
    out.push_str(if sem.state.disabled { "true" } else { "false" });
    out.push_str("},\"level\":");
    match sem.level {
        None => out.push_str("null"),
        Some(l) => out.push_str(&l.to_string()),
    }
    out.push_str(",\"posInSet\":");
    match sem.pos_in_set {
        None => out.push_str("null"),
        Some(p) => out.push_str(&p.to_string()),
    }
    out.push_str(",\"setSize\":");
    match sem.set_size {
        None => out.push_str("null"),
        Some(s) => out.push_str(&s.to_string()),
    }
    out.push_str(",\"table\":");
    match &sem.table {
        None => out.push_str("null"),
        Some(t) => {
            out.push_str("{\"rowIndex\":");
            match t.row_index {
                None => out.push_str("null"),
                Some(r) => out.push_str(&r.to_string()),
            }
            out.push_str(",\"colIndex\":");
            match t.col_index {
                None => out.push_str("null"),
                Some(c) => out.push_str(&c.to_string()),
            }
            out.push_str(",\"rowCount\":");
            out.push_str(&t.row_count.to_string());
            out.push_str(",\"colCount\":");
            out.push_str(&t.col_count.to_string());
            out.push_str(",\"rowSpan\":");
            out.push_str(&t.row_span.to_string());
            out.push_str(",\"colSpan\":");
            out.push_str(&t.col_span.to_string());
            out.push('}');
        }
    }
    out.push_str(",\"direction\":");
    push_escaped_json_str(out, sem.direction.as_str());
    out.push_str(",\"language\":");
    match &sem.language {
        None => out.push_str("null"),
        Some(l) => push_escaped_json_str(out, l),
    }
    out.push_str(",\"actions\":[");
    for (i, act) in sem.actions.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_escaped_json_str(out, act.as_str());
    }
    out.push_str("]}");
}

pub(crate) fn encode_table_grid_json(
    out: &mut String,
    grid: Option<&crate::derive::DerivedTableGrid>,
) {
    match grid {
        None => out.push_str("null"),
        Some(grid) => {
            out.push_str("{\"rowCount\":");
            out.push_str(&grid.row_count.to_string());
            out.push_str(",\"colCount\":");
            out.push_str(&grid.col_count.to_string());
            out.push_str(",\"hasHeaderRow\":");
            out.push_str(if grid.has_header_row { "true" } else { "false" });
            out.push_str(",\"degradedFallback\":");
            out.push_str(if grid.degraded_fallback {
                "true"
            } else {
                "false"
            });
            out.push_str(",\"rows\":[");
            for (ri, r) in grid.rows.iter().enumerate() {
                if ri > 0 {
                    out.push(',');
                }
                out.push_str("{\"rowIndex\":");
                out.push_str(&r.row_index.to_string());
                out.push_str(",\"isHeaderRow\":");
                out.push_str(if r.is_header_row { "true" } else { "false" });
                out.push_str(",\"cells\":[");
                for (ci, c) in r.cells.iter().enumerate() {
                    if ci > 0 {
                        out.push(',');
                    }
                    out.push_str("{\"slotIndex\":");
                    out.push_str(&c.slot_index.to_string());
                    out.push_str(",\"text\":");
                    push_escaped_json_str(out, &c.text);
                    out.push_str(",\"pos\":");
                    encode_table_pos_json(out, &c.pos);
                    out.push('}');
                }
                out.push_str("]}");
            }
            out.push(']');
            if !grid.column_widths.is_empty() {
                out.push_str(",\"columnWidths\":[");
                for (i, w) in grid.column_widths.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&w.to_string());
                }
                out.push(']');
            }
            for (field, vals) in [
                ("columnAlignments", &grid.column_alignments),
                ("columnValignments", &grid.column_valignments),
                ("columnColors", &grid.column_colors),
                ("rowColors", &grid.row_colors),
            ] {
                if !vals.is_empty() {
                    out.push_str(",\"");
                    out.push_str(field);
                    out.push_str("\":[");
                    for (i, v) in vals.iter().enumerate() {
                        if i > 0 {
                            out.push(',');
                        }
                        push_escaped_json_str(out, v);
                    }
                    out.push(']');
                }
            }
            out.push('}');
        }
    }
}
