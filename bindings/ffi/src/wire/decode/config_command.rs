use crate::ravz_doc::{
    parse_json_bounded, BlockId, BlockTypeId, JsonValue, PropertyMap, UnknownBlockPolicy,
};
use crate::ravz_editor::history::HistoryConfig;
use crate::ravz_editor::{Command, CompositionConflictPolicy, EditorMode};

use crate::error::FfiError;

use super::super::helpers::{
    decode_inline_attrs, decode_parent_id, decode_property_map, ffi_json_limits, opt_str,
    parse_mark_kind, req_str, req_usize,
};
use super::super::CreateConfig;
use super::primitives::{
    decode_block_id_vec, decode_child_policy, decode_opt_block_id, decode_opt_props,
    decode_rich_text_wire, decode_single_mark,
};

pub fn decode_create_config(raw: &str) -> Result<CreateConfig, FfiError> {
    if raw.trim().is_empty() {
        return Ok(CreateConfig::default());
    }
    let val = parse_json_bounded(raw, &ffi_json_limits())?;
    let obj = val
        .as_object()
        .ok_or_else(|| FfiError::InvalidWire("create config must be a JSON object".to_owned()))?;

    let mut cfg = CreateConfig::default();
    if let Some(seed_val) = obj.get("seed") {
        let seed_i64 = seed_val
            .as_i64()
            .ok_or_else(|| FfiError::InvalidWire("'seed' must be an integer".to_owned()))?;
        let seed_u64 = seed_i64 as u64;
        cfg.seed_hi = seed_u64 ^ 0x9E37_79B9_7F4A_7C15;
        cfg.seed_lo = seed_u64 ^ 0xBF58_476D_1CE4_E5B9;
        if cfg.seed_hi == 0 && cfg.seed_lo == 0 {
            cfg.seed_hi = 1;
        }
    }
    if let Some(v) = obj.get("emptyDocument") {
        cfg.empty_document = v
            .as_bool()
            .ok_or_else(|| FfiError::InvalidWire("'emptyDocument' must be boolean".to_owned()))?;
    }
    if let Some(v) = obj.get("historyMaxEntries") {
        let n = v.as_i64().ok_or_else(|| {
            FfiError::InvalidWire("'historyMaxEntries' must be integer".to_owned())
        })?;
        cfg.editor_config.history.max_depth = usize::try_from(n)
            .map_err(|_| FfiError::InvalidWire("'historyMaxEntries' must be >= 0".to_owned()))?;
    }
    if let Some(v) = obj.get("historyMaxBytes") {
        let n = v
            .as_i64()
            .ok_or_else(|| FfiError::InvalidWire("'historyMaxBytes' must be integer".to_owned()))?;
        cfg.editor_config.history.max_bytes = usize::try_from(n)
            .map_err(|_| FfiError::InvalidWire("'historyMaxBytes' must be >= 0".to_owned()))?;
    }
    if let Some(v) = obj.get("coalesceWindowMs") {
        let n = v.as_i64().ok_or_else(|| {
            FfiError::InvalidWire("'coalesceWindowMs' must be integer".to_owned())
        })?;
        cfg.editor_config.history.group_window_ms = u64::try_from(n)
            .map_err(|_| FfiError::InvalidWire("'coalesceWindowMs' must be >= 0".to_owned()))?;
    }
    if let Some(v) = obj.get("manualClockMs") {
        let n = v
            .as_i64()
            .ok_or_else(|| FfiError::InvalidWire("'manualClockMs' must be integer".to_owned()))?;
        let ms = u64::try_from(n)
            .map_err(|_| FfiError::InvalidWire("'manualClockMs' must be >= 0".to_owned()))?;
        cfg.manual_clock_ms = Some(ms);
    }
    if let Some(v) = obj.get("mode") {
        let m = v
            .as_str()
            .ok_or_else(|| FfiError::InvalidWire("'mode' must be string".to_owned()))?;
        cfg.initial_mode = match m {
            "editable" | "Editable" => EditorMode::Editable,
            "readOnly" | "ReadOnly" | "read_only" => EditorMode::ReadOnly,
            _ => return Err(FfiError::InvalidWire(format!("unknown mode {m:?}"))),
        };
    }
    if let Some(v) = obj.get("compositionConflictPolicy") {
        let p = v.as_str().ok_or_else(|| {
            FfiError::InvalidWire("'compositionConflictPolicy' must be string".to_owned())
        })?;
        cfg.editor_config.composition_conflict_policy = match p {
            "RejectWithConflict" | "rejectWithConflict" => {
                CompositionConflictPolicy::RejectWithConflict
            }
            "AutoCancel" | "autoCancel" => CompositionConflictPolicy::AutoCancel,
            _ => {
                return Err(FfiError::InvalidWire(format!(
                    "unknown compositionConflictPolicy {p:?}"
                )))
            }
        };
    }
    if let Some(v) = obj.get("unknownBlockPolicy") {
        let p = v.as_str().ok_or_else(|| {
            FfiError::InvalidWire("'unknownBlockPolicy' must be string".to_owned())
        })?;
        cfg.unknown_block_policy = match p {
            "reject" | "Reject" => UnknownBlockPolicy::Reject,
            "preserve" | "Preserve" | "preserveInert" | "PreserveInert" => {
                UnknownBlockPolicy::PreserveInert
            }
            _ => {
                return Err(FfiError::InvalidWire(format!(
                    "unknown unknownBlockPolicy {p:?}"
                )))
            }
        };
    }

    let _ = HistoryConfig::default();
    Ok(cfg)
}

