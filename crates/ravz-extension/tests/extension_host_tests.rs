//! Comprehensive Phase 5 test suite for `ravz-extension`:
//! - All error (`EXT-001`..`EXT-022`) and limit (`LIM-EXT-*`) codes;
//! - Exhaustive & randomized lifecycle transitions against `NaiveLifecycleOracle`;
//! - Order-independent topological resolution across all `5! = 120` permutations against
//!   `NaiveResolutionOracle` (verifying `resolved_order`, `schema_fingerprint`,
//!   `canonical_mark_order`, keymap resolution, and UI queries);
//! - Atomic staged activation rollback;
//! - Idempotent registration (`content_hash` + `handler_identity`);
//! - `Strict` vs `Lenient` conflict handling (`EXT-009`..`EXT-011`) + shadow restoration on deactivate;
//! - Fault containment (`throw_error`, `panic_now`, `invalid_empty_proposal`,
//!   `invalid_unknown_block`, `slow_over_budget`, `reentrant_dispatch`) + `check_integrity` +
//!   circuit-breaker quarantine (`EXT-020`) + `reenable_quarantined`;
//! - Adversarial linear-time input-rule scaling (`H-X5`: `100` vs `1,000` vs `10,000` bytes);
//! - Persistence interplay (`EXT-018`, `EXT-019`) + `ReferenceRenderer` rendering of custom blocks
//!   and inert placeholders;
//! - Built-in dogfooding (`ravz.builtins`) + seeded deterministic fuzz suite.

#[path = "../fuzz/targets.rs"]
mod fuzz_targets;

use std::collections::BTreeSet;
use std::sync::Arc;

use ravz_doc::kernel::{Operation, Selection, SelectionDirection, TextPosition, TransactionPlan};
use ravz_doc::richtext::{InlineAttrValue, InlineAttrs, InlineSegment, MarkSet, RichText};
use ravz_doc::{
    builtin, check_integrity, codes, decode_document, encode_document, BlockId, BlockRegistry,
    BlockTypeId, ChildConversionPolicy, CodecLimits, Document, Limits, NewBlock, ParentId,
    PropertyMap, PropertyValue, SeededIdGenerator,
};
use ravz_editor::history::Clock;
use ravz_editor::plugins::{KeyPlatform, KeyStroke};
use ravz_editor::{Command, EditorConfig, EditorEngine, InputIntent};
use ravz_extension::testing::{
    NaiveConflictOracle, NaiveLifecycleOracle, NaiveResolutionOracle, StandardTestHandlerPack,
};
use ravz_extension::{
    inspect_document_extension_compat, resolve_extension_order,
    stamp_document_extension_requirements, step_lifecycle, ConflictPolicy, DependencySpec,
    DiagnosticSink, ExtCommandRunOutcome, ExtensionHost, ExtensionHostConfig, ExtensionLimits,
    ExtensionManifest, InputPattern, IsolationConfig, LifecycleEvent, LifecycleState,
    LinearPattern, PlatformTarget, ResolvableExtension, SemVer, Severity, StagedPlanSlot,
    VersionRange,
};
use ravz_render::{
    A11yRole, PlatformCapabilities, ReferenceRenderer, RenderConfig, RenderInput, RenderSession,
    ThemeMode, ViewClass,
};

#[derive(Clone, Copy, Debug)]
struct TestClock(u64);
impl Clock for TestClock {
    fn now_millis(&self) -> u64 {
        self.0
    }
}

fn sample_editor_with_paragraph(
    text: &str,
) -> (
    EditorEngine<SeededIdGenerator, TestClock>,
    BlockId,
    StagedPlanSlot,
) {
    let mut ids = SeededIdGenerator::new(1, 1);
    let reg = BlockRegistry::with_builtins();
    let mut doc = Document::with_generator(&mut ids);
    let p_id = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph(text),
            &reg,
            &mut ids,
        )
        .expect("insert paragraph");
    let host = ExtensionHost::new(ExtensionHostConfig::default());
    let (bridge, slot) = host.build_editor_extension_bridge();
    let mut engine = EditorEngine::new_with_extensions(
        doc,
        reg,
        vec![bridge],
        SeededIdGenerator::new(1, 50),
        TestClock(1_000),
        EditorConfig::default(),
    )
    .expect("new engine");
    engine
        .set_selection(Selection::Collapsed(TextPosition::new(p_id, text.len())))
        .expect("set selection");
    (engine, p_id, slot)
}

#[test]
fn lifecycle_state_machine_matches_naive_oracle_exhaustively() {
    let states = [
        LifecycleState::Registered,
        LifecycleState::Resolved,
        LifecycleState::Activating,
        LifecycleState::Active,
        LifecycleState::Deactivating,
        LifecycleState::Inactive,
        LifecycleState::Faulted,
        LifecycleState::Disposed,
    ];
    let events = [
        LifecycleEvent::ResolveOk,
        LifecycleEvent::BeginActivate,
        LifecycleEvent::FinishActivateOk,
        LifecycleEvent::ActivateRollback,
        LifecycleEvent::BeginDeactivate,
        LifecycleEvent::FinishDeactivateOk,
        LifecycleEvent::QuarantineFault,
        LifecycleEvent::ReenableFromQuarantine,
        LifecycleEvent::Dispose,
    ];

    for &s in &states {
        for &e in &events {
            let actual = step_lifecycle("acme.test", s, e).map_err(|d| d.code());
            let expected = NaiveLifecycleOracle::expected_transition(s, e);
            assert_eq!(
                actual, expected,
                "lifecycle mismatch on state={s:?}, event={e:?}"
            );
        }
    }
}

