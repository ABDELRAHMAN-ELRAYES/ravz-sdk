use ravz_doc::kernel::{Operation, Selection, TextPosition, TransactionPlan};
use ravz_doc::richtext::RichText;
use ravz_doc::{
    BlockId, BlockRegistry, BlockTypeId, Document, IdGenerator, NewBlock, ParentId, PropertyMap,
    UnknownBlockPolicy,
};

use crate::error::EditorError;
use crate::selection::marks_at_position;

/// Maximum total blocks permitted inside a single [`DocumentSlice`] paste payload.
pub const MAX_PASTE_BLOCKS: usize = 5_000;

/// Maximum nesting depth permitted inside a [`DocumentSlice`] paste payload.
pub const MAX_SLICE_DEPTH: usize = 16;

/// Single hierarchical block node inside a clipboard [`DocumentSlice`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SliceNode {
    pub block_type: BlockTypeId,
    pub content: RichText,
    pub properties: PropertyMap,
    pub children: Vec<SliceNode>,
}

/// Platform-neutral structured clipboard slice (`slice.rs`).
///
/// Always carries no `BlockId`s of its own—fresh IDs are minted during paste fitting and all
/// schemas, URLs, and child constraints are validated before executing one atomic transaction.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct DocumentSlice {
    pub nodes: Vec<SliceNode>,
}

impl DocumentSlice {
    #[must_use]
    pub const fn new(nodes: Vec<SliceNode>) -> Self {
        Self { nodes }
    }

    #[must_use]
    pub fn total_blocks(&self) -> usize {
        fn count(nodes: &[SliceNode]) -> usize {
            nodes.iter().map(|n| 1 + count(&n.children)).sum()
        }
        count(&self.nodes)
    }

    /// Validates block-count/depth bounds, block schemas, URLs, and child constraints.
    pub fn validate(&self, registry: &BlockRegistry) -> Result<(), EditorError> {
        if self.nodes.is_empty() {
            return Err(EditorError::CannotExecute {
                command: "PasteSlice",
                reason: "clipboard slice is empty",
            });
        }
        let mut count = 0usize;
        for node in &self.nodes {
            validate_slice_node(node, 1, &mut count, registry)?;
        }
        Ok(())
    }

    /// Plans an atomic [`TransactionPlan`] inserting `self` at `selection` with newly minted [`BlockId`]s.
    pub fn plan_paste(
        &self,
        doc: &Document,
        selection: &Selection,
        registry: &BlockRegistry,
        id_gen: &mut dyn IdGenerator,
    ) -> Result<TransactionPlan, EditorError> {
        self.validate(registry)?;

        let (target_parent, after_sibling, anchor_pos) = match selection {
            Selection::Collapsed(pos) => {
                let block = doc
                    .block(pos.block_id)
                    .ok_or(EditorError::InvalidSelectionBlock {
                        raw_id: pos.block_id.as_u128(),
                    })?;
                (block.parent_id, Some(pos.block_id), Some(*pos))
            }
            Selection::TextRange { anchor, .. } => {
                let block =
                    doc.block(anchor.block_id)
                        .ok_or(EditorError::InvalidSelectionBlock {
                            raw_id: anchor.block_id.as_u128(),
                        })?;
                (block.parent_id, Some(anchor.block_id), Some(*anchor))
            }
            Selection::Block(ids) => {
                let &last_id = ids
                    .last()
                    .ok_or(EditorError::InvalidSelectionBlock { raw_id: 0 })?;
                let block = doc
                    .block(last_id)
                    .ok_or(EditorError::InvalidSelectionBlock {
                        raw_id: last_id.as_u128(),
                    })?;
                (block.parent_id, Some(last_id), None)
            }
            Selection::None => (ParentId::Root, doc.root_block_ids().last().copied(), None),
        };

        // Fast-path: single leaf paragraph/text slice pasted inside an existing text block merges inline.
        if self.nodes.len() == 1 && self.nodes[0].children.is_empty() {
            if let Some(pos) = anchor_pos {
                if let Some(target_block) = doc.block(pos.block_id) {
                    if self.nodes[0].block_type == target_block.block_type
                        && !self.nodes[0].content.is_empty()
                    {
                        let slice = self.nodes[0].content.clone();
                        let new_off = pos.offset + slice.len_utf8();
                        let _ = marks_at_position(pos, doc);
                        return Ok(TransactionPlan::new(vec![Operation::InsertRichSlice {
                            block_id: pos.block_id,
                            offset: pos.offset,
                            slice,
                        }])
                        .with_selection(Selection::Collapsed(TextPosition::new(
                            pos.block_id,
                            new_off,
                        )))
                        .force_new_group());
                    }
                }
            }
        }

        // Validate that every top-level pasted node is accepted by `target_parent`.
        if let ParentId::Block(pid) = target_parent {
            let parent_block = doc.block(pid).ok_or(EditorError::InvalidSelectionBlock {
                raw_id: pid.as_u128(),
            })?;
            let parent_def = registry.get(&parent_block.block_type).ok_or_else(|| {
                EditorError::SelectionCapabilityInvalid {
                    type_id: parent_block.block_type.as_str().to_owned(),
                }
            })?;
            for node in &self.nodes {
                parent_def.validate_child_type(pid.as_u128(), &node.block_type)?;
            }
        }

        let mut ops = Vec::new();
        let mut prev_sib = after_sibling;
        let mut last_inserted_id = None;

        for node in &self.nodes {
            let new_id =
                append_slice_node(node, target_parent, prev_sib, registry, id_gen, &mut ops);
            prev_sib = Some(new_id);
            last_inserted_id = Some(new_id);
        }

        let sel = if let Some(last_id) = last_inserted_id {
            let last_node = &self.nodes[self.nodes.len() - 1];
            let def = registry.get(&last_node.block_type);
            if def.is_some_and(|d| d.text_capability != ravz_doc::TextCapability::None) {
                Selection::Collapsed(TextPosition::new(last_id, last_node.content.len_utf8()))
            } else {
                Selection::Block(vec![last_id])
            }
        } else {
            selection.clone()
        };

        Ok(TransactionPlan::new(ops)
            .with_kind(ravz_doc::kernel::TransactionKind::Paste)
            .with_origin(ravz_doc::kernel::TransactionOrigin::Clipboard)
            .with_selection(sel)
            .force_new_group())
    }
}

