use std::collections::BTreeMap;

use crate::ravz_doc::richtext::{InlineSegment, Mark, MarkSet, RichText};
use crate::ravz_doc::{
    BlockId, BlockRegistry, BlockTypeId, ChildConversionPolicy, Document, JsonValue, PropertyMap,
};
use crate::ravz_editor::{DocumentSlice, SliceNode, TextPosition};

use crate::error::FfiError;

use super::super::helpers::{decode_inline_attrs, decode_property_map, opt_str, req_str};

pub(super) fn decode_text_position(
    obj: &BTreeMap<String, JsonValue>,
    doc: &Document,
    registry: &BlockRegistry,
) -> Result<TextPosition, FfiError> {
    let block_id = BlockId::from_wire_str(req_str(obj, "blockId")?)?;
    if let Some(u8_val) = obj.get("offsetUtf8").or_else(|| obj.get("offset")) {
        let n = u8_val.as_i64().ok_or_else(|| {
            FfiError::InvalidWire("'offsetUtf8' must be non-negative integer".to_owned())
        })?;
        let offset = usize::try_from(n)
            .map_err(|_| FfiError::InvalidWire("'offsetUtf8' must be >= 0".to_owned()))?;
        return Ok(TextPosition::new(block_id, offset));
    }
    if let Some(u16_val) = obj.get("offsetUtf16") {
        let n = u16_val.as_i64().ok_or_else(|| {
            FfiError::InvalidWire("'offsetUtf16' must be non-negative integer".to_owned())
        })?;
        let u16_off = usize::try_from(n)
            .map_err(|_| FfiError::InvalidWire("'offsetUtf16' must be >= 0".to_owned()))?;
        let pos = crate::ravz_editor::text_position_from_utf16(doc, block_id, u16_off, registry)?;
        return Ok(pos);
    }
    Err(FfiError::InvalidWire(
        "text position missing 'offsetUtf16' or 'offsetUtf8'".to_owned(),
    ))
}

pub(super) fn decode_slice(val: &JsonValue) -> Result<DocumentSlice, FfiError> {
    let obj = val
        .as_object()
        .ok_or_else(|| FfiError::InvalidWire("slice must be a JSON object".to_owned()))?;
    let arr = obj
        .get("nodes")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| FfiError::InvalidWire("slice missing 'nodes' array".to_owned()))?;
    let mut nodes = Vec::with_capacity(arr.len());
    for item in arr {
        nodes.push(decode_slice_node(item)?);
    }
    Ok(DocumentSlice::new(nodes))
}

pub(super) fn decode_slice_node(val: &JsonValue) -> Result<SliceNode, FfiError> {
    let obj = val
        .as_object()
        .ok_or_else(|| FfiError::InvalidWire("slice node must be a JSON object".to_owned()))?;
    let block_type = BlockTypeId::new(req_str(obj, "blockType")?)?;
    let properties = match obj.get("properties") {
        None | Some(JsonValue::Null) => PropertyMap::new(),
        Some(v) => decode_property_map(v)?,
    };
    let content_arr = obj
        .get("content")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| FfiError::InvalidWire("slice node missing 'content' array".to_owned()))?;
    let mut segs = Vec::with_capacity(content_arr.len());
    for item in content_arr {
        segs.push(decode_inline_segment(item)?);
    }
    let content = RichText::from_segments(segs)
        .map_err(|e| FfiError::Editor(crate::ravz_editor::EditorError::RichText(e)))?;

    let mut children = Vec::new();
    if let Some(ch_arr) = obj.get("children").and_then(JsonValue::as_array) {
        for ch in ch_arr {
            children.push(decode_slice_node(ch)?);
        }
    }
    Ok(SliceNode {
        block_type,
        content,
        properties,
        children,
    })
}

pub(super) fn decode_inline_segment(val: &JsonValue) -> Result<InlineSegment, FfiError> {
    let obj = val
        .as_object()
        .ok_or_else(|| FfiError::InvalidWire("segment must be a JSON object".to_owned()))?;
    let kind = req_str(obj, "kind")?;
    match kind {
        "text" => {
            let text = req_str(obj, "text")?.to_owned();
            let marks = decode_mark_set(obj.get("marks"))?;
            Ok(InlineSegment::Text { text, marks })
        }
        "hard_break" => Ok(InlineSegment::HardBreak),
        "inline_node" => {
            let node_type = req_str(obj, "nodeType")?.to_owned();
            let attrs = decode_inline_attrs(obj.get("attrs"))?;
            let marks = decode_mark_set(obj.get("marks"))?;
            Ok(InlineSegment::InlineNode {
                kind: node_type,
                attrs,
                marks,
            })
        }
        other => Err(FfiError::InvalidWire(format!(
            "unknown inline segment kind {other:?}"
        ))),
    }
}

