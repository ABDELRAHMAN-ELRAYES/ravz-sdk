//! Versioned, untrusted-input-safe [`DocumentSlice`] JSON codec and plain-text flavor helpers
//! (`ADR-E10` / Section 15.2 & 15.4).

use std::collections::BTreeMap;

use ravz_doc::richtext::{InlineSegment, Mark, MarkSet, RichText};
use ravz_doc::{
    builtin, parse_json_bounded, BlockRegistry, BlockTypeId, CodecLimits, JsonValue, PropertyMap,
    PropertyValue,
};

use crate::clipboard::slice::{DocumentSlice, SliceNode, MAX_PASTE_BLOCKS, MAX_SLICE_DEPTH};
use crate::error::EditorError;

pub const SLICE_FORMAT_VERSION: i64 = 1;
pub const SLICE_MIME_TYPE: &str = "application/x-ravz-slice+json";

/// Encodes `slice` into canonical versioned JSON (`ravz.slice.v1`).
pub fn encode_slice_json(
    slice: &DocumentSlice,
    registry: &BlockRegistry,
) -> Result<String, EditorError> {
    slice.validate(registry)?;
    let mut out = String::new();
    out.push_str("{\"sliceVersion\":1,\"nodes\":[");
    for (idx, node) in slice.nodes.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        write_slice_node(&mut out, node);
    }
    out.push_str("]}");
    Ok(out)
}

/// Decodes untrusted clipboard JSON into a validated [`DocumentSlice`] using the bounded iterative
/// parser (`CLP-MALFORMED-SLICE`, `CLP-LIMIT-EXCEEDED`).
pub fn decode_slice_json(
    raw: &str,
    registry: &BlockRegistry,
    limits: &CodecLimits,
) -> Result<DocumentSlice, EditorError> {
    if raw.len() > limits.max_payload_bytes {
        return Err(EditorError::ClipboardLimitExceeded {
            limit_name: "max_payload_bytes",
            limit: limits.max_payload_bytes,
        });
    }
    let val = parse_json_bounded(raw, limits).map_err(|doc_err| match doc_err {
        ravz_doc::DocumentError::SerializationLimitExceeded { limit_name, limit } => {
            EditorError::ClipboardLimitExceeded { limit_name, limit }
        }
        other => EditorError::ClipboardMalformedSlice {
            reason: other.to_string(),
        },
    })?;

    let obj = val
        .as_object()
        .ok_or_else(|| EditorError::ClipboardMalformedSlice {
            reason: "slice envelope must be a JSON object".to_owned(),
        })?;

    let version = obj
        .get("sliceVersion")
        .and_then(JsonValue::as_i64)
        .ok_or_else(|| EditorError::ClipboardMalformedSlice {
            reason: "missing integer sliceVersion".to_owned(),
        })?;
    if version != SLICE_FORMAT_VERSION {
        return Err(EditorError::ClipboardMalformedSlice {
            reason: format!("unsupported sliceVersion {version}"),
        });
    }

    let nodes_arr = obj
        .get("nodes")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| EditorError::ClipboardMalformedSlice {
            reason: "missing nodes array".to_owned(),
        })?;
    if nodes_arr.is_empty() {
        return Err(EditorError::ClipboardMalformedSlice {
            reason: "clipboard slice nodes array must not be empty".to_owned(),
        });
    }

    let mut total = 0usize;
    let mut nodes = Vec::with_capacity(nodes_arr.len());
    for item in nodes_arr {
        nodes.push(decode_node_iterative_guard(item, 1, &mut total)?);
    }

    let slice = DocumentSlice::new(nodes);
    slice.validate(registry)?;
    Ok(slice)
}

/// Renders a [`DocumentSlice`] into newline-separated plain text (preserving list prefixes and
/// indentation for external clipboard consumers).
#[must_use]
pub fn slice_to_plain_text(slice: &DocumentSlice) -> String {
    let mut lines = Vec::new();
    for (idx, node) in slice.nodes.iter().enumerate() {
        collect_plain_lines(node, 0, idx + 1, &mut lines);
    }
    lines.join("\n")
}