pub fn decode_command(raw: &str) -> Result<Command, FfiError> {
    let val = parse_json_bounded(raw, &ffi_json_limits())?;
    let obj = val
        .as_object()
        .ok_or_else(|| FfiError::InvalidWire("command must be a JSON object".to_owned()))?;
    let kind = req_str(obj, "type")?;
    match kind {
        "InsertText" => Ok(Command::InsertText {
            text: req_str(obj, "text")?.to_owned(),
        }),
        "DeleteBackward" => Ok(Command::DeleteBackward),
        "DeleteForward" => Ok(Command::DeleteForward),
        "ToggleMark" => Ok(Command::ToggleMark {
            mark: parse_mark_kind(req_str(obj, "mark")?)?,
        }),
        "ApplyMark" => {
            let mark_val = obj.get("mark").ok_or_else(|| {
                FfiError::InvalidWire("ApplyMark missing 'mark' object".to_owned())
            })?;
            let mark = decode_single_mark(mark_val)?;
            Ok(Command::ApplyMark { mark })
        }
        "RemoveMark" => Ok(Command::RemoveMark {
            mark: parse_mark_kind(req_str(obj, "mark")?)?,
        }),
        "ApplyLink" => Ok(Command::ApplyLink {
            href: req_str(obj, "href")?.to_owned(),
            title: opt_str(obj, "title")?.map(ToOwned::to_owned),
        }),
        "RemoveLink" => Ok(Command::RemoveLink),
        "InsertBlockBefore" => {
            let target_block_id = decode_opt_block_id(obj.get("targetBlockId"))?;
            let block_type = BlockTypeId::new(req_str(obj, "blockType")?)?;
            let properties = decode_opt_props(obj.get("properties"))?;
            Ok(Command::InsertBlockBefore {
                target_block_id,
                block_type,
                properties,
            })
        }
        "InsertBlockAfter" => {
            let target_block_id = decode_opt_block_id(obj.get("targetBlockId"))?;
            let block_type = BlockTypeId::new(req_str(obj, "blockType")?)?;
            let properties = decode_opt_props(obj.get("properties"))?;
            if let Some(target) = target_block_id {
                Ok(Command::InsertBlockAfterTarget {
                    target_block_id: target,
                    block_type,
                    properties,
                })
            } else {
                Ok(Command::InsertBlockAfter {
                    block_type,
                    properties,
                })
            }
        }
        "InsertBlockAfterTarget" => {
            let target_block_id = BlockId::from_wire_str(req_str(obj, "targetBlockId")?)?;
            let block_type = BlockTypeId::new(req_str(obj, "blockType")?)?;
            let properties = decode_opt_props(obj.get("properties"))?;
            Ok(Command::InsertBlockAfterTarget {
                target_block_id,
                block_type,
                properties,
            })
        }
        "InsertChildBlock" => {
            let parent_block_id = BlockId::from_wire_str(req_str(obj, "parentBlockId")?)?;
            let block_type = BlockTypeId::new(req_str(obj, "blockType")?)?;
            let properties = decode_opt_props(obj.get("properties"))?;
            Ok(Command::InsertChildBlock {
                parent_block_id,
                block_type,
                properties,
            })
        }
        "DeleteSelectionOrBlock" => Ok(Command::DeleteSelectionOrBlock),
        "DeleteBlocks" => Ok(Command::DeleteBlocks {
            block_ids: decode_block_id_vec(obj.get("blockIds"), "blockIds")?,
        }),
        "DuplicateBlocks" => Ok(Command::DuplicateBlocks {
            block_ids: match obj.get("blockIds") {
                None | Some(JsonValue::Null) => Vec::new(),
                Some(_) => decode_block_id_vec(obj.get("blockIds"), "blockIds")?,
            },
        }),
        "SplitBlockAtSelection" => Ok(Command::SplitBlockAtSelection),
        "MergeWithPreviousBlock" => Ok(Command::MergeWithPreviousBlock),
        "MoveBlock" => Ok(Command::MoveBlock {
            block_id: BlockId::from_wire_str(req_str(obj, "blockId")?)?,
            new_parent: decode_parent_id(obj.get("newParent"))?,
            after_sibling: decode_opt_block_id(obj.get("afterSibling"))?,
        }),
        "MoveBlocks" => Ok(Command::MoveBlocks {
            block_ids: decode_block_id_vec(obj.get("blockIds"), "blockIds")?,
            new_parent: decode_parent_id(obj.get("newParent"))?,
            after_sibling: decode_opt_block_id(obj.get("afterSibling"))?,
        }),
        "MoveBlockUp" => Ok(Command::MoveBlockUp {
            block_id: BlockId::from_wire_str(req_str(obj, "blockId")?)?,
        }),
        "MoveBlockDown" => Ok(Command::MoveBlockDown {
            block_id: BlockId::from_wire_str(req_str(obj, "blockId")?)?,
        }),
        "ChangeBlockType" => {
            let block_id = BlockId::from_wire_str(req_str(obj, "blockId")?)?;
            let new_type = BlockTypeId::new(req_str(obj, "newType")?)?;
            let new_properties = decode_opt_props(obj.get("newProperties"))?;
            let child_policy = decode_child_policy(obj.get("childPolicy"))?;
            Ok(Command::ChangeBlockType {
                block_id,
                new_type,
                new_properties,
                child_policy,
            })
        }
        "TransformBlocks" => {
            let block_ids = decode_block_id_vec(obj.get("blockIds"), "blockIds")?;
            let new_type = BlockTypeId::new(req_str(obj, "newType")?)?;
            let new_properties = decode_opt_props(obj.get("newProperties"))?;
            let child_policy = decode_child_policy(obj.get("childPolicy"))?;
            Ok(Command::TransformBlocks {
                block_ids,
                new_type,
                new_properties,
                child_policy,
            })
        }
        "ReplaceBlock" => {
            let block_id = BlockId::from_wire_str(req_str(obj, "blockId")?)?;
            let block_type = BlockTypeId::new(req_str(obj, "blockType")?)?;
            let properties = decode_opt_props(obj.get("properties"))?;
            let content = match obj.get("content") {
                None | Some(JsonValue::Null) => None,
                Some(v) => Some(decode_rich_text_wire(v)?),
            };
            Ok(Command::ReplaceBlock {
                block_id,
                block_type,
                properties,
                content,
            })
        }
        "ExecuteSlashCommand" => {
            let block_id = BlockId::from_wire_str(req_str(obj, "blockId")?)?;
            let slash_start_utf16 = req_usize(obj, "slashStartUtf16")?;
            let slash_end_utf16 = req_usize(obj, "slashEndUtf16")?;
            let block_type = match opt_str(obj, "blockType")? {
                Some(bt) => Some(BlockTypeId::new(bt)?),
                None => None,
            };
            let properties = decode_opt_props(obj.get("properties"))?;
            let custom_command = opt_str(obj, "customCommand")?.map(ToOwned::to_owned);
            let custom_args = match obj.get("customArgs") {
                None | Some(JsonValue::Null) => PropertyMap::new(),
                Some(v) => decode_property_map(v)?,
            };
            Ok(Command::ExecuteSlashCommand {
                block_id,
                slash_start_utf16,
                slash_end_utf16,
                block_type,
                properties,
                custom_command,
                custom_args,
            })
        }
        "IndentBlock" => Ok(Command::IndentBlock {
            block_id: BlockId::from_wire_str(req_str(obj, "blockId")?)?,
        }),
        "OutdentBlock" => Ok(Command::OutdentBlock {
            block_id: BlockId::from_wire_str(req_str(obj, "blockId")?)?,
        }),
        "ToggleTodo" => Ok(Command::ToggleTodo {
            block_id: BlockId::from_wire_str(req_str(obj, "blockId")?)?,
        }),
        "ToggleCollapse" => Ok(Command::ToggleCollapse {
            block_id: BlockId::from_wire_str(req_str(obj, "blockId")?)?,
        }),
        "Undo" => Ok(Command::Undo),
        "Redo" => Ok(Command::Redo),
        "InsertInlineNode" => Ok(Command::InsertInlineNode {
            kind: req_str(obj, "kind")?.to_owned(),
            attrs: decode_inline_attrs(obj.get("attrs"))?,
        }),
        "UpdateBlockProperties" => {
            let block_id = BlockId::from_wire_str(req_str(obj, "blockId")?)?;
            let patch = match obj.get("patch") {
                None | Some(JsonValue::Null) => PropertyMap::new(),
                Some(v) => decode_property_map(v)?,
            };
            Ok(Command::UpdateBlockProperties { block_id, patch })
        }
        "UpdateBlockContent" => {
            let block_id = BlockId::from_wire_str(req_str(obj, "blockId")?)?;
            let content_val = obj.get("content").ok_or_else(|| {
                FfiError::InvalidWire("UpdateBlockContent missing 'content' array".to_owned())
            })?;
            let content = decode_rich_text_wire(content_val)?;
            Ok(Command::UpdateBlockContent { block_id, content })
        }
        "UpdateDocumentMetadata" => {
            let patch = match obj.get("patch") {
                None | Some(JsonValue::Null) => PropertyMap::new(),
                Some(v) => decode_property_map(v)?,
            };
            Ok(Command::UpdateDocumentMetadata { patch })
        }
        "Custom" => {
            let name = req_str(obj, "name")?.to_owned();
            let args = match obj.get("args") {
                None | Some(JsonValue::Null) => PropertyMap::new(),
                Some(v) => decode_property_map(v)?,
            };
            Ok(Command::Custom { name, args })
        }
        other => Err(FfiError::InvalidWire(format!(
            "unknown command type {other:?}"
        ))),
    }
}
