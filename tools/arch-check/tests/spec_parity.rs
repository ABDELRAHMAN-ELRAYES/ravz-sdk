use std::path::PathBuf;

use ravz_doc::{
    builtin, parse_json_bounded, BlockRegistry, BlockTypeId, ChildConstraint, CodecLimits,
    TextCapability,
};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn builtin_blocks_json_matches_block_registry_one_to_one() {
    let root = workspace_root();
    let spec_raw =
        std::fs::read_to_string(root.join("contracts/schemas/v1/document/builtin-blocks.json"))
            .expect("read builtin-blocks.json");
    let spec_json = parse_json_bounded(&spec_raw, &CodecLimits::default()).expect("parse spec");
    let entries = spec_json
        .as_object()
        .and_then(|o| o.get("builtinBlocks"))
        .and_then(|v| v.as_array())
        .expect("builtinBlocks array");

    let reg = BlockRegistry::with_builtins();
    assert_eq!(entries.len(), builtin::ALL.len());
    assert_eq!(entries.len(), reg.len());

    for item in entries {
        let obj = item.as_object().expect("entry object");
        let type_id_str = obj
            .get("typeId")
            .and_then(|v| v.as_str())
            .expect("typeId string");
        let type_id = BlockTypeId::new(type_id_str).expect("valid typeId");
        let def = reg
            .get(&type_id)
            .unwrap_or_else(|| panic!("missing built-in in BlockRegistry: {type_id_str}"));

        let expected_cap = match obj
            .get("textCapability")
            .and_then(|v| v.as_str())
            .expect("textCapability")
        {
            "None" => TextCapability::None,
            "PlainText" => TextCapability::PlainText,
            "RichText" => TextCapability::RichText,
            other => panic!("unexpected textCapability {other}"),
        };
        assert_eq!(
            def.text_capability, expected_cap,
            "{type_id_str} capability"
        );

        let cc_obj = obj
            .get("childConstraint")
            .and_then(|v| v.as_object())
            .expect("childConstraint");
        let mode = cc_obj.get("mode").and_then(|v| v.as_str()).expect("mode");
        match (&def.child_constraint, mode) {
            (ChildConstraint::Disallowed, "Disallowed") => {}
            (ChildConstraint::AnyRegistered, "AnyRegistered") => {}
            (ChildConstraint::OnlyTypes(actual_types), "OnlyTypes") => {
                let spec_allowed: Vec<String> = cc_obj
                    .get("allowed")
                    .and_then(|v| v.as_array())
                    .expect("allowed array")
                    .iter()
                    .map(|s| s.as_str().expect("str").to_owned())
                    .collect();
                let actual_strs: Vec<String> =
                    actual_types.iter().map(|t| t.as_str().to_owned()).collect();
                assert_eq!(actual_strs, spec_allowed, "{type_id_str} allowed children");
            }
            (actual, spec_mode) => {
                panic!("{type_id_str} childConstraint mismatch: {actual:?} vs {spec_mode}")
            }
        }
    }
}

#[test]
fn editor_contracts_json_schemas_and_error_catalog_are_valid() {
    let root = workspace_root();
    let versions_raw =
        std::fs::read_to_string(root.join("contracts/versions.json")).expect("versions.json");
    let versions =
        parse_json_bounded(&versions_raw, &CodecLimits::default()).expect("parse versions");
    assert_eq!(
        versions
            .as_object()
            .and_then(|o| o.get("editorContractVersion"))
            .and_then(|v| v.as_i64()),
        Some(1)
    );

    let errors_raw =
        std::fs::read_to_string(root.join("contracts/errors/codes.json")).expect("errors.json");
    let errors_json =
        parse_json_bounded(&errors_raw, &CodecLimits::default()).expect("parse errors");
    let entries = errors_json
        .as_object()
        .and_then(|o| o.get("errors"))
        .and_then(|v| v.as_array())
        .expect("errors array");
    assert!(entries.len() >= 40);
}

#[test]
fn platform_contracts_and_versions_are_valid() {
    let root = workspace_root();
    let versions_raw =
        std::fs::read_to_string(root.join("contracts/versions.json")).expect("versions.json");
    let versions =
        parse_json_bounded(&versions_raw, &CodecLimits::default()).expect("parse versions");
    let vobj = versions.as_object().expect("versions object");
    assert_eq!(
        vobj.get("extensionAbiVersion").and_then(|v| v.as_i64()),
        Some(1)
    );
    assert_eq!(vobj.get("ffiAbiVersion").and_then(|v| v.as_i64()), Some(1));
    assert_eq!(
        vobj.get("publicApiVersion").and_then(|v| v.as_i64()),
        Some(1)
    );

    let ext_schema_raw =
        std::fs::read_to_string(root.join("contracts/schemas/v1/editor/extensions.schema.json"))
            .expect("extensions.schema.json");
    let ext_schema =
        parse_json_bounded(&ext_schema_raw, &CodecLimits::default()).expect("parse ext schema");
    assert_eq!(
        ext_schema
            .as_object()
            .and_then(|o| o.get("extensionAbiVersion"))
            .and_then(|v| v.as_i64()),
        Some(ravz_editor::plugins::EXTENSION_ABI_VERSION as i64)
    );

    let schema_raw =
        std::fs::read_to_string(root.join("contracts/tokens/theme-tokens.schema.json"))
            .expect("theme-tokens.schema.json");
    let schema =
        parse_json_bounded(&schema_raw, &CodecLimits::default()).expect("parse theme schema");
    let req = schema
        .as_object()
        .and_then(|o| o.get("required"))
        .and_then(|v| v.as_array())
        .expect("theme required array");
    assert_eq!(req.len(), 6);
}
