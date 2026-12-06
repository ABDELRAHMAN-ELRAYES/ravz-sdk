//! Extension host boundary bridge (`Phase 5 §15.1`–`§15.3`, `ADR-X06`).
//!
//! Bridges `ravz-extension` (`ExtensionHost`, `HandlerPort`, `ExtDiag`, `ResolvedUiItem`) across
//! the single `ravz-api` boundary protocol so Rust, TypeScript/WASM, Swift, and Kotlin share
//! byte-identical behavior and error codes (`EXT-001`..`EXT-022`, `LIM-EXT-*`).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use ravz_doc::kernel::Bias;
use ravz_doc::richtext::{InlineAttrValue, InlineAttrs};
use ravz_doc::{
    parse_json_bounded, BlockId, BlockTypeId, CodecLimits, Document, JsonValue, PropertyMap,
    PropertyValue,
};
use ravz_editor::plugins::{Decoration, DecorationId, DecorationTarget};
use ravz_extension::{
    AssembledSchema, CommitEventView, ExtDiag, ExtensionHost, HandlerCallReturn, HandlerContext,
    HandlerFault, HandlerOutcome, HandlerPort, ProposedOp, ResolvedUiItem, Severity,
};

use crate::errors::ApiError;
use crate::protocol::codec::{encode_prop_map_into, json_escape};

/// Host-provided extension callback service (`Phase 5 §15.2`, `experimental` tier).
///
/// Bindings (`ravz-wasm`, `ravz-uniffi`) implement this trait over a single JSON-framed host
/// callback invoked with **zero internal editor locks held** (`BND-007`), catching any host-language
/// exception at the FFI shim and returning `Err(reason)` or a structured JSON outcome.
pub trait HostExtensionService: Send + Sync {
    /// Returns a stable identity string if the host supplies `T2` handlers for `extension_id`.
    /// Used by idempotent registration (`EXT-003` if re-registered with a different identity).
    fn handler_identity(&self, extension_id: &str) -> Option<String>;

    /// Invokes a named command, event, or decoration handler serialized per
    /// `contracts/schemas/v1/extension/test-handler-pack.schema.json`.
    fn invoke_handler_json(&self, request_json: &str) -> Result<String, String>;
}

/// Rust-native [`HostExtensionService`] backed by direct `Arc<dyn HandlerPort>` instances.
#[derive(Clone, Default)]
pub struct RustExtensionPortRegistry {
    ports: BTreeMap<String, Arc<dyn HandlerPort>>,
}

impl fmt::Debug for RustExtensionPortRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RustExtensionPortRegistry")
            .field("extensions", &self.ports.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl RustExtensionPortRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, extension_id: impl Into<String>, port: Arc<dyn HandlerPort>) {
        self.ports.insert(extension_id.into(), port);
    }

    #[must_use]
    pub fn get_port(&self, extension_id: &str) -> Option<Arc<dyn HandlerPort>> {
        self.ports.get(extension_id).cloned()
    }
}

/// Adapts a [`HostExtensionService`] (WASM JS callback or Native C-ABI callback) into a
/// [`ravz_extension::HandlerPort`] for one `extension_id`.
pub struct WireExtensionHandlerPort {
    extension_id: String,
    identity: String,
    service: Arc<dyn HostExtensionService>,
    max_callback_bytes: usize,
}

impl fmt::Debug for WireExtensionHandlerPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WireExtensionHandlerPort")
            .field("extension_id", &self.extension_id)
            .field("identity", &self.identity)
            .finish()
    }
}

impl WireExtensionHandlerPort {
    #[must_use]
    pub fn new(
        extension_id: impl Into<String>,
        identity: impl Into<String>,
        service: Arc<dyn HostExtensionService>,
        max_callback_bytes: usize,
    ) -> Self {
        Self {
            extension_id: extension_id.into(),
            identity: identity.into(),
            service,
            max_callback_bytes,
        }
    }
}

impl HandlerPort for WireExtensionHandlerPort {
    fn handler_identity(&self) -> &str {
        &self.identity
    }