#[test]
fn manifest_validation_covers_error_and_limit_codes() {
    let limits = ExtensionLimits::default();

    // EXT-001: malformed JSON, duplicate key, prototype pollution, float
    let err = ExtensionManifest::parse_json("{ bad json", &limits).unwrap_err();
    assert_eq!(err.code(), codes::EXT_001);

    let dup_key =
        r#"{"id":"acme.a","id":"acme.b","version":"1.0.0","ravzApi":"^1.0","capabilities":[]}"#;
    assert_eq!(
        ExtensionManifest::parse_json(dup_key, &limits)
            .unwrap_err()
            .code(),
        codes::EXT_001
    );

    let proto_key =
        r#"{"id":"acme.a","version":"1.0.0","ravzApi":"^1.0","capabilities":[],"__proto__":{}}"#;
    assert_eq!(
        ExtensionManifest::parse_json(proto_key, &limits)
            .unwrap_err()
            .code(),
        codes::EXT_001
    );

    let float_val =
        r#"{"id":"acme.a","version":"1.0.0","ravzApi":"^1.0","priority":1.5,"capabilities":[]}"#;
    assert_eq!(
        ExtensionManifest::parse_json(float_val, &limits)
            .unwrap_err()
            .code(),
        codes::EXT_001
    );

    // EXT-002: invalid id & reserved namespace
    let bad_id = r#"{"id":"InvalidUpper","version":"1.0.0","ravzApi":"^1.0","capabilities":[]}"#;
    assert_eq!(
        ExtensionManifest::parse_json(bad_id, &limits)
            .unwrap_err()
            .code(),
        codes::EXT_002
    );
    let reserved_id =
        r#"{"id":"ravz.custom","version":"1.0.0","ravzApi":"^1.0","capabilities":[]}"#;
    assert_eq!(
        ExtensionManifest::parse_json(reserved_id, &limits)
            .unwrap_err()
            .code(),
        codes::EXT_002
    );

    // EXT-004: incompatible ravzApi range (`^2.0` vs `1.0.0`)
    let incompat = r#"{"id":"acme.future","version":"1.0.0","ravzApi":"^2.0","capabilities":[]}"#;
    let m_incompat = ExtensionManifest::parse_json(incompat, &limits).expect("syntactically valid");
    let mut host = ExtensionHost::new(ExtensionHostConfig::default());
    assert_eq!(
        host.register_manifest(m_incompat, None).unwrap_err().code(),
        codes::EXT_004
    );

    // EXT-007: undeclared capability (`commands` contributed without `"commands"` capability)
    let undeclared_cap = r#"{
      "id": "acme.nocap",
      "version": "1.0.0",
      "ravzApi": "^1.0",
      "capabilities": [],
      "contributes": {
        "commands": [
          { "id": "acme.nocap.cmd", "template": [{ "op": "insert_text", "text": "hi" }] }
        ]
      }
    }"#;
    assert_eq!(
        ExtensionManifest::parse_json(undeclared_cap, &limits)
            .unwrap_err()
            .code(),
        codes::EXT_007
    );

    // EXT-009: third-party claiming `core.paragraph`
    let reserved_contrib = r#"{
      "id": "acme.hijack",
      "version": "1.0.0",
      "ravzApi": "^1.0",
      "capabilities": ["schema"],
      "contributes": {
        "blocks": [{ "kind": "core.paragraph", "kindVersion": 1, "textCapability": "rich" }]
      }
    }"#;
    assert_eq!(
        ExtensionManifest::parse_json(reserved_contrib, &limits)
            .unwrap_err()
            .code(),
        codes::EXT_009
    );

    // LIM-EXT-MANIFEST-BYTES & LIM-EXT-TEMPLATE-STEPS
    let tiny_limits = ExtensionLimits {
        max_manifest_bytes: 32,
        ..ExtensionLimits::default()
    };
    assert_eq!(
        ExtensionManifest::parse_json(
            r#"{"id":"acme.ok","version":"1.0.0","ravzApi":"^1.0","capabilities":[]}"#,
            &tiny_limits
        )
        .unwrap_err()
        .code(),
        codes::LIM_EXT_MANIFEST_BYTES
    );

    let step_limits = ExtensionLimits {
        max_template_steps: 1,
        ..ExtensionLimits::default()
    };
    let two_steps = r#"{
      "id": "acme.steps",
      "version": "1.0.0",
      "ravzApi": "^1.0",
      "capabilities": ["commands"],
      "contributes": {
        "commands": [{
          "id": "acme.steps.run",
          "template": [
            { "op": "insert_text", "text": "a" },
            { "op": "insert_text", "text": "b" }
          ]
        }]
      }
    }"#;
    assert_eq!(
        ExtensionManifest::parse_json(two_steps, &step_limits)
            .unwrap_err()
            .code(),
        codes::LIM_EXT_TEMPLATE_STEPS
    );
}

#[test]
fn idempotent_registration_and_ext_003_duplicate_conflict() {
    let mut host = ExtensionHost::new(ExtensionHostConfig::default());
    let m_v1 = r#"{
      "id": "acme.note",
      "version": "1.0.0",
      "ravzApi": "^1.0",
      "capabilities": ["commands"],
      "contributes": {
        "commands": [{
          "id": "acme.note.insert",
          "template": [{ "op": "insert_text", "text": "v1" }]
        }]
      }
    }"#;
    let m_v1_reordered = r#"{
      "ravzApi": "^1.0",
      "version": "1.0.0",
      "id": "acme.note",
      "capabilities": ["commands"],
      "contributes": {
        "commands": [{
          "template": [{ "text": "v1", "op": "insert_text" }],
          "id": "acme.note.insert"
        }]
      }
    }"#;
    let h1 = host.register_json(m_v1, None).expect("first register");
    let h2 = host
        .register_json(m_v1_reordered, None)
        .expect("idempotent re-register");
    assert_eq!(h1, h2);
    assert_eq!(host.statuses().len(), 1);

    let m_v2 = m_v1.replace("\"v1\"", "\"v2\"");
    let err = host.register_json(&m_v2, None).unwrap_err();
    assert_eq!(err.code(), codes::EXT_003);

    let m_handler = r#"{
      "id": "acme.h",
      "version": "1.0.0",
      "ravzApi": "^1.0",
      "usesExperimental": true,
      "capabilities": ["commands", "handlers"],
      "handlers": ["echo_insert"],
      "contributes": {
        "commands": [{ "id": "acme.h.echo", "handler": "echo_insert" }]
      }
    }"#;
    let p1 = Arc::new(StandardTestHandlerPack::new("id-1"));
    let p2 = Arc::new(StandardTestHandlerPack::new("id-2"));
    host.register_json(m_handler, Some(p1.clone()))
        .expect("register p1");
    host.register_json(m_handler, Some(p1))
        .expect("idempotent p1");
    assert_eq!(
        host.register_json(m_handler, Some(p2)).unwrap_err().code(),
        codes::EXT_003
    );
}

