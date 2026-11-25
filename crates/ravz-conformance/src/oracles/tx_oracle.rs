use ravz_doc::{BlockRegistry, Document};

/// Deliberately naive full-document cloning transaction oracle (`Stage 2 §10`).
///
/// Clones the entire `Document` before executing operations, applies every op directly using
/// Pillar 1 primitives, runs full `Document::validate()`, and discards the clone on any error.
/// Used to verify `TransactionExecutor`'s localized `RollbackJournal` and `validate_targeted()`
/// produce identical state and identical error acceptance/rejection across 1,050+ PRNG runs.
#[derive(Clone, Debug)]
pub struct FullCloneTxOracle {
    pub doc: Document,
    pub id_gen: crate::ids::DeterministicIdGenerator,
}

impl FullCloneTxOracle {
    #[must_use]
    pub fn new(doc: Document, id_gen: crate::ids::DeterministicIdGenerator) -> Self {
        Self { doc, id_gen }
    }

    pub fn apply_plan(
        &mut self,
        plan: &ravz_doc::kernel::TransactionPlan,
        registry: &BlockRegistry,
    ) -> Result<(), ravz_doc::kernel::TransactionError> {
        if plan.ops.is_empty() {
            return Err(ravz_doc::kernel::TransactionError::EmptyPlan);
        }
        if plan.ops.len() > ravz_doc::kernel::MAX_OPS_PER_TX {
            return Err(ravz_doc::kernel::TransactionError::LimitExceeded {
                limit_name: "MAX_OPS_PER_TX",
                limit: ravz_doc::kernel::MAX_OPS_PER_TX,
            });
        }

        let mut draft = self.doc.clone();
        let mut draft_ids = self.id_gen.clone();

        for op in &plan.ops {
            apply_op_naive(&mut draft, op, registry, &mut draft_ids)?;
        }
        draft.validate(registry)?;

        self.doc = draft;
        self.id_gen = draft_ids;
        Ok(())
    }
}

