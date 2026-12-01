use std::collections::BTreeMap;

use crate::ravz_doc::richtext::{InlineAttrValue, InlineAttrs, MarkKind};
use crate::ravz_doc::{BlockId, CodecLimits, JsonValue, ParentId, PropertyMap, PropertyValue};
use crate::ravz_editor::DeleteUnit;

use crate::error::FfiError;

use super::MAX_FFI_COMMAND_BYTES;

pub(super) fn ffi_json_limits() -> CodecLimits {
    CodecLimits {
        max_payload_bytes: MAX_FFI_COMMAND_BYTES,
        max_blocks: 100_000,
        max_json_depth: 64,
        max_block_text_bytes: 1024 * 1024,
    }
}

pub(super) fn req_str<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a str, FfiError> {
    obj.get(key)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| FfiError::InvalidWire(format!("missing or non-string field {key:?}")))
}

pub(super) fn opt_str<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<Option<&'a str>, FfiError> {
    match obj.get(key) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(v) => v
            .as_str()
            .map(Some)
            .ok_or_else(|| FfiError::InvalidWire(format!("field {key:?} must be string or null"))),
    }
}

pub(super) fn req_usize(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<usize, FfiError> {
    let n = obj
        .get(key)
        .and_then(JsonValue::as_i64)
        .ok_or_else(|| FfiError::InvalidWire(format!("missing or non-integer field {key:?}")))?;
    usize::try_from(n)
        .map_err(|_| FfiError::InvalidWire(format!("field {key:?} must be non-negative")))
}

pub(super) fn parse_mark_kind(s: &str) -> Result<MarkKind, FfiError> {
    match s {
        "bold" | "Bold" => Ok(MarkKind::Bold),
        "italic" | "Italic" => Ok(MarkKind::Italic),
        "underline" | "Underline" => Ok(MarkKind::Underline),
        "strikethrough" | "Strikethrough" => Ok(MarkKind::Strikethrough),
        "code" | "inline_code" | "InlineCode" => Ok(MarkKind::InlineCode),
        "link" | "Link" => Ok(MarkKind::Link),
        "textColor" | "text_color" | "TextColor" => Ok(MarkKind::TextColor),
        "highlight" | "Highlight" => Ok(MarkKind::Highlight),
        other => Err(FfiError::InvalidWire(format!(
            "unknown mark kind {other:?}"
        ))),
    }
}

pub(super) fn parse_delete_unit(val: Option<&JsonValue>) -> Result<DeleteUnit, FfiError> {
    match val.and_then(JsonValue::as_str) {
        None | Some("grapheme") | Some("Grapheme") => Ok(DeleteUnit::Grapheme),
        Some("word") | Some("Word") => Ok(DeleteUnit::Word),
        Some("line") | Some("Line") => Ok(DeleteUnit::Line),
        Some(other) => Err(FfiError::InvalidWire(format!(
            "unknown delete unit {other:?}"
        ))),
    }
}

pub(super) fn decode_parent_id(val: Option<&JsonValue>) -> Result<ParentId, FfiError> {
    match val {
        None | Some(JsonValue::Null) => Ok(ParentId::Root),
        Some(v) => {
            let s = v.as_str().ok_or_else(|| {
                FfiError::InvalidWire("parent ID must be null, 'root', or hex ID".to_owned())
            })?;
            if s == "root" {
                Ok(ParentId::Root)
            } else {
                Ok(ParentId::Block(BlockId::from_wire_str(s)?))
            }
        }
    }
}

pub(super) fn decode_inline_attrs(val: Option<&JsonValue>) -> Result<InlineAttrs, FfiError> {
    let mut attrs = InlineAttrs::new();
    let Some(v) = val else {
        return Ok(attrs);
    };
    if matches!(v, JsonValue::Null) {
        return Ok(attrs);
    }
    let attr_obj = v
        .as_object()
        .ok_or_else(|| FfiError::InvalidWire("inline attrs must be a JSON object".to_owned()))?;
    for (k, v) in attr_obj {
        let av = match v {
            JsonValue::Bool(b) => InlineAttrValue::Bool(*b),
            JsonValue::Int(n) => InlineAttrValue::Int(*n),
            JsonValue::Float(f) => InlineAttrValue::Float(*f),
            JsonValue::String(s) => InlineAttrValue::String(s.clone()),
            _ => {
                return Err(FfiError::InvalidWire(
                    "inline_node attr must be bool, int, float, or string".to_owned(),
                ))
            }
        };
        attrs.insert(k.clone(), av);
    }
    Ok(attrs)
}

pub(super) fn decode_property_map(val: &JsonValue) -> Result<PropertyMap, FfiError> {
    let obj = val
        .as_object()
        .ok_or_else(|| FfiError::InvalidWire("properties must be a JSON object".to_owned()))?;
    let mut map = PropertyMap::new();
    for (k, v) in obj {
        map.insert(k.clone(), decode_property_value(v)?);
    }
    Ok(map)
}

fn decode_property_value(val: &JsonValue) -> Result<PropertyValue, FfiError> {
    match val {
        JsonValue::Null => Ok(PropertyValue::Null),
        JsonValue::Bool(b) => Ok(PropertyValue::Bool(*b)),
        JsonValue::Int(n) => Ok(PropertyValue::Int(*n)),
        JsonValue::Float(f) => Ok(PropertyValue::Float(*f)),
        JsonValue::String(s) => Ok(PropertyValue::String(s.clone())),
        JsonValue::Array(items) => {
            let mut list = Vec::with_capacity(items.len());
            for item in items {
                list.push(decode_property_value(item)?);
            }
            Ok(PropertyValue::List(list))
        }
        JsonValue::Object(m) => {
            let mut map = BTreeMap::new();
            for (k, v) in m {
                map.insert(k.clone(), decode_property_value(v)?);
            }
            Ok(PropertyValue::Map(map))
        }
    }
}