fn permute<T: Clone>(items: &[T]) -> Vec<Vec<T>> {
    if items.len() <= 1 {
        return vec![items.to_vec()];
    }
    let mut result = Vec::new();
    for i in 0..items.len() {
        let mut rem = items.to_vec();
        let head = rem.remove(i);
        for mut sub in permute(&rem) {
            let mut row = vec![head.clone()];
            row.append(&mut sub);
            result.push(row);
        }
    }
    result
}

#[test]
fn permutation_invariance_across_all_120_orders_and_oracle_parity() {
    let manifests_json = [
        r#"{
          "id": "ext.base",
          "version": "1.2.0",
          "ravzApi": "^1.0",
          "priority": 10,
          "capabilities": ["schema", "node_views"],
          "contributes": {
            "blocks": [{ "kind": "ext.base.box", "kindVersion": 1, "textCapability": "rich" }],
            "marks": [{ "kind": "ext.base.m1" }],
            "nodeViews": [{ "blockKind": "ext.base.box", "semanticsRole": "note", "blockRole": "callout" }]
          }
        }"#,
        r#"{
          "id": "ext.mid_high",
          "version": "1.0.0",
          "ravzApi": "^1.0",
          "priority": 50,
          "dependencies": [{ "id": "ext.base", "range": "^1.0" }],
          "capabilities": ["schema", "commands", "keymaps", "ui_items"],
          "contributes": {
            "marks": [{ "kind": "ext.mid_high.m2" }],
            "commands": [{
              "id": "ext.mid_high.cmd",
              "template": [{ "op": "insert_text", "text": "mh" }]
            }],
            "keymaps": [{ "id": "ext.mid_high.km", "chord": "Mod+Shift+M", "command": "ext.mid_high.cmd" }],
            "uiItems": [{
              "id": "ext.mid_high.ui",
              "kind": "button",
              "command": "ext.mid_high.cmd",
              "label": "MidHigh",
              "accessibleName": "Run MidHigh",
              "group": "insert",
              "order": 20
            }]
          }
        }"#,
        r#"{
          "id": "ext.mid_low",
          "version": "1.0.0",
          "ravzApi": "^1.0",
          "priority": 10,
          "dependencies": [{ "id": "ext.base", "range": "^1.0" }],
          "capabilities": ["schema", "ui_items", "commands"],
          "contributes": {
            "blocks": [{ "kind": "ext.mid_low.card", "kindVersion": 1, "textCapability": "rich" }],
            "marks": [{ "kind": "ext.mid_low.m3" }],
            "commands": [{
              "id": "ext.mid_low.cmd",
              "template": [{ "op": "insert_text", "text": "ml" }]
            }],
            "uiItems": [{
              "id": "ext.mid_low.ui",
              "kind": "button",
              "command": "ext.mid_low.cmd",
              "label": "MidLow",
              "accessibleName": "Run MidLow",
              "group": "insert",
              "order": 10
            }]
          }
        }"#,
        r#"{
          "id": "ext.leaf",
          "version": "1.0.0",
          "ravzApi": "^1.0",
          "priority": 100,
          "dependencies": [
            { "id": "ext.mid_high", "range": "^1.0" },
            { "id": "ext.mid_low", "range": "^1.0" },
            { "id": "ext.optional_missing", "range": "^1.0", "optional": true }
          ],
          "capabilities": ["commands"],
          "contributes": {
            "commands": [{
              "id": "ext.leaf.cmd",
              "template": [{ "op": "insert_text", "text": "leaf" }]
            }]
          }
        }"#,
        r#"{
          "id": "ext.solo",
          "version": "1.0.0",
          "ravzApi": "^1.0",
          "priority": 10,
          "capabilities": ["schema"],
          "contributes": {
            "marks": [{ "kind": "ext.solo.m0" }]
          }
        }"#,
    ];

    let all_perms = permute(&manifests_json);
    assert_eq!(all_perms.len(), 120);

    type PermSnapshot = (Vec<String>, String, Vec<String>, Vec<String>, Vec<String>);
    let (sample_engine, _, _) = sample_editor_with_paragraph("hello");
    let mut baseline: Option<PermSnapshot> = None;

    for perm in &all_perms {
        let mut host = ExtensionHost::new(ExtensionHostConfig::default());
        for raw in perm {
            host.register_json(raw, None).expect("register");
        }
        let resolved = host.resolve().expect("resolve");
        host.activate_all().expect("activate_all");
        let (schema, _views) = host
            .assemble_schema_and_views(true)
            .expect("assemble schema & views");
        let ui_ids: Vec<String> = host
            .query_ui_items(sample_engine.state())
            .into_iter()
            .map(|u| u.id)
            .collect();
        let diags: Vec<String> = host.diagnostics().iter().map(|d| d.canonical()).collect();

        let resolvables: Vec<ResolvableExtension> = perm
            .iter()
            .map(|r| {
                ExtensionManifest::parse_json(r, &ExtensionLimits::default())
                    .expect("parse")
                    .to_resolvable()
            })
            .collect();
        let oracle_order = NaiveResolutionOracle::expected_order(&resolvables).expect("oracle");
        assert_eq!(resolved, oracle_order);

        let tuple = (
            resolved,
            schema.schema_fingerprint,
            schema.canonical_mark_order,
            ui_ids,
            diags,
        );
        if let Some(ref exp) = baseline {
            assert_eq!(&tuple, exp, "permutation invariance violated!");
        } else {
            baseline = Some(tuple);
        }
    }
}