    #[allow(clippy::panic)]
    fn invoke_command(&self, handler_name: &str, ctx: &HandlerContext) -> HandlerCallReturn {
        let mut req = String::from("{\"args\":");
        encode_prop_map_into(&ctx.args, &mut req);
        req.push_str(",\"blockCount\":");
        req.push_str(&ctx.block_count.to_string());
        req.push_str(",\"commandId\":");
        json_escape(&ctx.command_id, &mut req);
        req.push_str(",\"extensionId\":");
        json_escape(&ctx.extension_id, &mut req);
        req.push_str(",\"focusedBlockId\":");
        match ctx.focused_block_id {
            Some(bid) => json_escape(&bid.as_u128().to_string(), &mut req),
            None => req.push_str("null"),
        }
        req.push_str(",\"focusedBlockText\":");
        match &ctx.focused_block_text {
            Some(t) => json_escape(t, &mut req),
            None => req.push_str("null"),
        }
        req.push_str(",\"focusedOffsetUtf8\":");
        match ctx.focused_offset_utf8 {
            Some(off) => req.push_str(&off.to_string()),
            None => req.push_str("null"),
        }
        req.push_str(",\"handlerName\":");
        json_escape(handler_name, &mut req);
        req.push_str(",\"kind\":\"command\",\"revision\":");
        json_escape(&ctx.revision.to_string(), &mut req);
        req.push('}');

        let raw_resp = match self.service.invoke_handler_json(&req) {
            Ok(s) => s,
            Err(err_msg) => {
                if err_msg.contains("REENTRANT_CALL") {
                    return HandlerCallReturn {
                        outcome: Err(HandlerFault::ReentrantDispatch),
                        elapsed_us: 10,
                    };
                }
                return HandlerCallReturn {
                    outcome: Err(HandlerFault::ThrewOrPanicked { detail: err_msg }),
                    elapsed_us: 10,
                };
            }
        };

        decode_command_handler_response(&raw_resp, self.max_callback_bytes)
    }

    fn on_event(&self, handler_name: &str, event: &CommitEventView) -> Result<u64, HandlerFault> {
        let mut req = String::from("{\"extensionId\":");
        json_escape(&self.extension_id, &mut req);
        req.push_str(",\"handlerName\":");
        json_escape(handler_name, &mut req);
        req.push_str(",\"kind\":\"event\",\"originExtension\":");
        match &event.origin_extension {
            Some(ext) => json_escape(ext, &mut req),
            None => req.push_str("null"),
        }
        req.push_str(",\"revision\":");
        json_escape(&event.revision.to_string(), &mut req);
        req.push_str(",\"selectionChanged\":");
        req.push_str(if event.selection_changed {
            "true"
        } else {
            "false"
        });
        req.push_str(",\"touchedBlockCount\":");
        req.push_str(&event.touched_block_count.to_string());
        req.push('}');

        match self.service.invoke_handler_json(&req) {
            Ok(raw) => {
                let lim = CodecLimits {
                    max_payload_bytes: self.max_callback_bytes,
                    ..CodecLimits::default()
                };
                if let Ok(val) = parse_json_bounded(&raw, &lim) {
                    if let Some(obj) = val.as_object() {
                        if obj.get("status").and_then(JsonValue::as_str) == Some("fault") {
                            let detail = obj
                                .get("detail")
                                .and_then(JsonValue::as_str)
                                .unwrap_or("event handler fault")
                                .to_owned();
                            return Err(HandlerFault::ThrewOrPanicked { detail });
                        }
                        let elapsed = obj
                            .get("elapsedUs")
                            .and_then(JsonValue::as_i64)
                            .unwrap_or(10)
                            .max(0) as u64;
                        return Ok(elapsed);
                    }
                }
                Ok(10)
            }
            Err(detail) => Err(HandlerFault::ThrewOrPanicked { detail }),
        }
    }

