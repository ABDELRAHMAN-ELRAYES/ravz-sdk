//! Conservative, deterministic document recovery (`LoadMode::Recovering`, ADR D11).
//!
//! Never silently discards text: unrecoverable blocks are quarantined with their extracted text
//! scalars, orphaned blocks and cycle edges are deterministically re-attached under `ParentId::Root`,
//! invalid ordering keys are regenerated, and the recovered document is guaranteed to pass
//! `validate_document`.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::model::block::{Block, BlockTypeId};
use crate::model::document::{Document, MAX_NESTING_DEPTH};
use crate::model::error::DocumentError;
use crate::model::ids::{BlockId, DocumentId, ParentId};
use crate::ordering::PositionKey;
use crate::richtext::RichText;
use crate::schema::{builtin, BlockRegistry};
use crate::serialize::{decode_document, parse_json_bounded, CodecLimits, JsonValue};

use super::check::validate_document;

/// Controls whether loading rejects structural violations or conservatively repairs them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LoadMode {
    /// Any invariant violation returns `Err`.
    Strict,
    /// Conservatively repairs structural defects and quarantines unsalvageable blocks.
    Recovering,
}

/// Non-fatal diagnostic emitted during document loading or recovery.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RecoveryDiagnostic {
    pub code: &'static str,
    pub block_id: Option<BlockId>,
    pub detail: String,
}

/// Raw block entry that could not be represented validly; preserves extracted text scalars so
/// recovery satisfies content conservation.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct QuarantinedBlock {
    pub raw_id: Option<String>,
    pub text_scalars: String,
    pub reason: String,
}

/// Result returned by [`decode_document_with_mode`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RecoveryReport {
    pub document: Document,
    pub diagnostics: Vec<RecoveryDiagnostic>,
    pub quarantined: Vec<QuarantinedBlock>,
}