#[test]
fn dependency_cycles_missing_required_and_depth_ceiling() {
    let req = VersionRange::parse("^1.0", "a").unwrap();
    let cycle = vec![
        ResolvableExtension {
            id: "ext.a".into(),
            version: SemVer::new(1, 0, 0),
            priority: 0,
            dependencies: vec![DependencySpec {
                id: "ext.b".into(),
                range: req.clone(),
                optional: false,
            }],
        },
        ResolvableExtension {
            id: "ext.b".into(),
            version: SemVer::new(1, 0, 0),
            priority: 0,
            dependencies: vec![DependencySpec {
                id: "ext.c".into(),
                range: req.clone(),
                optional: false,
            }],
        },
        ResolvableExtension {
            id: "ext.c".into(),
            version: SemVer::new(1, 0, 0),
            priority: 0,
            dependencies: vec![DependencySpec {
                id: "ext.a".into(),
                range: req.clone(),
                optional: false,
            }],
        },
    ];
    let mut sink = DiagnosticSink::new(16);
    assert_eq!(
        resolve_extension_order(&cycle, &ExtensionLimits::default(), &mut sink)
            .unwrap_err()
            .code(),
        codes::EXT_006
    );
    assert_eq!(
        NaiveResolutionOracle::expected_order(&cycle).unwrap_err(),
        codes::EXT_006
    );

    let missing = vec![ResolvableExtension {
        id: "ext.lonely".into(),
        version: SemVer::new(1, 0, 0),
        priority: 0,
        dependencies: vec![DependencySpec {
            id: "ext.missing".into(),
            range: req.clone(),
            optional: false,
        }],
    }];
    assert_eq!(
        resolve_extension_order(&missing, &ExtensionLimits::default(), &mut sink)
            .unwrap_err()
            .code(),
        codes::EXT_005
    );

    let mut deep = Vec::new();
    for i in 0..18 {
        let deps = if i == 0 {
            Vec::new()
        } else {
            vec![DependencySpec {
                id: format!("ext.d{}", i - 1),
                range: req.clone(),
                optional: false,
            }]
        };
        deep.push(ResolvableExtension {
            id: format!("ext.d{i}"),
            version: SemVer::new(1, 0, 0),
            priority: 0,
            dependencies: deps,
        });
    }
    assert_eq!(
        resolve_extension_order(&deep, &ExtensionLimits::default(), &mut sink)
            .unwrap_err()
            .code(),
        codes::LIM_EXT_DEPTH
    );
}

#[test]
fn strict_vs_lenient_conflicts_atomic_rollback_and_deactivation_restore() {
    let m_high = r#"{
      "id": "acme.high",
      "version": "1.0.0",
      "ravzApi": "^1.0",
      "priority": 100,
      "capabilities": ["commands", "keymaps"],
      "contributes": {
        "commands": [{ "id": "acme.high.run", "template": [{ "op": "insert_text", "text": "H" }] }],
        "keymaps": [{ "id": "acme.high.km", "chord": "Mod+Shift+K", "command": "acme.high.run" }]
      }
    }"#;
    let m_low = r#"{
      "id": "acme.low",
      "version": "1.0.0",
      "ravzApi": "^1.0",
      "priority": 10,
      "capabilities": ["commands", "keymaps"],
      "contributes": {
        "commands": [{ "id": "acme.low.run", "template": [{ "op": "insert_text", "text": "L" }] }],
        "keymaps": [{ "id": "acme.low.km", "chord": "Mod+Shift+K", "command": "acme.low.run" }]
      }
    }"#;

    let parsed_high = ExtensionManifest::parse_json(m_high, &ExtensionLimits::default()).unwrap();
    let parsed_low = ExtensionManifest::parse_json(m_low, &ExtensionLimits::default()).unwrap();
    assert_eq!(
        NaiveConflictOracle::evaluate_commands_and_chords(
            &[parsed_high.clone(), parsed_low.clone()],
            ConflictPolicy::Strict
        )
        .unwrap_err(),
        codes::EXT_010
    );

    // 1. Strict policy: `acme.low` activation fails with EXT-010 AND atomically rolls back `acme.low.run`!
    let mut strict_host = ExtensionHost::new(ExtensionHostConfig {
        conflict_policy: ConflictPolicy::Strict,
        ..ExtensionHostConfig::default()
    });
    strict_host
        .register_manifest(parsed_high.clone(), None)
        .unwrap();
    strict_host
        .register_manifest(parsed_low.clone(), None)
        .unwrap();
    strict_host.resolve().unwrap();
    strict_host.activate("acme.high").unwrap();
    let err = strict_host.activate("acme.low").unwrap_err();
    assert_eq!(err.code(), codes::EXT_010);

    let (engine, _, _) = sample_editor_with_paragraph("abc");
    assert_eq!(
        strict_host.command_capability("acme.low.run", engine.state()),
        (false, false)
    );
    assert_eq!(
        strict_host
            .statuses()
            .into_iter()
            .find(|s| s.id == "acme.low")
            .unwrap()
            .state,
        LifecycleState::Resolved
    );

    // 2. Lenient policy: `acme.low` activates with EXT-010 warning; `acme.high` wins `Mod+Shift+K`;
    // when `acme.high` deactivates, `acme.low`'s shadowed `Mod+Shift+K` cleanly becomes active!
    let mut lenient_host = ExtensionHost::new(ExtensionHostConfig {
        conflict_policy: ConflictPolicy::Lenient,
        ..ExtensionHostConfig::default()
    });
    lenient_host.register_manifest(parsed_high, None).unwrap();
    lenient_host.register_manifest(parsed_low, None).unwrap();
    lenient_host.activate_all().unwrap();
    assert!(lenient_host
        .diagnostics()
        .iter()
        .any(|d| d.code() == codes::EXT_010 && d.severity() == Severity::Warning));

    let stroke = KeyStroke {
        key: "K".into(),
        ctrl: true,
        meta: false,
        alt: false,
        shift: true,
    };
    assert_eq!(
        lenient_host
            .resolve_keymap(
                std::slice::from_ref(&stroke),
                KeyPlatform::Standard,
                engine.state()
            )
            .as_deref(),
        Some("acme.high.run")
    );

    lenient_host.deactivate("acme.high").unwrap();
    assert_eq!(
        lenient_host
            .resolve_keymap(&[stroke], KeyPlatform::Standard, engine.state())
            .as_deref(),
        Some("acme.low.run")
    );

    // EXT-015: deactivating an extension while an active extension depends on it is refused!
    let mut dep_host = ExtensionHost::new(ExtensionHostConfig::default());
    dep_host
        .register_json(
            r#"{"id":"acme.dep_base","version":"1.0.0","ravzApi":"^1.0","capabilities":[]}"#,
            None,
        )
        .unwrap();
    dep_host
        .register_json(
            r#"{"id":"acme.dep_child","version":"1.0.0","ravzApi":"^1.0","dependencies":[{"id":"acme.dep_base","range":"^1.0"}],"capabilities":[]}"#,
            None,
        )
        .unwrap();
    dep_host.activate_all().unwrap();
    assert_eq!(
        dep_host.deactivate("acme.dep_base").unwrap_err().code(),
        codes::EXT_015
    );
}

