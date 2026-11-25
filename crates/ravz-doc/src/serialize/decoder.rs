use std::collections::{HashMap, HashSet};

use crate::richtext::{InlineAttrValue, InlineAttrs, InlineSegment, Mark, MarkSet, RichText};

use crate::migrate::MigrationPipeline;
use crate::model::block::{Block, BlockTypeId, PropertyMap, PropertyValue};
use crate::model::document::{Document, DocumentMetadata, CURRENT_DOCUMENT_SCHEMA_VERSION};
use crate::model::error::DocumentError;
use crate::model::ids::{BlockId, DocumentId, ParentId};
use crate::model::index::ChildrenIndex;
use crate::ordering::PositionKey;
use crate::schema::BlockRegistry;

use super::json_parser::{malformed, parse_json_bounded, JsonValue};
use super::CodecLimits;

/// Deserializes and validates a [`Document`] from JSON using default [`CodecLimits`] and an empty
/// [`MigrationPipeline`].
pub fn decode_document(json: &str, registry: &BlockRegistry) -> Result<Document, DocumentError> {
    decode_document_with_options(
        json,
        registry,
        &CodecLimits::default(),
        &MigrationPipeline::default(),
    )
}

/// Deserializes, migrates (if needed), and validates a [`Document`] from untrusted JSON bytes.
pub fn decode_document_with_options(
    json: &str,
    registry: &BlockRegistry,
    limits: &CodecLimits,
    migrations: &MigrationPipeline,
) -> Result<Document, DocumentError> {
    let raw_val = parse_json_bounded(json, limits)?;
    let raw_obj = raw_val
        .as_object()
        .ok_or_else(|| malformed(0, "document envelope must be a JSON object"))?;

    let raw_version_i64 = raw_obj
        .get("schemaVersion")
        .and_then(JsonValue::as_i64)
        .ok_or_else(|| malformed(0, "missing or non-integer 'schemaVersion'"))?;
    let raw_version = u32::try_from(raw_version_i64)
        .map_err(|_| DocumentError::UnsupportedSchemaVersion { version: 0 })?;

    let upgraded_val = if raw_version == CURRENT_DOCUMENT_SCHEMA_VERSION {
        raw_val
    } else {
        migrations.upgrade_to_current(raw_version, raw_val)?
    };

    let obj = upgraded_val
        .as_object()
        .ok_or_else(|| malformed(0, "migrated envelope must be a JSON object"))?;

    for key in obj.keys() {
        if !matches!(
            key.as_str(),
            "schemaVersion" | "documentId" | "metadata" | "deletedBlockIds" | "blocks"
        ) {
            return Err(malformed(0, format!("unexpected envelope field {key:?}")));
        }
    }

    let doc_id_str = obj
        .get("documentId")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| malformed(0, "missing or non-string 'documentId'"))?;
    let doc_id = DocumentId::from_wire_str(doc_id_str)?;

    let metadata_attrs = match obj.get("metadata") {
        None => PropertyMap::new(),
        Some(meta_val) => decode_property_map(meta_val)?,
    };

    let mut deleted_block_ids = HashSet::new();
    if let Some(del_val) = obj.get("deletedBlockIds") {
        let del_arr = del_val
            .as_array()
            .ok_or_else(|| malformed(0, "'deletedBlockIds' must be an array"))?;
        if del_arr.len() > limits.max_blocks {
            return Err(DocumentError::SerializationLimitExceeded {
                limit_name: "max_blocks",
                limit: limits.max_blocks,
            });
        }
        for item in del_arr {
            let s = item
                .as_str()
                .ok_or_else(|| malformed(0, "deletedBlockIds entry must be a string"))?;
            let bid = BlockId::from_wire_str(s)?;
            deleted_block_ids.insert(bid);
        }
    }

    let blocks_arr = obj
        .get("blocks")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| malformed(0, "missing or non-array 'blocks'"))?;

    if blocks_arr.len() > limits.max_blocks {
        return Err(DocumentError::SerializationLimitExceeded {
            limit_name: "max_blocks",
            limit: limits.max_blocks,
        });
    }

    let mut blocks: HashMap<BlockId, Block> = HashMap::with_capacity(blocks_arr.len());
    for item in blocks_arr {
        let block = decode_block(item, limits)?;
        if deleted_block_ids.contains(&block.id) || blocks.contains_key(&block.id) {
            return Err(DocumentError::DuplicateBlockId {
                raw_id: block.id.as_u128(),
            });
        }
        blocks.insert(block.id, block);
    }

    let children_index = ChildrenIndex::rebuild_from(&blocks);
    let doc = Document {
        id: doc_id,
        schema_version: CURRENT_DOCUMENT_SCHEMA_VERSION,
        metadata: DocumentMetadata {
            attributes: metadata_attrs,
        },
        blocks,
        children_index,
        deleted_block_ids,
    };

    doc.validate(registry)?;
    Ok(doc)
}

