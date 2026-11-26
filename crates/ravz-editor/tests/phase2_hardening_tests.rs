use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ravz_doc::kernel::{
    Bias, ChangeSet, Operation, PositionMap, PositionStep, Selection, TextPosition,
    TransactionExecutor, TransactionPlan,
};
use ravz_doc::richtext::{InlineSegment, Mark, MarkKind};
use ravz_doc::{
    builtin, encode_document, parse_json_bounded, BlockId, BlockRegistry, CodecLimits,
    DeletePolicy, Document, NewBlock, ParentId, SeededIdGenerator,
};
use ravz_editor::history::Clock;
use ravz_editor::plugins::{
    KeyChord, KeyPlatform, KeyStroke, Keymap, SearchPlugin, SEARCH_ACTIVE_KIND, SEARCH_MATCH_KIND,
};
use ravz_editor::{
    decode_slice_json, encode_slice_json, slice_from_plain_text, slice_to_plain_text,
    verify_supplied_step_map, ChangeSubscriber, Command, CommitEntry, CommitSink,
    DeferredCommandQueue, EditorConfig, EditorEngine, EditorMode, FixedWidthFakeLayout,
    InputIntent, LineEdge, SelectionDirection, SnapDirection, SubscriberTopics, TelemetryEvent,
    TelemetryPort, VerticalDir, VisualDir,
};

#[derive(Clone, Debug)]
struct TestClock(Arc<Mutex<u64>>);

impl TestClock {
    fn new(start: u64) -> Self {
        Self(Arc::new(Mutex::new(start)))
    }
    fn advance(&self, delta: u64) {
        if let Ok(mut g) = self.0.lock() {
            *g += delta;
        }
    }
}

impl Clock for TestClock {
    fn now_millis(&self) -> u64 {
        self.0.lock().map_or(0, |g| *g)
    }
}

#[derive(Clone, Default, Debug)]
struct RecordingTelemetry {
    events: Arc<Mutex<Vec<TelemetryEvent>>>,
}

impl TelemetryPort for RecordingTelemetry {
    fn emit(&mut self, event: &TelemetryEvent) {
        if let Ok(mut g) = self.events.lock() {
            g.push(event.clone());
        }
    }
}

#[derive(Clone, Default, Debug)]
struct RecordingCommitSink {
    commits: Arc<Mutex<Vec<CommitEntry>>>,
    fail_with: Option<&'static str>,
}

impl CommitSink for RecordingCommitSink {
    fn on_commit(&mut self, entry: &CommitEntry) -> Result<(), &'static str> {
        if let Some(code) = self.fail_with {
            return Err(code);
        }
        if let Ok(mut g) = self.commits.lock() {
            g.push(entry.clone());
        }
        Ok(())
    }
}

#[test]
fn snapshot_send_sync_isolation_and_state_dump_atomicity_on_failures() {
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(101, 1);
    let mut doc = Document::with_generator(&mut id_gen);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("Hello Phase 2"),
            &reg,
            &mut id_gen,
        )
        .expect("insert");

    let clock = TestClock::new(1_000);
    let mut engine = EditorEngine::new(
        doc,
        reg,
        SeededIdGenerator::new(202, 2),
        clock,
        EditorConfig::default(),
    )
    .expect("engine");

    let snap = engine.snapshot();
    let handle = std::thread::spawn(move || {
        assert_eq!(snap.revision(), 0);
        assert_eq!(
            snap.document()
                .block(b1)
                .expect("b1")
                .content
                .to_plain_text(),
            "Hello Phase 2"
        );
    });

    engine
        .dispatch_command(Command::InsertText {
            text: "!".to_owned(),
        })
        .expect("insert !");
    handle.join().expect("thread join");

    // Capture full EditorStateDump with an anchor and verify failed/refused dispatches leave ALL
    // editor state bit-identical.
    let anchor = engine
        .create_anchor(TextPosition::new(b1, 1), Bias::After)
        .expect("anchor");
    let before_dump = engine.state_dump().expect("before dump");

    // 1. Unknown custom command fails -> state_dump unchanged.
    assert_eq!(
        engine
            .dispatch_command(Command::Custom {
                name: "missing.cmd".to_owned(),
                args: Default::default()
            })
            .expect_err("unknown cmd")
            .code(),
        "CMD-UNKNOWN-COMMAND"
    );
    assert_eq!(engine.state_dump().expect("after unknown"), before_dump);

    // 2. Self-cycle MoveBlock fails -> state_dump unchanged.
    assert!(engine
        .dispatch_command(Command::MoveBlock {
            block_id: b1,
            new_parent: ParentId::Block(b1),
            after_sibling: None,
        })
        .is_err());
    assert_eq!(engine.state_dump().expect("after cycle"), before_dump);
    assert!(engine.resolve_anchor(anchor).is_some());
}