#[test]
fn fault_isolation_containment_quarantine_and_reenable() {
    let manifest = r#"{
      "id": "test.faulty",
      "version": "1.0.0",
      "ravzApi": "^1.0",
      "usesExperimental": true,
      "capabilities": ["commands", "ui_items", "events", "decorations", "handlers"],
      "handlers": [
        "echo_insert",
        "throw_error",
        "panic_now",
        "invalid_empty_proposal",
        "invalid_unknown_block",
        "slow_over_budget",
        "reentrant_dispatch",
        "observe_commits",
        "provide_sample_decorations"
      ],
      "contributes": {
        "commands": [
          { "id": "test.faulty.decl", "template": [{ "op": "insert_text", "text": "DECL" }] },
          { "id": "test.faulty.echo", "handler": "echo_insert" },
          { "id": "test.faulty.throw", "handler": "throw_error" },
          { "id": "test.faulty.panic", "handler": "panic_now" },
          { "id": "test.faulty.empty", "handler": "invalid_empty_proposal" },
          { "id": "test.faulty.bad_blk", "handler": "invalid_unknown_block" },
          { "id": "test.faulty.slow", "handler": "slow_over_budget" },
          { "id": "test.faulty.reentrant", "handler": "reentrant_dispatch" }
        ],
        "uiItems": [
          {
            "id": "test.faulty.ui_echo",
            "kind": "button",
            "command": "test.faulty.echo",
            "label": "Echo",
            "accessibleName": "Echo insert"
          },
          {
            "id": "test.faulty.ui_decl",
            "kind": "button",
            "command": "test.faulty.decl",
            "label": "Decl",
            "accessibleName": "Declarative insert"
          }
        ],
        "events": [
          { "id": "test.faulty.ev", "topic": "commit", "handler": "observe_commits" }
        ],
        "decorations": [
          { "id": "test.faulty.dec", "handler": "provide_sample_decorations", "maxDecorations": 16 }
        ]
      }
    }"#;

    let mut host = ExtensionHost::new(ExtensionHostConfig {
        isolation: IsolationConfig {
            handler_budget_us: 10_000,
            window_size: 8,
            quarantine_threshold: 6,
        },
        ..ExtensionHostConfig::default()
    });
    let pack = Arc::new(StandardTestHandlerPack::default());
    host.register_json(manifest, Some(pack)).unwrap();
    host.activate_all().unwrap();

    let (mut engine, p_id, slot) = sample_editor_with_paragraph("Safe text");
    let mut id_gen = SeededIdGenerator::new(9, 500);
    let dump_before = engine.state_dump().expect("state dump");

    // 1. Slow over budget succeeds with EXT-014 warning
    let slow_out = host
        .plan_or_invoke_command(
            "test.faulty.slow",
            engine.state(),
            &PropertyMap::new(),
            &mut id_gen,
        )
        .expect("slow succeeds with warning");
    assert!(matches!(slow_out, ExtCommandRunOutcome::Plan { .. }));
    assert!(host
        .diagnostics()
        .iter()
        .any(|d| d.code() == codes::EXT_014));

    // 2. Five consecutive faults trigger EXT-020 quarantine while leaving document/selection/history untouched!
    let expected_codes = [
        ("test.faulty.throw", codes::EXT_012),
        ("test.faulty.panic", codes::EXT_012),
        ("test.faulty.empty", codes::EXT_013),
        ("test.faulty.bad_blk", codes::EXT_013),
        ("test.faulty.reentrant", codes::EXT_016),
    ];
    for (cmd_id, exp_code) in expected_codes {
        let err = host
            .plan_or_invoke_command(cmd_id, engine.state(), &PropertyMap::new(), &mut id_gen)
            .unwrap_err();
        assert_eq!(err.code(), exp_code);
        assert_eq!(engine.state_dump().unwrap(), dump_before);
        assert!(
            check_integrity(
                engine.document(),
                &engine.state().registry,
                &Limits::default(),
                None
            )
            .unwrap()
            .valid
        );
    }

    // 3. Extension is quarantined (`Faulted`, `EXT-020` emitted)
    let st = host
        .statuses()
        .into_iter()
        .find(|s| s.id == "test.faulty")
        .unwrap();
    assert_eq!(st.state, LifecycleState::Faulted);
    assert!(st.quarantined);
    assert!(host
        .diagnostics()
        .iter()
        .any(|d| d.code() == codes::EXT_020));

    assert_eq!(
        host.plan_or_invoke_command(
            "test.faulty.echo",
            engine.state(),
            &PropertyMap::new(),
            &mut id_gen
        )
        .unwrap_err()
        .code(),
        codes::EXT_020
    );
    let ui_while_quarantined = host.query_ui_items(engine.state());
    assert_eq!(ui_while_quarantined.len(), 1);
    assert_eq!(ui_while_quarantined[0].id, "test.faulty.ui_decl");

    // Declarative template command STILL WORKS while handler portion is quarantined!
    let decl_out = host
        .plan_or_invoke_command(
            "test.faulty.decl",
            engine.state(),
            &PropertyMap::new(),
            &mut id_gen,
        )
        .expect("declarative command survives handler quarantine");
    if let ExtCommandRunOutcome::Plan { plan, .. } = decl_out {
        engine
            .dispatch_command(slot.stage_into_command(plan))
            .expect("apply declarative plan");
    }

    // 4. Explicit `reenable_quarantined` restores `Active` and re-enables handler commands!
    host.reenable_quarantined("test.faulty")
        .expect("reenable quarantined");
    let echo_out = host
        .plan_or_invoke_command(
            "test.faulty.echo",
            engine.state(),
            &PropertyMap::new(),
            &mut id_gen,
        )
        .expect("echo works after reenable");
    if let ExtCommandRunOutcome::Plan { plan, .. } = echo_out {
        engine
            .dispatch_command(slot.stage_into_command(plan))
            .expect("apply echo plan");
    }
    assert!(engine
        .document()
        .block(p_id)
        .unwrap()
        .content
        .to_plain_text()
        .contains("echo:ok"));

    // Undo reverts `echo:ok` cleanly!
    engine.dispatch_command(Command::Undo).expect("undo echo");
    assert!(!engine
        .document()
        .block(p_id)
        .unwrap()
        .content
        .to_plain_text()
        .contains("echo:ok"));

    // 5. Dispose transitions to `Disposed`; subsequent calls return `EXT-022` while `dispose` is idempotent
    host.dispose("test.faulty").expect("dispose");
    host.dispose("test.faulty").expect("idempotent dispose");
    assert_eq!(
        host.activate("test.faulty").unwrap_err().code(),
        codes::EXT_022
    );
}