fn decode_block(val: &JsonValue, limits: &CodecLimits) -> Result<Block, DocumentError> {
    let obj = val
        .as_object()
        .ok_or_else(|| malformed(0, "block entry must be a JSON object"))?;

    for key in obj.keys() {
        if !matches!(
            key.as_str(),
            "id" | "type" | "parentId" | "position" | "properties" | "content"
        ) {
            return Err(malformed(0, format!("unexpected block field {key:?}")));
        }
    }

    let id_str = obj
        .get("id")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| malformed(0, "block missing string 'id'"))?;
    let id = BlockId::from_wire_str(id_str)?;

    let type_str = obj
        .get("type")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| malformed(0, "block missing string 'type'"))?;
    let block_type = BlockTypeId::new(type_str)?;

    let parent_id = match obj.get("parentId") {
        None | Some(JsonValue::Null) => ParentId::Root,
        Some(JsonValue::String(pid_str)) => ParentId::Block(BlockId::from_wire_str(pid_str)?),
        _ => return Err(malformed(0, "'parentId' must be null or a string ID")),
    };

    let pos_str = obj
        .get("position")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| malformed(0, "block missing string 'position'"))?;
    let position = PositionKey::new(pos_str)?;

    let properties = match obj.get("properties") {
        None => PropertyMap::new(),
        Some(p_val) => decode_property_map(p_val)?,
    };

    let content = match obj.get("content") {
        None => RichText::empty(),
        Some(c_val) => decode_rich_text(c_val, limits)?,
    };

    Ok(Block {
        id,
        block_type,
        parent_id,
        position,
        content,
        properties,
    })
}

fn decode_rich_text(val: &JsonValue, limits: &CodecLimits) -> Result<RichText, DocumentError> {
    let arr = val
        .as_array()
        .ok_or_else(|| malformed(0, "'content' must be a JSON array of inline segments"))?;

    let mut segments = Vec::with_capacity(arr.len());
    let mut total_text_bytes = 0usize;

    for seg_val in arr {
        let obj = seg_val
            .as_object()
            .ok_or_else(|| malformed(0, "inline segment must be a JSON object"))?;
        let kind = obj
            .get("kind")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| malformed(0, "inline segment missing string 'kind'"))?;

        match kind {
            "text" => {
                let text = obj
                    .get("text")
                    .and_then(JsonValue::as_str)
                    .ok_or_else(|| malformed(0, "text segment missing string 'text'"))?;
                total_text_bytes = total_text_bytes.saturating_add(text.len());
                if total_text_bytes > limits.max_block_text_bytes {
                    return Err(DocumentError::SerializationLimitExceeded {
                        limit_name: "max_block_text_bytes",
                        limit: limits.max_block_text_bytes,
                    });
                }
                let marks = match obj.get("marks") {
                    None => MarkSet::new(),
                    Some(m_val) => decode_marks(m_val)?,
                };
                segments.push(InlineSegment::Text {
                    text: text.to_owned(),
                    marks,
                });
            }
            "hard_break" => {
                total_text_bytes = total_text_bytes.saturating_add(1);
                segments.push(InlineSegment::HardBreak);
            }
            "inline_node" => {
                total_text_bytes = total_text_bytes.saturating_add(3);
                let node_type = obj
                    .get("nodeType")
                    .and_then(JsonValue::as_str)
                    .ok_or_else(|| malformed(0, "inline_node missing string 'nodeType'"))?;
                let mut attrs = InlineAttrs::new();
                if let Some(attrs_val) = obj.get("attrs") {
                    let attrs_obj = attrs_val
                        .as_object()
                        .ok_or_else(|| malformed(0, "'attrs' must be a JSON object"))?;
                    for (k, v) in attrs_obj {
                        let attr_v = match v {
                            JsonValue::Bool(b) => InlineAttrValue::Bool(*b),
                            JsonValue::Int(n) => InlineAttrValue::Int(*n),
                            JsonValue::Float(f) => InlineAttrValue::Float(*f),
                            JsonValue::String(s) => InlineAttrValue::String(s.clone()),
                            _ => {
                                return Err(malformed(
                                    0,
                                    "inline_node attr value must be bool, int, float, or string",
                                ));
                            }
                        };
                        attrs.insert(k.clone(), attr_v);
                    }
                }
                let marks = match obj.get("marks") {
                    None => MarkSet::new(),
                    Some(m_val) => decode_marks(m_val)?,
                };
                segments.push(InlineSegment::InlineNode {
                    kind: node_type.to_owned(),
                    attrs,
                    marks,
                });
            }
            other => {
                return Err(malformed(
                    0,
                    format!("unknown inline segment kind {other:?}"),
                ));
            }
        }
    }

    Ok(RichText::from_segments(segments)?)
}

