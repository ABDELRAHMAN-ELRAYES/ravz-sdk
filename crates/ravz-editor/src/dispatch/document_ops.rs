use crate::history::Clock;
use crate::plugins::DecorationSet;
use ravz_doc::kernel::{ChangeSet, Selection, TextPosition};
use ravz_doc::richtext::RichText;
use ravz_doc::{
    builtin, BlockId, BlockTypeId, Document, IdGenerator, ParentId, PropertyMap, TextCapability,
};

use crate::clipboard::slice::{DocumentSlice, SliceNode};
use crate::commands::policies::sync_stored_marks_for_selection;
use crate::error::EditorError;
use crate::selection::{ordered_range_endpoints, validate_selection};

use super::EditorEngine;

impl<G: IdGenerator, C: Clock> EditorEngine<G, C> {
    /// Replaces the engine's canonical [`Document`] in-place (for FFI `load_serialized`),
    /// resetting transient history/composition/decorations and emitting a [`ChangeSet`].
    pub fn replace_document(&mut self, doc: Document) -> Result<ChangeSet, EditorError> {
        doc.validate(&self.state.registry)?;

        let old_ids: std::collections::BTreeSet<BlockId> =
            self.state.doc.blocks().keys().copied().collect();
        let new_ids: std::collections::BTreeSet<BlockId> = doc.blocks().keys().copied().collect();

        let mut parents = std::collections::BTreeSet::new();
        parents.insert(ParentId::Root);
        for b in self.state.doc.blocks().values() {
            if !self.state.doc.children_of(ParentId::Block(b.id)).is_empty() {
                parents.insert(ParentId::Block(b.id));
            }
        }
        for b in doc.blocks().values() {
            if !doc.children_of(ParentId::Block(b.id)).is_empty() {
                parents.insert(ParentId::Block(b.id));
            }
        }

        let deleted_blocks: Vec<BlockId> = old_ids.difference(&new_ids).copied().collect();
        let inserted_blocks: Vec<BlockId> = new_ids.difference(&old_ids).copied().collect();
        let updated_blocks: Vec<BlockId> = new_ids.intersection(&old_ids).copied().collect();

        let had_history = self.state.history.can_undo() || self.state.history.can_redo();
        let comp_changed = self.state.composition.take().is_some();

        self.state.doc = doc;
        self.state.history.clear();
        self.state.decorations = DecorationSet::new();
        self.anchors.clear();
        self.pending_commits.clear();
        self.queued_remote_txs.clear();
        self.goal_column = None;
        self.state.revision = self.state.revision.saturating_add(1);
        self.change_log.force_resync_before(self.state.revision);

        let mut next_sel = Selection::None;
        let preorder = self.state.doc.traverse_preorder();
        for id in &preorder {
            if let Some(b) = self.state.doc.block(*id) {
                let is_text = match self.state.registry.get(&b.block_type) {
                    Some(d) => d.text_capability != TextCapability::None,
                    None => false,
                };
                if is_text {
                    next_sel = Selection::Collapsed(TextPosition::new(*id, 0));
                    break;
                }
            }
        }
        if matches!(next_sel, Selection::None) {
            if let Some(&first_id) = preorder.first() {
                next_sel = Selection::Block(vec![first_id]);
            }
        }

        let selection_changed = self.state.selection != next_sel;
        self.state.selection = next_sel;
        let next_marks = sync_stored_marks_for_selection(&self.state.selection, &self.state.doc);
        let active_marks_changed = self.state.stored_marks != next_marks;
        self.state.stored_marks = next_marks;

        let cs = ChangeSet {
            revision: self.state.revision,
            kind: ravz_doc::kernel::TransactionKind::DocumentReplace,
            origin: ravz_doc::kernel::TransactionOrigin::Api,
            inserted_blocks,
            updated_blocks,
            deleted_blocks,
            moved_blocks: Vec::new(),
            affected_parents: parents.into_iter().collect(),
            metadata_changed: true,
            selection_changed,
            active_marks_changed,
            history_changed: had_history,
            composition_changed: comp_changed,
            ..ChangeSet::default()
        };
        self.notify(&cs);
        Ok(cs)
    }

