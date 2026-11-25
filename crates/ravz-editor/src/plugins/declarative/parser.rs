use ravz_doc::richtext::{InlineAttrValue, InlineAttrs};
use ravz_doc::{
    parse_json_bounded, BlockTypeId, ChildConstraint, CodecLimits, FiniteF64, JsonValue,
    PropertyMap, PropertyValue, TextCapability,
};

use crate::plugins::constraints::{
    PropertyConstraint, PropertyFieldSpec, EXTENSION_ABI_VERSION, MAX_CUSTOM_BLOCKS,
    MAX_CUSTOM_COMMANDS, MAX_CUSTOM_INLINES, MAX_ENUM_VARIANTS, MAX_MANIFEST_BYTES,
    MAX_PROPS_PER_SPEC,
};
use crate::plugins::error::ExtensionError;

use super::{
    CustomBlockSpec, CustomCommandSpec, CustomInlineSpec, DeclarativeCommandAction,
    ExtensionManifest,
};

/// Parses and validates an untrusted JSON [`ExtensionManifest`] using bounded iterative parsing.
pub fn parse_extension_manifest(raw: &str) -> Result<ExtensionManifest, ExtensionError> {
    if raw.len() > MAX_MANIFEST_BYTES {
        return Err(ExtensionError::AbiBounded {
            limit_name: "MAX_MANIFEST_BYTES",
            limit: MAX_MANIFEST_BYTES,
        });
    }
    if raw.trim().is_empty() {
        return Ok(ExtensionManifest::default());
    }
    let limits = CodecLimits {
        max_payload_bytes: MAX_MANIFEST_BYTES,
        max_blocks: MAX_CUSTOM_BLOCKS,
        max_json_depth: 32,
        max_block_text_bytes: 64 * 1024,
    };
    let root = parse_json_bounded(raw, &limits).map_err(|cause| ExtensionError::InvalidSchema {
        id: "manifest".to_owned(),
        reason: cause.to_string(),
    })?;
    let obj = root
        .as_object()
        .ok_or_else(|| ExtensionError::InvalidSchema {
            id: "manifest".to_owned(),
            reason: "extension manifest must be a JSON object".to_owned(),
        })?;

    let abi_version = match obj.get("extensionAbiVersion") {
        None => EXTENSION_ABI_VERSION,
        Some(v) => {
            let n = v.as_i64().ok_or_else(|| ExtensionError::InvalidSchema {
                id: "manifest".to_owned(),
                reason: "'extensionAbiVersion' must be an integer".to_owned(),
            })?;
            u32::try_from(n).unwrap_or(0)
        }
    };
    if abi_version != EXTENSION_ABI_VERSION {
        return Err(ExtensionError::AbiVersionMismatch {
            got: abi_version,
            expected: EXTENSION_ABI_VERSION,
        });
    }

    let mut blocks = Vec::new();
    if let Some(arr) = obj.get("blocks").and_then(JsonValue::as_array) {
        if arr.len() > MAX_CUSTOM_BLOCKS {
            return Err(ExtensionError::AbiBounded {
                limit_name: "MAX_CUSTOM_BLOCKS",
                limit: MAX_CUSTOM_BLOCKS,
            });
        }
        for item in arr {
            blocks.push(decode_block_spec(item)?);
        }
    }

    let mut inlines = Vec::new();
    if let Some(arr) = obj.get("inlines").and_then(JsonValue::as_array) {
        if arr.len() > MAX_CUSTOM_INLINES {
            return Err(ExtensionError::AbiBounded {
                limit_name: "MAX_CUSTOM_INLINES",
                limit: MAX_CUSTOM_INLINES,
            });
        }
        for item in arr {
            inlines.push(decode_inline_spec(item)?);
        }
    }

    let mut commands = Vec::new();
    if let Some(arr) = obj.get("commands").and_then(JsonValue::as_array) {
        if arr.len() > MAX_CUSTOM_COMMANDS {
            return Err(ExtensionError::AbiBounded {
                limit_name: "MAX_CUSTOM_COMMANDS",
                limit: MAX_CUSTOM_COMMANDS,
            });
        }
        for item in arr {
            commands.push(decode_command_spec(item)?);
        }
    }

    let manifest = ExtensionManifest {
        abi_version,
        blocks,
        inlines,
        commands,
    };
    manifest.validate()?;
    Ok(manifest)
}