pub(super) fn decode_opt_block_id(val: Option<&JsonValue>) -> Result<Option<BlockId>, FfiError> {
    match val {
        None | Some(JsonValue::Null) => Ok(None),
        Some(v) => {
            let s = v.as_str().ok_or_else(|| {
                FfiError::InvalidWire("expected block ID string or null".to_owned())
            })?;
            Ok(Some(BlockId::from_wire_str(s)?))
        }
    }
}

pub(super) fn decode_block_id_vec(
    val: Option<&JsonValue>,
    field_name: &str,
) -> Result<Vec<BlockId>, FfiError> {
    let arr = val.and_then(JsonValue::as_array).ok_or_else(|| {
        FfiError::InvalidWire(format!("'{field_name}' must be an array of block IDs"))
    })?;
    let mut ids = Vec::with_capacity(arr.len());
    for item in arr {
        let s = item
            .as_str()
            .ok_or_else(|| FfiError::InvalidWire(format!("'{field_name}' entry must be string")))?;
        ids.push(BlockId::from_wire_str(s)?);
    }
    Ok(ids)
}

pub(super) fn decode_opt_props(val: Option<&JsonValue>) -> Result<Option<PropertyMap>, FfiError> {
    match val {
        None | Some(JsonValue::Null) => Ok(None),
        Some(v) => Ok(Some(decode_property_map(v)?)),
    }
}

pub(super) fn decode_child_policy(
    val: Option<&JsonValue>,
) -> Result<ChildConversionPolicy, FfiError> {
    match val.and_then(JsonValue::as_str) {
        None | Some("RejectIfDisallowed") => Ok(ChildConversionPolicy::RejectIfDisallowed),
        Some("LiftToParent") => Ok(ChildConversionPolicy::LiftToParent),
        Some("CascadeDelete") => Ok(ChildConversionPolicy::CascadeDelete),
        Some(other) => Err(FfiError::InvalidWire(format!(
            "unknown childPolicy {other:?}"
        ))),
    }
}

pub(super) fn decode_rich_text_wire(val: &JsonValue) -> Result<RichText, FfiError> {
    let content_arr = val
        .as_array()
        .ok_or_else(|| FfiError::InvalidWire("'content' must be an array".to_owned()))?;
    let mut segs = Vec::with_capacity(content_arr.len());
    for item in content_arr {
        segs.push(decode_inline_segment(item)?);
    }
    RichText::from_segments(segs)
        .map_err(|e| FfiError::Editor(crate::ravz_editor::EditorError::RichText(e)))
}

pub(super) fn decode_single_mark(item: &JsonValue) -> Result<Mark, FfiError> {
    let m_obj = item
        .as_object()
        .ok_or_else(|| FfiError::InvalidWire("mark must be object".to_owned()))?;
    let t = req_str(m_obj, "type")?;
    match t {
        "bold" => Ok(Mark::Bold),
        "italic" => Ok(Mark::Italic),
        "underline" => Ok(Mark::Underline),
        "strikethrough" => Ok(Mark::Strikethrough),
        "code" => Ok(Mark::InlineCode),
        "link" => {
            let href = req_str(m_obj, "href")?;
            let title = opt_str(m_obj, "title")?.map(ToOwned::to_owned);
            Mark::link(href, title)
                .map_err(|e| FfiError::Editor(crate::ravz_editor::EditorError::RichText(e)))
        }
        "textColor" => {
            let color = req_str(m_obj, "color")?;
            Mark::text_color(color)
                .map_err(|e| FfiError::Editor(crate::ravz_editor::EditorError::RichText(e)))
        }
        "highlight" => {
            let color = req_str(m_obj, "color")?;
            Mark::highlight(color)
                .map_err(|e| FfiError::Editor(crate::ravz_editor::EditorError::RichText(e)))
        }
        other => Err(FfiError::InvalidWire(format!(
            "unknown mark type {other:?}"
        ))),
    }
}

pub(super) fn decode_mark_set(val: Option<&JsonValue>) -> Result<MarkSet, FfiError> {
    let Some(v) = val else {
        return Ok(MarkSet::new());
    };
    let arr = v
        .as_array()
        .ok_or_else(|| FfiError::InvalidWire("'marks' must be array".to_owned()))?;
    let mut marks = Vec::with_capacity(arr.len());
    for item in arr {
        marks.push(decode_single_mark(item)?);
    }
    MarkSet::from_marks(marks)
        .map_err(|e| FfiError::Editor(crate::ravz_editor::EditorError::RichText(e)))
}