fn validate_slice_node(
    node: &SliceNode,
    depth: usize,
    count: &mut usize,
    registry: &BlockRegistry,
) -> Result<(), EditorError> {
    if depth > MAX_SLICE_DEPTH {
        return Err(EditorError::CannotExecute {
            command: "PasteSlice",
            reason: "slice nesting exceeds MAX_SLICE_DEPTH",
        });
    }
    *count += 1;
    if *count > MAX_PASTE_BLOCKS {
        return Err(EditorError::Transaction(
            ravz_doc::kernel::TransactionError::LimitExceeded {
                limit_name: "MAX_PASTE_BLOCKS",
                limit: MAX_PASTE_BLOCKS,
            },
        ));
    }

    let def_opt = registry.get(&node.block_type);
    if def_opt.is_none()
        && !(registry.unknown_block_policy() == UnknownBlockPolicy::PreserveInert
            && !node.block_type.as_str().starts_with("core."))
    {
        return Err(EditorError::Document(
            ravz_doc::DocumentError::UnknownBlockType {
                type_id: node.block_type.as_str().to_owned(),
            },
        ));
    }

    // Validate block content, normalization, URLs, and properties using a dummy validated block.
    let mut normalized_rt = node.content.clone();
    normalized_rt.normalize();
    let dummy_block = ravz_doc::Block {
        id: BlockId::MIN,
        block_type: node.block_type.clone(),
        parent_id: ParentId::Root,
        position: ravz_doc::PositionKey::initial(),
        content: normalized_rt,
        properties: node.properties.clone(),
    };
    registry.validate_block(&dummy_block)?;

    for child in &node.children {
        if let Some(def) = def_opt {
            def.validate_child_type(BlockId::MIN.as_u128(), &child.block_type)?;
        }
        validate_slice_node(child, depth + 1, count, registry)?;
    }
    Ok(())
}

fn append_slice_node(
    node: &SliceNode,
    parent: ParentId,
    after_sibling: Option<BlockId>,
    registry: &BlockRegistry,
    id_gen: &mut dyn IdGenerator,
    ops: &mut Vec<Operation>,
) -> BlockId {
    let new_id = id_gen.next_block_id();
    let mut content = node.content.clone();
    content.normalize();
    if registry.get(&node.block_type).is_some() {
        ops.push(Operation::InsertBlock {
            parent,
            after_sibling,
            block: NewBlock {
                id: Some(new_id),
                block_type: node.block_type.clone(),
                content,
                properties: Some(node.properties.clone()),
            },
        });
    } else {
        // Unknown preserved block: use InsertPositionedBlock with a valid initial PositionKey
        ops.push(Operation::InsertPositionedBlock {
            block: ravz_doc::Block {
                id: new_id,
                block_type: node.block_type.clone(),
                parent_id: parent,
                position: ravz_doc::PositionKey::initial(),
                content,
                properties: node.properties.clone(),
            },
            unretire_if_deleted: false,
        });
    }

    let mut prev_child = None;
    for child in &node.children {
        let cid = append_slice_node(
            child,
            ParentId::Block(new_id),
            prev_child,
            registry,
            id_gen,
            ops,
        );
        prev_child = Some(cid);
    }
    new_id
}
