//! Seeded deterministic random editor-session driver exercising `EditorEngine` -> `RenderSession`
//! -> `ReferenceRenderer` and checking all `REN-*` invariants + naive oracles after every step (`§18.2`).

use std::collections::BTreeSet;
use std::sync::Arc;

use ravz_doc::kernel::{Bias, Selection, TextPosition};
use ravz_doc::richtext::{Mark, MarkKind};
use ravz_doc::{
    builtin, BlockId, BlockRegistry, BlockTypeId, ChildConversionPolicy, Document, IdGenerator,
    Meter, NewBlock, ParentId, PropertyMap, PropertyValue, SeededIdGenerator,
};
use ravz_editor::history::Clock;
use ravz_editor::plugins::{Decoration, DecorationId, DecorationTarget};
use ravz_editor::{Command, EditorConfig, EditorEngine, EditorMode, InputIntent};

use crate::config::{OffsetUnit, RenderConfig, ThemeMode};
use crate::error::RenderError;
use crate::reference::{build_projection, encode_projection_canonical, ReferenceRenderer};
use crate::session::RenderSession;
use crate::testing::oracles::{
    naive_list_ordinals, naive_per_scalar_segments, naive_selection_fragments,
};
use crate::tree::{
    build_full, encode_render_tree_canonical, project_decorations, segments_for_block, RenderInput,
};
use crate::views::ViewRegistry;

#[derive(Debug)]
struct StepClock(u64);
impl Clock for StepClock {
    fn now_millis(&self) -> u64 {
        self.0
    }
}

/// Deterministic SplitMix64 PRNG local to `testing::generators` (zero external crates).
#[derive(Clone, Debug)]
struct LocalRng(u64);

impl LocalRng {
    const fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn choose_index(&mut self, len: usize) -> usize {
        if len <= 1 {
            0
        } else {
            (self.next_u64() as usize) % len
        }
    }
}

/// Summary returned by [`run_random_editor_render_session`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SessionRunSummary {
    pub seed: u64,
    pub steps_executed: usize,
    pub incremental_updates: usize,
    pub reset_updates: usize,
    pub final_block_count: usize,
}

const SAMPLE_SNIPPETS: &[&str] = &[
    "hello ",
    "world",
    "مرحبا ",
    "שלום",
    "👨‍👩‍👧‍👦",
    "🇺🇸",
    "e\u{0301}",
    "<script>alert(1)</script>",
    "rust_std",
];