#[test]
fn recent_change_log_aggregates_and_enforces_resync_required() {
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(11, 22);
    let mut doc = Document::with_generator(&mut id_gen);
    doc.insert_block(
        ParentId::Root,
        None,
        NewBlock::paragraph("Start"),
        &reg,
        &mut id_gen,
    )
    .expect("insert");

    let cfg = EditorConfig {
        max_change_log: 3,
        ..EditorConfig::default()
    };
    let mut engine = EditorEngine::new(
        doc,
        BlockRegistry::with_builtins(),
        SeededIdGenerator::new(33, 44),
        TestClock::new(100),
        cfg,
    )
    .expect("engine");

    for ch in ["a", "b", "c"] {
        engine
            .dispatch_command(Command::InsertText {
                text: ch.to_owned(),
            })
            .expect("type");
    }
    let summary = engine.changes_since(0).expect("within window");
    assert_eq!(summary.from_revision, 0);
    assert_eq!(summary.to_revision, 3);
    assert_eq!(summary.touched_blocks.len(), 1);
    assert!(summary.history_changed);

    // 4th commit evicts revision 1 -> changes_since(0) now returns EDT-RESYNC-REQUIRED!
    engine
        .dispatch_command(Command::InsertText {
            text: "d".to_owned(),
        })
        .expect("4th");
    assert_eq!(
        engine.changes_since(0).expect_err("evicted").code(),
        "EDT-RESYNC-REQUIRED"
    );
    assert!(engine.changes_since(1).is_ok());

    // replace_document forces resync for all prior revisions!
    let mut fresh_gen = SeededIdGenerator::new(55, 66);
    let mut replacement = Document::with_generator(&mut fresh_gen);
    replacement
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("Replaced"),
            &reg,
            &mut fresh_gen,
        )
        .expect("insert");
    let prev_rev = engine.state().revision;
    engine.replace_document(replacement).expect("replace");
    assert_eq!(
        engine.changes_since(prev_rev).expect_err("replaced").code(),
        "EDT-RESYNC-REQUIRED"
    );
}

#[test]
fn grapheme_snapping_contiguous_blocks_selection_summary_and_telemetry_privacy() {
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(300, 1);
    let mut doc = Document::with_generator(&mut id_gen);
    // Sentinel string must NEVER leak into any TelemetryEvent!
    let secret_text = "SUPER_SECRET_SENTINEL_9911 👨‍👩‍👧‍👦 end";
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph(secret_text),
            &reg,
            &mut id_gen,
        )
        .expect("b1");
    let b2 = doc
        .insert_block(
            ParentId::Root,
            Some(b1),
            NewBlock::paragraph("Middle"),
            &reg,
            &mut id_gen,
        )
        .expect("b2");
    let b3 = doc
        .insert_block(
            ParentId::Root,
            Some(b2),
            NewBlock::paragraph("Last"),
            &reg,
            &mut id_gen,
        )
        .expect("b3");

    let telemetry = RecordingTelemetry::default();
    let mut engine = EditorEngine::new(
        doc,
        reg,
        SeededIdGenerator::new(301, 2),
        TestClock::new(500),
        EditorConfig::default(),
    )
    .expect("engine");
    engine.set_telemetry_port(Box::new(telemetry.clone()));

    // Land right inside the 25-byte ZWJ family emoji cluster (`offset = 27 + 4 = 31` is after first man, before ZWJ).
    let emoji_start = "SUPER_SECRET_SENTINEL_9911 ".len();
    let mid_cluster = emoji_start + 4;
    engine
        .set_selection_normalized(
            Selection::Collapsed(TextPosition::new(b1, mid_cluster)),
            SnapDirection::Backward,
        )
        .expect("snap backward");
    assert_eq!(
        engine.state().selection,
        Selection::Collapsed(TextPosition::new(b1, emoji_start))
    );

    // Non-contiguous block selection `[b1, b3]` fails with SEL-NON-CONTIGUOUS-BLOCKS!
    assert_eq!(
        engine
            .set_selection_normalized(Selection::Block(vec![b1, b3]), SnapDirection::Forward)
            .expect_err("non-contiguous")
            .code(),
        "SEL-NON-CONTIGUOUS-BLOCKS"
    );
    // Contiguous `[b1, b2]` succeeds and produces accurate SelectionSummary.
    engine
        .set_selection_normalized(Selection::Block(vec![b1, b2]), SnapDirection::Forward)
        .expect("contiguous");
    let summary = engine.selection_summary();
    assert_eq!(summary.kind, "block");
    assert_eq!(summary.touched_blocks, vec![b1, b2]);
    assert!(summary.crosses_blocks);

    // Verify telemetry privacy: sentinel text never appears in any emitted event.
    let recorded = telemetry.events.lock().expect("lock");
    assert!(!recorded.is_empty());
    for ev in recorded.iter() {
        let formatted = format!("{ev:?}");
        assert!(
            !formatted.contains("SUPER_SECRET_SENTINEL_9911"),
            "telemetry leaked document text: {formatted}"
        );
    }
}

