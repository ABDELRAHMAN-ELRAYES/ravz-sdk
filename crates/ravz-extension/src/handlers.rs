//! Pure snapshot-to-proposal [`HandlerPort`] contract for `T2` / `T3` extensions (`Phase 5 §6.3`,
//! `ADR-X06`).
//!
//! Handlers never hold mutable engine references. They inspect a read-only [`HandlerContext`] and
//! return a [`HandlerOutcome`] that the kernel validates and applies atomically.

use std::fmt;

use ravz_doc::kernel::{Operation, Selection, TextPosition, TransactionPlan};
use ravz_doc::richtext::{InlineAttrValue, InlineAttrs, InlineSegment, MarkSet, RichText};
use ravz_doc::{
    BlockId, BlockRegistry, BlockTypeId, ChildConversionPolicy, Document, IdGenerator, NewBlock,
    ParentId, PropertyMap,
};
use ravz_editor::plugins::Decoration;

/// Read-only snapshot context passed to a command handler (`§6.3`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HandlerContext {
    pub extension_id: String,
    pub command_id: String,
    pub revision: u64,
    pub block_count: usize,
    pub focused_block_id: Option<BlockId>,
    pub focused_offset_utf8: Option<usize>,
    pub focused_block_text: Option<String>,
    pub args: PropertyMap,
}

impl HandlerContext {
    #[must_use]
    pub fn from_document(
        extension_id: impl Into<String>,
        command_id: impl Into<String>,
        revision: u64,
        doc: &Document,
        selection: &Selection,
        args: PropertyMap,
    ) -> Self {
        let pos = selection.focus_text_position();
        let focused_block_text = pos
            .and_then(|p| doc.block(p.block_id))
            .map(|b| b.content.to_plain_text());
        Self {
            extension_id: extension_id.into(),
            command_id: command_id.into(),
            revision,
            block_count: doc.block_count(),
            focused_block_id: pos.map(|p| p.block_id),
            focused_offset_utf8: pos.map(|p| p.offset),
            focused_block_text,
            args,
        }
    }
}

/// Public, bounded operation vocabulary a handler may propose (`§6.3`).
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum ProposedOp {
    InsertTextAtCursor {
        text: String,
    },
    InsertBlockAfterCursor {
        block_type: BlockTypeId,
        text: String,
        properties: PropertyMap,
    },
    UpdateFocusedBlockProperties {
        patch: PropertyMap,
    },
    ChangeFocusedBlockType {
        new_type: BlockTypeId,
        properties: PropertyMap,
    },
    InsertInlineAtomAtCursor {
        kind: String,
        attrs: InlineAttrs,
    },
}

/// Structured outcome returned by a command handler (`§6.3`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HandlerOutcome {
    /// Proposes `1..=16` operations to apply atomically as one command transaction.
    Propose { ops: Vec<ProposedOp> },
    /// Command preconditions do not hold in the current state.
    NotApplicable,
    /// Handler explicitly rejected execution with a namespaced extension reason code (`<ext_id>.*`).
    Rejected {
        reason_code: String,
        message: String,
    },
    /// Malformed payload returned by an untrusted host handler (`EXT-013`).
    Malformed { detail: String },
}

/// Call measurement wrapper returned by `HandlerPort::invoke_command`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HandlerCallReturn {
    pub outcome: Result<HandlerOutcome, HandlerFault>,
    pub elapsed_us: u64,
}

/// Failure modes trapped at the handler boundary (`§11.2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HandlerFault {
    /// Handler threw an exception or panicked (`EXT-012`).
    ThrewOrPanicked { detail: String },
    /// Handler attempted a re-entrant mutating dispatch while running (`EXT-016`).
    ReentrantDispatch,
}

/// Immutable post-commit notification payload delivered to read-only event observers (`§9.7`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CommitEventView {
    pub revision: u64,
    pub origin_extension: Option<String>,
    pub touched_block_count: usize,
    pub selection_changed: bool,
}

/// Port implemented by host-language bridges (WASM JS, Native C-ABI, or Rust-native `T3`) (`§6.3`).
pub trait HandlerPort: Send + Sync + fmt::Debug {
    /// Stable identity token for idempotent handler registration checks (`§8.3`).
    fn handler_identity(&self) -> &str;

    /// Invokes a named command handler (`T2` / `T3`). Never mutates engine state directly.
    fn invoke_command(&self, handler_name: &str, ctx: &HandlerContext) -> HandlerCallReturn;

    /// Invokes a named read-only event observer (`§9.7`).
    fn on_event(&self, _handler_name: &str, _event: &CommitEventView) -> Result<u64, HandlerFault> {
        Ok(0)
    }

    /// Invokes an experimental decoration provider (`§9.7`).
    fn provide_decorations(
        &self,
        _handler_name: &str,
        _doc: &Document,
    ) -> Result<(Vec<Decoration>, u64), HandlerFault> {
        Ok((Vec::new(), 0))
    }
}

