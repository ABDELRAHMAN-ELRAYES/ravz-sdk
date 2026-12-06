//! Pure-`std` deterministic fuzz targets for `ravz-extension` (`Phase 5 §19.1`).
//!
//! Six fuzz entry points exercise hostile byte slices without external crates:
//! 1. `fuzz_manifest_json`: arbitrary manifest bytes into `ExtensionManifest::parse_json`;
//! 2. `fuzz_chord_grammar`: arbitrary chord strings into `ChordSequence::parse`;
//! 3. `fuzz_input_rule_linear`: arbitrary pattern + adversarial text into `LinearPattern`;
//! 4. `fuzz_command_template`: arbitrary args into template execution against a live document;
//! 5. `fuzz_resolution_graph`: arbitrary synthetic dependency graphs into `resolve_extension_order`;
//! 6. `fuzz_host_lifecycle`: arbitrary register/resolve/activate/deactivate/dispose sequences.
//!
//! Note: Nightly `cargo-fuzz` / libFuzzer is not installed on this offline Linux host; these
//! entry points are exercised deterministically in CI via seeded PRNG corpora in
//! `tests/extension_host_tests.rs`.

use ravz_doc::{
    check_integrity, BlockRegistry, BlockTypeId, Document, Limits, NewBlock, ParentId, PropertyMap,
    PropertyValue, SeededIdGenerator,
};
use ravz_editor::history::Clock;
use ravz_editor::{EditorConfig, EditorEngine};
use ravz_extension::{
    resolve_extension_order, ChordSequence, CommandTemplate, DependencySpec, DiagnosticSink,
    ExtensionHost, ExtensionHostConfig, ExtensionLimits, ExtensionManifest, InsertRelativePos,
    LinearPattern, ResolvableExtension, SemVer, TemplateStep, ValueExpr, VersionRange,
};

#[derive(Clone, Copy, Debug)]
struct FixedClock;
impl Clock for FixedClock {
    fn now_millis(&self) -> u64 {
        1_000
    }
}

pub fn fuzz_manifest_json(bytes: &[u8]) {
    if let Ok(s) = std::str::from_utf8(bytes) {
        let limits = ExtensionLimits::default();
        let _ = ExtensionManifest::parse_json(s, &limits);
    }
}

pub fn fuzz_chord_grammar(bytes: &[u8]) {
    if let Ok(s) = std::str::from_utf8(bytes) {
        let _ = ChordSequence::parse(s, "fuzz.ext");
    }
}

pub fn fuzz_input_rule_linear(pat_bytes: &[u8], text_bytes: &[u8]) {
    if let (Ok(p), Ok(t)) = (
        std::str::from_utf8(pat_bytes),
        std::str::from_utf8(text_bytes),
    ) {
        let limits = ExtensionLimits::default();
        if let Ok(compiled) = LinearPattern::parse(p, "fuzz.ext", &limits) {
            let (_m, steps) = compiled.match_suffix(t, limits.max_pattern_window);
            assert!(steps <= 9_000, "non-linear step count detected: {steps}");
        }
    }
}

pub fn fuzz_command_template(seed: &[u8]) {
    let text = String::from_utf8_lossy(seed).into_owned();
    let mut id_gen = SeededIdGenerator::new(1, 1);
    let reg = BlockRegistry::with_builtins();
    let mut doc = Document::with_generator(&mut id_gen);
    let _ = doc.insert_block(
        ParentId::Root,
        None,
        NewBlock::paragraph("base"),
        &reg,
        &mut id_gen,
    );
    let host = ExtensionHost::new(ExtensionHostConfig::default());
    let (bridge, slot) = host.build_editor_extension_bridge();
    let mut engine = EditorEngine::new_with_extensions(
        doc,
        reg,
        vec![bridge],
        SeededIdGenerator::new(1, 50),
        FixedClock,
        EditorConfig::default(),
    )
    .expect("engine");
    let tpl = CommandTemplate {
        steps: vec![TemplateStep::InsertBlock {
            position: InsertRelativePos::After,
            block_type: BlockTypeId::from_static("core.paragraph"),
            properties: Default::default(),
            initial_text: Some(ValueExpr::Param("body".to_owned())),
            select_inserted: true,
        }],
    };
    let mut args = PropertyMap::new();
    args.insert("body".to_owned(), PropertyValue::String(text));
    if let Ok(plan) = tpl.plan(
        engine.document(),
        &engine.state().registry,
        &engine.state().selection,
        &args,
        &mut SeededIdGenerator::new(1, 200),
    ) {
        let _ = engine.dispatch_command(slot.stage_into_command(plan));
        assert!(
            check_integrity(
                engine.document(),
                &engine.state().registry,
                &Limits::default(),
                None
            )
            .unwrap()
            .valid,
            "template fuzz must preserve document integrity"
        );
    }
}

pub fn fuzz_resolution_graph(bytes: &[u8]) {
    let n = (bytes.first().copied().unwrap_or(0) as usize % 8) + 1;
    let mut manifests = Vec::with_capacity(n);
    let req_any = VersionRange::parse("^1.0", "fuzz.ext").expect("valid range");
    for i in 0..n {
        let prio = i32::from(bytes.get(i + 1).copied().unwrap_or(0) as i8);
        let mut deps = Vec::new();
        if let Some(&dep_b) = bytes.get(i + 10) {
            let target = (dep_b as usize) % (n + 1);
            if target < n {
                deps.push(DependencySpec {
                    id: format!("fuzz.n{target}"),
                    range: req_any.clone(),
                    optional: (dep_b & 0x80) != 0,
                });
            }
        }
        manifests.push(ResolvableExtension {
            id: format!("fuzz.n{i}"),
            version: SemVer::new(1, 0, 0),
            priority: prio,
            dependencies: deps,
        });
    }
    let mut sink = DiagnosticSink::new(64);
    let _ = resolve_extension_order(&manifests, &ExtensionLimits::default(), &mut sink);
}

pub fn fuzz_host_lifecycle(ops: &[u8]) {
    let mut host = ExtensionHost::new(ExtensionHostConfig::default());
    let manifest_json = r#"{
      "id": "fuzz.alpha",
      "version": "1.0.0",
      "ravzApi": "^1.0",
      "capabilities": ["commands"],
      "contributes": {
        "commands": [
          {
            "id": "fuzz.alpha.noop",
            "template": [
              { "op": "insert_text", "text": { "const": "x" } }
            ]
          }
        ]
      }
    }"#;
    for &b in ops.iter().take(64) {
        match b % 6 {
            0 => {
                let _ = host.register_json(manifest_json, None);
            }
            1 => {
                let _ = host.resolve();
            }
            2 => {
                let _ = host.activate("fuzz.alpha");
            }
            3 => {
                let _ = host.deactivate("fuzz.alpha");
            }
            4 => {
                let _ = host.reenable_quarantined("fuzz.alpha");
            }
            _ => {
                let _ = host.dispose("fuzz.alpha");
            }
        }
    }
}