#[test]
fn anchors_track_edits_and_forged_step_maps_are_rejected() {
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(401, 1);
    let mut doc = Document::with_generator(&mut id_gen);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("HelloWorld"),
            &reg,
            &mut id_gen,
        )
        .expect("b1");

    let cfg = EditorConfig {
        max_anchors: 2,
        ..EditorConfig::default()
    };
    let mut engine = EditorEngine::new(
        doc,
        reg,
        SeededIdGenerator::new(402, 2),
        TestClock::new(100),
        cfg,
    )
    .expect("engine");

    let a_before = engine
        .create_anchor(TextPosition::new(b1, 5), Bias::Before)
        .expect("a_before");
    let a_after = engine
        .create_anchor(TextPosition::new(b1, 5), Bias::After)
        .expect("a_after");
    // 3rd anchor exceeds max_anchors = 2 -> EDT-LIMIT-EXCEEDED!
    assert_eq!(
        engine
            .create_anchor(TextPosition::new(b1, 0), Bias::After)
            .expect_err("anchor limit")
            .code(),
        "EDT-LIMIT-EXCEEDED"
    );

    // Insert " " at offset 5 -> a_before stays at 5, a_after shifts to 6!
    engine
        .set_selection(Selection::Collapsed(TextPosition::new(b1, 5)))
        .expect("sel");
    let cs = engine
        .dispatch_command(Command::InsertText {
            text: " ".to_owned(),
        })
        .expect("insert space");
    assert_eq!(
        engine.resolve_anchor(a_before).expect("res").position,
        Some(TextPosition::new(b1, 5))
    );
    assert_eq!(
        engine.resolve_anchor(a_after).expect("res").position,
        Some(TextPosition::new(b1, 6))
    );

    // Forged step map referencing an untouched block ID is rejected with MAP-INCONSISTENT-STEPMAP!
    let mut forged = PositionMap::new();
    forged.push(PositionStep::TextInsert {
        block_id: BlockId::new(999_999).expect("id"),
        offset: 0,
        len: 4,
    });
    assert_eq!(
        verify_supplied_step_map(&forged, &cs)
            .expect_err("forged")
            .code(),
        "MAP-INCONSISTENT-STEPMAP"
    );
}

#[test]
fn differential_capabilities_cache_matches_uncached_across_all_transitions() {
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(501, 1);
    let mut doc = Document::with_generator(&mut id_gen);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("Capabilities check"),
            &reg,
            &mut id_gen,
        )
        .expect("b1");

    let clock = TestClock::new(1000);
    let mut engine = EditorEngine::new(
        doc,
        reg,
        SeededIdGenerator::new(502, 2),
        clock.clone(),
        EditorConfig::default(),
    )
    .expect("engine");

    assert_eq!(engine.capabilities(), engine.capabilities_uncached());

    let steps = [
        Command::ToggleMark {
            mark: MarkKind::Bold,
        },
        Command::InsertText {
            text: " bold".to_owned(),
        },
        Command::SplitBlockAtSelection,
        Command::InsertText {
            text: "second".to_owned(),
        },
        Command::Undo,
        Command::Redo,
    ];

    for cmd in steps {
        clock.advance(600);
        let can = engine.can_execute(&cmd);
        let res = engine.dispatch_command(cmd);
        assert_eq!(can, res.is_ok());
        assert_eq!(engine.capabilities(), engine.capabilities_uncached());
    }

    engine.set_mode(EditorMode::ReadOnly);
    let ro_caps = engine.capabilities();
    assert!(ro_caps.is_read_only);
    assert!(!ro_caps.can_undo);
    assert_eq!(ro_caps, engine.capabilities_uncached());

    engine.set_mode(EditorMode::Editable);
    engine
        .set_selection(Selection::TextRange {
            anchor: TextPosition::new(b1, 0),
            focus: TextPosition::new(b1, 5),
            direction: SelectionDirection::Forward,
        })
        .expect("range");
    assert_eq!(engine.capabilities(), engine.capabilities_uncached());
}