/// Drives `steps` random editing, restructuring, decoration, selection, mode, theme, coalescing,
/// and document-replacement operations through the real [`EditorEngine`], asserting after **every**
/// emitted update that:
/// 1. `ReferenceRenderer` projection JSON == fresh `build_full` projection JSON (`REN-005`).
/// 2. Session tree canonical JSON == fresh `build_full` canonical JSON (`REN-005`).
/// 3. Derived list ordinals equal `naive_list_ordinals` (`REN-013`).
/// 4. `segments_for_block` equals `naive_per_scalar_segments` (`REN-011`).
/// 5. `SelectionView::fragments` equals `naive_selection_fragments` (`REN-017`).
/// 6. Partial-mirror `ReferenceRenderer` matches full projection on every windowed block (`§13.2`).
pub fn run_random_editor_render_session(
    seed: u64,
    steps: usize,
    offset_unit: OffsetUnit,
) -> Result<SessionRunSummary, RenderError> {
    let mut rng = LocalRng::new(seed);
    let schema = BlockRegistry::with_builtins();
    let views = Arc::new(ViewRegistry::with_builtins(&schema)?);
    let mut id_gen = SeededIdGenerator::new(seed.max(1), 1);
    let mut doc = Document::with_generator(&mut id_gen);
    for text in ["Initial alpha", "Initial beta", "Initial gamma"] {
        let _ = doc.insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph(text),
            &schema,
            &mut id_gen,
        );
    }

    let mut engine = EditorEngine::new(
        doc,
        schema,
        SeededIdGenerator::new(seed.wrapping_add(10_000).max(1), 2),
        StepClock(1_000),
        EditorConfig::default(),
    )
    .map_err(|e| RenderError::InternalInvariant {
        detail: format!("engine init failed: {e}"),
    })?;

    let cfg = RenderConfig::default().with_offset_unit(offset_unit);
    let mut session = RenderSession::new(cfg.clone(), Arc::clone(&views));
    let mut full_renderer = ReferenceRenderer::new(cfg.capabilities.clone());
    let initial_window: BTreeSet<BlockId> = engine
        .document()
        .root_block_ids()
        .iter()
        .take(2)
        .copied()
        .collect();
    let mut partial_renderer =
        ReferenceRenderer::new_partial(cfg.capabilities.clone(), initial_window);

    let mut theme = ThemeMode::Light;
    let init_input = RenderInput::from_editor_state(engine.state(), &views, theme);
    let reset = session.reset(&init_input)?;
    full_renderer.apply_reset(&reset);
    partial_renderer.apply_reset(&reset);

    let mut pending_changes = Vec::new();
    let mut incremental_updates = 0usize;
    let mut reset_updates = 0usize;
    let mut next_dec_id = 1u64;

    for step in 0..steps {
        let action = rng.choose_index(12);
        match action {
            0..=2 => {
                // Insert snippet at current selection or start of a random text block.
                let blocks = engine.document().traverse_preorder();
                if !blocks.is_empty() {
                    let bid = blocks[rng.choose_index(blocks.len())];
                    let _ = engine.set_selection(Selection::Collapsed(TextPosition::new(bid, 0)));
                    let snip = SAMPLE_SNIPPETS[rng.choose_index(SAMPLE_SNIPPETS.len())];
                    if let Ok(cs) = engine.dispatch_intent(InputIntent::InsertText {
                        text: snip.to_owned(),
                    }) {
                        pending_changes.push(cs);
                    }
                }
            }
            3 => {
                // Split block (`Enter`)
                if let Ok(cs) = engine.dispatch_intent(InputIntent::InsertParagraph) {
                    pending_changes.push(cs);
                }
            }
            4 => {
                // Delete backward
                if let Ok(cs) = engine.dispatch_intent(InputIntent::DeleteBackward {
                    unit: ravz_editor::DeleteUnit::Grapheme,
                }) {
                    pending_changes.push(cs);
                }
            }
            5 | 6 => {
                // Transform block type (heavily exercises list runs & ripple closure!)
                let kinds = [
                    builtin::PARAGRAPH,
                    builtin::HEADING,
                    builtin::BULLET_LIST_ITEM,
                    builtin::NUMBERED_LIST_ITEM,
                    builtin::TODO_ITEM,
                    builtin::QUOTE,
                    builtin::CALLOUT,
                    builtin::TOGGLE,
                    builtin::CODE,
                ];
                let blocks = engine.document().traverse_preorder();
                if !blocks.is_empty() {
                    let bid = blocks[rng.choose_index(blocks.len())];
                    let target = BlockTypeId::from_static(kinds[rng.choose_index(kinds.len())]);
                    let mut props = PropertyMap::new();
                    if target.as_str() == builtin::HEADING {
                        props.insert(
                            "level".to_owned(),
                            PropertyValue::Int(1 + (rng.choose_index(3) as i64)),
                        );
                    } else if target.as_str() == builtin::TODO_ITEM {
                        props.insert(
                            "checked".to_owned(),
                            PropertyValue::Bool(rng.choose_index(2) == 1),
                        );
                    } else if target.as_str() == builtin::CALLOUT {
                        props.insert(
                            "tone".to_owned(),
                            PropertyValue::String("warning".to_owned()),
                        );
                    } else if target.as_str() == builtin::TOGGLE {
                        props.insert("collapsed_default".to_owned(), PropertyValue::Bool(false));
                    } else if target.as_str() == builtin::CODE {
                        props.insert(
                            "language".to_owned(),
                            PropertyValue::String("rust".to_owned()),
                        );
                    }
                    if let Ok(cs) = engine.dispatch_command(Command::ChangeBlockType {
                        block_id: bid,
                        new_type: target,
                        new_properties: Some(props),
                        child_policy: ChildConversionPolicy::LiftToParent,
                    }) {
                        pending_changes.push(cs);
                    }
                }
            }
            7 => {
                // Toggle inline mark over range on a random block
                let blocks = engine.document().traverse_preorder();
                if !blocks.is_empty() {
                    let bid = blocks[rng.choose_index(blocks.len())];
                    if let Some(b) = engine.document().block(bid) {
                        let len = b.content.len_utf8();
                        if len > 0 {
                            let _ = engine.set_selection(Selection::TextRange {
                                anchor: TextPosition::new(bid, 0),
                                focus: TextPosition::new(bid, len),
                                direction: ravz_doc::kernel::SelectionDirection::Forward,
                            });
                            let mark = match rng.choose_index(4) {
                                0 => Mark::Bold,
                                1 => Mark::Italic,
                                2 => Mark::InlineCode,
                                _ => Mark::Link {
                                    href: "https://ravz.dev/docs".to_owned(),
                                    title: None,
                                },
                            };
                            let kind = mark.kind();
                            let cmd = if kind == MarkKind::Link {
                                Command::ApplyLink {
                                    href: "https://ravz.dev/docs".to_owned(),
                                    title: None,
                                }
                            } else {
                                Command::ToggleMark { mark: kind }
                            };
                            if let Ok(cs) = engine.dispatch_command(cmd) {
                                pending_changes.push(cs);
                            }
                        }
                    }
                }
            }
            8 => {
                // Move or indent/outdent block
                let blocks = engine.document().root_block_ids().to_vec();
                if blocks.len() >= 2 {
                    let src = blocks[rng.choose_index(blocks.len())];
                    let after = if rng.choose_index(2) == 0 {
                        None
                    } else {
                        let cand = blocks[rng.choose_index(blocks.len())];
                        if cand == src {
                            None
                        } else {
                            Some(cand)
                        }
                    };
                    if let Ok(cs) = engine.dispatch_command(Command::MoveBlock {
                        block_id: src,
                        new_parent: ParentId::Root,
                        after_sibling: after,
                    }) {
                        pending_changes.push(cs);
                    }
                }
            }
            9 => {
                // Undo or Redo
                let cmd = if rng.choose_index(2) == 0 {
                    Command::Undo
                } else {
                    Command::Redo
                };
                if let Ok(cs) = engine.dispatch_command(cmd) {
                    pending_changes.push(cs);
                }
            }
            10 => {
                // Decoration-only or theme-only change!
                if rng.choose_index(2) == 0 {
                    theme = match theme {
                        ThemeMode::Light => ThemeMode::Dark,
                        ThemeMode::Dark => ThemeMode::HighContrast,
                        ThemeMode::HighContrast => ThemeMode::Light,
                    };
                } else {
                    let blocks = engine.document().traverse_preorder();
                    if !blocks.is_empty() {
                        let bid = blocks[rng.choose_index(blocks.len())];
                        let len = engine
                            .document()
                            .block(bid)
                            .map_or(0, |b| b.content.len_utf8());
                        let id = DecorationId(next_dec_id);
                        next_dec_id += 1;
                        engine.decorations_mut().insert(Decoration {
                            id,
                            kind: if rng.choose_index(2) == 0 {
                                "search.match".to_owned()
                            } else {
                                "diagnostic.warning".to_owned()
                            },
                            target: DecorationTarget::InlineRange {
                                block_id: bid,
                                start: 0,
                                end: len,
                                start_bias: Bias::After,
                                end_bias: Bias::Before,
                            },
                            priority: (rng.choose_index(5) as i32) - 2,
                            attributes: PropertyMap::new(),
                        });
                    }
                }
            }
            _ => {
                // Mode toggle or whole-document replace trigger (rare)
                if rng.choose_index(6) == 0 {
                    let rep_schema = BlockRegistry::with_builtins();
                    let mut rep_gen = SeededIdGenerator::new(
                        seed.wrapping_add(step as u64 + 999).max(1),
                        step as u64 + 1,
                    );
                    let mut new_doc = Document::with_generator(&mut rep_gen);
                    let _ = new_doc.insert_block(
                        ParentId::Root,
                        None,
                        NewBlock::paragraph("Replaced document root"),
                        &rep_schema,
                        &mut rep_gen,
                    );
                    if let Ok(cs) = engine.replace_document(new_doc) {
                        pending_changes.push(cs);
                    }
                } else {
                    let next_mode = match engine.mode() {
                        EditorMode::Editable => EditorMode::ReadOnly,
                        EditorMode::ReadOnly => EditorMode::Editable,
                    };
                    engine.set_mode(next_mode);
                    // Put editor back to Editable half the time so subsequent steps keep mutating!
                    if next_mode == EditorMode::ReadOnly && rng.choose_index(2) == 0 {
                        engine.set_mode(EditorMode::Editable);
                    }
                }
            }
        }

        // Flush update either every step or coalesce 2–3 steps (`§9.6` coalescing check)!
        let should_flush = step + 1 == steps || rng.choose_index(3) != 0;
        if !should_flush {
            continue;
        }

        let cs_refs: Vec<&ravz_doc::kernel::ChangeSet> = pending_changes.iter().collect();
        let input = RenderInput::from_editor_state(engine.state(), &views, theme);
        let update = session.update(&input, &cs_refs)?;
        pending_changes.clear();

        match &update.body {
            crate::session::UpdateBody::Incremental { .. } => incremental_updates += 1,
            crate::session::UpdateBody::Reset { .. } => reset_updates += 1,
        }

        full_renderer.apply_update(&update)?;
        partial_renderer.apply_update(&update)?;

        // Rotate partial window across active blocks and pull!
        let all_ids = engine.document().traverse_preorder();
        let mut new_win = BTreeSet::new();
        for &id in all_ids.iter().step_by(2) {
            new_win.insert(id);
        }
        partial_renderer.set_partial_window_and_pull(new_win.clone(), &session)?;

        // ─── Differential & Invariant Verification After Every Flushed Step ───
        let mut fresh_meter = Meter::new(cfg.limits.to_doc_limits());
        let (mut fresh_tree, _) = build_full(&input, &cfg, &mut fresh_meter)?;
        fresh_tree.epoch = update.to_epoch;

        let inc_tree = full_renderer
            .tree()
            .ok_or_else(|| RenderError::InternalInvariant {
                detail: "missing full_renderer tree".to_owned(),
            })?;

        let inc_tree_json = encode_render_tree_canonical(inc_tree);
        let fresh_tree_json = encode_render_tree_canonical(&fresh_tree);
        if inc_tree_json != fresh_tree_json {
            return Err(RenderError::InternalInvariant {
                detail: format!(
                    "REN-005 tree mismatch at seed={seed} step={step}:\ninc={inc_tree_json}\nfresh={fresh_tree_json}"
                ),
            });
        }

        let (fresh_decs, _) =
            project_decorations(engine.document(), &engine.state().decorations, &cfg)?;
        let fresh_sel = crate::selection::project_selection(
            engine.document(),
            &views,
            &engine.state().selection,
            cfg.offset_unit,
            crate::selection::CaretAffinity::Downstream,
        )?;
        let fresh_proj = build_projection(&fresh_tree, &fresh_decs, &fresh_sel, &cfg.capabilities)?;
        if encode_projection_canonical(&full_renderer.project()?)
            != encode_projection_canonical(&fresh_proj)
        {
            return Err(RenderError::InternalInvariant {
                detail: format!("REN-005 projection mismatch at seed={seed} step={step}"),
            });
        }

        // Verify partial mirror matches full projection on every windowed block!
        let full_proj = full_renderer.project()?;
        for &wid in &new_win {
            let p_blk = partial_renderer.project_partial_block(wid)?;
            let Some(f_blk) = full_proj.blocks.iter().find(|b| b.id == wid) else {
                return Err(RenderError::InternalInvariant {
                    detail: format!("windowed block {wid} missing from full projection"),
                });
            };
            let mut f_cmp = f_blk.clone();
            f_cmp.parent_id = None;
            if p_blk != f_cmp {
                return Err(RenderError::InternalInvariant {
                    detail: format!(
                        "partial mirror mismatch on block {wid} at seed={seed} step={step}"
                    ),
                });
            }
        }

        // Verify list ordinals against naive oracle (`REN-013`).
        let oracle_lists = naive_list_ordinals(engine.document(), &views);
        for node in inc_tree.preorder_nodes() {
            let expected_marker = oracle_lists.get(&node.id).map(|ld| ld.marker);
            if node.marker != expected_marker {
                return Err(RenderError::InternalInvariant {
                    detail: format!(
                        "REN-013 list marker mismatch on block {} at seed={seed} step={step}",
                        node.id
                    ),
                });
            }
            // Verify segments against per-scalar oracle!
            let bdecs = full_renderer.decorations().for_block(node.id);
            let fast_segs = segments_for_block(node, bdecs, cfg.offset_unit, &cfg.limits)?;
            let naive_segs = naive_per_scalar_segments(node, bdecs, cfg.offset_unit)?;
            if fast_segs != naive_segs {
                return Err(RenderError::InternalInvariant {
                    detail: format!(
                        "REN-011 segments mismatch on block {} at seed={seed} step={step}",
                        node.id
                    ),
                });
            }
        }

        // Verify selection fragments against naive oracle (`REN-017`).
        let fast_frags: Vec<_> = full_renderer
            .selection()
            .fragments(engine.document(), &views, cfg.offset_unit, &cfg.limits)?
            .collect::<Result<Vec<_>, _>>()?;
        let naive_frags = naive_selection_fragments(
            engine.document(),
            &views,
            full_renderer.selection(),
            cfg.offset_unit,
        )?;
        if fast_frags != naive_frags {
            return Err(RenderError::InternalInvariant {
                detail: format!("REN-017 selection fragments mismatch at seed={seed} step={step}"),
            });
        }
    }

    let _ = StepClock(0).now_millis();
    let mut dummy_id = SeededIdGenerator::new(1, 1);
    let _ = dummy_id.next_block_id();

    Ok(SessionRunSummary {
        seed,
        steps_executed: steps,
        incremental_updates,
        reset_updates,
        final_block_count: engine.document().block_count(),
    })
}