    fn provide_decorations(
        &self,
        handler_name: &str,
        doc: &Document,
    ) -> Result<(Vec<Decoration>, u64), HandlerFault> {
        let first_block = doc.children_of(ravz_doc::ParentId::Root).first().copied();
        let first_len = first_block
            .and_then(|bid| doc.block(bid))
            .map_or(0, |b| b.content.len_utf8());
        let mut req = String::from("{\"blockCount\":");
        req.push_str(&doc.block_count().to_string());
        req.push_str(",\"extensionId\":");
        json_escape(&self.extension_id, &mut req);
        req.push_str(",\"firstBlockId\":");
        match first_block {
            Some(bid) => json_escape(&bid.as_u128().to_string(), &mut req),
            None => req.push_str("null"),
        }
        req.push_str(",\"firstBlockLenUtf8\":");
        req.push_str(&first_len.to_string());
        req.push_str(",\"handlerName\":");
        json_escape(handler_name, &mut req);
        req.push_str(",\"kind\":\"decorations\"}");

        let raw = self
            .service
            .invoke_handler_json(&req)
            .map_err(|detail| HandlerFault::ThrewOrPanicked { detail })?;
        decode_decorations_response(&raw, self.max_callback_bytes)
    }
}

fn decode_command_handler_response(raw: &str, max_bytes: usize) -> HandlerCallReturn {
    if raw.len() > max_bytes {
        return HandlerCallReturn {
            outcome: Ok(HandlerOutcome::Malformed {
                detail: "handler response exceeds maxCallbackResultBytes".to_owned(),
            }),
            elapsed_us: 10,
        };
    }
    let lim = CodecLimits {
        max_payload_bytes: max_bytes,
        ..CodecLimits::default()
    };
    let Ok(val) = parse_json_bounded(raw, &lim) else {
        return HandlerCallReturn {
            outcome: Ok(HandlerOutcome::Malformed {
                detail: "handler response is not valid JSON".to_owned(),
            }),
            elapsed_us: 10,
        };
    };
    let Some(obj) = val.as_object() else {
        return HandlerCallReturn {
            outcome: Ok(HandlerOutcome::Malformed {
                detail: "handler response must be a JSON object".to_owned(),
            }),
            elapsed_us: 10,
        };
    };
    let elapsed_us = obj
        .get("elapsedUs")
        .and_then(JsonValue::as_i64)
        .unwrap_or(20)
        .max(0) as u64;
    let Some(status) = obj.get("status").and_then(JsonValue::as_str) else {
        return HandlerCallReturn {
            outcome: Ok(HandlerOutcome::Malformed {
                detail: "handler response missing 'status'".to_owned(),
            }),
            elapsed_us,
        };
    };

    match status {
        "propose" => {
            let Some(arr) = obj.get("ops").and_then(JsonValue::as_array) else {
                return HandlerCallReturn {
                    outcome: Ok(HandlerOutcome::Malformed {
                        detail: "propose status requires 'ops' array".to_owned(),
                    }),
                    elapsed_us,
                };
            };
            let mut ops = Vec::with_capacity(arr.len());
            for item in arr {
                match decode_proposed_op(item) {
                    Ok(op) => ops.push(op),
                    Err(detail) => {
                        return HandlerCallReturn {
                            outcome: Ok(HandlerOutcome::Malformed { detail }),
                            elapsed_us,
                        }
                    }
                }
            }
            HandlerCallReturn {
                outcome: Ok(HandlerOutcome::Propose { ops }),
                elapsed_us,
            }
        }
        "not_applicable" => HandlerCallReturn {
            outcome: Ok(HandlerOutcome::NotApplicable),
            elapsed_us,
        },
        "rejected" => {
            let reason_code = obj
                .get("reasonCode")
                .and_then(JsonValue::as_str)
                .unwrap_or("")
                .to_owned();
            let message = obj
                .get("message")
                .and_then(JsonValue::as_str)
                .unwrap_or("rejected")
                .to_owned();
            HandlerCallReturn {
                outcome: Ok(HandlerOutcome::Rejected {
                    reason_code,
                    message,
                }),
                elapsed_us,
            }
        }
        "fault" => {
            let fault_kind = obj
                .get("faultKind")
                .and_then(JsonValue::as_str)
                .unwrap_or("threw");
            let detail = obj
                .get("detail")
                .and_then(JsonValue::as_str)
                .unwrap_or("host handler fault")
                .to_owned();
            if fault_kind == "reentrant" || detail.contains("REENTRANT_CALL") {
                HandlerCallReturn {
                    outcome: Err(HandlerFault::ReentrantDispatch),
                    elapsed_us,
                }
            } else {
                HandlerCallReturn {
                    outcome: Err(HandlerFault::ThrewOrPanicked { detail }),
                    elapsed_us,
                }
            }
        }
        other => HandlerCallReturn {
            outcome: Ok(HandlerOutcome::Malformed {
                detail: format!("unknown handler response status '{other}'"),
            }),
            elapsed_us,
        },
    }
}

