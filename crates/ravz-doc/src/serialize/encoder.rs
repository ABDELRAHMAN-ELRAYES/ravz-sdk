use crate::richtext::{InlineAttrValue, InlineSegment, Mark, MarkSet, RichText};

use crate::model::block::{Block, PropertyMap, PropertyValue};
use crate::model::document::Document;
use crate::model::error::DocumentError;
use crate::model::ids::{BlockId, ParentId};

use super::CodecLimits;

const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";

/// Serializes `doc` into canonical, deterministic versioned JSON enforcing `CodecLimits::default()`.
pub fn encode_document(doc: &Document) -> Result<String, DocumentError> {
    encode_document_with_limits(doc, &CodecLimits::default())
}

/// Serializes `doc` into canonical versioned JSON with explicit [`CodecLimits`].
pub fn encode_document_with_limits(
    doc: &Document,
    limits: &CodecLimits,
) -> Result<String, DocumentError> {
    if doc.block_count() > limits.max_blocks {
        return Err(DocumentError::SerializationLimitExceeded {
            limit_name: "max_blocks",
            limit: limits.max_blocks,
        });
    }

    let mut out = String::with_capacity(256 + doc.block_count() * 128);
    out.push('{');

    // 1. schemaVersion
    out.push_str("\"schemaVersion\":");
    out.push_str(&doc.schema_version.to_string());

    // 2. documentId
    out.push_str(",\"documentId\":");
    write_json_string(&mut out, &doc.id.to_wire_string());

    // 3. metadata (BTreeMap -> deterministically sorted keys)
    out.push_str(",\"metadata\":");
    write_property_map(&mut out, &doc.metadata.attributes, 1, limits)?;

    // 4. deletedBlockIds (sorted ascending)
    out.push_str(",\"deletedBlockIds\":[");
    let mut deleted: Vec<BlockId> = doc.deleted_block_ids.iter().copied().collect();
    deleted.sort();
    for (idx, id) in deleted.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        write_json_string(&mut out, &id.to_wire_string());
    }
    out.push(']');

    // 4b. requiredExtensions (canonical sorted/deduped, omitted when empty)
    if !doc.required_extensions.is_empty() {
        let mut reqs = doc.required_extensions.clone();
        reqs.sort();
        reqs.dedup();
        out.push_str(",\"requiredExtensions\":[");
        for (idx, ext) in reqs.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            write_json_string(&mut out, ext);
        }
        out.push(']');
    }

    // 5. blocks (canonical pre-order document traversal)
    out.push_str(",\"blocks\":[");
    let ordered_ids = doc.traverse_preorder();
    for (idx, id) in ordered_ids.iter().enumerate() {
        let Some(block) = doc.blocks.get(id) else {
            continue;
        };
        if block.content.len_utf8() > limits.max_block_text_bytes {
            return Err(DocumentError::SerializationLimitExceeded {
                limit_name: "max_block_text_bytes",
                limit: limits.max_block_text_bytes,
            });
        }
        if idx > 0 {
            out.push(',');
        }
        write_block(&mut out, block, doc.block_extras.get(id), limits)?;
        if out.len() > limits.max_payload_bytes {
            return Err(DocumentError::SerializationLimitExceeded {
                limit_name: "max_payload_bytes",
                limit: limits.max_payload_bytes,
            });
        }
    }
    out.push(']');

    // 6. extras (preserved unknown top-level envelope fields, omitted when empty)
    if !doc.envelope_extras.is_empty() {
        out.push_str(",\"extras\":");
        write_property_map(&mut out, &doc.envelope_extras, 1, limits)?;
    }
    out.push('}');

    if out.len() > limits.max_payload_bytes {
        return Err(DocumentError::SerializationLimitExceeded {
            limit_name: "max_payload_bytes",
            limit: limits.max_payload_bytes,
        });
    }
    Ok(out)
}

fn write_block(
    out: &mut String,
    block: &Block,
    extras: Option<&PropertyMap>,
    limits: &CodecLimits,
) -> Result<(), DocumentError> {
    out.push_str("{\"id\":");
    write_json_string(out, &block.id.to_wire_string());
    out.push_str(",\"type\":");
    write_json_string(out, block.block_type.as_str());
    out.push_str(",\"parentId\":");
    match block.parent_id {
        ParentId::Root => out.push_str("null"),
        ParentId::Block(pid) => write_json_string(out, &pid.to_wire_string()),
    }
    out.push_str(",\"position\":");
    write_json_string(out, block.position.as_str());
    out.push_str(",\"properties\":");
    write_property_map(out, &block.properties, 2, limits)?;
    out.push_str(",\"content\":");
    write_rich_text(out, &block.content);
    if let Some(ext) = extras {
        if !ext.is_empty() {
            out.push_str(",\"extras\":");
            write_property_map(out, ext, 2, limits)?;
        }
    }
    out.push('}');
    Ok(())
}