fn decode_marks(val: &JsonValue) -> Result<MarkSet, DocumentError> {
    let arr = val
        .as_array()
        .ok_or_else(|| malformed(0, "'marks' must be a JSON array"))?;
    let mut marks = Vec::with_capacity(arr.len());
    for item in arr {
        match item {
            JsonValue::String(shorthand) => {
                let mark = decode_simple_mark_name(shorthand)?;
                marks.push(mark);
            }
            JsonValue::Object(obj) => {
                let mtype = obj
                    .get("type")
                    .and_then(JsonValue::as_str)
                    .ok_or_else(|| malformed(0, "mark object missing string 'type'"))?;
                if mtype == "link" {
                    let href = obj
                        .get("href")
                        .and_then(JsonValue::as_str)
                        .ok_or_else(|| malformed(0, "link mark missing string 'href'"))?;
                    let title = match obj.get("title") {
                        None | Some(JsonValue::Null) => None,
                        Some(JsonValue::String(t)) => Some(t.clone()),
                        _ => return Err(malformed(0, "link mark 'title' must be string or null")),
                    };
                    marks.push(Mark::link(href, title)?);
                } else if mtype == "textColor" {
                    let color = obj
                        .get("color")
                        .and_then(JsonValue::as_str)
                        .ok_or_else(|| malformed(0, "textColor mark missing string 'color'"))?;
                    marks.push(Mark::text_color(color)?);
                } else if mtype == "highlight" {
                    let color = obj
                        .get("color")
                        .and_then(JsonValue::as_str)
                        .ok_or_else(|| malformed(0, "highlight mark missing string 'color'"))?;
                    marks.push(Mark::highlight(color)?);
                } else {
                    marks.push(decode_simple_mark_name(mtype)?);
                }
            }
            _ => return Err(malformed(0, "mark entry must be an object or string")),
        }
    }
    Ok(MarkSet::from_marks(marks)?)
}

fn decode_simple_mark_name(name: &str) -> Result<Mark, DocumentError> {
    match name {
        "bold" => Ok(Mark::Bold),
        "italic" => Ok(Mark::Italic),
        "underline" => Ok(Mark::Underline),
        "strikethrough" => Ok(Mark::Strikethrough),
        "code" => Ok(Mark::InlineCode),
        other => Err(malformed(0, format!("unknown mark type {other:?}"))),
    }
}

fn decode_property_map(val: &JsonValue) -> Result<PropertyMap, DocumentError> {
    let obj = val
        .as_object()
        .ok_or_else(|| malformed(0, "properties/metadata must be a JSON object"))?;
    let mut out = PropertyMap::new();
    for (k, v) in obj {
        out.insert(k.clone(), decode_property_value(v)?);
    }
    Ok(out)
}

fn decode_property_value(val: &JsonValue) -> Result<PropertyValue, DocumentError> {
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
        JsonValue::Object(map) => {
            let mut out = PropertyMap::new();
            for (k, v) in map {
                out.insert(k.clone(), decode_property_value(v)?);
            }
            Ok(PropertyValue::Map(out))
        }
    }
}
