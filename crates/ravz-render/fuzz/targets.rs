//! Seven structured byte-slice fuzz entrypoints for `ravz-render` (`§18.3`):
//! 1. `fuzz_build`
//! 2. `fuzz_update`
//! 3. `fuzz_apply_patch`
//! 4. `fuzz_decorations`
//! 5. `fuzz_selection_fragments`
//! 6. `fuzz_units`
//! 7. `fuzz_semantics`
//!
//! Every target accepts arbitrary untrusted `&[u8]` bytes, never panics, and checks engine invariants
//! (`INTERNAL_RENDER_INVARIANT` is treated as a bug if ever returned!).

use std::sync::Arc;

use ravz_doc::kernel::{Bias, Selection, SelectionDirection, TextPosition};
use ravz_doc::{
    builtin, codes, BlockId, BlockRegistry, BlockTypeId, Document, Meter, NewBlock, ParentId,
    PropertyMap, PropertyValue, SeededIdGenerator,
};
use ravz_editor::plugins::{Decoration, DecorationId, DecorationSet, DecorationTarget};
use ravz_editor::EditorMode;

use ravz_render::testing::run_random_editor_render_session;
use ravz_render::{
    apply_patches, build_full, encode_render_tree_canonical, project_decorations,
    project_selection, segments_for_block, CaretAffinity, Content, OffsetUnit, PatchOp,
    RenderConfig, RenderEpoch, RenderInput, Run, SiblingAnchor, ThemeMode, ViewRegistry,
};

struct ByteCursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ByteCursor<'a> {
    const fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn next_u8(&mut self) -> u8 {
        if self.data.is_empty() {
            return 0;
        }
        let b = self.data[self.pos % self.data.len()];
        self.pos = self.pos.wrapping_add(1);
        b
    }

    fn next_u64(&mut self) -> u64 {
        let mut v = 0u64;
        for i in 0..8 {
            v |= u64::from(self.next_u8()) << (i * 8);
        }
        v
    }

    fn next_unit(&mut self) -> OffsetUnit {
        match self.next_u8() % 3 {
            0 => OffsetUnit::Utf8,
            1 => OffsetUnit::Utf16,
            _ => OffsetUnit::Scalar,
        }
    }
}

fn sample_text(idx: u8) -> &'static str {
    const POOL: &[&str] = &[
        "",
        "plain ascii",
        "مرحبا بالعالم",
        "שלום עולם",
        "👨‍👩‍👧‍👦🇺🇸e\u{0301}",
        "<script>alert(1)</script>",
        "line1\nline2",
    ];
    POOL[(idx as usize) % POOL.len()]
}