/// Builds a [`DocumentSlice`] of `core.paragraph` blocks from external plain text.
#[must_use]
pub fn slice_from_plain_text(text: &str) -> DocumentSlice {
    let normalized = text.replace("\r\n", "\n");
    let nodes: Vec<SliceNode> = normalized
        .split('\n')
        .map(|line| SliceNode {
            block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
            content: RichText::plain(line),
            properties: PropertyMap::new(),
            children: Vec::new(),
        })
        .collect();
    DocumentSlice::new(nodes)
}

fn collect_plain_lines(node: &SliceNode, depth: usize, ordinal: usize, out: &mut Vec<String>) {
    let indent = "  ".repeat(depth);
    let prefix = match node.block_type.as_str() {
        builtin::BULLET_LIST_ITEM => "- ".to_owned(),
        builtin::NUMBERED_LIST_ITEM => format!("{ordinal}. "),
        builtin::TODO_ITEM => {
            let checked = matches!(
                node.properties.get("checked"),
                Some(PropertyValue::Bool(true))
            );
            if checked {
                "[x] ".to_owned()
            } else {
                "[ ] ".to_owned()
            }
        }
        builtin::QUOTE => "> ".to_owned(),
        builtin::DIVIDER => "---".to_owned(),
        _ => String::new(),
    };
    out.push(format!("{indent}{prefix}{}", node.content.to_plain_text()));
    for (c_idx, child) in node.children.iter().enumerate() {
        collect_plain_lines(child, depth + 1, c_idx + 1, out);
    }
}

fn decode_node_iterative_guard(
    val: &JsonValue,
    depth: usize,
    total: &mut usize,
) -> Result<SliceNode, EditorError> {
    if depth > MAX_SLICE_DEPTH {
        return Err(EditorError::ClipboardLimitExceeded {
            limit_name: "MAX_SLICE_DEPTH",
            limit: MAX_SLICE_DEPTH,
        });
    }
    *total += 1;
    if *total > MAX_PASTE_BLOCKS {
        return Err(EditorError::ClipboardLimitExceeded {
            limit_name: "MAX_PASTE_BLOCKS",
            limit: MAX_PASTE_BLOCKS,
        });
    }
    let obj = val
        .as_object()
        .ok_or_else(|| EditorError::ClipboardMalformedSlice {
            reason: "slice node must be an object".to_owned(),
        })?;
    let type_str = obj.get("type").and_then(JsonValue::as_str).ok_or_else(|| {
        EditorError::ClipboardMalformedSlice {
            reason: "slice node missing string type".to_owned(),
        }
    })?;
    let block_type =
        BlockTypeId::new(type_str).map_err(|e| EditorError::ClipboardMalformedSlice {
            reason: e.to_string(),
        })?;

    let content = match obj.get("content") {
        Some(c) => decode_richtext(c)?,
        None => RichText::empty(),
    };
    let properties = match obj.get("properties") {
        Some(p) => decode_props(p)?,
        None => PropertyMap::new(),
    };
    let mut children = Vec::new();
    if let Some(ch_val) = obj.get("children") {
        let arr = ch_val
            .as_array()
            .ok_or_else(|| EditorError::ClipboardMalformedSlice {
                reason: "children must be an array".to_owned(),
            })?;
        for c in arr {
            children.push(decode_node_iterative_guard(c, depth + 1, total)?);
        }
    }

    Ok(SliceNode {
        block_type,
        content,
        properties,
        children,
    })
}

fn decode_richtext(val: &JsonValue) -> Result<RichText, EditorError> {
    let arr = val
        .as_array()
        .ok_or_else(|| EditorError::ClipboardMalformedSlice {
            reason: "content must be an array of inline segments".to_owned(),
        })?;
    let mut segments = Vec::with_capacity(arr.len());
    for item in arr {
        let obj = item
            .as_object()
            .ok_or_else(|| EditorError::ClipboardMalformedSlice {
                reason: "segment must be an object".to_owned(),
            })?;
        let kind = obj
            .get("kind")
            .and_then(JsonValue::as_str)
            .unwrap_or("text");
        match kind {
            "text" => {
                let text = obj.get("text").and_then(JsonValue::as_str).ok_or_else(|| {
                    EditorError::ClipboardMalformedSlice {
                        reason: "text segment missing text string".to_owned(),
                    }
                })?;
                let marks = match obj.get("marks") {
                    Some(m) => decode_marks(m)?,
                    None => MarkSet::new(),
                };
                segments.push(InlineSegment::Text {
                    text: text.to_owned(),
                    marks,
                });
            }
            "hardBreak" => segments.push(InlineSegment::HardBreak),
            other => {
                return Err(EditorError::ClipboardMalformedSlice {
                    reason: format!("unsupported inline segment kind {other:?}"),
                });
            }
        }
    }
    Ok(RichText::from_segments(segments)?)
}