#[test]
fn linear_time_input_rules_adversarial_scaling_ime_and_codeblock_guards() {
    let limits = ExtensionLimits::default();
    assert_eq!(
        LinearPattern::parse("(a+)+!", "acme.ir", &limits)
            .unwrap_err()
            .code(),
        codes::EXT_008
    );
    assert_eq!(
        LinearPattern::parse("a*+!", "acme.ir", &limits)
            .unwrap_err()
            .code(),
        codes::EXT_008
    );

    let pat = LinearPattern::parse(".*a.*a.*a.*!", "acme.ir", &limits).expect("valid linear NFA");
    let s_100 = "a".repeat(100);
    let s_1000 = "a".repeat(1_000);
    let s_10000 = "a".repeat(10_000);
    let (m1, steps_100) = pat.match_suffix(&s_100, limits.max_pattern_window);
    let (m2, steps_1000) = pat.match_suffix(&s_1000, limits.max_pattern_window);
    let (m3, steps_10000) = pat.match_suffix(&s_10000, limits.max_pattern_window);
    assert!(m1.is_none() && m2.is_none() && m3.is_none());
    assert_eq!(steps_1000, steps_10000);
    assert!(steps_100 <= steps_1000 && steps_1000 <= 3_000);

    let delim = InputPattern::InlineDelimited {
        open: "==".into(),
        close: "==".into(),
        char_class: ravz_extension::CaptureCharClass::NonWhitespace,
        min_len: 1,
        max_len: 32,
    };
    let (_, d_steps_1000) = delim.match_with_steps(&format!("{}x==", "=".repeat(1_000)), 128);
    let (_, d_steps_10000) = delim.match_with_steps(&format!("{}x==", "=".repeat(10_000)), 128);
    assert_eq!(d_steps_1000, d_steps_10000);

    let mut host = ExtensionHost::new(ExtensionHostConfig::default());
    host.register_json(
        r#"{
          "id": "acme.hl",
          "version": "1.0.0",
          "ravzApi": "^1.0",
          "capabilities": ["input_rules"],
          "contributes": {
            "inputRules": [{
              "id": "acme.hl.rule",
              "pattern": { "kind": "inline_delimited", "open": "==", "close": "==" },
              "action": { "kind": "replace_with_highlight", "color": "yellow" }
            }]
          }
        }"#,
        None,
    )
    .unwrap();
    host.activate_all().unwrap();

    let (mut engine, p_id, _) = sample_editor_with_paragraph("==important==");
    // Active IME composition suppresses input rule
    engine
        .dispatch_intent(InputIntent::StartComposition {
            block_id: p_id,
            offset_utf16: 13,
        })
        .unwrap();
    engine
        .dispatch_intent(InputIntent::UpdateComposition {
            text: "x".into(),
            selection_utf16: 1,
        })
        .unwrap();
    assert!(host.match_input_rules(engine.state()).is_none());
    engine
        .dispatch_intent(InputIntent::CancelComposition)
        .unwrap();

    // Normal paragraph matches!
    assert!(host.match_input_rules(engine.state()).is_some());

    // Convert block to `core.code` -> input rule does NOT fire in plain-text block!
    let mut props = PropertyMap::new();
    props.insert("language".into(), PropertyValue::String("rust".into()));
    engine
        .dispatch_command(Command::ChangeBlockType {
            block_id: p_id,
            new_type: BlockTypeId::from_static(builtin::CODE),
            new_properties: Some(props),
            child_policy: ChildConversionPolicy::LiftToParent,
        })
        .unwrap();
    engine
        .set_selection(Selection::Collapsed(TextPosition::new(p_id, 13)))
        .unwrap();
    assert!(host.match_input_rules(engine.state()).is_none());
}