fn apply_op_naive(
    doc: &mut Document,
    op: &ravz_doc::kernel::Operation,
    registry: &BlockRegistry,
    id_gen: &mut dyn ravz_doc::IdGenerator,
) -> Result<(), ravz_doc::kernel::TransactionError> {
    use ravz_doc::kernel::Operation;
    use ravz_doc::DocumentError;

    match op {
        Operation::InsertBlock {
            parent,
            after_sibling,
            block,
        } => {
            doc.insert_block(*parent, *after_sibling, block.clone(), registry, id_gen)?;
        }
        Operation::InsertPositionedBlock {
            block,
            unretire_if_deleted,
        } => {
            doc.insert_positioned_block(block.clone(), *unretire_if_deleted, registry)?;
        }
        Operation::RestoreSubtree { subtree } => {
            for b in &subtree.blocks {
                doc.insert_positioned_block(b.clone(), true, registry)?;
            }
            for (cid, orig_parent, orig_pos) in &subtree.reparented_children {
                doc.set_block_placement_exact(*cid, *orig_parent, orig_pos.clone(), registry)?;
            }
        }
        Operation::DeleteBlock { id, policy } => {
            doc.remove_block(*id, *policy, registry)?;
        }
        Operation::MoveBlock {
            id,
            new_parent,
            after_sibling,
        } => {
            doc.move_block(*id, *new_parent, *after_sibling, registry)?;
        }
        Operation::SetBlockPlacement {
            id,
            parent,
            position,
        } => {
            doc.set_block_placement_exact(*id, *parent, position.clone(), registry)?;
        }
        Operation::SplitBlock {
            block_id,
            offset,
            new_block_id,
            new_block_type,
            new_properties,
            unretire_if_deleted,
        } => {
            if *unretire_if_deleted {
                doc.set_deleted_flag_raw(*new_block_id, false);
            }
            let created = doc.split_block(
                *block_id,
                *offset,
                Some(*new_block_id),
                Some(new_block_type.clone()),
                registry,
                id_gen,
            )?;
            if let Some(props) = new_properties {
                doc.replace_properties_exact(created, props.clone(), registry)?;
            }
        }
        Operation::MergeBlocks {
            target_id,
            source_id,
        } => {
            doc.merge_blocks(*target_id, *source_id, registry)?;
        }
        Operation::ChangeBlockType {
            id,
            new_type,
            new_properties,
            child_policy,
        } => {
            doc.change_block_type(
                *id,
                new_type.clone(),
                new_properties.clone(),
                *child_policy,
                registry,
            )?;
        }
        Operation::RestoreBlockState {
            block,
            restored_children,
            reparented_children,
        } => {
            let preserved = doc
                .block(block.id)
                .map_or(block.position.clone(), |b| b.position.clone());
            let mut b2 = block.clone();
            b2.position = preserved;
            doc.restore_block_raw(block.id, Some(b2));
            for ch in restored_children {
                doc.insert_positioned_block(ch.clone(), true, registry)?;
            }
            for (cid, orig_p, orig_pos) in reparented_children {
                doc.set_block_placement_exact(*cid, *orig_p, orig_pos.clone(), registry)?;
            }
        }
        Operation::UpdateProperties { id, patch } => {
            doc.update_properties(*id, patch.clone(), registry)?;
        }
        Operation::ReplaceProperties { id, properties } => {
            doc.replace_properties_exact(*id, properties.clone(), registry)?;
        }
        Operation::UpdateDocumentMetadata { patch } => {
            doc.update_document_metadata(patch.clone());
        }
        Operation::ReplaceDocumentMetadata { attributes } => {
            doc.replace_document_metadata(attributes.clone());
        }
        Operation::InsertText {
            block_id,
            offset,
            text,
            marks,
        } => {
            let mut rt = doc
                .block(*block_id)
                .ok_or(DocumentError::BlockNotFound {
                    raw_id: block_id.as_u128(),
                })?
                .content
                .clone();
            rt.insert_text(*offset, text, marks.clone())?;
            doc.replace_block_content(*block_id, rt, registry)?;
        }
        Operation::InsertRichSlice {
            block_id,
            offset,
            slice,
        } => {
            let rt = doc
                .block(*block_id)
                .ok_or(DocumentError::BlockNotFound {
                    raw_id: block_id.as_u128(),
                })?
                .content
                .clone();
            let (mut l, r) = rt.split_at(*offset)?;
            l.append(slice);
            l.append(&r);
            doc.replace_block_content(*block_id, l, registry)?;
        }
        Operation::DeleteText {
            block_id,
            start,
            end,
        } => {
            let mut rt = doc
                .block(*block_id)
                .ok_or(DocumentError::BlockNotFound {
                    raw_id: block_id.as_u128(),
                })?
                .content
                .clone();
            let _ = rt.delete_range(*start, *end)?;
            doc.replace_block_content(*block_id, rt, registry)?;
        }
        Operation::ReplaceRichRange {
            block_id,
            start,
            end,
            replacement,
        } => {
            let mut rt = doc
                .block(*block_id)
                .ok_or(DocumentError::BlockNotFound {
                    raw_id: block_id.as_u128(),
                })?
                .content
                .clone();
            let _ = rt.delete_range(*start, *end)?;
            let (mut l, r) = rt.split_at(*start)?;
            l.append(replacement);
            l.append(&r);
            doc.replace_block_content(*block_id, l, registry)?;
        }
        Operation::ApplyMark {
            block_id,
            start,
            end,
            mark,
        } => {
            let mut rt = doc
                .block(*block_id)
                .ok_or(DocumentError::BlockNotFound {
                    raw_id: block_id.as_u128(),
                })?
                .content
                .clone();
            rt.apply_mark(*start, *end, mark.clone())?;
            doc.replace_block_content(*block_id, rt, registry)?;
        }
        Operation::RemoveMark {
            block_id,
            start,
            end,
            mark_kind,
        } => {
            let mut rt = doc
                .block(*block_id)
                .ok_or(DocumentError::BlockNotFound {
                    raw_id: block_id.as_u128(),
                })?
                .content
                .clone();
            rt.remove_mark(*start, *end, *mark_kind)?;
            doc.replace_block_content(*block_id, rt, registry)?;
        }
        Operation::InsertInlineNode {
            block_id,
            offset,
            segment,
        } => {
            let mut rt = doc
                .block(*block_id)
                .ok_or(DocumentError::BlockNotFound {
                    raw_id: block_id.as_u128(),
                })?
                .content
                .clone();
            rt.insert_segment(*offset, segment.clone())?;
            doc.replace_block_content(*block_id, rt, registry)?;
        }
    }
    Ok(())
}