fn write_rich_text(out: &mut String, rt: &RichText) {
    out.push('[');
    for (idx, seg) in rt.segments().iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        match seg {
            InlineSegment::Text { text, marks } => {
                out.push_str("{\"kind\":\"text\",\"text\":");
                write_json_string(out, text);
                out.push_str(",\"marks\":");
                write_marks(out, marks);
                out.push('}');
            }
            InlineSegment::HardBreak => {
                out.push_str("{\"kind\":\"hard_break\"}");
            }
            InlineSegment::InlineNode { kind, attrs, marks } => {
                out.push_str("{\"kind\":\"inline_node\",\"nodeType\":");
                write_json_string(out, kind);
                out.push_str(",\"attrs\":{");
                for (a_idx, (k, v)) in attrs.iter().enumerate() {
                    if a_idx > 0 {
                        out.push(',');
                    }
                    write_json_string(out, k);
                    out.push(':');
                    match v {
                        InlineAttrValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
                        InlineAttrValue::Int(n) => out.push_str(&n.to_string()),
                        InlineAttrValue::Float(f) => out.push_str(&f.to_string()),
                        InlineAttrValue::String(s) => write_json_string(out, s),
                    }
                }
                out.push_str("},\"marks\":");
                write_marks(out, marks);
                out.push('}');
            }
        }
    }
    out.push(']');
}

fn write_marks(out: &mut String, marks: &MarkSet) {
    out.push('[');
    for (idx, m) in marks.iter().enumerate() {
        if idx > 0 {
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
                write_json_string(out, href);
                out.push_str(",\"title\":");
                match title {
                    Some(t) => write_json_string(out, t),
                    None => out.push_str("null"),
                }
                out.push('}');
            }
            Mark::TextColor { color } => {
                out.push_str("{\"type\":\"textColor\",\"color\":");
                write_json_string(out, color);
                out.push('}');
            }
            Mark::Highlight { color } => {
                out.push_str("{\"type\":\"highlight\",\"color\":");
                write_json_string(out, color);
                out.push('}');
            }
        }
    }
    out.push(']');
}

fn write_property_map(
    out: &mut String,
    map: &PropertyMap,
    depth: usize,
    limits: &CodecLimits,
) -> Result<(), DocumentError> {
    if depth > limits.max_json_depth {
        return Err(DocumentError::SerializationLimitExceeded {
            limit_name: "max_json_depth",
            limit: limits.max_json_depth,
        });
    }
    out.push('{');
    for (idx, (k, v)) in map.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        write_json_string(out, k);
        out.push(':');
        write_property_value(out, v, depth + 1, limits)?;
    }
    out.push('}');
    Ok(())
}

fn write_property_value(
    out: &mut String,
    val: &PropertyValue,
    depth: usize,
    limits: &CodecLimits,
) -> Result<(), DocumentError> {
    if depth > limits.max_json_depth {
        return Err(DocumentError::SerializationLimitExceeded {
            limit_name: "max_json_depth",
            limit: limits.max_json_depth,
        });
    }
    match val {
        PropertyValue::Null => out.push_str("null"),
        PropertyValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        PropertyValue::Int(n) => out.push_str(&n.to_string()),
        PropertyValue::Float(f) => out.push_str(&f.to_string()),
        PropertyValue::String(s) => write_json_string(out, s),
        PropertyValue::List(items) => {
            out.push('[');
            for (idx, item) in items.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_property_value(out, item, depth + 1, limits)?;
            }
            out.push(']');
        }
        PropertyValue::Map(m) => write_property_map(out, m, depth, limits)?,
    }
    Ok(())
}

fn write_json_string(out: &mut String, s: &str) {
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
                let hex = [
                    b'\\',
                    b'u',
                    b'0',
                    b'0',
                    HEX_LOWER[((code >> 4) & 0xF) as usize],
                    HEX_LOWER[(code & 0xF) as usize],
                ];
                if let Ok(esc) = std::str::from_utf8(&hex) {
                    out.push_str(esc);
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