#[test]
fn layout_query_enforces_refusal_preserves_goal_column_and_handles_rtl() {
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(601, 1);
    let mut doc = Document::with_generator(&mut id_gen);
    // 10 columns per line: line 0 = "0123456789", line 1 = "ab", line 2 (next block) = "ABCDEFGHIJ"
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("0123456789ab"),
            &reg,
            &mut id_gen,
        )
        .expect("b1");
    let b2 = doc
        .insert_block(
            ParentId::Root,
            Some(b1),
            NewBlock::paragraph("ABCDEFGHIJ"),
            &reg,
            &mut id_gen,
        )
        .expect("b2");
    let rtl_blk = doc
        .insert_block(
            ParentId::Root,
            Some(b2),
            NewBlock::paragraph("مرحبا"),
            &reg,
            &mut id_gen,
        )
        .expect("rtl");

    let mut engine = EditorEngine::new(
        doc,
        reg,
        SeededIdGenerator::new(602, 2),
        TestClock::new(100),
        EditorConfig::default(),
    )
    .expect("engine");

    // Without LayoutQuery attached -> CMD-LAYOUT-UNAVAILABLE!
    assert_eq!(
        engine
            .move_caret_vertical(VerticalDir::Down)
            .expect_err("no layout")
            .code(),
        "CMD-LAYOUT-UNAVAILABLE"
    );

    let mut fake_layout = FixedWidthFakeLayout::new(10);
    fake_layout.mark_rtl(rtl_blk);
    engine.set_layout_query(Some(Box::new(fake_layout)));

    // Start at column 7 on line 0 of b1 -> Down lands on short line 1 (offset 12 = col 2),
    // second Down into b2 restores GoalColumn(7) -> offset 7!
    engine
        .set_selection(Selection::Collapsed(TextPosition::new(b1, 7)))
        .expect("col 7");
    engine
        .move_caret_vertical(VerticalDir::Down)
        .expect("down 1");
    assert_eq!(
        engine.state().selection,
        Selection::Collapsed(TextPosition::new(b1, 12))
    );
    engine
        .move_caret_vertical(VerticalDir::Down)
        .expect("down 2");
    assert_eq!(
        engine.state().selection,
        Selection::Collapsed(TextPosition::new(b2, 7))
    );

    engine
        .move_caret_line_boundary(LineEdge::Start)
        .expect("line start");
    assert_eq!(
        engine.state().selection,
        Selection::Collapsed(TextPosition::new(b2, 0))
    );

    // On RTL Arabic block ("مرحبا"), VisualDir::Left advances forward one grapheme (`'م'` = 2 UTF-8 bytes)!
    engine
        .set_selection(Selection::Collapsed(TextPosition::new(rtl_blk, 0)))
        .expect("rtl start");
    engine
        .move_caret_visual(VisualDir::Left)
        .expect("visual left in RTL");
    assert_eq!(
        engine.state().selection,
        Selection::Collapsed(TextPosition::new(rtl_blk, 2))
    );
}

