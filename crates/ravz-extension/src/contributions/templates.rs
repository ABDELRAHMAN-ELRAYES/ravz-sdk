//! Bounded, non-Turing-complete declarative command template language (`Phase 5 §6.4`, `ADR-X02`).

use std::collections::BTreeMap;

use ravz_doc::kernel::{Operation, Selection, TextPosition, TransactionPlan};
use ravz_doc::richtext::{
    InlineAttrValue, InlineAttrs, InlineSegment, Mark, MarkKind, MarkSet, RichText,
};
use ravz_doc::{
    codes, BlockId, BlockRegistry, BlockTypeId, ChildConversionPolicy, Document, IdGenerator,
    NewBlock, ParentId, PropertyMap, PropertyValue, TextCapability,
};
use ravz_editor::plugins::PropertyFieldSpec;
use ravz_editor::EditorState;

use crate::diagnostics::ExtDiag;
use crate::limits::ExtensionLimits;

/// Declarative availability & context predicate (`§6.4`, `§9.2`, `§9.3`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum WhenCondition {
    Always,
    IsEditable,
    SelectionKind(SelectionKindMatch),
    InBlockKind(String),
    NotInBlockKind(String),
    ActiveMark(MarkKind),
    All(Vec<WhenCondition>),
    Any(Vec<WhenCondition>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SelectionKindMatch {
    Collapsed,
    Range,
    Text,
    Block,
    AnyNonEmpty,
}

impl WhenCondition {
    pub fn validate(&self, ext_id: &str, depth: usize) -> Result<(), ExtDiag> {
        if depth > 4 {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                "when condition nesting exceeds maximum depth 4",
            ));
        }
        match self {
            Self::All(items) | Self::Any(items) => {
                if items.is_empty() || items.len() > 16 {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        "compound when condition must contain 1..=16 clauses",
                    ));
                }
                for item in items {
                    item.validate(ext_id, depth + 1)?;
                }
                Ok(())
            }
            Self::InBlockKind(k) | Self::NotInBlockKind(k) if k.trim().is_empty() => {
                Err(ExtDiag::error(
                    codes::EXT_008,
                    ext_id,
                    "block kind in condition cannot be empty",
                ))
            }
            _ => Ok(()),
        }
    }

    #[must_use]
    pub fn evaluate(&self, doc: &Document, selection: &Selection, is_read_only: bool) -> bool {
        match self {
            Self::Always => true,
            Self::IsEditable => !is_read_only,
            Self::SelectionKind(kind) => match (kind, selection) {
                (SelectionKindMatch::Collapsed, Selection::Collapsed(_)) => true,
                (SelectionKindMatch::Range, Selection::TextRange { .. }) => true,
                (
                    SelectionKindMatch::Text,
                    Selection::Collapsed(_) | Selection::TextRange { .. },
                ) => true,
                (SelectionKindMatch::Block, Selection::Block(_)) => true,
                (SelectionKindMatch::AnyNonEmpty, s) => !matches!(s, Selection::None),
                _ => false,
            },
            Self::InBlockKind(want) => focused_block_kind(doc, selection) == Some(want.as_str()),
            Self::NotInBlockKind(forbid) => {
                focused_block_kind(doc, selection) != Some(forbid.as_str())
            }
            Self::ActiveMark(mk) => match selection.focus_text_position() {
                Some(pos) => doc
                    .block(pos.block_id)
                    .is_some_and(|b| block_has_mark_at(&b.content, pos.offset, *mk)),
                None => false,
            },
            Self::All(items) => items
                .iter()
                .all(|c| c.evaluate(doc, selection, is_read_only)),
            Self::Any(items) => items
                .iter()
                .any(|c| c.evaluate(doc, selection, is_read_only)),
        }
    }

    #[must_use]
    pub fn evaluate_state(&self, state: &EditorState) -> bool {
        self.evaluate(&state.doc, &state.selection, state.is_read_only())
    }
}

fn focused_block_kind<'a>(doc: &'a Document, sel: &Selection) -> Option<&'a str> {
    let bid = match sel {
        Selection::Collapsed(p) => Some(p.block_id),
        Selection::TextRange { focus, .. } => Some(focus.block_id),
        Selection::Block(ids) => ids.first().copied(),
        Selection::None => None,
    }?;
    doc.block(bid).map(|b| b.block_type.as_str())
}