fn decode_proposed_op(val: &JsonValue) -> Result<ProposedOp, String> {
    let o = val
        .as_object()
        .ok_or_else(|| "proposed op must be an object".to_owned())?;
    let op = o
        .get("op")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| "proposed op missing 'op'".to_owned())?;
    match op {
        "insert_text_at_cursor" => {
            let text = o
                .get("text")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| "insert_text_at_cursor requires 'text'".to_owned())?
                .to_owned();
            Ok(ProposedOp::InsertTextAtCursor { text })
        }
        "insert_block_after_cursor" => {
            let bt = o
                .get("blockType")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| "insert_block_after_cursor requires 'blockType'".to_owned())?;
            let block_type = BlockTypeId::new(bt).map_err(|e| e.to_string())?;
            let text = o
                .get("text")
                .and_then(JsonValue::as_str)
                .unwrap_or("")
                .to_owned();
            let properties = decode_json_prop_map(o.get("properties"))?;
            Ok(ProposedOp::InsertBlockAfterCursor {
                block_type,
                text,
                properties,
            })
        }
        "update_focused_block_properties" => {
            let patch = decode_json_prop_map(o.get("patch"))?;
            Ok(ProposedOp::UpdateFocusedBlockProperties { patch })
        }
        "change_focused_block_type" => {
            let bt = o
                .get("newType")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| "change_focused_block_type requires 'newType'".to_owned())?;
            let new_type = BlockTypeId::new(bt).map_err(|e| e.to_string())?;
            let properties = decode_json_prop_map(o.get("properties"))?;
            Ok(ProposedOp::ChangeFocusedBlockType {
                new_type,
                properties,
            })
        }
        "insert_inline_atom_at_cursor" => {
            let kind = o
                .get("kind")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| "insert_inline_atom_at_cursor requires 'kind'".to_owned())?
                .to_owned();
            let mut attrs = InlineAttrs::new();
            if let Some(ao) = o.get("attrs").and_then(JsonValue::as_object) {
                for (k, v) in ao {
                    let iv = match v {
                        JsonValue::Bool(b) => InlineAttrValue::Bool(*b),
                        JsonValue::Int(i) => InlineAttrValue::Int(*i),
                        JsonValue::String(s) => InlineAttrValue::String(s.clone()),
                        _ => return Err(format!("unsupported inline attr value on '{k}'")),
                    };
                    attrs.insert(k.clone(), iv);
                }
            }
            Ok(ProposedOp::InsertInlineAtomAtCursor { kind, attrs })
        }
        other => Err(format!("unknown proposed op '{other}'")),
    }
}

fn decode_json_prop_map(val: Option<&JsonValue>) -> Result<PropertyMap, String> {
    let Some(v) = val else {
        return Ok(PropertyMap::new());
    };
    let o = v
        .as_object()
        .ok_or_else(|| "properties must be an object".to_owned())?;
    let mut map = PropertyMap::new();
    for (k, item) in o {
        map.insert(k.clone(), decode_json_prop_val(item)?);
    }
    Ok(map)
}

fn decode_json_prop_val(val: &JsonValue) -> Result<PropertyValue, String> {
    match val {
        JsonValue::Null => Ok(PropertyValue::Null),
        JsonValue::Bool(b) => Ok(PropertyValue::Bool(*b)),
        JsonValue::Int(i) => Ok(PropertyValue::Int(*i)),
        JsonValue::String(s) => Ok(PropertyValue::String(s.clone())),
        JsonValue::Array(arr) => {
            let mut out = Vec::with_capacity(arr.len());
            for x in arr {
                out.push(decode_json_prop_val(x)?);
            }
            Ok(PropertyValue::List(out))
        }
        JsonValue::Object(o) => {
            let mut m = BTreeMap::new();
            for (k, v) in o {
                m.insert(k.clone(), decode_json_prop_val(v)?);
            }
            Ok(PropertyValue::Map(m))
        }
        JsonValue::Float(_) => Err("floating-point numbers are forbidden in proposals".to_owned()),
    }
}