#[test]
fn foreign_origin_history_rebasing_never_undoes_remote_peer_work() {
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(701, 1);
    let mut doc = Document::with_generator(&mut id_gen);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("World"),
            &reg,
            &mut id_gen,
        )
        .expect("b1");

    let clock = TestClock::new(1000);
    let mut engine = EditorEngine::new(
        doc,
        reg,
        SeededIdGenerator::new(702, 2),
        clock,
        EditorConfig::default(),
    )
    .expect("engine");

    // User appends "!" at offset 5 -> "World!"
    engine
        .set_selection(Selection::Collapsed(TextPosition::new(b1, 5)))
        .expect("end");
    engine
        .dispatch_command(Command::InsertText {
            text: "!".to_owned(),
        })
        .expect("user !");
    assert_eq!(
        engine
            .document()
            .block(b1)
            .expect("b1")
            .content
            .to_plain_text(),
        "World!"
    );

    // Remote peer prepends "Hello " at offset 0 -> "Hello World!"
    let remote_plan = TransactionPlan::new(vec![Operation::InsertText {
        block_id: b1,
        offset: 0,
        text: "Hello ".to_owned(),
        marks: Default::default(),
    }]);
    engine.apply_remote(vec![remote_plan]).expect("remote");
    assert_eq!(
        engine
            .document()
            .block(b1)
            .expect("b1")
            .content
            .to_plain_text(),
        "Hello World!"
    );

    // User presses Undo -> ONLY user's "!" at shifted offset 11..12 is undone; Remote's "Hello " stays!
    engine.undo().expect("rebased undo");
    assert_eq!(
        engine
            .document()
            .block(b1)
            .expect("b1")
            .content
            .to_plain_text(),
        "Hello World"
    );

    // User presses Redo -> re-applies "!" at shifted offset 11 -> "Hello World!"
    engine.redo().expect("rebased redo");
    assert_eq!(
        engine
            .document()
            .block(b1)
            .expect("b1")
            .content
            .to_plain_text(),
        "Hello World!"
    );
}

#[test]
fn composition_queues_remote_flushes_on_end_overflows_cleanly_and_cancels_on_mode_change() {
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(801, 1);
    let mut doc = Document::with_generator(&mut id_gen);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("Base"),
            &reg,
            &mut id_gen,
        )
        .expect("b1");

    let cfg = EditorConfig {
        max_queued_remote_txs: 2,
        ..EditorConfig::default()
    };
    let telemetry = RecordingTelemetry::default();
    let mut engine = EditorEngine::new(
        doc,
        reg,
        SeededIdGenerator::new(802, 2),
        TestClock::new(100),
        cfg,
    )
    .expect("engine");
    engine.set_telemetry_port(Box::new(telemetry.clone()));

    // Start composition at end of "Base" (utf16 offset 4).
    engine
        .dispatch_intent(InputIntent::StartComposition {
            block_id: b1,
            offset_utf16: 4,
        })
        .expect("start comp");
    engine
        .dispatch_intent(InputIntent::UpdateComposition {
            text: "かん".to_owned(),
            selection_utf16: 2,
        })
        .expect("update comp");

    // Remote tx on composing block is queued (not yet applied to doc)!
    let r1 = TransactionPlan::new(vec![Operation::InsertText {
        block_id: b1,
        offset: 0,
        text: "[R1]".to_owned(),
        marks: Default::default(),
    }]);
    let res = engine.apply_remote(vec![r1]).expect("queued");
    assert!(res.is_empty());
    assert_eq!(
        engine
            .document()
            .block(b1)
            .expect("b1")
            .content
            .to_plain_text(),
        "Base"
    );

    // CommitComposition commits "漢字" AND flushes queued [R1]!
    engine
        .dispatch_intent(InputIntent::CommitComposition {
            final_text: "漢字".to_owned(),
        })
        .expect("commit comp");
    assert_eq!(
        engine
            .document()
            .block(b1)
            .expect("b1")
            .content
            .to_plain_text(),
        "[R1]Base漢字"
    );

    // Start another composition, then switch to ReadOnly -> composition is automatically cancelled!
    let u16_len = engine.document().block(b1).expect("b1").content.len_utf16();
    engine
        .dispatch_intent(InputIntent::StartComposition {
            block_id: b1,
            offset_utf16: u16_len,
        })
        .expect("start 2");
    assert!(engine.state().has_active_composition());
    engine.set_mode(EditorMode::ReadOnly);
    assert!(!engine.state().has_active_composition());
    engine.set_mode(EditorMode::Editable);

    // Queue overflow test (`max_queued_remote_txs = 2`): 3rd remote tx cancels composition & flushes!
    engine
        .dispatch_intent(InputIntent::StartComposition {
            block_id: b1,
            offset_utf16: 0,
        })
        .expect("start 3");
    let mk_remote = |s: &str| {
        TransactionPlan::new(vec![Operation::InsertText {
            block_id: b1,
            offset: 0,
            text: s.to_owned(),
            marks: Default::default(),
        }])
    };
    let applied = engine
        .apply_remote(vec![mk_remote("1"), mk_remote("2"), mk_remote("3")])
        .expect("overflow flush");
    assert_eq!(applied.len(), 3);
    assert!(!engine.state().has_active_composition());
    assert!(telemetry
        .events
        .lock()
        .expect("lock")
        .iter()
        .any(|e| matches!(e, TelemetryEvent::RemoteQueueOverflow { limit: 2 })));
}