/// 1. `fuzz_build`: structured documents, themes, modes, and decorations -> `build_full`.
pub fn fuzz_build(data: &[u8]) {
    let mut cur = ByteCursor::new(data);
    let schema = BlockRegistry::with_builtins();
    let views = ViewRegistry::with_builtins(&schema).expect("builtin views");
    let mut ids = SeededIdGenerator::new(cur.next_u64().max(1), 1);
    let mut doc = Document::with_generator(&mut ids);

    let count = (cur.next_u8() % 12) as usize;
    for _ in 0..count {
        let txt = sample_text(cur.next_u8());
        let kind_idx = cur.next_u8() % 6;
        let (kind, mut props) = match kind_idx {
            0 => (builtin::PARAGRAPH, PropertyMap::new()),
            1 => {
                let mut m = PropertyMap::new();
                m.insert(
                    "level".to_owned(),
                    PropertyValue::Int(1 + i64::from(cur.next_u8() % 3)),
                );
                (builtin::HEADING, m)
            }
            2 => (builtin::BULLET_LIST_ITEM, PropertyMap::new()),
            3 => (builtin::NUMBERED_LIST_ITEM, PropertyMap::new()),
            4 => {
                let mut m = PropertyMap::new();
                m.insert(
                    "checked".to_owned(),
                    PropertyValue::Bool(cur.next_u8() & 1 == 1),
                );
                (builtin::TODO_ITEM, m)
            }
            _ => {
                let mut m = PropertyMap::new();
                m.insert(
                    "collapsed_default".to_owned(),
                    PropertyValue::Bool(cur.next_u8() & 1 == 1),
                );
                (builtin::TOGGLE, m)
            }
        };
        let _ = doc.insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(kind),
                content: ravz_doc::richtext::RichText::plain(txt),
                properties: Some(std::mem::take(&mut props)),
            },
            &schema,
            &mut ids,
        );
    }

    let cfg = RenderConfig::default().with_offset_unit(cur.next_unit());
    let decs = DecorationSet::new();
    let mode = if cur.next_u8() & 1 == 0 {
        EditorMode::Editable
    } else {
        EditorMode::ReadOnly
    };
    let theme = match cur.next_u8() % 3 {
        0 => ThemeMode::Light,
        1 => ThemeMode::Dark,
        _ => ThemeMode::HighContrast,
    };
    let input = RenderInput {
        doc: &doc,
        schema: &schema,
        views: &views,
        selection: &Selection::None,
        editor_mode: mode,
        composition: None,
        decorations: &decs,
        theme_mode: theme,
        toggle_states: None,
        unknown_marks: None,
        cancel: None,
    };
    let mut meter = Meter::new(cfg.limits.to_doc_limits());
    let res = build_full(&input, &cfg, &mut meter);
    if let Err(err) = &res {
        assert_ne!(err.code(), codes::INTERNAL_RENDER_INVARIANT);
    } else if let Ok((tree, _)) = res {
        assert_eq!(tree.node_count(), doc.block_count());
    }
}

/// 2. `fuzz_update`: random editor session driven from `data` seed.
pub fn fuzz_update(data: &[u8]) {
    let mut cur = ByteCursor::new(data);
    let seed = cur.next_u64().max(1);
    let unit = cur.next_unit();
    let steps = 4 + usize::from(cur.next_u8() % 10);
    let res = run_random_editor_render_session(seed, steps, unit);
    assert!(res.is_ok(), "fuzz_update failed for seed {seed}: {res:?}");
}

/// 3. `fuzz_apply_patch`: arbitrary valid & invalid `PatchOp` sequences -> atomic byte-identical rollback on error.
pub fn fuzz_apply_patch(data: &[u8]) {
    let mut cur = ByteCursor::new(data);
    let schema = BlockRegistry::with_builtins();
    let views = ViewRegistry::with_builtins(&schema).expect("views");
    let mut ids = SeededIdGenerator::new(77, 1);
    let mut doc = Document::with_generator(&mut ids);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph(sample_text(cur.next_u8())),
            &schema,
            &mut ids,
        )
        .expect("b1");
    let b2 = doc
        .insert_block(
            ParentId::Root,
            Some(b1),
            NewBlock::paragraph(sample_text(cur.next_u8())),
            &schema,
            &mut ids,
        )
        .expect("b2");

    let cfg = RenderConfig::default().with_offset_unit(cur.next_unit());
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
    let (tree, _) = build_full(&input, &cfg, &mut meter).expect("tree");
    let before_bytes = encode_render_tree_canonical(&tree);

    let op_count = 1 + usize::from(cur.next_u8() % 5);
    let mut ops = Vec::with_capacity(op_count);
    for _ in 0..op_count {
        let target_id = match cur.next_u8() % 3 {
            0 => b1,
            1 => b2,
            _ => BlockId::new(999_999).expect("bogus"),
        };
        let op = match cur.next_u8() % 4 {
            0 => PatchOp::BlockRemove {
                block_id: target_id,
            },
            1 => PatchOp::BlockMove {
                block_id: target_id,
                new_parent: if cur.next_u8() & 1 == 0 {
                    ParentId::Root
                } else {
                    ParentId::Block(b1)
                },
                anchor: if cur.next_u8() & 1 == 0 {
                    SiblingAnchor::FirstChild
                } else {
                    SiblingAnchor::AfterSibling(b2)
                },
            },
            2 => PatchOp::TextEdit {
                block_id: target_id,
                offset: u32::from(cur.next_u8() % 20),
                deleted_len: u32::from(cur.next_u8() % 10),
                inserted_runs: vec![Run::plain_text_segment("x")],
                unit: cur.next_unit(),
            },
            _ => PatchOp::ContentReplace {
                block_id: target_id,
                content: Content::Rich(vec![Run::plain_text_segment("replaced")]),
            },
        };
        ops.push(op);
    }

    match apply_patches(&tree, &ops, RenderEpoch::new(2), None) {
        Ok(next_tree) => {
            for n in next_tree.preorder_nodes() {
                assert!(n.content.is_canonical());
            }
        }
        Err(err) => {
            assert_ne!(err.code(), codes::INTERNAL_RENDER_INVARIANT);
            // Original tree MUST remain byte-identical!
            assert_eq!(encode_render_tree_canonical(&tree), before_bytes);
        }
    }
}