fn decode_block_spec(val: &JsonValue) -> Result<CustomBlockSpec, ExtensionError> {
    let obj = val
        .as_object()
        .ok_or_else(|| ExtensionError::InvalidSchema {
            id: "block".to_owned(),
            reason: "custom block spec must be a JSON object".to_owned(),
        })?;
    let tid_str = obj
        .get("typeId")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| ExtensionError::InvalidSchema {
            id: "block".to_owned(),
            reason: "custom block missing 'typeId'".to_owned(),
        })?;
    let type_id =
        BlockTypeId::new(tid_str).map_err(|cause| ExtensionError::RegistrationFailed {
            id: tid_str.to_owned(),
            cause,
        })?;
    let text_capability = match obj
        .get("textCapability")
        .and_then(JsonValue::as_str)
        .unwrap_or("None")
    {
        "None" => TextCapability::None,
        "PlainText" => TextCapability::PlainText,
        "RichText" => TextCapability::RichText,
        other => {
            return Err(ExtensionError::InvalidSchema {
                id: tid_str.to_owned(),
                reason: format!("unknown textCapability {other:?}"),
            })
        }
    };
    let child_constraint = match obj.get("childConstraint") {
        None => ChildConstraint::Disallowed,
        Some(cc_val) => {
            let cc = cc_val
                .as_object()
                .ok_or_else(|| ExtensionError::InvalidSchema {
                    id: tid_str.to_owned(),
                    reason: "'childConstraint' must be an object".to_owned(),
                })?;
            match cc.get("mode").and_then(JsonValue::as_str) {
                Some("Disallowed") | None => ChildConstraint::Disallowed,
                Some("AnyRegistered") => ChildConstraint::AnyRegistered,
                Some("OnlyTypes") => {
                    let allowed_arr =
                        cc.get("allowed")
                            .and_then(JsonValue::as_array)
                            .ok_or_else(|| ExtensionError::InvalidSchema {
                                id: tid_str.to_owned(),
                                reason: "OnlyTypes childConstraint missing 'allowed'".to_owned(),
                            })?;
                    let mut list = Vec::with_capacity(allowed_arr.len());
                    for entry in allowed_arr {
                        let s = entry
                            .as_str()
                            .ok_or_else(|| ExtensionError::InvalidSchema {
                                id: tid_str.to_owned(),
                                reason: "allowed type entry must be string".to_owned(),
                            })?;
                        list.push(BlockTypeId::new(s).map_err(|cause| {
                            ExtensionError::RegistrationFailed {
                                id: tid_str.to_owned(),
                                cause,
                            }
                        })?);
                    }
                    ChildConstraint::OnlyTypes(list)
                }
                Some(other) => {
                    return Err(ExtensionError::InvalidSchema {
                        id: tid_str.to_owned(),
                        reason: format!("unknown childConstraint mode {other:?}"),
                    })
                }
            }
        }
    };

    let mut convertible_to = Vec::new();
    if let Some(arr) = obj.get("convertibleTo").and_then(JsonValue::as_array) {
        for item in arr {
            let s = item.as_str().ok_or_else(|| ExtensionError::InvalidSchema {
                id: tid_str.to_owned(),
                reason: "convertibleTo entries must be strings".to_owned(),
            })?;
            convertible_to.push(BlockTypeId::new(s).map_err(|cause| {
                ExtensionError::RegistrationFailed {
                    id: tid_str.to_owned(),
                    cause,
                }
            })?);
        }
    }

    let properties = decode_field_list(tid_str, obj.get("properties"))?;
    Ok(CustomBlockSpec {
        type_id,
        text_capability,
        child_constraint,
        convertible_to,
        properties,
    })
}

fn decode_inline_spec(val: &JsonValue) -> Result<CustomInlineSpec, ExtensionError> {
    let obj = val
        .as_object()
        .ok_or_else(|| ExtensionError::InvalidSchema {
            id: "inline".to_owned(),
            reason: "custom inline spec must be a JSON object".to_owned(),
        })?;
    let kind = obj
        .get("kind")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| ExtensionError::InvalidSchema {
            id: "inline".to_owned(),
            reason: "custom inline spec missing 'kind'".to_owned(),
        })?
        .to_owned();
    let attributes = decode_field_list(&kind, obj.get("attributes"))?;
    Ok(CustomInlineSpec { kind, attributes })
}

