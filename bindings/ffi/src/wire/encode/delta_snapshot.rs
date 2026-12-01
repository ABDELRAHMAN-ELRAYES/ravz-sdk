use std::collections::BTreeSet;

use crate::ravz_doc::kernel::ChangeSet;
use crate::ravz_doc::{BlockId, ParentId, SeededIdGenerator};
use crate::ravz_editor::EditorEngine;

use crate::error::push_json_escaped;
use crate::handle::FfiClock;

use super::super::{INLINE_PARENT_CHILDREN_THRESHOLD, MAX_PARENT_PATCH_ITEMS};
use super::primitives::{
    write_block_id_array, write_parent_id_array, write_parent_key, write_props,
};
use super::slice_block::write_block_snapshot;
use super::state_writers::{
    write_composition_snapshot, write_convertible_targets, write_selection_snapshot,
    write_toolbar_snapshot,
};

type ParentChildrenPatchEntry = (ParentId, Vec<BlockId>, Vec<(usize, BlockId)>, usize);

/// Encodes ONLY the delta `ChangeSet`, touched `BlockSnapshot`s, changed `parentChildren`,
/// current `selection`, `toolbar`, and `composition` (`FFI-003`).
#[must_use]
pub fn encode_delta(engine: &EditorEngine<SeededIdGenerator, FfiClock>, cs: &ChangeSet) -> Vec<u8> {
    let doc = engine.document();
    let mut touched_ids = BTreeSet::new();
    touched_ids.extend(cs.inserted_blocks.iter().copied());
    touched_ids.extend(cs.updated_blocks.iter().copied());
    touched_ids.extend(cs.moved_blocks.iter().copied());

    let doc_changed = cs.has_document_changes();
    let mut out = String::with_capacity(320 + touched_ids.len() * 192);
    out.push('{');
    out.push_str("\"revision\":");
    out.push_str(&cs.revision.to_string());
    out.push_str(",\"kind\":");
    push_json_escaped(&mut out, cs.kind.as_str());
    out.push_str(",\"origin\":");
    push_json_escaped(&mut out, cs.origin.as_str());
    out.push_str(",\"docChanged\":");
    out.push_str(if doc_changed { "true" } else { "false" });

    out.push_str(",\"changeSet\":{");
    out.push_str("\"revision\":");
    out.push_str(&cs.revision.to_string());
    out.push_str(",\"kind\":");
    push_json_escaped(&mut out, cs.kind.as_str());
    out.push_str(",\"origin\":");
    push_json_escaped(&mut out, cs.origin.as_str());
    out.push_str(",\"docChanged\":");
    out.push_str(if doc_changed { "true" } else { "false" });
    out.push_str(",\"insertedBlocks\":");
    write_block_id_array(&mut out, &cs.inserted_blocks);
    out.push_str(",\"updatedBlocks\":");
    write_block_id_array(&mut out, &cs.updated_blocks);
    out.push_str(",\"deletedBlocks\":");
    write_block_id_array(&mut out, &cs.deleted_blocks);
    out.push_str(",\"movedBlocks\":");
    write_block_id_array(&mut out, &cs.moved_blocks);
    out.push_str(",\"affectedParents\":");
    write_parent_id_array(&mut out, &cs.affected_parents);
    out.push_str(",\"metadataChanged\":");
    out.push_str(if cs.metadata_changed { "true" } else { "false" });
    out.push_str(",\"selectionChanged\":");
    out.push_str(if cs.selection_changed {
        "true"
    } else {
        "false"
    });
    out.push_str(",\"activeMarksChanged\":");
    out.push_str(if cs.active_marks_changed {
        "true"
    } else {
        "false"
    });
    out.push_str(",\"historyChanged\":");
    out.push_str(if cs.history_changed { "true" } else { "false" });
    out.push_str(",\"compositionChanged\":");
    out.push_str(if cs.composition_changed {
        "true"
    } else {
        "false"
    });
    out.push('}');

    out.push_str(",\"upsertedBlocks\":[");
    let mut first = true;
    for id in touched_ids {
        if let Some(block) = doc.block(id) {
            if !first {
                out.push(',');
            }
            first = false;
            write_block_snapshot(&mut out, block);
        }
    }
    out.push(']');

    let mut full_parents: Vec<(ParentId, &[BlockId])> = Vec::new();
    let mut patch_parents: Vec<ParentChildrenPatchEntry> = Vec::new();

    for &parent in &cs.affected_parents {
        let children = doc.children_of(parent);
        if children.len() > INLINE_PARENT_CHILDREN_THRESHOLD {
            let mut removed = BTreeSet::new();
            for &id in &cs.deleted_blocks {
                removed.insert(id);
            }
            for &id in &cs.moved_blocks {
                removed.insert(id);
            }
            let mut inserted_here = BTreeSet::new();
            for &id in cs.inserted_blocks.iter().chain(cs.moved_blocks.iter()) {
                if let Some(b) = doc.block(id) {
                    if b.parent_id == parent {
                        inserted_here.insert(id);
                    }
                }
            }

            if removed.len() <= MAX_PARENT_PATCH_ITEMS
                && inserted_here.len() <= MAX_PARENT_PATCH_ITEMS
            {
                let mut inserts: Vec<(usize, BlockId)> = Vec::with_capacity(inserted_here.len());
                let mut all_located = true;
                for &id in &inserted_here {
                    let Some(target) = doc.block(id) else {
                        all_located = false;
                        break;
                    };
                    let idx_opt = children
                        .binary_search_by(|&other_id| match doc.block(other_id) {
                            Some(ob) => ob
                                .position
                                .as_str()
                                .cmp(target.position.as_str())
                                .then_with(|| other_id.cmp(&id)),
                            None => std::cmp::Ordering::Less,
                        })
                        .ok()
                        .or_else(|| children.iter().position(|&x| x == id));
                    if let Some(idx) = idx_opt {
                        inserts.push((idx, id));
                    } else {
                        all_located = false;
                        break;
                    }
                }
                if all_located {
                    inserts.sort_by_key(|(idx, id)| (*idx, *id));
                    patch_parents.push((
                        parent,
                        removed.into_iter().collect(),
                        inserts,
                        children.len(),
                    ));
                    continue;
                }
            }
        }
        full_parents.push((parent, children));
    }

    out.push_str(",\"parentChildren\":{");
    for (idx, (parent, children)) in full_parents.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        write_parent_key(&mut out, *parent);
        out.push(':');
        write_block_id_array(&mut out, children);
    }
    out.push('}');

    if !patch_parents.is_empty() {
        out.push_str(",\"parentPatches\":{");
        for (idx, (parent, removed, inserts, expected_len)) in patch_parents.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            write_parent_key(&mut out, *parent);
            out.push_str(":{\"remove\":");
            write_block_id_array(&mut out, removed);
            out.push_str(",\"insert\":[");
            for (i_idx, (pos_idx, bid)) in inserts.iter().enumerate() {
                if i_idx > 0 {
                    out.push(',');
                }
                out.push_str("{\"id\":");
                push_json_escaped(&mut out, &bid.to_wire_string());
                out.push_str(",\"index\":");
                out.push_str(&pos_idx.to_string());
                out.push('}');
            }
            out.push_str("],\"expectedLen\":");
            out.push_str(&expected_len.to_string());
            out.push('}');
        }
        out.push('}');
    }

    if cs.metadata_changed {
        out.push_str(",\"documentMetadata\":");
        write_props(&mut out, &doc.metadata.attributes);
    }

    out.push_str(",\"selection\":");
    write_selection_snapshot(&mut out, &engine.state().selection, doc);

    out.push_str(",\"toolbar\":");
    write_toolbar_snapshot(&mut out, engine);

    out.push_str(",\"composition\":");
    write_composition_snapshot(&mut out, engine);

    out.push('}');
    out.into_bytes()
}