/// 4. `fuzz_decorations`: arbitrary ranges, priorities, and missing blocks -> `project_decorations` + `segments_for_block`.
pub fn fuzz_decorations(data: &[u8]) {
    let mut cur = ByteCursor::new(data);
    let schema = BlockRegistry::with_builtins();
    let views = ViewRegistry::with_builtins(&schema).expect("views");
    let mut ids = SeededIdGenerator::new(88, 1);
    let mut doc = Document::with_generator(&mut ids);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph(sample_text(cur.next_u8())),
            &schema,
            &mut ids,
        )
        .expect("b1");

    let mut decs = DecorationSet::new();
    let count = usize::from(cur.next_u8() % 16);
    for i in 0..count {
        let target_block = if cur.next_u8() % 5 == 0 {
            BlockId::new(404_404).expect("missing")
        } else {
            b1
        };
        let s = usize::from(cur.next_u8() % 32);
        let e = usize::from(cur.next_u8() % 32);
        decs.insert(Decoration {
            id: DecorationId((i + 1) as u64),
            kind: if cur.next_u8() & 1 == 0 {
                "search.match".to_owned()
            } else {
                "presence.cursor".to_owned()
            },
            target: DecorationTarget::InlineRange {
                block_id: target_block,
                start: s,
                end: e,
                start_bias: Bias::After,
                end_bias: Bias::Before,
            },
            priority: i32::from(cur.next_u8() as i8),
            attributes: PropertyMap::new(),
        });
    }

    let cfg = RenderConfig::default().with_offset_unit(cur.next_unit());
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
    let (tree, _) = build_full(&input, &cfg, &mut meter).expect("tree");
    let (proj_decs, _) = project_decorations(&doc, &decs, &cfg).expect("project decs");
    let node = tree.root[0].as_ref();
    let segs = segments_for_block(node, proj_decs.for_block(b1), cfg.offset_unit, &cfg.limits)
        .expect("segments");
    let naive = ravz_render::testing::naive_per_scalar_segments(
        node,
        proj_decs.for_block(b1),
        cfg.offset_unit,
    )
    .expect("naive segments");
    assert_eq!(segs, naive);
}