fn decode_command_spec(val: &JsonValue) -> Result<CustomCommandSpec, ExtensionError> {
    let obj = val
        .as_object()
        .ok_or_else(|| ExtensionError::InvalidSchema {
            id: "command".to_owned(),
            reason: "custom command spec must be a JSON object".to_owned(),
        })?;
    let id = obj
        .get("id")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| ExtensionError::InvalidSchema {
            id: "command".to_owned(),
            reason: "custom command missing 'id'".to_owned(),
        })?
        .to_owned();
    let act_obj = obj
        .get("action")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| ExtensionError::InvalidSchema {
            id: id.clone(),
            reason: "custom command missing 'action' object".to_owned(),
        })?;
    let act_type = act_obj
        .get("type")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| ExtensionError::InvalidSchema {
            id: id.clone(),
            reason: "command action missing 'type'".to_owned(),
        })?;
    let action = match act_type {
        "InsertBlockAfter" => {
            let bt_str = act_obj
                .get("blockType")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| ExtensionError::InvalidSchema {
                    id: id.clone(),
                    reason: "InsertBlockAfter missing 'blockType'".to_owned(),
                })?;
            let block_type =
                BlockTypeId::new(bt_str).map_err(|cause| ExtensionError::RegistrationFailed {
                    id: id.clone(),
                    cause,
                })?;
            let properties = match act_obj.get("properties") {
                None | Some(JsonValue::Null) => None,
                Some(v) => Some(decode_json_prop_map(&id, v)?),
            };
            DeclarativeCommandAction::InsertBlockAfter {
                block_type,
                properties,
            }
        }
        "InsertInlineNode" => {
            let kind = act_obj
                .get("kind")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| ExtensionError::InvalidSchema {
                    id: id.clone(),
                    reason: "InsertInlineNode missing 'kind'".to_owned(),
                })?
                .to_owned();
            let mut attrs = InlineAttrs::new();
            if let Some(aobj) = act_obj.get("attrs").and_then(JsonValue::as_object) {
                for (k, v) in aobj {
                    let av = match v {
                        JsonValue::Bool(b) => InlineAttrValue::Bool(*b),
                        JsonValue::Int(n) => InlineAttrValue::Int(*n),
                        JsonValue::Float(f) => InlineAttrValue::Float(*f),
                        JsonValue::String(s) => InlineAttrValue::String(s.clone()),
                        _ => {
                            return Err(ExtensionError::InvalidSchema {
                                id: id.clone(),
                                reason: "inline command attr must be scalar".to_owned(),
                            })
                        }
                    };
                    attrs.insert(k.clone(), av);
                }
            }
            DeclarativeCommandAction::InsertInlineNode { kind, attrs }
        }
        other => {
            return Err(ExtensionError::InvalidSchema {
                id,
                reason: format!("unsupported declarative command action {other:?}"),
            })
        }
    };
    Ok(CustomCommandSpec { id, action })
}

