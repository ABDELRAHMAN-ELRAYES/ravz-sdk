use std::fs;
use std::path::PathBuf;

use ravz_conformance::run_all_conformance_suites;
use ravz_doc::{
    decode_document, encode_document, parse_json_bounded, BlockRegistry, CodecLimits,
    CURRENT_DOCUMENT_SCHEMA_VERSION,
};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn executes_all_pillar_1_pillar_2_and_render_conformance_vectors() {
    let root = workspace_root();
    let vectors_dir = root.join("contracts/vectors");
    let report = run_all_conformance_suites(&vectors_dir);

    assert!(report.rich_text_vectors >= 9);
    assert!(report.ordering_vectors >= 13);
    assert!(report.operation_vectors >= 2);
    assert!(report.serialization_vectors >= 11);
    assert!(report.editor_transaction_vectors >= 3);
    assert!(report.ime_composition_vectors >= 3);
    assert!(report.extension_vectors >= 6);
    assert!(
        report.render_vectors >= 45,
        "expected >= 45 render conformance vectors, got {}",
        report.render_vectors
    );
    assert_eq!(
        report.skeleton_vectors, 4,
        "expected 4 re-targeted skeleton vectors running through ravz-api"
    );
    assert!(
        report.api_vectors >= 20,
        "expected >= 20 Phase 4 api conformance vectors, got {}",
        report.api_vectors
    );
    assert!(
        report.ext_vectors >= 25,
        "expected >= 25 Phase 5 ext conformance vectors, got {}",
        report.ext_vectors
    );
    assert!(report.total() >= 141);

    // Negative proofs (§18.4, §24.4, Phase 5 §17): deliberately wrong conformance targets MUST fail!
    ravz_conformance::targets::api::verify_deliberate_wrong_target_fails(&vectors_dir);
    ravz_conformance::targets::ext::verify_deliberate_wrong_ext_target_fails(&vectors_dir);
}

#[test]
fn validates_specifications_versions_and_sample_fixtures() {
    let root = workspace_root();

    // 1. Verify contracts/versions.json matches CURRENT_DOCUMENT_SCHEMA_VERSION & renderContractVersion
    let versions_raw =
        fs::read_to_string(root.join("contracts/versions.json")).expect("versions.json");
    let versions = parse_json_bounded(&versions_raw, &CodecLimits::default()).expect("valid json");
    let obj = versions.as_object().expect("versions object");
    assert_eq!(
        obj.get("documentSchemaVersion")
            .and_then(|v| v.as_i64())
            .expect("documentSchemaVersion"),
        i64::from(CURRENT_DOCUMENT_SCHEMA_VERSION)
    );
    assert_eq!(
        obj.get("conformanceFormatVersion")
            .and_then(|v| v.as_i64())
            .expect("conformanceFormatVersion"),
        1
    );
    assert_eq!(
        obj.get("editorContractVersion")
            .and_then(|v| v.as_i64())
            .expect("editorContractVersion"),
        1
    );
    assert_eq!(
        obj.get("renderContractVersion")
            .and_then(|v| v.as_i64())
            .expect("renderContractVersion"),
        1
    );

    // 2. Verify all JSON schema & contract files parse cleanly as valid JSON
    for schema_rel in [
        "contracts/schemas/v1/document/document-envelope.schema.json",
        "contracts/schemas/v1/document/block.schema.json",
        "contracts/schemas/v1/document/richtext.schema.json",
        "contracts/schemas/v1/document/builtin-blocks.json",
        "contracts/schemas/v1/editor/commands.schema.json",
        "contracts/schemas/v1/editor/operations.schema.json",
        "contracts/schemas/v1/editor/selection.schema.json",
        "contracts/schemas/v1/editor/input-intents.schema.json",
        "contracts/schemas/v1/editor/changeset.schema.json",
        "contracts/schemas/v1/editor/extensions.schema.json",
        "contracts/schemas/v1/render/style-roles.schema.json",
        "contracts/schemas/v1/render/a11y-semantics.schema.json",
        "contracts/schemas/v1/render/render-tree.schema.json",
        "contracts/schemas/v1/render/patch.schema.json",
        "contracts/schemas/v1/render/update.schema.json",
        "contracts/schemas/v1/render/decoration.schema.json",
        "contracts/schemas/v1/render/selection-view.schema.json",
        "contracts/schemas/v1/render/geometry.schema.json",
        "contracts/schemas/v1/render/projection.schema.json",
        "contracts/style/roles.json",
        "contracts/a11y/semantics.json",
        "contracts/errors/codes.json",
    ] {
        let content = fs::read_to_string(root.join(schema_rel)).expect(schema_rel);
        let parsed = parse_json_bounded(&content, &CodecLimits::default()).expect(schema_rel);
        assert!(parsed.as_object().is_some(), "{schema_rel} must be object");
    }

    // 3. Round-trip multilingual sample fixture
    let reg = BlockRegistry::with_builtins();
    let sample_raw = fs::read_to_string(root.join("tests/perf/corpus/multilingual-sample.json"))
        .expect("multilingual-sample.json");
    let doc = decode_document(&sample_raw, &reg).expect("decode multilingual fixture");
    assert_eq!(doc.block_count(), 5);
    let encoded = encode_document(&doc).expect("encode fixture");
    let redecoded = decode_document(&encoded, &reg).expect("re-decode fixture");
    assert_eq!(doc, redecoded);
}