fn decode_decorations_response(
    raw: &str,
    max_bytes: usize,
) -> Result<(Vec<Decoration>, u64), HandlerFault> {
    let lim = CodecLimits {
        max_payload_bytes: max_bytes,
        ..CodecLimits::default()
    };
    let val = parse_json_bounded(raw, &lim).map_err(|e| HandlerFault::ThrewOrPanicked {
        detail: e.to_string(),
    })?;
    let obj = val
        .as_object()
        .ok_or_else(|| HandlerFault::ThrewOrPanicked {
            detail: "decorations response must be object".to_owned(),
        })?;
    if obj.get("status").and_then(JsonValue::as_str) == Some("fault") {
        let detail = obj
            .get("detail")
            .and_then(JsonValue::as_str)
            .unwrap_or("decoration fault")
            .to_owned();
        return Err(HandlerFault::ThrewOrPanicked { detail });
    }
    let elapsed = obj
        .get("elapsedUs")
        .and_then(JsonValue::as_i64)
        .unwrap_or(15)
        .max(0) as u64;
    let mut out = Vec::new();
    if let Some(arr) = obj.get("items").and_then(JsonValue::as_array) {
        for (idx, item) in arr.iter().enumerate() {
            let Some(io) = item.as_object() else {
                continue;
            };
            let Some(bid_str) = io.get("blockId").and_then(JsonValue::as_str) else {
                continue;
            };
            let Ok(bid) = BlockId::from_wire_str(bid_str) else {
                continue;
            };
            let start = io
                .get("start")
                .and_then(JsonValue::as_i64)
                .unwrap_or(0)
                .max(0) as usize;
            let end = io
                .get("end")
                .and_then(JsonValue::as_i64)
                .unwrap_or(0)
                .max(0) as usize;
            let kind = io
                .get("kind")
                .and_then(JsonValue::as_str)
                .unwrap_or("ext.highlight")
                .to_owned();
            let id_raw = io
                .get("id")
                .and_then(JsonValue::as_str)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(900_001 + idx as u64);
            out.push(Decoration {
                id: DecorationId(id_raw),
                kind,
                target: DecorationTarget::InlineRange {
                    block_id: bid,
                    start,
                    end,
                    start_bias: Bias::After,
                    end_bias: Bias::Before,
                },
                priority: io.get("priority").and_then(JsonValue::as_i64).unwrap_or(10) as i32,
                attributes: PropertyMap::new(),
            });
        }
    }
    Ok((out, elapsed))
}

/// Converts an [`ExtDiag`] into a boundary [`ApiError`] preserving exact registered code & context.
#[must_use]
pub fn ext_diag_to_api_error(diag: &ExtDiag) -> ApiError {
    let mut err = ApiError::new(diag.code(), diag.message().to_owned())
        .with_ctx("extension", diag.extension());
    if let Some(contrib) = diag.contribution() {
        err = err.with_ctx("contribution", contrib);
    }
    if let Some(rel) = diag.related_extension() {
        err = err.with_ctx("relatedExtension", rel);
    }
    err
}

/// Encodes canonical `query_extensions` JSON (`contracts/schemas/v1/extension/ext-query.schema.json`).
#[must_use]
pub fn encode_query_extensions_canonical(
    host: Option<&ExtensionHost>,
    assembled_meta: Option<&(String, Vec<String>)>,
) -> String {
    let empty_fp = ravz_doc::sha256_hex(b"ravz-schema-v1:builtins-only");
    let (resolved_order, statuses, diags) = match host {
        Some(h) => (
            h.resolved_order().to_vec(),
            h.statuses(),
            h.diagnostics().to_vec(),
        ),
        None => (Vec::new(), Vec::new(), Vec::new()),
    };
    let (fp, mark_order): (&str, &[String]) = match assembled_meta {
        Some((f, m)) => (f.as_str(), m.as_slice()),
        None => (empty_fp.as_str(), &[]),
    };

    let mut out = String::from("{\"canonicalMarkOrder\":[");
    for (i, m) in mark_order.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json_escape(m, &mut out);
    }
    out.push_str("],\"diagnostics\":[");
    for (i, d) in diags.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        encode_ext_diag_into(d, &mut out);
    }
    out.push_str("],\"resolvedOrder\":[");
    for (i, id) in resolved_order.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json_escape(id, &mut out);
    }
    out.push_str("],\"schemaFingerprint\":");
    json_escape(fp, &mut out);
    out.push_str(",\"statuses\":[");
    for (i, st) in statuses.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"contentHash\":");
        json_escape(&st.content_hash, &mut out);
        out.push_str(",\"id\":");
        json_escape(&st.id, &mut out);
        out.push_str(",\"priority\":");
        out.push_str(&st.priority.to_string());
        out.push_str(",\"quarantined\":");
        out.push_str(if st.quarantined { "true" } else { "false" });
        out.push_str(",\"state\":");
        json_escape(st.state.as_str(), &mut out);
        out.push_str(",\"totalFaults\":");
        json_escape(&st.total_faults.to_string(), &mut out);
        out.push_str(",\"usesExperimental\":");
        out.push_str(if st.uses_experimental {
            "true"
        } else {
            "false"
        });
        out.push_str(",\"version\":");
        json_escape(&st.version, &mut out);
        out.push('}');
    }
    out.push_str("]}");
    out
}