fn block_has_mark_at(rt: &RichText, utf8_offset: usize, mk: MarkKind) -> bool {
    let mut cur = 0usize;
    for seg in rt.segments() {
        let len = seg.len_utf8();
        let next = cur + len;
        if utf8_offset >= cur && utf8_offset <= next {
            if let InlineSegment::Text { marks, .. } | InlineSegment::InlineNode { marks, .. } = seg
            {
                if marks.contains_kind(mk) {
                    return true;
                }
            }
        }
        cur = next;
    }
    false
}

/// Literal or parameter-bound value inside a [`TemplateStep`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ValueExpr {
    Literal(PropertyValue),
    Param(String),
}

impl ValueExpr {
    pub fn resolve(&self, args: &PropertyMap) -> Result<PropertyValue, String> {
        match self {
            Self::Literal(v) => Ok(v.clone()),
            Self::Param(name) => args
                .get(name)
                .cloned()
                .ok_or_else(|| format!("missing required template parameter '{name}'")),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InsertRelativePos {
    Before,
    After,
    Child,
}

/// Bounded command template step (`§6.4` — zero loops, zero recursion).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TemplateStep {
    InsertBlock {
        position: InsertRelativePos,
        block_type: BlockTypeId,
        properties: BTreeMap<String, ValueExpr>,
        initial_text: Option<ValueExpr>,
        select_inserted: bool,
    },
    ToggleMark {
        mark: MarkKind,
    },
    ApplyHighlight {
        color: ValueExpr,
    },
    SetBlockProperties {
        allowed_kinds: Vec<BlockTypeId>,
        patch: BTreeMap<String, ValueExpr>,
    },
    UnsetBlockProperties {
        allowed_kinds: Vec<BlockTypeId>,
        keys: Vec<String>,
    },
    TransformSelectedBlocks {
        target_block_type: BlockTypeId,
        properties: BTreeMap<String, ValueExpr>,
    },
    WrapSelectionInContainer {
        container_type: BlockTypeId,
        properties: BTreeMap<String, ValueExpr>,
    },
    UnwrapContainer {
        container_type: BlockTypeId,
    },
    InsertInlineAtom {
        kind: String,
        attrs: BTreeMap<String, ValueExpr>,
    },
    InsertText {
        text: ValueExpr,
    },
}

/// Validated, flat sequence of [`TemplateStep`]s (`1..=max_template_steps`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CommandTemplate {
    pub steps: Vec<TemplateStep>,
}

impl CommandTemplate {
    pub fn validate(
        &self,
        ext_id: &str,
        cmd_id: &str,
        params: &[PropertyFieldSpec],
        limits: &ExtensionLimits,
    ) -> Result<(), ExtDiag> {
        if self.steps.is_empty() {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                "command template must contain at least 1 step",
            )
            .with_contribution(cmd_id));
        }
        if self.steps.len() > limits.max_template_steps {
            return Err(ExtDiag::error(
                codes::LIM_EXT_TEMPLATE_STEPS,
                ext_id,
                format!(
                    "command template has {} steps > limit {}",
                    self.steps.len(),
                    limits.max_template_steps
                ),
            )
            .with_contribution(cmd_id));
        }