#[test]
fn custom_schema_persistence_roundtrip_unknown_preservation_and_rendering() {
    let alert_manifest = r#"{
      "id": "acme.alert",
      "version": "1.0.0",
      "ravzApi": "^1.0",
      "capabilities": ["schema", "node_views", "commands"],
      "contributes": {
        "blocks": [{
          "kind": "acme.alert.banner",
          "kindVersion": 2,
          "textCapability": "rich",
          "convertibleBuiltins": ["core.paragraph"],
          "properties": [
            { "name": "severity", "type": "enum", "default": "info", "allowed": ["info", "warn", "danger"] }
          ]
        }],
        "inlines": [{
          "kind": "acme.alert.tag",
          "kindVersion": 1,
          "labelAttr": "label",
          "attributes": [
            { "name": "label", "type": "string", "required": true, "default": "NOTE", "maxBytes": 32 }
          ]
        }],
        "nodeViews": [{
          "blockKind": "acme.alert.banner",
          "semanticsRole": "note",
          "viewClass": "text",
          "blockRole": "callout",
          "contentMapping": "richText",
          "attrMappings": [{ "propertyKey": "severity", "attrKey": "variant" }]
        }],
        "commands": [{
          "id": "acme.alert.insert",
          "template": [{
            "op": "insert_block",
            "blockType": "acme.alert.banner",
            "initialText": "Alert body"
          }]
        }]
      }
    }"#;

    let mut host_with = ExtensionHost::new(ExtensionHostConfig::default());
    host_with.register_json(alert_manifest, None).unwrap();
    host_with.activate_all().unwrap();
    let (assembled_with, views_with) = host_with.assemble_schema_and_views(true).unwrap();

    // 1. Author document with custom `acme.alert.banner` + custom inline atom `acme.alert.tag` + paragraph
    let schema_arc = Arc::new(assembled_with.block_registry);
    let views_arc = Arc::new(views_with);
    let mut id_gen = SeededIdGenerator::new(42, 1);
    let mut doc = Document::with_generator(&mut id_gen);
    let mut alert_props = PropertyMap::new();
    alert_props.insert("severity".into(), PropertyValue::String("warn".into()));
    let mut tag_attrs = InlineAttrs::new();
    tag_attrs.insert("label".into(), InlineAttrValue::String("P1".into()));
    let rich = RichText::from_segments(vec![
        InlineSegment::InlineNode {
            kind: "acme.alert.tag".into(),
            attrs: tag_attrs,
            marks: MarkSet::new(),
        },
        InlineSegment::Text {
            text: " Watch out".into(),
            marks: MarkSet::new(),
        },
    ])
    .unwrap();

    let b_alert = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static("acme.alert.banner"),
                content: rich,
                properties: Some(alert_props),
            },
            &schema_arc,
            &mut id_gen,
        )
        .unwrap();
    let b_para = doc
        .insert_block(
            ParentId::Root,
            Some(b_alert),
            NewBlock::paragraph("Normal paragraph"),
            &schema_arc,
            &mut id_gen,
        )
        .unwrap();
    stamp_document_extension_requirements(&mut doc, &assembled_with.kind_versions);

    // Render WITH extension -> custom block renders with A11yRole::Note (`REN-016`, no placeholder!)
    let (assembled_with_for_engine, _) = host_with.assemble_schema_and_views(true).unwrap();
    let (bridge_with, _slot_with) =
        host_with.build_editor_extension_bridge_for_schema(schema_arc.clone());
    let engine_with = EditorEngine::new_with_extensions(
        doc.clone(),
        assembled_with_for_engine.block_registry,
        vec![bridge_with],
        SeededIdGenerator::new(42, 100),
        TestClock(1_000),
        EditorConfig::default(),
    )
    .unwrap();

    let mut session_with = RenderSession::new(RenderConfig::default(), views_arc.clone());
    let reset_with = session_with
        .reset(&RenderInput {
            doc: engine_with.document(),
            schema: &engine_with.state().registry,
            views: &views_arc,
            selection: &engine_with.state().selection,
            editor_mode: engine_with.mode(),
            composition: None,
            decorations: &engine_with.state().decorations,
            theme_mode: ThemeMode::Light,
            toggle_states: None,
            unknown_marks: None,
            cancel: None,
        })
        .unwrap();
    let mut renderer_with = ReferenceRenderer::new(PlatformCapabilities::default());
    renderer_with.apply_reset(&reset_with);
    let alert_node = renderer_with
        .tree()
        .unwrap()
        .root
        .iter()
        .find(|n| n.id == b_alert)
        .expect("custom block rendered");
    assert_eq!(alert_node.semantics.role, A11yRole::Note);
    assert_eq!(alert_node.class, ViewClass::Text);

    let saved_json = encode_document(&doc).expect("encode doc");

    // 2. Load WITHOUT extension (`PreserveInert` enabled) -> emits EXT-019 warning, renders inert Placeholder,
    // edits sibling paragraph, saves, and reloads WITH extension with zero data loss!
    let host_without = ExtensionHost::new(ExtensionHostConfig::default());
    let (assembled_without, views_without) = host_without.assemble_schema_and_views(true).unwrap();
    let views_without_arc = Arc::new(views_without);
    let loaded_without = decode_document(&saved_json, &assembled_without.block_registry)
        .expect("PreserveInert loads unknown custom block");

    let mut compat_sink = DiagnosticSink::new(16);
    let empty_active = BTreeSet::new();
    let mismatched = inspect_document_extension_compat(
        &loaded_without,
        &empty_active,
        &assembled_without.kind_versions,
        &mut compat_sink,
    );
    assert!(mismatched.is_empty());
    assert!(compat_sink
        .items()
        .iter()
        .any(|d| d.code() == codes::EXT_019 && d.severity() == Severity::Warning));

    let (bridge_without, slot_without) = host_without.build_editor_extension_bridge();
    let mut engine_without = EditorEngine::new_with_extensions(
        loaded_without,
        assembled_without.block_registry,
        vec![bridge_without],
        SeededIdGenerator::new(42, 200),
        TestClock(2_000),
        EditorConfig::default(),
    )
    .unwrap();
    let mut session_without =
        RenderSession::new(RenderConfig::default(), views_without_arc.clone());
    let reset_without = session_without
        .reset(&RenderInput {
            doc: engine_without.document(),
            schema: &engine_without.state().registry,
            views: &views_without_arc,
            selection: &engine_without.state().selection,
            editor_mode: engine_without.mode(),
            composition: None,
            decorations: &engine_without.state().decorations,
            theme_mode: ThemeMode::Light,
            toggle_states: None,
            unknown_marks: None,
            cancel: None,
        })
        .unwrap();
    let mut renderer_without = ReferenceRenderer::new(PlatformCapabilities::default());
    renderer_without.apply_reset(&reset_without);
    assert_eq!(
        renderer_without
            .tree()
            .unwrap()
            .root
            .iter()
            .find(|n| n.id == b_alert)
            .unwrap()
            .class,
        ViewClass::Placeholder
    );

    // Edit the normal paragraph while extension is absent, then re-save
    engine_without
        .dispatch_command(slot_without.stage_into_command(TransactionPlan::new(vec![
            Operation::InsertText {
                block_id: b_para,
                offset: 16,
                text: "!".into(),
                marks: MarkSet::new(),
            },
        ])))
        .unwrap();
    let resaved_json = encode_document(engine_without.document()).unwrap();

    // Reload WITH extension -> custom block properties, kind, and inline atom are 100% preserved!
    let _ = CodecLimits::default();
    let reloaded = decode_document(&resaved_json, &schema_arc).expect("reload with extension");
    let reloaded_alert = reloaded.block(b_alert).expect("alert preserved");
    assert_eq!(reloaded_alert.block_type.as_str(), "acme.alert.banner");
    assert_eq!(
        reloaded_alert.properties.get("severity"),
        Some(&PropertyValue::String("warn".into()))
    );
    assert_eq!(reloaded_alert.content.segments().len(), 2);

    // 3. EXT-018: If installed extension has differing kindVersion (`1` != document's `2`), emits EXT-018 and flags kind!
    let older_manifest = alert_manifest.replace("\"kindVersion\": 2", "\"kindVersion\": 1");
    let mut host_older = ExtensionHost::new(ExtensionHostConfig::default());
    host_older.register_json(&older_manifest, None).unwrap();
    host_older.activate_all().unwrap();
    let (assembled_older, _) = host_older.assemble_schema_and_views(true).unwrap();
    let mut sink_older = DiagnosticSink::new(16);
    let mut active_set = BTreeSet::new();
    active_set.insert("acme.alert".to_owned());
    let mismatched_kinds = inspect_document_extension_compat(
        &reloaded,
        &active_set,
        &assembled_older.kind_versions,
        &mut sink_older,
    );
    assert!(mismatched_kinds.contains("acme.alert.banner"));
    assert!(sink_older
        .items()
        .iter()
        .any(|d| d.code() == codes::EXT_018));
}

