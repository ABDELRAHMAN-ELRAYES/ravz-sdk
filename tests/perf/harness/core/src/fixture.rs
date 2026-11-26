use ravz_conformance::DeterministicIdGenerator;
use ravz_doc::richtext::{Mark, RichText};
use ravz_doc::{
    builtin, BlockId, BlockRegistry, BlockTypeId, Document, NewBlock, ParentId, PropertyMap,
    PropertyValue,
};

/// Builds a synthetic mixed-block document of `total_blocks` containing paragraphs, headings,
/// nested toggles (with nested list items and Arabic/Emoji rich text), and code blocks.
pub fn build_synthetic_document(
    total_blocks: usize,
    registry: &BlockRegistry,
    id_gen: &mut DeterministicIdGenerator,
) -> (Document, Vec<BlockId>, Vec<BlockId>) {
    let mut doc = Document::with_generator(id_gen);
    let mut all_ids = Vec::with_capacity(total_blocks);
    let mut toggle_ids = Vec::new();
    let mut last_root: Option<BlockId> = None;
    let mut current_toggle: Option<BlockId> = None;
    let mut last_in_toggle: Option<BlockId> = None;

    for i in 0..total_blocks {
        match i % 10 {
            0 => {
                // Root toggle container every 10 blocks
                let id = doc
                    .insert_block(
                        ParentId::Root,
                        last_root,
                        NewBlock {
                            id: None,
                            block_type: BlockTypeId::from_static(builtin::TOGGLE),
                            content: RichText::plain(format!("Section Toggle #{i} 🇪🇬")),
                            properties: None,
                        },
                        registry,
                        id_gen,
                    )
                    .expect("insert toggle");
                last_root = Some(id);
                current_toggle = Some(id);
                last_in_toggle = None;
                toggle_ids.push(id);
                all_ids.push(id);
            }
            1 => {
                let mut props = PropertyMap::new();
                props.insert("level".to_owned(), PropertyValue::Int(((i % 3) + 1) as i64));
                let id = doc
                    .insert_block(
                        ParentId::Root,
                        last_root,
                        NewBlock {
                            id: None,
                            block_type: BlockTypeId::from_static(builtin::HEADING),
                            content: RichText::plain(format!("Heading {i} — عنوان فرعي")),
                            properties: Some(props),
                        },
                        registry,
                        id_gen,
                    )
                    .expect("insert heading");
                last_root = Some(id);
                all_ids.push(id);
            }
            2..=5 => {
                let parent = current_toggle.map_or(ParentId::Root, ParentId::Block);
                let after = if current_toggle.is_some() {
                    last_in_toggle
                } else {
                    last_root
                };
                let mut rt = RichText::plain(format!(
                    "Paragraph {i}: مرحبا بالعالم 👨‍👩‍👧‍👦 with mixed BiDi content."
                ));
                let _ = rt.apply_mark(0, 9, Mark::Bold);
                let id = doc
                    .insert_block(
                        parent,
                        after,
                        NewBlock {
                            id: None,
                            block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
                            content: rt,
                            properties: None,
                        },
                        registry,
                        id_gen,
                    )
                    .expect("insert paragraph");
                if current_toggle.is_some() {
                    last_in_toggle = Some(id);
                } else {
                    last_root = Some(id);
                }
                all_ids.push(id);
            }
            6 | 7 => {
                let parent = current_toggle.map_or(ParentId::Root, ParentId::Block);
                let after = if current_toggle.is_some() {
                    last_in_toggle
                } else {
                    last_root
                };
                let id = doc
                    .insert_block(
                        parent,
                        after,
                        NewBlock {
                            id: None,
                            block_type: BlockTypeId::from_static(builtin::TODO_ITEM),
                            content: RichText::plain(format!("Task item #{i}")),
                            properties: None,
                        },
                        registry,
                        id_gen,
                    )
                    .expect("insert todo");
                if current_toggle.is_some() {
                    last_in_toggle = Some(id);
                } else {
                    last_root = Some(id);
                }
                all_ids.push(id);
            }
            _ => {
                let mut props = PropertyMap::new();
                props.insert(
                    "language".to_owned(),
                    PropertyValue::String("rust".to_owned()),
                );
                let id = doc
                    .insert_block(
                        ParentId::Root,
                        last_root,
                        NewBlock {
                            id: None,
                            block_type: BlockTypeId::from_static(builtin::CODE),
                            content: RichText::plain("fn compute(x: usize) -> usize { x * 2 }"),
                            properties: Some(props),
                        },
                        registry,
                        id_gen,
                    )
                    .expect("insert code");
                last_root = Some(id);
                all_ids.push(id);
            }
        }
    }

    (doc, all_ids, toggle_ids)
}