/// Encodes the full initial UI hydration snapshot (`get_state_snapshot` / `load_serialized`).
#[must_use]
pub fn encode_full_snapshot(engine: &EditorEngine<SeededIdGenerator, FfiClock>) -> Vec<u8> {
    let doc = engine.document();
    let preorder = doc.traverse_preorder();
    let mut out = String::with_capacity(512 + preorder.len() * 192);

    out.push('{');
    out.push_str("\"documentId\":");
    push_json_escaped(&mut out, &doc.id.to_wire_string());
    out.push_str(",\"revision\":");
    out.push_str(&engine.state().revision.to_string());
    out.push_str(",\"documentMetadata\":");
    write_props(&mut out, &doc.metadata.attributes);
    out.push_str(",\"convertibleTargets\":");
    write_convertible_targets(&mut out, &engine.state().registry);

    out.push_str(",\"rootIds\":");
    write_block_id_array(&mut out, doc.root_block_ids());

    out.push_str(",\"blocks\":[");
    for (idx, id) in preorder.iter().enumerate() {
        if let Some(block) = doc.block(*id) {
            if idx > 0 {
                out.push(',');
            }
            write_block_snapshot(&mut out, block);
        }
    }
    out.push(']');

    out.push_str(",\"childrenByParent\":{\"root\":");
    write_block_id_array(&mut out, doc.root_block_ids());
    for id in &preorder {
        let children = doc.children_of(ParentId::Block(*id));
        if !children.is_empty() {
            out.push(',');
            write_parent_key(&mut out, ParentId::Block(*id));
            out.push(':');
            write_block_id_array(&mut out, children);
        }
    }
    out.push('}');

    out.push_str(",\"selection\":");
    write_selection_snapshot(&mut out, &engine.state().selection, doc);

    out.push_str(",\"toolbar\":");
    write_toolbar_snapshot(&mut out, engine);

    out.push_str(",\"composition\":");
    write_composition_snapshot(&mut out, engine);

    out.push('}');
    out.into_bytes()
}