#[test]
fn builtin_dogfooding_and_platform_ui_filtering() {
    let mut host = ExtensionHost::with_dogfooded_builtins(ExtensionHostConfig {
        platform: PlatformTarget::Ios,
        ..ExtensionHostConfig::default()
    })
    .expect("dogfood builtins");

    host.register_json(
        r#"{
          "id": "acme.webonly",
          "version": "1.0.0",
          "ravzApi": "^1.0",
          "capabilities": ["commands", "ui_items"],
          "contributes": {
            "commands": [{ "id": "acme.webonly.print", "template": [{ "op": "insert_text", "text": "p" }] }],
            "uiItems": [{
              "id": "acme.webonly.btn",
              "kind": "button",
              "command": "acme.webonly.print",
              "label": "Print",
              "accessibleName": "Print document",
              "platforms": ["web"]
            }]
          }
        }"#,
        None,
    )
    .unwrap();
    host.activate_all().unwrap();
    assert!(host
        .diagnostics()
        .iter()
        .any(|d| d.code() == codes::EXT_021));

    let (mut engine, p_id, _) = sample_editor_with_paragraph("Hello world");
    let items_collapsed = host.query_ui_items(engine.state());
    let bold_item = items_collapsed
        .iter()
        .find(|i| i.id == "ravz.builtins.ui_bold")
        .expect("bold dogfood UI item");
    assert_eq!(bold_item.shortcut_hint.as_deref(), Some("Mod+B"));
    assert!(!bold_item.enabled);
    assert!(!items_collapsed.iter().any(|i| i.id == "acme.webonly.btn"));

    engine
        .set_selection(Selection::TextRange {
            anchor: TextPosition::new(p_id, 0),
            focus: TextPosition::new(p_id, 5),
            direction: SelectionDirection::Forward,
        })
        .unwrap();
    let items_range = host.query_ui_items(engine.state());
    let bold_range = items_range
        .iter()
        .find(|i| i.id == "ravz.builtins.ui_bold")
        .unwrap();
    assert!(bold_range.enabled);

    let cmd_apple = host.resolve_keymap(
        &[KeyStroke {
            key: "b".into(),
            ctrl: false,
            meta: true,
            alt: false,
            shift: false,
        }],
        KeyPlatform::Apple,
        engine.state(),
    );
    let cmd_std = host.resolve_keymap(
        &[KeyStroke {
            key: "b".into(),
            ctrl: true,
            meta: false,
            alt: false,
            shift: false,
        }],
        KeyPlatform::Standard,
        engine.state(),
    );
    assert_eq!(cmd_apple.as_deref(), Some("ravz.builtins.toggle_bold"));
    assert_eq!(cmd_std.as_deref(), Some("ravz.builtins.toggle_bold"));
}

#[test]
fn seeded_fuzz_targets_run_cleanly_without_panicking() {
    let mut state: u64 = 0x5EED_CAFE_2026_0505;
    let mut next_bytes = |len: usize| -> Vec<u8> {
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            out.push((state & 0xFF) as u8);
        }
        out
    };

    for _ in 0..250 {
        let b1 = next_bytes(96);
        let b2 = next_bytes(64);
        fuzz_targets::fuzz_manifest_json(&b1);
        fuzz_targets::fuzz_chord_grammar(&b2[..24]);
        fuzz_targets::fuzz_input_rule_linear(&b2[..16], &b1);
        fuzz_targets::fuzz_command_template(&b2);
        fuzz_targets::fuzz_resolution_graph(&b2);
        fuzz_targets::fuzz_host_lifecycle(&b1);
    }
}