/// Validates and compiles a handler's [`ProposedOp`] list into a kernel [`TransactionPlan`],
/// returning `Err(reason)` (`EXT-013`) on empty, oversized, or invalid proposals (`§6.3`).
pub fn compile_proposal_to_plan(
    ext_id: &str,
    ops: &[ProposedOp],
    doc: &Document,
    registry: &BlockRegistry,
    selection: &Selection,
    id_gen: &mut dyn IdGenerator,
) -> Result<TransactionPlan, String> {
    if ops.is_empty() || ops.len() > 16 {
        return Err(format!(
            "proposal from '{ext_id}' must contain 1..=16 operations, got {}",
            ops.len()
        ));
    }

    let mut kernel_ops = Vec::with_capacity(ops.len());
    let mut current_pos = selection.focus_text_position();

    for prop in ops {
        match prop {
            ProposedOp::InsertTextAtCursor { text } => {
                if text.len() > 64 * 1024 {
                    return Err("proposed InsertTextAtCursor exceeds 64 KiB".to_owned());
                }
                let pos = current_pos.ok_or("InsertTextAtCursor requires active text selection")?;
                let blk = doc
                    .block(pos.block_id)
                    .ok_or("target block does not exist")?;
                if pos.offset > blk.content.len_utf8() {
                    return Err("cursor offset out of bounds".to_owned());
                }
                let next_off = pos.offset + text.len();
                kernel_ops.push(Operation::InsertText {
                    block_id: pos.block_id,
                    offset: pos.offset,
                    text: text.clone(),
                    marks: MarkSet::new(),
                });
                current_pos = Some(TextPosition::new(pos.block_id, next_off));
            }
            ProposedOp::InsertBlockAfterCursor {
                block_type,
                text,
                properties,
            } => {
                let def = registry.get(block_type).ok_or_else(|| {
                    format!("unknown block type '{}' in proposal", block_type.as_str())
                })?;
                let mut merged = def.validator.default_properties();
                for (k, v) in properties {
                    merged.insert(k.clone(), v.clone());
                }
                def.validator
                    .validate(&merged)
                    .map_err(|e| format!("invalid proposed block properties: {e}"))?;
                let content = if text.is_empty() {
                    RichText::empty()
                } else {
                    RichText::plain(text.clone())
                };
                let (parent, after) = match current_pos {
                    Some(p) => (
                        doc.block(p.block_id)
                            .map_or(ParentId::Root, |b| b.parent_id),
                        Some(p.block_id),
                    ),
                    None => (ParentId::Root, doc.root_block_ids().last().copied()),
                };
                let new_id = id_gen.next_block_id();
                let len_u8 = content.len_utf8();
                kernel_ops.push(Operation::InsertBlock {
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
                current_pos = Some(TextPosition::new(new_id, len_u8));
            }
            ProposedOp::UpdateFocusedBlockProperties { patch } => {
                let pos = current_pos.ok_or("UpdateFocusedBlockProperties requires selection")?;
                kernel_ops.push(Operation::UpdateProperties {
                    id: pos.block_id,
                    patch: patch.clone(),
                });
            }
            ProposedOp::ChangeFocusedBlockType {
                new_type,
                properties,
            } => {
                let pos = current_pos.ok_or("ChangeFocusedBlockType requires selection")?;
                if !registry.contains(new_type) {
                    return Err(format!("unknown block type '{}'", new_type.as_str()));
                }
                kernel_ops.push(Operation::ChangeBlockType {
                    id: pos.block_id,
                    new_type: new_type.clone(),
                    new_properties: if properties.is_empty() {
                        None
                    } else {
                        Some(properties.clone())
                    },
                    child_policy: ChildConversionPolicy::LiftToParent,
                });
            }
            ProposedOp::InsertInlineAtomAtCursor { kind, attrs } => {
                let pos = current_pos.ok_or("InsertInlineAtomAtCursor requires selection")?;
                if !registry.has_inline_validator(kind) {
                    return Err(format!("unregistered inline atom kind '{kind}'"));
                }
                for (k, v) in attrs {
                    let _ = (k, InlineAttrValue::clone(v));
                }
                let next_off = pos.offset + ravz_doc::richtext::INLINE_NODE_UTF8_LEN;
                kernel_ops.push(Operation::InsertInlineNode {
                    block_id: pos.block_id,
                    offset: pos.offset,
                    segment: InlineSegment::InlineNode {
                        kind: kind.clone(),
                        attrs: attrs.clone(),
                        marks: MarkSet::new(),
                    },
                });
                current_pos = Some(TextPosition::new(pos.block_id, next_off));
            }
        }
    }

    let mut plan = TransactionPlan::new(kernel_ops).force_new_group();
    if let Some(pos) = current_pos {
        plan = plan.with_selection(Selection::Collapsed(pos));
    }
    Ok(plan)
}