fn decode_marks(val: &JsonValue) -> Result<MarkSet, EditorError> {
    let arr = val
        .as_array()
        .ok_or_else(|| EditorError::ClipboardMalformedSlice {
            reason: "marks must be an array".to_owned(),
        })?;
    let mut vec = Vec::with_capacity(arr.len());
    for item in arr {
        let obj = item
            .as_object()
            .ok_or_else(|| EditorError::ClipboardMalformedSlice {
                reason: "mark must be an object".to_owned(),
            })?;
        let mtype = obj.get("type").and_then(JsonValue::as_str).ok_or_else(|| {
            EditorError::ClipboardMalformedSlice {
                reason: "mark missing type".to_owned(),
            }
        })?;
        let mark = match mtype {
            "bold" => Mark::Bold,
            "italic" => Mark::Italic,
            "underline" => Mark::Underline,
            "strikethrough" => Mark::Strikethrough,
            "code" => Mark::InlineCode,
            "link" => {
                let href = obj.get("href").and_then(JsonValue::as_str).ok_or_else(|| {
                    EditorError::ClipboardMalformedSlice {
                        reason: "link mark missing href".to_owned(),
                    }
                })?;
                ravz_doc::richtext::validate_safe_url(href)?;
                let title = obj
                    .get("title")
                    .and_then(JsonValue::as_str)
                    .map(ToOwned::to_owned);
                Mark::Link {
                    href: href.to_owned(),
                    title,
                }
            }
            "textColor" => {
                let color = obj
                    .get("color")
                    .and_then(JsonValue::as_str)
                    .ok_or_else(|| EditorError::ClipboardMalformedSlice {
                        reason: "textColor mark missing color".to_owned(),
                    })?;
                let safe = ravz_doc::richtext::validate_safe_color_token(color)?;
                Mark::TextColor { color: safe }
            }
            "highlight" => {
                let color = obj
                    .get("color")
                    .and_then(JsonValue::as_str)
                    .ok_or_else(|| EditorError::ClipboardMalformedSlice {
                        reason: "highlight mark missing color".to_owned(),
                    })?;
                let safe = ravz_doc::richtext::validate_safe_color_token(color)?;
                Mark::Highlight { color: safe }
            }
            other => {
                return Err(EditorError::ClipboardMalformedSlice {
                    reason: format!("unknown mark type {other:?}"),
                });
            }
        };
        vec.push(mark);
    }
    Ok(MarkSet::from_vec_normalized(vec))
}

fn decode_prop_value(k: &str, v: &JsonValue, depth: usize) -> Result<PropertyValue, EditorError> {
    if depth > 8 {
        return Err(EditorError::ClipboardMalformedSlice {
            reason: format!("nested property depth exceeded for key {k:?}"),
        });
    }
    match v {
        JsonValue::Null => Ok(PropertyValue::Null),
        JsonValue::Bool(b) => Ok(PropertyValue::Bool(*b)),
        JsonValue::Int(i) => Ok(PropertyValue::Int(*i)),
        JsonValue::Float(f) => Ok(PropertyValue::Float(*f)),
        JsonValue::String(s) => Ok(PropertyValue::String(s.clone())),
        JsonValue::Array(items) => {
            let mut list = Vec::with_capacity(items.len());
            for item in items {
                list.push(decode_prop_value(k, item, depth + 1)?);
            }
            Ok(PropertyValue::List(list))
        }
        JsonValue::Object(map) => {
            let mut m = BTreeMap::new();
            for (mk, mv) in map {
                m.insert(mk.clone(), decode_prop_value(mk, mv, depth + 1)?);
            }
            Ok(PropertyValue::Map(m))
        }
    }
}