    /// Extracts a platform-neutral [`DocumentSlice`] from the active selection
    /// for rich Copy/Cut clipboard round-trips.
    pub fn extract_selection_slice(&self) -> Result<DocumentSlice, EditorError> {
        validate_selection(&self.state.selection, &self.state.doc, &self.state.registry)?;
        match &self.state.selection {
            Selection::None | Selection::Collapsed(_) => Err(EditorError::CannotExecute {
                command: "ExtractSlice",
                reason: "selection is empty or collapsed",
            }),
            Selection::Block(ids) => {
                let id_set: std::collections::HashSet<BlockId> = ids.iter().copied().collect();
                let mut nodes = Vec::new();
                for &id in ids {
                    let Some(block) = self.state.doc.block(id) else {
                        continue;
                    };
                    if let ParentId::Block(pid) = block.parent_id {
                        if id_set.contains(&pid) {
                            continue;
                        }
                    }
                    nodes.push(build_slice_subtree(&self.state.doc, id));
                }
                if nodes.is_empty() {
                    return Err(EditorError::CannotExecute {
                        command: "ExtractSlice",
                        reason: "no blocks selected",
                    });
                }
                let slice = DocumentSlice::new(nodes);
                slice.validate(&self.state.registry)?;
                Ok(slice)
            }
            Selection::TextRange { anchor, focus, .. } => {
                let (start, end) = ordered_range_endpoints(*anchor, *focus, &self.state.doc)?;
                if start.block_id == end.block_id {
                    if start.offset == end.offset {
                        return Err(EditorError::CannotExecute {
                            command: "ExtractSlice",
                            reason: "text selection is empty",
                        });
                    }
                    let block = self.state.doc.block(start.block_id).ok_or(
                        EditorError::InvalidSelectionBlock {
                            raw_id: start.block_id.as_u128(),
                        },
                    )?;
                    let sliced = block.content.slice(start.offset, end.offset)?;
                    let slice = DocumentSlice::new(vec![SliceNode {
                        block_type: block.block_type.clone(),
                        content: sliced,
                        properties: block.properties.clone(),
                        children: Vec::new(),
                    }]);
                    slice.validate(&self.state.registry)?;
                    return Ok(slice);
                }

                let order = self.state.doc.traverse_preorder();
                let start_idx = order.iter().position(|&id| id == start.block_id).ok_or(
                    EditorError::InvalidSelectionBlock {
                        raw_id: start.block_id.as_u128(),
                    },
                )?;
                let end_idx = order.iter().position(|&id| id == end.block_id).ok_or(
                    EditorError::InvalidSelectionBlock {
                        raw_id: end.block_id.as_u128(),
                    },
                )?;

                let mut nodes = Vec::new();
                for &bid in &order[start_idx..=end_idx] {
                    let Some(block) = self.state.doc.block(bid) else {
                        continue;
                    };
                    let cap = match self.state.registry.get(&block.block_type) {
                        Some(d) => d.text_capability,
                        None => TextCapability::None,
                    };
                    let content = if cap == TextCapability::None {
                        RichText::empty()
                    } else {
                        let s_off = if bid == start.block_id {
                            start.offset
                        } else {
                            0
                        };
                        let e_off = if bid == end.block_id {
                            end.offset
                        } else {
                            block.content.len_utf8()
                        };
                        if s_off <= e_off {
                            block.content.slice(s_off, e_off)?
                        } else {
                            RichText::empty()
                        }
                    };
                    nodes.push(SliceNode {
                        block_type: block.block_type.clone(),
                        content,
                        properties: block.properties.clone(),
                        children: Vec::new(),
                    });
                }
                let slice = DocumentSlice::new(nodes);
                slice.validate(&self.state.registry)?;
                Ok(slice)
            }
        }
    }
}

fn build_slice_subtree(doc: &Document, block_id: BlockId) -> SliceNode {
    let Some(block) = doc.block(block_id) else {
        return SliceNode {
            block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
            content: RichText::empty(),
            properties: PropertyMap::new(),
            children: Vec::new(),
        };
    };
    let children = doc
        .children_of(ParentId::Block(block_id))
        .iter()
        .map(|&cid| build_slice_subtree(doc, cid))
        .collect();
    SliceNode {
        block_type: block.block_type.clone(),
        content: block.content.clone(),
        properties: block.properties.clone(),
        children,
    }
}