pub fn encode_ext_diag_into(d: &ExtDiag, out: &mut String) {
    out.push_str("{\"canonical\":");
    json_escape(&d.canonical(), out);
    out.push_str(",\"code\":");
    json_escape(d.code_str(), out);
    out.push_str(",\"contribution\":");
    match d.contribution() {
        Some(c) => json_escape(c, out),
        None => out.push_str("null"),
    }
    out.push_str(",\"extension\":");
    json_escape(d.extension(), out);
    out.push_str(",\"relatedExtension\":");
    match d.related_extension() {
        Some(r) => json_escape(r, out),
        None => out.push_str("null"),
    }
    out.push_str(",\"severity\":");
    json_escape(
        match d.severity() {
            Severity::Error => "error",
            Severity::Warning => "warning",
        },
        out,
    );
    out.push('}');
}

/// Encodes canonical `query_ui_items` JSON (`{"items":[...]}`).
#[must_use]
pub fn encode_ui_items_canonical(items: &[ResolvedUiItem]) -> String {
    let mut out = String::from("{\"items\":[");
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"accessibleName\":");
        json_escape(&item.accessible_name, &mut out);
        out.push_str(",\"active\":");
        out.push_str(if item.active { "true" } else { "false" });
        out.push_str(",\"commandId\":");
        match &item.command_id {
            Some(c) => json_escape(c, &mut out),
            None => out.push_str("null"),
        }
        out.push_str(",\"enabled\":");
        out.push_str(if item.enabled { "true" } else { "false" });
        out.push_str(",\"extensionId\":");
        json_escape(&item.extension_id, &mut out);
        out.push_str(",\"group\":");
        json_escape(&item.group, &mut out);
        out.push_str(",\"i18nKey\":");
        match &item.i18n_key {
            Some(k) => json_escape(k, &mut out),
            None => out.push_str("null"),
        }
        out.push_str(",\"icon\":");
        match &item.icon {
            Some(ic) => json_escape(ic, &mut out),
            None => out.push_str("null"),
        }
        out.push_str(",\"id\":");
        json_escape(&item.id, &mut out);
        out.push_str(",\"kind\":");
        json_escape(item.kind.as_str(), &mut out);
        out.push_str(",\"label\":");
        json_escape(&item.label, &mut out);
        out.push_str(",\"order\":");
        out.push_str(&item.order.to_string());
        out.push_str(",\"shortcutHint\":");
        match &item.shortcut_hint {
            Some(h) => json_escape(h, &mut out),
            None => out.push_str("null"),
        }
        out.push_str(",\"tooltip\":");
        match &item.tooltip {
            Some(t) => json_escape(t, &mut out),
            None => out.push_str("null"),
        }
        out.push('}');
    }
    out.push_str("]}");
    out
}

/// Helper extracting `(schema_fingerprint, canonical_mark_order)` from an [`AssembledSchema`].
#[must_use]
pub fn extract_assembled_meta(schema: &AssembledSchema) -> (String, Vec<String>) {
    (
        schema.schema_fingerprint.clone(),
        schema.canonical_mark_order.clone(),
    )
}