#[test]
fn input_rules_autoformat_and_immediate_undo_restores_literal_text() {
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(901, 1);
    let mut doc = Document::with_generator(&mut id_gen);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph(""),
            &reg,
            &mut id_gen,
        )
        .expect("b1");

    let clock = TestClock::new(1000);
    let mut engine = EditorEngine::new(
        doc,
        reg,
        SeededIdGenerator::new(902, 2),
        clock.clone(),
        EditorConfig {
            enable_input_rules: true,
            ..EditorConfig::default()
        },
    )
    .expect("engine");

    // Type "#" then " " -> auto-converts paragraph to Heading level 1!
    engine
        .dispatch_intent(InputIntent::InsertText {
            text: "#".to_owned(),
        })
        .expect("type #");
    engine
        .dispatch_intent(InputIntent::InsertText {
            text: " ".to_owned(),
        })
        .expect("type space");
    assert_eq!(
        engine.document().block(b1).expect("b1").block_type.as_str(),
        builtin::HEADING
    );
    assert_eq!(
        engine
            .document()
            .block(b1)
            .expect("b1")
            .content
            .to_plain_text(),
        ""
    );

    // Immediate Undo reverts ONLY the input-rule conversion, restoring literal "# " in paragraph!
    engine.undo().expect("undo rule conversion");
    assert_eq!(
        engine.document().block(b1).expect("b1").block_type.as_str(),
        builtin::PARAGRAPH
    );
    assert_eq!(
        engine
            .document()
            .block(b1)
            .expect("b1")
            .content
            .to_plain_text(),
        "# "
    );

    // Inline bold rule `**hi**` -> applies Mark::Bold to "hi"!
    clock.advance(1000);
    engine
        .dispatch_command(Command::UpdateBlockContent {
            block_id: b1,
            content: ravz_doc::richtext::RichText::plain("**hi*"),
        })
        .expect("set **hi*");
    engine
        .set_selection(Selection::Collapsed(TextPosition::new(b1, 5)))
        .expect("end");
    engine
        .dispatch_intent(InputIntent::InsertText {
            text: "*".to_owned(),
        })
        .expect("closing *");
    let blk = engine.document().block(b1).expect("b1");
    assert_eq!(blk.content.to_plain_text(), "hi");
    assert!(matches!(
        &blk.content.segments()[0],
        InlineSegment::Text { marks, .. } if marks.contains(&Mark::Bold)
    ));
}

#[test]
fn keymap_platform_normalization_duplicate_detection_and_search_plugin_mapping() {
    let mut km = Keymap::with_defaults().expect("defaults");
    // Duplicate binding fails with PLG-DUPLICATE-KEYBINDING!
    assert_eq!(
        km.bind(KeyChord::mod_key("b", false), Command::Undo)
            .expect_err("dup")
            .code(),
        "PLG-DUPLICATE-KEYBINDING"
    );

    // Cmd+B on Apple resolves to ToggleMark(Bold), while Ctrl+B on Standard resolves to the same!
    let apple_cmd_b = KeyStroke {
        key: "B".to_owned(),
        ctrl: false,
        meta: true,
        alt: false,
        shift: false,
    };
    let linux_ctrl_b = KeyStroke {
        key: "b".to_owned(),
        ctrl: true,
        meta: false,
        alt: false,
        shift: false,
    };
    assert_eq!(
        km.resolve(&apple_cmd_b, KeyPlatform::Apple),
        Some(&Command::ToggleMark {
            mark: MarkKind::Bold
        })
    );
    assert_eq!(
        km.resolve(&linux_ctrl_b, KeyPlatform::Standard),
        Some(&Command::ToggleMark {
            mark: MarkKind::Bold
        })
    );

    // Reference SearchPlugin end-to-end: finds matches, cycles active match, and decorations shift
    // automatically through PositionMap without adding history entries!
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(950, 1);
    let mut doc = Document::with_generator(&mut id_gen);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("rust core and rust editor"),
            &reg,
            &mut id_gen,
        )
        .expect("b1");

    let mut engine = EditorEngine::new(
        doc,
        BlockRegistry::with_builtins(),
        SeededIdGenerator::new(951, 2),
        TestClock::new(100),
        EditorConfig::default(),
    )
    .expect("engine");

    let mut search = SearchPlugin::new();
    let doc_clone = engine.document().clone();
    search.set_query("rust", false, &doc_clone, &reg, engine.decorations_mut());
    assert_eq!(search.matches().len(), 2);
    assert_eq!(engine.state().history.undo_len(), 0);
    assert_eq!(
        search.next_match(engine.decorations_mut()),
        Some(ravz_editor::plugins::SearchMatch {
            block_id: b1,
            start: 14,
            end: 18,
        })
    );

    // Prepend ">> " to b1 -> decorations shift +3 bytes automatically!
    engine
        .set_selection(Selection::Collapsed(TextPosition::new(b1, 0)))
        .expect("start");
    engine
        .dispatch_command(Command::InsertText {
            text: ">> ".to_owned(),
        })
        .expect("prepend");
    let decs = engine.state().decorations.for_block(b1);
    assert_eq!(decs.len(), 2);
    let active_dec = decs
        .iter()
        .find(|d| d.kind == SEARCH_ACTIVE_KIND)
        .expect("active dec");
    let first_dec = decs
        .iter()
        .find(|d| d.kind == SEARCH_MATCH_KIND)
        .expect("match dec");
    assert_eq!(
        first_dec.target,
        ravz_editor::plugins::DecorationTarget::InlineRange {
            block_id: b1,
            start: 3,
            end: 7,
            start_bias: Bias::After,
            end_bias: Bias::Before,
        }
    );
    assert_eq!(
        active_dec.target,
        ravz_editor::plugins::DecorationTarget::InlineRange {
            block_id: b1,
            start: 17,
            end: 21,
            start_bias: Bias::After,
            end_bias: Bias::Before,
        }
    );
}