/// Loads a document in either [`LoadMode::Strict`] or [`LoadMode::Recovering`].
pub fn decode_document_with_mode(
    json: &str,
    registry: &BlockRegistry,
    mode: LoadMode,
) -> Result<RecoveryReport, DocumentError> {
    if mode == LoadMode::Strict {
        let document = decode_document(json, registry)?;
        return Ok(RecoveryReport {
            document,
            diagnostics: Vec::new(),
            quarantined: Vec::new(),
        });
    }

    // Fast path: if already strictly valid, recovery is an exact no-op (idempotent).
    if let Ok(document) = decode_document(json, registry) {
        return Ok(RecoveryReport {
            document,
            diagnostics: Vec::new(),
            quarantined: Vec::new(),
        });
    }

    let limits = CodecLimits::default();
    let root = parse_json_bounded(json, &limits)?;
    let obj = root
        .as_object()
        .ok_or_else(|| DocumentError::MalformedJson {
            offset: 0,
            reason: "document envelope must be a JSON object".to_owned(),
        })?;

    let doc_id = obj
        .get("documentId")
        .and_then(JsonValue::as_str)
        .and_then(|s| DocumentId::from_wire_str(s).ok())
        .or_else(|| DocumentId::new(1).ok())
        .ok_or(DocumentError::ZeroReservedId { kind: "DocumentId" })?;

    let mut diagnostics = Vec::new();
    let mut quarantined = Vec::new();
    let mut blocks_by_id: BTreeMap<BlockId, Block> = BTreeMap::new();
    let mut needs_key_repair = false;

    let raw_blocks = obj
        .get("blocks")
        .and_then(JsonValue::as_array)
        .map(<[JsonValue]>::to_vec)
        .unwrap_or_default();

    for (idx, item) in raw_blocks.iter().enumerate() {
        let Some(bobj) = item.as_object() else {
            quarantined.push(QuarantinedBlock {
                raw_id: None,
                text_scalars: String::new(),
                reason: format!("block entry #{idx} is not a JSON object"),
            });
            continue;
        };

        let raw_id_str = bobj
            .get("id")
            .and_then(JsonValue::as_str)
            .map(str::to_owned);
        let extracted_text = extract_plain_text(bobj.get("content"));

        let Some(block_id) = raw_id_str
            .as_deref()
            .and_then(|s| BlockId::from_wire_str(s).ok())
        else {
            quarantined.push(QuarantinedBlock {
                raw_id: raw_id_str,
                text_scalars: extracted_text,
                reason: "invalid or reserved zero blockId".to_owned(),
            });
            continue;
        };

        if blocks_by_id.contains_key(&block_id) {
            quarantined.push(QuarantinedBlock {
                raw_id: raw_id_str,
                text_scalars: extracted_text,
                reason: format!("duplicate blockId {block_id}"),
            });
            continue;
        }

        let block_type = match bobj
            .get("type")
            .and_then(JsonValue::as_str)
            .and_then(|s| BlockTypeId::new(s).ok())
        {
            Some(bt) if registry.get(&bt).is_some() => bt,
            _ => {
                diagnostics.push(RecoveryDiagnostic {
                    code: "SCH-UNKNOWN-BLOCK",
                    block_id: Some(block_id),
                    detail: "unknown or invalid block type downgraded to core.paragraph".to_owned(),
                });
                BlockTypeId::from_static(builtin::PARAGRAPH)
            }
        };

        let parent_id = match bobj.get("parentId") {
            None | Some(JsonValue::Null) => ParentId::Root,
            Some(JsonValue::String(s)) => match BlockId::from_wire_str(s) {
                Ok(pid) => ParentId::Block(pid),
                Err(_) => {
                    diagnostics.push(RecoveryDiagnostic {
                        code: "STR-MISSING-PARENT",
                        block_id: Some(block_id),
                        detail: format!("invalid parentId {s:?} re-attached to Root"),
                    });
                    ParentId::Root
                }
            },
            _ => {
                diagnostics.push(RecoveryDiagnostic {
                    code: "STR-MISSING-PARENT",
                    block_id: Some(block_id),
                    detail: "non-string parentId re-attached to Root".to_owned(),
                });
                ParentId::Root
            }
        };

        let position = match bobj
            .get("position")
            .and_then(JsonValue::as_str)
            .and_then(|s| PositionKey::new(s.to_owned()).ok())
        {
            Some(pos) => pos,
            None => {
                needs_key_repair = true;
                diagnostics.push(RecoveryDiagnostic {
                    code: "ORD-INVALID-KEY",
                    block_id: Some(block_id),
                    detail: "invalid position key scheduled for deterministic regeneration"
                        .to_owned(),
                });
                PositionKey::initial()
            }
        };

        let content = RichText::plain(extracted_text);
        let props = registry
            .get(&block_type)
            .map(|def| def.validator.default_properties())
            .unwrap_or_default();

        blocks_by_id.insert(
            block_id,
            Block {
                id: block_id,
                block_type,
                parent_id,
                position,
                content,
                properties: props,
            },
        );
    }

    // 1. Re-attach orphaned blocks & disallowed parent-child pairs to Root.
    let all_ids: Vec<BlockId> = blocks_by_id.keys().copied().collect();
    for id in &all_ids {
        let Some(blk) = blocks_by_id.get(id) else {
            continue;
        };
        let parent_id = blk.parent_id;
        let child_type = blk.block_type.clone();
        if let ParentId::Block(pid) = parent_id {
            let parent_ok = if pid == *id {
                false
            } else if let Some(pblk) = blocks_by_id.get(&pid) {
                registry
                    .validate_parent_child(pid.as_u128(), &pblk.block_type, &child_type)
                    .is_ok()
            } else {
                false
            };
            if !parent_ok {
                if let Some(mblk) = blocks_by_id.get_mut(id) {
                    mblk.parent_id = ParentId::Root;
                }
                diagnostics.push(RecoveryDiagnostic {
                    code: if pid == *id {
                        "STR-CYCLE-DETECTED"
                    } else {
                        "STR-MISSING-PARENT"
                    },
                    block_id: Some(*id),
                    detail: format!("re-attached block {id} from invalid parent {pid} to Root"),
                });
            }
        }
    }

    // 2. Break any remaining parent cycles or excessive depth deterministically.
    for id in &all_ids {
        let mut cursor = *id;
        let mut seen = HashSet::new();
        let mut depth = 0usize;
        let mut break_to_root = false;
        let mut diag_code = "STR-CYCLE-DETECTED";

        while let Some(blk) = blocks_by_id.get(&cursor) {
            if !seen.insert(cursor) {
                break_to_root = true;
                diag_code = "STR-CYCLE-DETECTED";
                break;
            }
            depth += 1;
            if depth > MAX_NESTING_DEPTH {
                break_to_root = true;
                diag_code = "STR-MAX-DEPTH";
                break;
            }
            match blk.parent_id {
                ParentId::Root => break,
                ParentId::Block(pid) => cursor = pid,
            }
        }

        if break_to_root {
            if let Some(mblk) = blocks_by_id.get_mut(id) {
                mblk.parent_id = ParentId::Root;
            }
            diagnostics.push(RecoveryDiagnostic {
                code: diag_code,
                block_id: Some(*id),
                detail: format!("re-attached block {id} to Root to restore acyclic bounded tree"),
            });
        }
    }

    // 3. Regenerate position keys cleanly if any key was invalid or duplicated under a parent.
    let mut by_parent: BTreeMap<ParentId, Vec<BlockId>> = BTreeMap::new();
    for (id, blk) in &blocks_by_id {
        by_parent.entry(blk.parent_id).or_default().push(*id);
    }
    for siblings in by_parent.values_mut() {
        siblings.sort_by(|a, b| {
            let ka = blocks_by_id
                .get(a)
                .map(|x| x.position.as_str())
                .unwrap_or("");
            let kb = blocks_by_id
                .get(b)
                .map(|x| x.position.as_str())
                .unwrap_or("");
            ka.cmp(kb).then_with(|| a.cmp(b))
        });
        let has_dup = siblings.windows(2).any(|w| {
            let ka = blocks_by_id.get(&w[0]).map(|x| x.position.as_str());
            let kb = blocks_by_id.get(&w[1]).map(|x| x.position.as_str());
            ka == kb
        });
        if needs_key_repair || has_dup {
            let fresh_keys = PositionKey::rebalance_keys(siblings.len());
            for (sid, key) in siblings.iter().zip(fresh_keys) {
                if let Some(mblk) = blocks_by_id.get_mut(sid) {
                    mblk.position = key;
                }
            }
        }
    }

    let mut map: HashMap<BlockId, Block> = HashMap::with_capacity(blocks_by_id.len());
    for (k, v) in blocks_by_id {
        map.insert(k, v);
    }

    let mut doc = Document::new(doc_id);
    doc.blocks = map;
    doc.rebuild_indexes();
    validate_document(&doc, registry)?;

    Ok(RecoveryReport {
        document: doc,
        diagnostics,
        quarantined,
    })
}

fn extract_plain_text(content: Option<&JsonValue>) -> String {
    let Some(arr) = content.and_then(JsonValue::as_array) else {
        return String::new();
    };
    let mut out = String::new();
    for seg in arr {
        if let Some(t) = seg
            .as_object()
            .and_then(|o| o.get("text"))
            .and_then(JsonValue::as_str)
        {
            out.push_str(t);
        }
    }
    out
}