        let check_expr = |expr: &ValueExpr| -> Result<(), ExtDiag> {
            if let ValueExpr::Param(name) = expr {
                if !params.iter().any(|p| &p.name == name) {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        format!("template references undeclared parameter '{name}'"),
                    )
                    .with_contribution(cmd_id));
                }
            }
            Ok(())
        };

        for step in &self.steps {
            match step {
                TemplateStep::InsertBlock {
                    properties,
                    initial_text,
                    ..
                } => {
                    for v in properties.values() {
                        check_expr(v)?;
                    }
                    if let Some(t) = initial_text {
                        check_expr(t)?;
                    }
                }
                TemplateStep::ApplyHighlight { color } => check_expr(color)?,
                TemplateStep::SetBlockProperties { patch, .. } => {
                    for v in patch.values() {
                        check_expr(v)?;
                    }
                }
                TemplateStep::TransformSelectedBlocks { properties, .. }
                | TemplateStep::WrapSelectionInContainer { properties, .. } => {
                    for v in properties.values() {
                        check_expr(v)?;
                    }
                }
                TemplateStep::InsertInlineAtom { attrs, .. } => {
                    for v in attrs.values() {
                        check_expr(v)?;
                    }
                }
                TemplateStep::InsertText { text } => check_expr(text)?,
                TemplateStep::ToggleMark { .. }
                | TemplateStep::UnsetBlockProperties { .. }
                | TemplateStep::UnwrapContainer { .. } => {}
            }
        }
        Ok(())
    }

    /// Compiles this template into an atomic [`TransactionPlan`] against `(doc, registry, selection)`.
    pub fn plan(
        &self,
        doc: &Document,
        registry: &BlockRegistry,
        selection: &Selection,
        args: &PropertyMap,
        id_gen: &mut dyn IdGenerator,
    ) -> Result<TransactionPlan, String> {
        let mut ops: Vec<Operation> = Vec::new();
        let mut sel_after: Option<Selection> = None;

        for step in &self.steps {
            match step {
                TemplateStep::InsertBlock {
                    position,
                    block_type,
                    properties,
                    initial_text,
                    select_inserted,
                } => {
                    let def = registry
                        .get(block_type)
                        .ok_or_else(|| format!("unknown block type '{}'", block_type.as_str()))?;
                    let mut merged = def.validator.default_properties();
                    for (k, expr) in properties {
                        merged.insert(k.clone(), expr.resolve(args)?);
                    }
                    let content = match initial_text {
                        Some(expr) => match expr.resolve(args)? {
                            PropertyValue::String(s) if !s.is_empty() => RichText::plain(s),
                            _ => RichText::empty(),
                        },
                        None => RichText::empty(),
                    };
                    let anchor_bid = target_block_ids(selection, doc).into_iter().last();
                    let (parent, after) = match (position, anchor_bid) {
                        (InsertRelativePos::Child, Some(pid)) => {
                            let last_child = doc.children_of(ParentId::Block(pid)).last().copied();
                            (ParentId::Block(pid), last_child)
                        }
                        (InsertRelativePos::Before, Some(bid)) => {
                            let parent = doc.block(bid).map_or(ParentId::Root, |b| b.parent_id);
                            let siblings = doc.children_of(parent);
                            let idx = siblings.iter().position(|x| *x == bid).unwrap_or(0);
                            let prev = if idx > 0 {
                                Some(siblings[idx - 1])
                            } else {
                                None
                            };
                            (parent, prev)
                        }
                        (_, Some(bid)) => {
                            let parent = doc.block(bid).map_or(ParentId::Root, |b| b.parent_id);
                            (parent, Some(bid))
                        }
                        (_, None) => (ParentId::Root, doc.root_block_ids().last().copied()),
                    };
                    let new_id = id_gen.next_block_id();
                    let text_len = content.len_utf8();
                    ops.push(Operation::InsertBlock {
                        parent,
                        after_sibling: after,
                        block: NewBlock {
                            id: Some(new_id),
                            block_type: block_type.clone(),
                            content,
                            properties: if merged.is_empty() {
                                None
                            } else {
                                Some(merged)
                            },
                        },
                    });
                    if *select_inserted {
                        sel_after = Some(match def.text_capability {
                            TextCapability::None => Selection::Block(vec![new_id]),
                            _ => Selection::Collapsed(TextPosition::new(new_id, text_len)),
                        });
                    }
                }

                TemplateStep::ToggleMark { mark } => {
                    let Selection::TextRange { anchor, focus, .. } = selection else {
                        return Err(
                            "ToggleMark template step requires a text range selection".to_owned()
                        );
                    };
                    if anchor.block_id != focus.block_id {
                        return Err(
                            "ToggleMark template step requires single-block range".to_owned()
                        );
                    }
                    let (start, end) = if anchor.offset <= focus.offset {
                        (anchor.offset, focus.offset)
                    } else {
                        (focus.offset, anchor.offset)
                    };
                    let blk = doc
                        .block(anchor.block_id)
                        .ok_or_else(|| "selected block not found".to_owned())?;
                    let active = block_has_mark_at(&blk.content, start, *mark);
                    if active {
                        ops.push(Operation::RemoveMark {
                            block_id: anchor.block_id,
                            start,
                            end,
                            mark_kind: *mark,
                        });
                    } else {
                        let m = match mark {
                            MarkKind::Bold => Mark::Bold,
                            MarkKind::Italic => Mark::Italic,
                            MarkKind::Underline => Mark::Underline,
                            MarkKind::Strikethrough => Mark::Strikethrough,
                            MarkKind::InlineCode => Mark::InlineCode,
                            _ => {
                                return Err("parameterized mark requires dedicated step".to_owned())
                            }
                        };
                        ops.push(Operation::ApplyMark {
                            block_id: anchor.block_id,
                            start,
                            end,
                            mark: m,
                        });
                    }
                }

                TemplateStep::ApplyHighlight { color } => {
                    let Selection::TextRange { anchor, focus, .. } = selection else {
                        return Err("ApplyHighlight requires a text range selection".to_owned());
                    };
                    let c_str = match color.resolve(args)? {
                        PropertyValue::String(s) => s,
                        _ => return Err("highlight color must evaluate to string".to_owned()),
                    };
                    let mark = Mark::highlight(c_str).map_err(|e| e.to_string())?;
                    let (start, end) = if anchor.offset <= focus.offset {
                        (anchor.offset, focus.offset)
                    } else {
                        (focus.offset, anchor.offset)
                    };
                    ops.push(Operation::ApplyMark {
                        block_id: anchor.block_id,
                        start,
                        end,
                        mark,
                    });
                }

                TemplateStep::SetBlockProperties {
                    allowed_kinds,
                    patch,
                } => {
                    let targets = target_block_ids(selection, doc);
                    if targets.is_empty() {
                        return Err("no selected blocks for SetBlockProperties".to_owned());
                    }
                    let mut resolved_patch = PropertyMap::new();
                    for (k, expr) in patch {
                        resolved_patch.insert(k.clone(), expr.resolve(args)?);
                    }
                    for bid in targets {
                        let blk = doc.block(bid).ok_or("block missing")?;
                        if !allowed_kinds.is_empty() && !allowed_kinds.contains(&blk.block_type) {
                            return Err(format!(
                                "block kind '{}' not in allowed_kinds",
                                blk.block_type.as_str()
                            ));
                        }
                        ops.push(Operation::UpdateProperties {
                            id: bid,
                            patch: resolved_patch.clone(),
                        });
                    }
                }

                TemplateStep::UnsetBlockProperties {
                    allowed_kinds,
                    keys,
                } => {
                    let targets = target_block_ids(selection, doc);
                    if targets.is_empty() {
                        return Err("no selected blocks for UnsetBlockProperties".to_owned());
                    }
                    for bid in targets {
                        let blk = doc.block(bid).ok_or("block missing")?;
                        if !allowed_kinds.is_empty() && !allowed_kinds.contains(&blk.block_type) {
                            return Err("block kind not in allowed_kinds".to_owned());
                        }
                        let mut next_props = blk.properties.clone();
                        for k in keys {
                            next_props.remove(k);
                        }
                        ops.push(Operation::ReplaceProperties {
                            id: bid,
                            properties: next_props,
                        });
                    }
                }

                TemplateStep::TransformSelectedBlocks {
                    target_block_type,
                    properties,
                } => {
                    let targets = target_block_ids(selection, doc);
                    if targets.is_empty() {
                        return Err("no selected blocks for TransformSelectedBlocks".to_owned());
                    }
                    let def = registry.get(target_block_type).ok_or_else(|| {
                        format!("unknown target block type '{}'", target_block_type.as_str())
                    })?;
                    let mut merged = def.validator.default_properties();
                    for (k, expr) in properties {
                        merged.insert(k.clone(), expr.resolve(args)?);
                    }
                    for bid in targets {
                        ops.push(Operation::ChangeBlockType {
                            id: bid,
                            new_type: target_block_type.clone(),
                            new_properties: Some(merged.clone()),
                            child_policy: ChildConversionPolicy::LiftToParent,
                        });
                    }
                }

                TemplateStep::WrapSelectionInContainer {
                    container_type,
                    properties,
                } => {
                    let targets = target_block_ids(selection, doc);
                    let first = *targets.first().ok_or("no selected block to wrap")?;
                    let blk = doc.block(first).ok_or("selected block missing")?;
                    let parent = blk.parent_id;
                    let siblings = doc.children_of(parent);
                    let idx = siblings.iter().position(|x| *x == first).unwrap_or(0);
                    let prev = if idx > 0 {
                        Some(siblings[idx - 1])
                    } else {
                        None
                    };
                    let def = registry
                        .get(container_type)
                        .ok_or_else(|| "unknown container block type".to_owned())?;
                    let mut merged = def.validator.default_properties();
                    for (k, expr) in properties {
                        merged.insert(k.clone(), expr.resolve(args)?);
                    }
                    let container_id = id_gen.next_block_id();
                    ops.push(Operation::InsertBlock {
                        parent,
                        after_sibling: prev,
                        block: NewBlock {
                            id: Some(container_id),
                            block_type: container_type.clone(),
                            content: RichText::empty(),
                            properties: if merged.is_empty() {
                                None
                            } else {
                                Some(merged)
                            },
                        },
                    });
                    let mut prev_child = None;
                    for bid in targets {
                        ops.push(Operation::MoveBlock {
                            id: bid,
                            new_parent: ParentId::Block(container_id),
                            after_sibling: prev_child,
                        });
                        prev_child = Some(bid);
                    }
                }

                TemplateStep::UnwrapContainer { container_type } => {
                    let targets = target_block_ids(selection, doc);
                    let first = *targets.first().ok_or("no selected block to unwrap")?;
                    let blk = doc.block(first).ok_or("block missing")?;
                    let container_id = if &blk.block_type == container_type {
                        first
                    } else if let ParentId::Block(pid) = blk.parent_id {
                        let pblk = doc.block(pid).ok_or("parent missing")?;
                        if &pblk.block_type == container_type {
                            pid
                        } else {
                            return Err("selection is not inside target container".to_owned());
                        }
                    } else {
                        return Err("selection is not inside target container".to_owned());
                    };
                    ops.push(Operation::DeleteBlock {
                        id: container_id,
                        policy: ravz_doc::DeletePolicy::ReparentChildren,
                    });
                }

                TemplateStep::InsertInlineAtom { kind, attrs } => {
                    let pos = selection
                        .focus_text_position()
                        .ok_or_else(|| "InsertInlineAtom requires text selection".to_owned())?;
                    let mut resolved_attrs = InlineAttrs::new();
                    for (k, expr) in attrs {
                        let val = match expr.resolve(args)? {
                            PropertyValue::Bool(b) => InlineAttrValue::Bool(b),
                            PropertyValue::Int(i) => InlineAttrValue::Int(i),
                            PropertyValue::Float(f) => InlineAttrValue::Float(f),
                            PropertyValue::String(s) => InlineAttrValue::String(s),
                            _ => return Err(format!("invalid inline attr value for '{k}'")),
                        };
                        resolved_attrs.insert(k.clone(), val);
                    }
                    let next_off = pos.offset + ravz_doc::richtext::INLINE_NODE_UTF8_LEN;
                    ops.push(Operation::InsertInlineNode {
                        block_id: pos.block_id,
                        offset: pos.offset,
                        segment: InlineSegment::InlineNode {
                            kind: kind.clone(),
                            attrs: resolved_attrs,
                            marks: MarkSet::new(),
                        },
                    });
                    sel_after = Some(Selection::Collapsed(TextPosition::new(
                        pos.block_id,
                        next_off,
                    )));
                }

                TemplateStep::InsertText { text } => {
                    let pos = selection
                        .focus_text_position()
                        .ok_or_else(|| "InsertText requires text selection".to_owned())?;
                    let s = match text.resolve(args)? {
                        PropertyValue::String(s) => s,
                        _ => return Err("InsertText parameter must be a string".to_owned()),
                    };
                    let next_off = pos.offset + s.len();
                    ops.push(Operation::InsertText {
                        block_id: pos.block_id,
                        offset: pos.offset,
                        text: s,
                        marks: MarkSet::new(),
                    });
                    sel_after = Some(Selection::Collapsed(TextPosition::new(
                        pos.block_id,
                        next_off,
                    )));
                }
            }
        }

        let mut plan = TransactionPlan::new(ops).force_new_group();
        if let Some(sel) = sel_after {
            plan = plan.with_selection(sel);
        }
        Ok(plan)
    }
}

fn target_block_ids(selection: &Selection, doc: &Document) -> Vec<BlockId> {
    match selection {
        Selection::Collapsed(p) => vec![p.block_id],
        Selection::TextRange { anchor, focus, .. } => {
            if anchor.block_id == focus.block_id {
                vec![anchor.block_id]
            } else {
                let order = doc.traverse_preorder();
                let ia = order.iter().position(|x| *x == anchor.block_id);
                let ib = order.iter().position(|x| *x == focus.block_id);
                match (ia, ib) {
                    (Some(a), Some(b)) => {
                        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                        order[lo..=hi].to_vec()
                    }
                    _ => vec![focus.block_id],
                }
            }
        }
        Selection::Block(ids) => ids.clone(),
        Selection::None => Vec::new(),
    }
}