#[test]
fn clipboard_slice_codec_roundtrip_plain_text_and_hostile_corpus() {
    let reg = BlockRegistry::with_builtins();
    let plain_in = "First line\nSecond line";
    let slice = slice_from_plain_text(plain_in);
    assert_eq!(slice_to_plain_text(&slice), plain_in);

    let json = encode_slice_json(&slice, &reg).expect("encode slice");
    let decoded = decode_slice_json(&json, &reg, &CodecLimits::default()).expect("decode slice");
    assert_eq!(decoded, slice);

    // Execute hostile clipboard corpus (`tests/security/hostile-inputs/editor-corpus.json`).
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("root")
        .to_path_buf();
    let corpus_raw =
        std::fs::read_to_string(root.join("tests/security/hostile-inputs/editor-corpus.json"))
            .expect("read editor-corpus.json");
    let corpus = parse_json_bounded(&corpus_raw, &CodecLimits::default()).expect("parse corpus");
    let cases = corpus
        .as_object()
        .and_then(|o| o.get("cases"))
        .and_then(|v| v.as_array())
        .expect("cases");
    assert!(cases.len() >= 6);

    for case in cases {
        let obj = case.as_object().expect("case obj");
        let id = obj.get("id").and_then(|v| v.as_str()).expect("id");
        let payload = obj
            .get("payload")
            .and_then(|v| v.as_str())
            .expect("payload");
        let expected_code = obj
            .get("expectedCode")
            .and_then(|v| v.as_str())
            .expect("expectedCode");
        let err = decode_slice_json(payload, &reg, &CodecLimits::default())
            .expect_err("expected hostile payload rejection");
        assert_eq!(err.code(), expected_code, "mismatch on {id}");
    }
}

#[test]
fn hostile_clipboard_corpus_rejects_every_entry_with_exact_code() {
    let reg = BlockRegistry::with_builtins();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("root")
        .to_path_buf();
    let corpus_raw =
        std::fs::read_to_string(root.join("tests/security/hostile-inputs/editor-corpus.json"))
            .expect("read editor-corpus.json");
    let corpus = parse_json_bounded(&corpus_raw, &CodecLimits::default()).expect("parse corpus");
    let cases = corpus
        .as_object()
        .and_then(|o| o.get("cases"))
        .and_then(|v| v.as_array())
        .expect("cases");

    for case in cases {
        let obj = case.as_object().expect("case obj");
        let id = obj.get("id").and_then(|v| v.as_str()).expect("id");
        let payload = obj
            .get("payload")
            .and_then(|v| v.as_str())
            .expect("payload");
        let expected_code = obj
            .get("expectedCode")
            .and_then(|v| v.as_str())
            .expect("expectedCode");
        let err = decode_slice_json(payload, &reg, &CodecLimits::default())
            .expect_err(&format!("hostile case {id} must fail"));
        assert_eq!(err.code(), expected_code, "mismatch on {id}");
    }
}