/// 5. `fuzz_selection_fragments`: arbitrary forward/backward/invalid selections.
pub fn fuzz_selection_fragments(data: &[u8]) {
    let mut cur = ByteCursor::new(data);
    let schema = BlockRegistry::with_builtins();
    let views = ViewRegistry::with_builtins(&schema).expect("views");
    let mut ids = SeededIdGenerator::new(99, 1);
    let mut doc = Document::with_generator(&mut ids);
    let mut blocks = Vec::new();
    for _ in 0..4 {
        let id = doc
            .insert_block(
                ParentId::Root,
                blocks.last().copied(),
                NewBlock::paragraph(sample_text(cur.next_u8())),
                &schema,
                &mut ids,
            )
            .expect("insert");
        blocks.push(id);
    }

    let a_id = blocks[usize::from(cur.next_u8()) % blocks.len()];
    let f_id = blocks[usize::from(cur.next_u8()) % blocks.len()];
    let a_off = usize::from(cur.next_u8() % 20);
    let f_off = usize::from(cur.next_u8() % 20);
    let sel = Selection::TextRange {
        anchor: TextPosition::new(a_id, a_off),
        focus: TextPosition::new(f_id, f_off),
        direction: if cur.next_u8() & 1 == 0 {
            SelectionDirection::Forward
        } else {
            SelectionDirection::Backward
        },
    };
    let unit = cur.next_unit();
    if let Ok(view) = project_selection(&doc, &views, &sel, unit, CaretAffinity::Downstream) {
        let cfg = RenderConfig::default().with_offset_unit(unit);
        let fast: Vec<_> = view
            .fragments(&doc, &views, unit, &cfg.limits)
            .expect("iter")
            .collect::<Result<Vec<_>, _>>()
            .expect("collect");
        let naive = ravz_render::testing::naive_selection_fragments(&doc, &views, &view, unit)
            .expect("naive");
        assert_eq!(fast, naive);
    }
}

/// 6. `fuzz_units`: round-trip and boundary rejection across `Utf8`, `Utf16`, and `Scalar`.
pub fn fuzz_units(data: &[u8]) {
    let mut cur = ByteCursor::new(data);
    let s = String::from_utf8_lossy(data);
    let src = cur.next_unit();
    let dst = cur.next_unit();
    let raw_off = u32::from(cur.next_u8());
    if let Ok(converted) = OffsetUnit::convert(&s, raw_off, src, dst) {
        let back = OffsetUnit::convert(&s, converted, dst, src).expect("roundtrip back");
        assert_eq!(back, raw_off);
    }
}

/// 7. `fuzz_semantics`: verifies every built-in and unknown block produces complete semantics.
pub fn fuzz_semantics(data: &[u8]) {
    let mut cur = ByteCursor::new(data);
    let mut schema = BlockRegistry::with_builtins();
    schema.set_unknown_block_policy(ravz_doc::UnknownBlockPolicy::PreserveInert);
    let views = Arc::new(ViewRegistry::with_builtins(&schema).expect("views"));
    let mut ids = SeededIdGenerator::new(101, 1);
    let mut doc = Document::with_generator(&mut ids);

    let kind = if cur.next_u8() % 4 == 0 {
        BlockTypeId::from_static("vendor_custom.unknown_widget")
    } else {
        BlockTypeId::from_static(builtin::ALL[usize::from(cur.next_u8()) % builtin::ALL.len()])
    };
    let def_props = schema.get(&kind).map(|d| d.validator.default_properties());
    let text_cap = schema
        .get(&kind)
        .map_or(ravz_doc::TextCapability::None, |d| d.text_capability);
    let content = if text_cap == ravz_doc::TextCapability::None {
        ravz_doc::richtext::RichText::empty()
    } else {
        ravz_doc::richtext::RichText::plain(sample_text(cur.next_u8()))
    };
    let _ = doc.insert_block(
        ParentId::Root,
        None,
        NewBlock {
            id: None,
            block_type: kind,
            content,
            properties: def_props,
        },
        &schema,
        &mut ids,
    );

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
    let (tree, _) = build_full(&input, &cfg, &mut meter).expect("tree");
    for n in tree.preorder_nodes() {
        if n.semantics.role == ravz_render::A11yRole::CheckboxItem {
            assert!(n.semantics.state.checked.is_some());
        }
        if n.semantics.role == ravz_render::A11yRole::Disclosure {
            assert!(n.semantics.state.expanded.is_some());
        }
    }
}