fn decode_props(val: &JsonValue) -> Result<PropertyMap, EditorError> {
    let obj = val
        .as_object()
        .ok_or_else(|| EditorError::ClipboardMalformedSlice {
            reason: "properties must be a JSON object".to_owned(),
        })?;
    let mut out = BTreeMap::new();
    for (k, v) in obj {
        out.insert(k.clone(), decode_prop_value(k, v, 0)?);
    }
    Ok(out)
}

fn write_slice_node(out: &mut String, node: &SliceNode) {
    out.push_str("{\"type\":");
    push_escaped(out, node.block_type.as_str());
    out.push_str(",\"content\":[");
    for (idx, seg) in node.content.segments().iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        match seg {
            InlineSegment::Text { text, marks } => {
                out.push_str("{\"kind\":\"text\",\"text\":");
                push_escaped(out, text);
                if !marks.is_empty() {
                    out.push_str(",\"marks\":[");
                    for (mi, m) in marks.iter().enumerate() {
                        if mi > 0 {
                            out.push(',');
                        }
                        match m {
                            Mark::Bold => out.push_str("{\"type\":\"bold\"}"),
                            Mark::Italic => out.push_str("{\"type\":\"italic\"}"),
                            Mark::Underline => out.push_str("{\"type\":\"underline\"}"),
                            Mark::Strikethrough => out.push_str("{\"type\":\"strikethrough\"}"),
                            Mark::InlineCode => out.push_str("{\"type\":\"code\"}"),
                            Mark::Link { href, title } => {
                                out.push_str("{\"type\":\"link\",\"href\":");
                                push_escaped(out, href);
                                if let Some(t) = title {
                                    out.push_str(",\"title\":");
                                    push_escaped(out, t);
                                }
                                out.push('}');
                            }
                            Mark::TextColor { color } => {
                                out.push_str("{\"type\":\"textColor\",\"color\":");
                                push_escaped(out, color);
                                out.push('}');
                            }
                            Mark::Highlight { color } => {
                                out.push_str("{\"type\":\"highlight\",\"color\":");
                                push_escaped(out, color);
                                out.push('}');
                            }
                        }
                    }
                    out.push(']');
                }
                out.push('}');
            }
            InlineSegment::HardBreak => out.push_str("{\"kind\":\"hardBreak\"}"),
            InlineSegment::InlineNode { .. } => {
                out.push_str("{\"kind\":\"text\",\"text\":\"\\uFFFC\"}");
            }
        }
    }
    out.push_str("],\"properties\":{");
    for (pi, (k, v)) in node.properties.iter().enumerate() {
        if pi > 0 {
            out.push(',');
        }
        push_escaped(out, k);
        out.push(':');
        write_prop_value(out, v);
    }
    out.push_str("},\"children\":[");
    for (ci, child) in node.children.iter().enumerate() {
        if ci > 0 {
            out.push(',');
        }
        write_slice_node(out, child);
    }
    out.push_str("]}");
}

fn write_prop_value(out: &mut String, v: &PropertyValue) {
    match v {
        PropertyValue::Null => out.push_str("null"),
        PropertyValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        PropertyValue::Int(i) => out.push_str(&i.to_string()),
        PropertyValue::Float(f) => out.push_str(&f.as_f64().to_string()),
        PropertyValue::String(s) => push_escaped(out, s),
        PropertyValue::List(items) => {
            out.push('[');
            for (si, item) in items.iter().enumerate() {
                if si > 0 {
                    out.push(',');
                }
                write_prop_value(out, item);
            }
            out.push(']');
        }
        PropertyValue::Map(map) => {
            out.push('{');
            for (mi, (mk, mv)) in map.iter().enumerate() {
                if mi > 0 {
                    out.push(',');
                }
                push_escaped(out, mk);
                out.push(':');
                write_prop_value(out, mv);
            }
            out.push('}');
        }
    }
}

fn push_escaped(out: &mut String, s: &str) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let code = c as u32;
                let buf = [
                    b'\\',
                    b'u',
                    b'0',
                    b'0',
                    HEX[((code >> 4) & 0xF) as usize],
                    HEX[(code & 0xF) as usize],
                ];
                if let Ok(esc) = std::str::from_utf8(&buf) {
                    out.push_str(esc);
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