#[test]
fn commit_sink_replay_pending_revert_prefix_remote_and_deferred_subscribers() {
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(1100, 1);
    let mut initial_doc = Document::with_generator(&mut id_gen);
    let b1 = initial_doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("Start"),
            &reg,
            &mut id_gen,
        )
        .expect("b1");
    let mut replay_doc = initial_doc.clone();

    let sink = RecordingCommitSink::default();
    let mut engine = EditorEngine::new(
        initial_doc,
        BlockRegistry::with_builtins(),
        SeededIdGenerator::new(1101, 2),
        TestClock::new(100),
        EditorConfig::default(),
    )
    .expect("engine");
    engine.set_commit_sink(Some(Box::new(sink.clone())));

    engine
        .set_selection(Selection::Collapsed(TextPosition::new(b1, 5)))
        .expect("end");
    engine
        .dispatch_command(Command::InsertText {
            text: " One".to_owned(),
        })
        .expect("one");
    let tx1 = engine.last_tx_id();
    engine
        .dispatch_command(Command::InsertText {
            text: " Two".to_owned(),
        })
        .expect("two");
    let tx2 = engine.last_tx_id();

    // Replay CommitSink forward_ops onto fresh `replay_doc` -> byte-identical document!
    {
        let mut replay_ids = SeededIdGenerator::new(1101, 2);
        let entries = sink.commits.lock().expect("lock").clone();
        assert_eq!(entries.len(), 2);
        for entry in entries {
            let plan = TransactionPlan::new(entry.forward_ops);
            TransactionExecutor::execute(
                &mut replay_doc,
                &reg,
                &mut replay_ids,
                entry.revision,
                &plan,
            )
            .expect("replay commit");
        }
        assert_eq!(
            encode_document(&replay_doc).expect("replay json"),
            encode_document(engine.document()).expect("live json")
        );
    }

    // Acknowledge tx1, revert unacknowledged tx2 -> removes " Two" while keeping "Start One"!
    engine.acknowledge_pending(&[tx1]);
    let report = engine.revert_pending(&[tx1, tx2]);
    assert_eq!(report.reverted_tx_ids, vec![tx2]);
    assert_eq!(
        engine
            .document()
            .block(b1)
            .expect("b1")
            .content
            .to_plain_text(),
        "Start One"
    );

    // Prefix-atomic apply_remote: 1st tx succeeds, 2nd tx fails -> applied_prefix has length 1!
    let good_remote = TransactionPlan::new(vec![Operation::InsertText {
        block_id: b1,
        offset: 9,
        text: " Remote".to_owned(),
        marks: Default::default(),
    }]);
    let bad_remote = TransactionPlan::new(vec![Operation::DeleteBlock {
        id: BlockId::new(404_404).expect("id"),
        policy: DeletePolicy::Cascade,
    }]);
    let batch_err = engine
        .apply_remote(vec![good_remote, bad_remote])
        .expect_err("2nd remote fails");
    assert_eq!(batch_err.applied_prefix.len(), 1);
    assert_eq!(batch_err.error.code(), "EDT-REMOTE-REJECTED");
    assert_eq!(
        engine
            .document()
            .block(b1)
            .expect("b1")
            .content
            .to_plain_text(),
        "Start One Remote"
    );

    // Deferred subscriber command runs cleanly after notification round in FIFO order!
    struct DeferOnceSubscriber {
        fired: bool,
    }
    impl ChangeSubscriber for DeferOnceSubscriber {
        fn topics(&self) -> SubscriberTopics {
            SubscriberTopics::all()
        }
        fn on_change(&mut self, _cs: &ChangeSet) {}
        fn on_change_with_defer(&mut self, _cs: &ChangeSet, queue: &mut DeferredCommandQueue) {
            if !self.fired {
                self.fired = true;
                queue.defer(Command::InsertText {
                    text: "!".to_owned(),
                });
            }
        }
    }
    engine.subscribe(Box::new(DeferOnceSubscriber { fired: false }));
    let end_off = engine.document().block(b1).expect("b1").content.len_utf8();
    engine
        .set_selection(Selection::Collapsed(TextPosition::new(b1, end_off)))
        .expect("end");
    engine
        .dispatch_command(Command::InsertText {
            text: "?".to_owned(),
        })
        .expect("trigger defer");
    assert_eq!(
        engine
            .document()
            .block(b1)
            .expect("b1")
            .content
            .to_plain_text(),
        "Start One Remote?!"
    );
}
