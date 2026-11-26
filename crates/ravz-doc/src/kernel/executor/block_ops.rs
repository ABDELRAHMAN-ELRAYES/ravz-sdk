use crate::{
    BlockId, BlockRegistry, ChildConversionPolicy, DeletePolicy, Document, IdGenerator, ParentId,
};

use crate::kernel::changeset::ChangeSetBuilder;
use crate::kernel::error::TransactionError;
use crate::kernel::journal::RollbackJournal;
use crate::kernel::mapping::{compute_delete_fallback, PositionMap, PositionStep};
use crate::ops::operation::{DeletedSubtree, ExecutedOp, Operation};

#[allow(clippy::too_many_arguments)]
pub(super) fn apply_block_op(
    doc: &mut Document,
    registry: &BlockRegistry,
    id_gen: &mut dyn IdGenerator,
    op: &Operation,
    journal: &mut RollbackJournal,
    executed_ops: &mut Vec<ExecutedOp>,
    pos_map: &mut PositionMap,
    cs_builder: &mut ChangeSetBuilder,
) -> Result<(), TransactionError> {
    match op {
        Operation::InsertBlock {
            parent,
            after_sibling,
            block,
        } => {
            if doc.will_rebalance_on_insert(*parent, *after_sibling)? {
                journal.record_parent_and_siblings(doc, *parent);
            } else {
                journal.record_parent(doc, *parent);
            }
            if let Some(explicit_id) = block.id {
                journal.record_block(doc, explicit_id);
            }
            let inserted_id =
                doc.insert_block(*parent, *after_sibling, block.clone(), registry, id_gen)?;
            journal.record_newly_inserted(inserted_id);
            cs_builder.record_inserted(inserted_id);
            cs_builder.record_parent(*parent);
            let inserted_block =
                doc.block(inserted_id)
                    .cloned()
                    .ok_or(crate::DocumentError::BlockNotFound {
                        raw_id: inserted_id.as_u128(),
                    })?;
            executed_ops.push(ExecutedOp {
                forward: Operation::InsertPositionedBlock {
                    block: inserted_block,
                    unretire_if_deleted: true,
                },
                inverse: Operation::DeleteBlock {
                    id: inserted_id,
                    policy: DeletePolicy::Cascade,
                },
            });
            Ok(())
        }

        Operation::InsertPositionedBlock {
            block,
            unretire_if_deleted,
        } => {
            journal.record_block(doc, block.id);
            journal.record_parent(doc, block.parent_id);
            doc.insert_positioned_block(block.clone(), *unretire_if_deleted, registry)?;
            cs_builder.record_inserted(block.id);
            cs_builder.record_parent(block.parent_id);
            executed_ops.push(ExecutedOp {
                forward: Operation::InsertPositionedBlock {
                    block: block.clone(),
                    unretire_if_deleted: true,
                },
                inverse: Operation::DeleteBlock {
                    id: block.id,
                    policy: DeletePolicy::Cascade,
                },
            });
            Ok(())
        }

        Operation::RestoreSubtree { subtree } => {
            for b in &subtree.blocks {
                journal.record_block(doc, b.id);
                journal.record_parent(doc, b.parent_id);
            }
            for (cid, orig_parent, _) in &subtree.reparented_children {
                journal.record_block(doc, *cid);
                if let Some(cur) = doc.block(*cid) {
                    journal.record_parent(doc, cur.parent_id);
                }
                journal.record_parent(doc, *orig_parent);
            }

            for b in &subtree.blocks {
                doc.insert_positioned_block(b.clone(), true, registry)?;
                cs_builder.record_inserted(b.id);
                cs_builder.record_parent(b.parent_id);
            }
            for (cid, orig_parent, orig_pos) in &subtree.reparented_children {
                let (cur_parent, _) =
                    doc.set_block_placement_exact(*cid, *orig_parent, orig_pos.clone(), registry)?;
                cs_builder.record_moved(*cid);
                cs_builder.record_parent(cur_parent);
                cs_builder.record_parent(*orig_parent);
            }

            let root_id = subtree.blocks.first().map(|b| b.id).ok_or(
                TransactionError::PreconditionFailed {
                    reason: "RestoreSubtree must contain at least one block",
                },
            )?;
            let policy = if subtree.reparented_children.is_empty() {
                DeletePolicy::Cascade
            } else {
                DeletePolicy::ReparentChildren
            };
            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::DeleteBlock {
                    id: root_id,
                    policy,
                },
            });
            Ok(())
        }

        Operation::DeleteBlock { id, policy } => {
            let target = doc
                .block(*id)
                .cloned()
                .ok_or(crate::DocumentError::BlockNotFound {
                    raw_id: id.as_u128(),
                })?;

            journal.record_parent(doc, target.parent_id);
            let deleting_ids: Vec<BlockId>;
            let mut reparented_meta = Vec::new();

            match policy {
                DeletePolicy::Cascade => {
                    deleting_ids = doc.collect_subtree_ids_preorder(*id);
                    journal.record_subtree(doc, *id);
                }
                DeletePolicy::ReparentChildren => {
                    deleting_ids = vec![*id];
                    journal.record_block(doc, *id);
                    journal.record_parent_and_siblings(doc, target.parent_id);
                    let children: Vec<BlockId> = doc.children_of(ParentId::Block(*id)).to_vec();
                    journal.record_parent(doc, ParentId::Block(*id));
                    for cid in children {
                        if let Some(ch) = doc.block(cid) {
                            journal.record_block(doc, cid);
                            reparented_meta.push((cid, ch.parent_id, ch.position.clone()));
                        }
                    }
                }
            }

            let fallback = compute_delete_fallback(doc, &deleting_ids, *id);
            let removed = doc.remove_block(*id, *policy, registry)?;

            cs_builder.record_parent(target.parent_id);
            for b in &removed {
                cs_builder.record_deleted(b.id);
            }
            for (cid, _, _) in &reparented_meta {
                cs_builder.record_moved(*cid);
            }

            pos_map.push(PositionStep::BlockDelete {
                deleted_ids: deleting_ids,
                fallback,
            });

            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::RestoreSubtree {
                    subtree: DeletedSubtree {
                        blocks: removed,
                        reparented_children: reparented_meta,
                    },
                },
            });
            Ok(())
        }

        Operation::MoveBlock {
            id,
            new_parent,
            after_sibling,
        } => {
            let existing = doc
                .block(*id)
                .cloned()
                .ok_or(crate::DocumentError::BlockNotFound {
                    raw_id: id.as_u128(),
                })?;
            let old_parent = existing.parent_id;
            let old_pos = existing.position.clone();

            journal.record_block(doc, *id);
            journal.record_parent(doc, old_parent);
            if doc.will_rebalance_on_insert(*new_parent, *after_sibling)? {
                journal.record_parent_and_siblings(doc, *new_parent);
            } else {
                journal.record_parent(doc, *new_parent);
            }

            doc.move_block(*id, *new_parent, *after_sibling, registry)?;
            cs_builder.record_moved(*id);
            cs_builder.record_parent(old_parent);
            cs_builder.record_parent(*new_parent);

            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::SetBlockPlacement {
                    id: *id,
                    parent: old_parent,
                    position: old_pos,
                },
            });
            Ok(())
        }

        Operation::SetBlockPlacement {
            id,
            parent,
            position,
        } => {
            let existing = doc
                .block(*id)
                .cloned()
                .ok_or(crate::DocumentError::BlockNotFound {
                    raw_id: id.as_u128(),
                })?;
            journal.record_block(doc, *id);
            journal.record_parent(doc, existing.parent_id);
            journal.record_parent(doc, *parent);

            let (old_parent, old_pos) =
                doc.set_block_placement_exact(*id, *parent, position.clone(), registry)?;
            cs_builder.record_moved(*id);
            cs_builder.record_parent(old_parent);
            cs_builder.record_parent(*parent);

            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::SetBlockPlacement {
                    id: *id,
                    parent: old_parent,
                    position: old_pos,
                },
            });
            Ok(())
        }

        Operation::SplitBlock {
            block_id,
            offset,
            new_block_id,
            new_block_type,
            new_properties,
            unretire_if_deleted,
        } => {
            let orig =
                doc.block(*block_id)
                    .cloned()
                    .ok_or(crate::DocumentError::BlockNotFound {
                        raw_id: block_id.as_u128(),
                    })?;
            journal.record_block(doc, *block_id);
            journal.record_block(doc, *new_block_id);
            if doc.will_rebalance_on_insert(orig.parent_id, Some(*block_id))? {
                journal.record_parent_and_siblings(doc, orig.parent_id);
            } else {
                journal.record_parent(doc, orig.parent_id);
            }

            if *unretire_if_deleted {
                doc.set_deleted_flag_raw(*new_block_id, false);
            }

            let created_id = doc.split_block(
                *block_id,
                *offset,
                Some(*new_block_id),
                Some(new_block_type.clone()),
                registry,
                id_gen,
            )?;

            if let Some(props) = new_properties {
                doc.replace_properties_exact(created_id, props.clone(), registry)?;
            }

            cs_builder.record_updated(*block_id);
            cs_builder.record_text_edit(
                *block_id,
                *offset,
                orig.content.len_utf8().saturating_sub(*offset),
                0,
            );
            cs_builder.record_inserted(created_id);
            cs_builder.record_parent(orig.parent_id);
            pos_map.push(PositionStep::BlockSplit {
                old_block_id: *block_id,
                offset: *offset,
                new_block_id: created_id,
            });

            executed_ops.push(ExecutedOp {
                forward: Operation::SplitBlock {
                    block_id: *block_id,
                    offset: *offset,
                    new_block_id: created_id,
                    new_block_type: new_block_type.clone(),
                    new_properties: new_properties.clone(),
                    unretire_if_deleted: true,
                },
                inverse: Operation::MergeBlocks {
                    target_id: *block_id,
                    source_id: created_id,
                },
            });
            Ok(())
        }

        Operation::MergeBlocks {
            target_id,
            source_id,
        } => {
            let target_before =
                doc.block(*target_id)
                    .cloned()
                    .ok_or(crate::DocumentError::BlockNotFound {
                        raw_id: target_id.as_u128(),
                    })?;
            let source_before =
                doc.block(*source_id)
                    .cloned()
                    .ok_or(crate::DocumentError::BlockNotFound {
                        raw_id: source_id.as_u128(),
                    })?;
            let target_prev_len = target_before.content.len_utf8();

            journal.record_block(doc, *target_id);
            journal.record_block(doc, *source_id);
            journal.record_parent(doc, target_before.parent_id);
            journal.record_parent_and_siblings(doc, ParentId::Block(*target_id));
            journal.record_parent(doc, ParentId::Block(*source_id));

            let mut reparented_children = Vec::new();
            for &cid in doc.children_of(ParentId::Block(*source_id)) {
                if let Some(ch) = doc.block(cid) {
                    journal.record_block(doc, cid);
                    reparented_children.push((cid, ch.parent_id, ch.position.clone()));
                }
            }

            doc.merge_blocks(*target_id, *source_id, registry)?;
            cs_builder.record_updated(*target_id);
            cs_builder.record_text_edit(
                *target_id,
                target_prev_len,
                0,
                source_before.content.len_utf8(),
            );
            cs_builder.record_deleted(*source_id);
            cs_builder.record_parent(target_before.parent_id);
            if !reparented_children.is_empty() {
                cs_builder.record_parent(ParentId::Block(*target_id));
                cs_builder.record_parent(ParentId::Block(*source_id));
                for (cid, _, _) in &reparented_children {
                    cs_builder.record_moved(*cid);
                }
            }

            pos_map.push(PositionStep::BlockMerge {
                target_id: *target_id,
                source_id: *source_id,
                target_prev_len,
            });

            let inverse = if reparented_children.is_empty() {
                Operation::SplitBlock {
                    block_id: *target_id,
                    offset: target_prev_len,
                    new_block_id: *source_id,
                    new_block_type: source_before.block_type,
                    new_properties: Some(source_before.properties),
                    unretire_if_deleted: true,
                }
            } else {
                Operation::RestoreBlockState {
                    block: target_before,
                    restored_children: vec![source_before],
                    reparented_children,
                }
            };

            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse,
            });
            Ok(())
        }

        Operation::ChangeBlockType {
            id,
            new_type,
            new_properties,
            child_policy,
        } => {
            let before_block =
                doc.block(*id)
                    .cloned()
                    .ok_or(crate::DocumentError::BlockNotFound {
                        raw_id: id.as_u128(),
                    })?;
            journal.record_block(doc, *id);
            journal.record_parent(doc, ParentId::Block(*id));

            let mut pre_children_blocks = Vec::new();
            let mut reparented_children = Vec::new();

            let direct_children: Vec<BlockId> = doc.children_of(ParentId::Block(*id)).to_vec();
            match child_policy {
                ChildConversionPolicy::RejectIfDisallowed => {}
                ChildConversionPolicy::LiftToParent => {
                    journal.record_parent_and_siblings(doc, before_block.parent_id);
                    for cid in direct_children {
                        if let Some(ch) = doc.block(cid) {
                            journal.record_block(doc, cid);
                            reparented_children.push((cid, ch.parent_id, ch.position.clone()));
                        }
                    }
                }
                ChildConversionPolicy::CascadeDelete => {
                    for cid in direct_children {
                        for sub_id in doc.collect_subtree_ids_preorder(cid) {
                            if let Some(sb) = doc.block(sub_id) {
                                pre_children_blocks.push(sb.clone());
                            }
                        }
                        journal.record_subtree(doc, cid);
                    }
                }
            }

            doc.change_block_type(
                *id,
                new_type.clone(),
                new_properties.clone(),
                *child_policy,
                registry,
            )?;

            cs_builder.record_updated(*id);
            if !reparented_children.is_empty() {
                cs_builder.record_parent(ParentId::Block(*id));
                cs_builder.record_parent(before_block.parent_id);
                for (cid, _, _) in &reparented_children {
                    cs_builder.record_moved(*cid);
                }
            }
            for ch in &pre_children_blocks {
                cs_builder.record_deleted(ch.id);
                cs_builder.record_parent(ParentId::Block(*id));
            }

            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::RestoreBlockState {
                    block: before_block,
                    restored_children: pre_children_blocks,
                    reparented_children,
                },
            });
            Ok(())
        }

        Operation::RestoreBlockState {
            block,
            restored_children,
            reparented_children,
        } => {
            let current_before =
                doc.block(block.id)
                    .cloned()
                    .ok_or(crate::DocumentError::BlockNotFound {
                        raw_id: block.id.as_u128(),
                    })?;
            journal.record_block(doc, block.id);
            journal.record_parent(doc, block.parent_id);
            journal.record_parent(doc, ParentId::Block(block.id));

            for ch in restored_children {
                journal.record_block(doc, ch.id);
                journal.record_parent(doc, ch.parent_id);
            }
            for (cid, orig_parent, _) in reparented_children {
                journal.record_block(doc, *cid);
                if let Some(cur) = doc.block(*cid) {
                    journal.record_parent(doc, cur.parent_id);
                }
                journal.record_parent(doc, *orig_parent);
            }

            let preserved_pos = doc
                .block(block.id)
                .map_or(block.position.clone(), |b| b.position.clone());
            let mut restored_main = block.clone();
            restored_main.position = preserved_pos;
            doc.restore_block_raw(block.id, Some(restored_main));
            doc.validate_targeted(&[block.id], &[block.parent_id], registry)?;
            cs_builder.record_updated(block.id);

            for ch in restored_children {
                doc.insert_positioned_block(ch.clone(), true, registry)?;
                cs_builder.record_inserted(ch.id);
                cs_builder.record_parent(ch.parent_id);
            }
            for (cid, orig_parent, orig_pos) in reparented_children {
                let (old_p, _) =
                    doc.set_block_placement_exact(*cid, *orig_parent, orig_pos.clone(), registry)?;
                cs_builder.record_moved(*cid);
                cs_builder.record_parent(old_p);
                cs_builder.record_parent(*orig_parent);
            }

            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::RestoreBlockState {
                    block: current_before,
                    restored_children: Vec::new(),
                    reparented_children: Vec::new(),
                },
            });
            Ok(())
        }

        Operation::UpdateProperties { id, patch } => {
            let old_props = doc
                .block(*id)
                .ok_or(crate::DocumentError::BlockNotFound {
                    raw_id: id.as_u128(),
                })?
                .properties
                .clone();
            journal.record_block(doc, *id);
            doc.update_properties(*id, patch.clone(), registry)?;
            cs_builder.record_updated(*id);
            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::ReplaceProperties {
                    id: *id,
                    properties: old_props,
                },
            });
            Ok(())
        }

        Operation::ReplaceProperties { id, properties } => {
            journal.record_block(doc, *id);
            let old_props = doc.replace_properties_exact(*id, properties.clone(), registry)?;
            cs_builder.record_updated(*id);
            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::ReplaceProperties {
                    id: *id,
                    properties: old_props,
                },
            });
            Ok(())
        }

        Operation::UpdateDocumentMetadata { patch } => {
            journal.record_metadata(doc);
            let old_meta = doc.update_document_metadata(patch.clone());
            cs_builder.record_metadata_changed();
            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::ReplaceDocumentMetadata {
                    attributes: old_meta,
                },
            });
            Ok(())
        }

        Operation::ReplaceDocumentMetadata { attributes } => {
            journal.record_metadata(doc);
            let old_meta = doc.replace_document_metadata(attributes.clone());
            cs_builder.record_metadata_changed();
            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::ReplaceDocumentMetadata {
                    attributes: old_meta,
                },
            });
            Ok(())
        }

        _ => Err(TransactionError::PreconditionFailed {
            reason: "unexpected non-block operation dispatched to apply_block_op",
        }),
    }
}