fn decode_field_list(
    owner: &str,
    val: Option<&JsonValue>,
) -> Result<Vec<PropertyFieldSpec>, ExtensionError> {
    let Some(v) = val else {
        return Ok(Vec::new());
    };
    let arr = v.as_array().ok_or_else(|| ExtensionError::InvalidSchema {
        id: owner.to_owned(),
        reason: "properties/attributes must be an array".to_owned(),
    })?;
    if arr.len() > MAX_PROPS_PER_SPEC {
        return Err(ExtensionError::AbiBounded {
            limit_name: "MAX_PROPS_PER_SPEC",
            limit: MAX_PROPS_PER_SPEC,
        });
    }
    let mut fields = Vec::with_capacity(arr.len());
    for item in arr {
        let obj = item
            .as_object()
            .ok_or_else(|| ExtensionError::InvalidSchema {
                id: owner.to_owned(),
                reason: "field spec must be an object".to_owned(),
            })?;
        let name = obj
            .get("name")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| ExtensionError::InvalidSchema {
                id: owner.to_owned(),
                reason: "field spec missing string 'name'".to_owned(),
            })?
            .to_owned();
        let required = obj
            .get("required")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);
        let kind = obj.get("kind").and_then(JsonValue::as_str).ok_or_else(|| {
            ExtensionError::InvalidSchema {
                id: owner.to_owned(),
                reason: format!("field {:?} missing 'kind'", name),
            }
        })?;

        let constraint = match kind {
            "boolean" => {
                let default = obj
                    .get("default")
                    .and_then(JsonValue::as_bool)
                    .unwrap_or(false);
                PropertyConstraint::Boolean { default }
            }
            "integer" => {
                let min = match obj.get("min") {
                    None | Some(JsonValue::Null) => None,
                    Some(v) => Some(v.as_i64().ok_or_else(|| ExtensionError::InvalidSchema {
                        id: owner.to_owned(),
                        reason: format!("field {:?} min must be integer", name),
                    })?),
                };
                let max = match obj.get("max") {
                    None | Some(JsonValue::Null) => None,
                    Some(v) => Some(v.as_i64().ok_or_else(|| ExtensionError::InvalidSchema {
                        id: owner.to_owned(),
                        reason: format!("field {:?} max must be integer", name),
                    })?),
                };
                let default = obj.get("default").and_then(JsonValue::as_i64).unwrap_or(0);
                PropertyConstraint::Integer { min, max, default }
            }
            "float" => {
                let min = match obj.get("min") {
                    None | Some(JsonValue::Null) => None,
                    Some(v) => {
                        let f = v.as_f64().and_then(FiniteF64::new).ok_or_else(|| {
                            ExtensionError::InvalidSchema {
                                id: owner.to_owned(),
                                reason: format!("field {:?} min must be finite float", name),
                            }
                        })?;
                        Some(f)
                    }
                };
                let max = match obj.get("max") {
                    None | Some(JsonValue::Null) => None,
                    Some(v) => {
                        let f = v.as_f64().and_then(FiniteF64::new).ok_or_else(|| {
                            ExtensionError::InvalidSchema {
                                id: owner.to_owned(),
                                reason: format!("field {:?} max must be finite float", name),
                            }
                        })?;
                        Some(f)
                    }
                };
                let default = obj
                    .get("default")
                    .and_then(JsonValue::as_f64)
                    .and_then(FiniteF64::new)
                    .unwrap_or(FiniteF64::ZERO);
                PropertyConstraint::Float { min, max, default }
            }
            "string" => {
                let max_bytes = obj
                    .get("maxBytes")
                    .and_then(JsonValue::as_i64)
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(1024);
                let default = obj
                    .get("default")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_owned();
                PropertyConstraint::String { max_bytes, default }
            }
            "enum" => {
                let arr = obj
                    .get("allowed")
                    .and_then(JsonValue::as_array)
                    .ok_or_else(|| ExtensionError::InvalidSchema {
                        id: owner.to_owned(),
                        reason: format!("enum field {:?} missing 'allowed'", name),
                    })?;
                if arr.len() > MAX_ENUM_VARIANTS {
                    return Err(ExtensionError::AbiBounded {
                        limit_name: "MAX_ENUM_VARIANTS",
                        limit: MAX_ENUM_VARIANTS,
                    });
                }
                let mut allowed = Vec::with_capacity(arr.len());
                for a in arr {
                    let s = a.as_str().ok_or_else(|| ExtensionError::InvalidSchema {
                        id: owner.to_owned(),
                        reason: "enum allowed entries must be strings".to_owned(),
                    })?;
                    allowed.push(s.to_owned());
                }
                let default = obj
                    .get("default")
                    .and_then(JsonValue::as_str)
                    .ok_or_else(|| ExtensionError::InvalidSchema {
                        id: owner.to_owned(),
                        reason: format!("enum field {:?} missing 'default'", name),
                    })?
                    .to_owned();
                PropertyConstraint::Enum { allowed, default }
            }
            "safe_url" => {
                let default = match obj.get("default") {
                    None | Some(JsonValue::Null) => None,
                    Some(v) => Some(
                        v.as_str()
                            .ok_or_else(|| ExtensionError::InvalidSchema {
                                id: owner.to_owned(),
                                reason: format!("safe_url field {:?} default must be string", name),
                            })?
                            .to_owned(),
                    ),
                };
                PropertyConstraint::SafeUrl { required, default }
            }
            other => {
                return Err(ExtensionError::InvalidSchema {
                    id: owner.to_owned(),
                    reason: format!("unknown property constraint kind {other:?}"),
                })
            }
        };
        fields.push(PropertyFieldSpec {
            name,
            required,
            constraint,
        });
    }
    Ok(fields)
}

fn decode_json_prop_map(owner: &str, val: &JsonValue) -> Result<PropertyMap, ExtensionError> {
    let obj = val
        .as_object()
        .ok_or_else(|| ExtensionError::InvalidSchema {
            id: owner.to_owned(),
            reason: "properties must be a JSON object".to_owned(),
        })?;
    let mut map = PropertyMap::new();
    for (k, v) in obj {
        map.insert(k.clone(), decode_json_prop_val(v));
    }
    Ok(map)
}

fn decode_json_prop_val(val: &JsonValue) -> PropertyValue {
    match val {
        JsonValue::Null => PropertyValue::Null,
        JsonValue::Bool(b) => PropertyValue::Bool(*b),
        JsonValue::Int(n) => PropertyValue::Int(*n),
        JsonValue::Float(f) => PropertyValue::Float(*f),
        JsonValue::String(s) => PropertyValue::String(s.clone()),
        JsonValue::Array(items) => {
            PropertyValue::List(items.iter().map(decode_json_prop_val).collect())
        }
        JsonValue::Object(obj) => {
            let mut map = PropertyMap::new();
            for (k, v) in obj {
                map.insert(k.clone(), decode_json_prop_val(v));
            }
            PropertyValue::Map(map)
        }
    }
}
