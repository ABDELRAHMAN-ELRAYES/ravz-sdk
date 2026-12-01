use crate::ravz_doc::{parse_json_bounded, BlockId, BlockRegistry, Document, JsonValue};
use crate::ravz_editor::{InputIntent, Selection, SelectionDirection};

use crate::error::FfiError;

use super::super::helpers::{ffi_json_limits, parse_delete_unit, req_str, req_usize};
use super::primitives::{decode_slice, decode_text_position};

pub fn decode_intent(raw: &str) -> Result<InputIntent, FfiError> {
    let val = parse_json_bounded(raw, &ffi_json_limits())?;
    let obj = val
        .as_object()
        .ok_or_else(|| FfiError::InvalidWire("intent must be a JSON object".to_owned()))?;
    let kind = req_str(obj, "type")?;
    match kind {
        "InsertText" => Ok(InputIntent::InsertText {
            text: req_str(obj, "text")?.to_owned(),
        }),
        "ReplaceRange" => Ok(InputIntent::ReplaceRange {
            block_id: BlockId::from_wire_str(req_str(obj, "blockId")?)?,
            start_utf16: req_usize(obj, "startUtf16")?,
            end_utf16: req_usize(obj, "endUtf16")?,
            text: req_str(obj, "text")?.to_owned(),
        }),
        "DeleteBackward" => Ok(InputIntent::DeleteBackward {
            unit: parse_delete_unit(obj.get("unit"))?,
        }),
        "DeleteForward" => Ok(InputIntent::DeleteForward {
            unit: parse_delete_unit(obj.get("unit"))?,
        }),
        "InsertParagraph" => Ok(InputIntent::InsertParagraph),
        "InsertHardBreak" => Ok(InputIntent::InsertHardBreak),
        "StartComposition" => Ok(InputIntent::StartComposition {
            block_id: BlockId::from_wire_str(req_str(obj, "blockId")?)?,
            offset_utf16: req_usize(obj, "offsetUtf16")?,
        }),
        "UpdateComposition" => Ok(InputIntent::UpdateComposition {
            text: req_str(obj, "text")?.to_owned(),
            selection_utf16: req_usize(obj, "selectionUtf16")?,
        }),
        "CommitComposition" => Ok(InputIntent::CommitComposition {
            final_text: req_str(obj, "finalText")?.to_owned(),
        }),
        "CancelComposition" => Ok(InputIntent::CancelComposition),
        "PastePlainText" => Ok(InputIntent::PastePlainText {
            text: req_str(obj, "text")?.to_owned(),
        }),
        "PasteSlice" => {
            let slice_val = obj
                .get("slice")
                .ok_or_else(|| FfiError::InvalidWire("PasteSlice missing 'slice'".to_owned()))?;
            let slice = decode_slice(slice_val)?;
            Ok(InputIntent::PasteSlice { slice })
        }
        other => Err(FfiError::InvalidWire(format!(
            "unknown intent type {other:?}"
        ))),
    }
}

pub fn decode_selection(
    raw: &str,
    doc: &Document,
    registry: &BlockRegistry,
) -> Result<Selection, FfiError> {
    let val = parse_json_bounded(raw, &ffi_json_limits())?;
    let obj = val
        .as_object()
        .ok_or_else(|| FfiError::InvalidWire("selection must be a JSON object".to_owned()))?;
    let kind = req_str(obj, "kind")?;
    match kind {
        "none" | "None" => Ok(Selection::None),
        "collapsed" | "Collapsed" => {
            let pos = decode_text_position(obj, doc, registry)?;
            Ok(Selection::Collapsed(pos))
        }
        "textRange" | "TextRange" => {
            let anchor_obj = obj
                .get("anchor")
                .and_then(JsonValue::as_object)
                .ok_or_else(|| {
                    FfiError::InvalidWire("TextRange missing 'anchor' object".to_owned())
                })?;
            let focus_obj = obj
                .get("focus")
                .and_then(JsonValue::as_object)
                .ok_or_else(|| {
                    FfiError::InvalidWire("TextRange missing 'focus' object".to_owned())
                })?;
            let anchor = decode_text_position(anchor_obj, doc, registry)?;
            let focus = decode_text_position(focus_obj, doc, registry)?;
            let direction = match obj.get("direction").and_then(JsonValue::as_str) {
                None | Some("forward") | Some("Forward") => SelectionDirection::Forward,
                Some("backward") | Some("Backward") => SelectionDirection::Backward,
                Some(d) => return Err(FfiError::InvalidWire(format!("invalid direction {d:?}"))),
            };
            Ok(Selection::TextRange {
                anchor,
                focus,
                direction,
            })
        }
        "block" | "Block" => {
            let arr = obj
                .get("blockIds")
                .and_then(JsonValue::as_array)
                .ok_or_else(|| {
                    FfiError::InvalidWire("Block selection missing 'blockIds' array".to_owned())
                })?;
            let mut ids = Vec::with_capacity(arr.len());
            for item in arr {
                let s = item.as_str().ok_or_else(|| {
                    FfiError::InvalidWire("'blockIds' entry must be string".to_owned())
                })?;
                ids.push(BlockId::from_wire_str(s)?);
            }
            Ok(Selection::Block(ids))
        }
        other => Err(FfiError::InvalidWire(format!(
            "unknown selection kind {other:?}"
        ))),
    }
}
