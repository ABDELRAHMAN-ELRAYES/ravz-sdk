//! Deterministic canonical JSON encoder & bounds-checked iterative decoder (`BND-012`..`BND-016`).

use std::collections::BTreeMap;

use ravz_doc::richtext::{InlineAttrs, Mark, MarkKind, RichText};
use ravz_doc::{
    codes, parse_json_bounded, BlockId, BlockTypeId, ChildConversionPolicy, CodecLimits, JsonValue,
    ParentId, PropertyMap, PropertyValue,
};
use ravz_editor::plugins::{KeyPlatform, KeyStroke};
use ravz_editor::{decode_slice_json, Command, DeleteUnit, EditorMode, InputIntent};
use ravz_extension::{ConflictPolicy, PlatformTarget};
use ravz_render::ThemeMode;

use crate::errors::{lookup_registered_code, ApiError};
use crate::protocol::types::{
    BatchEnvelope, BatchFailurePolicy, BatchResult, BoundaryEvent, BoundaryEventKind,
    BoundaryLimits, CoreHello, CreateConfig, FaultTargetWire, HostHello, HostInfoWire,
    HostPlatform, LoadModeWire, ProtocolRequest, RequestResult, SliceFlags, StateSlices,
    WireOffset, WirePosition, WireSelection, WireUnit,
};

const B64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Pure-`std` RFC 4648 standard Base64 encoder.
#[must_use]
pub fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    let mut i = 0;
    while i + 3 <= bytes.len() {
        let n = ((bytes[i] as u32) << 16) | ((bytes[i + 1] as u32) << 8) | (bytes[i + 2] as u32);
        out.push(B64_ALPHABET[((n >> 18) & 0x3F) as usize] as char);
        out.push(B64_ALPHABET[((n >> 12) & 0x3F) as usize] as char);
        out.push(B64_ALPHABET[((n >> 6) & 0x3F) as usize] as char);
        out.push(B64_ALPHABET[(n & 0x3F) as usize] as char);
        i += 3;
    }
    let rem = bytes.len() - i;
    if rem == 1 {
        let n = (bytes[i] as u32) << 16;
        out.push(B64_ALPHABET[((n >> 18) & 0x3F) as usize] as char);
        out.push(B64_ALPHABET[((n >> 12) & 0x3F) as usize] as char);
        out.push('=');
        out.push('=');
    } else if rem == 2 {
        let n = ((bytes[i] as u32) << 16) | ((bytes[i + 1] as u32) << 8);
        out.push(B64_ALPHABET[((n >> 18) & 0x3F) as usize] as char);
        out.push(B64_ALPHABET[((n >> 12) & 0x3F) as usize] as char);
        out.push(B64_ALPHABET[((n >> 6) & 0x3F) as usize] as char);
        out.push('=');
    }
    out
}

/// Pure-`std` RFC 4648 standard Base64 decoder rejecting malformed padding or alphabet bytes.
pub fn base64_decode(input: &str) -> Result<Vec<u8>, ApiError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    if trimmed.len() % 4 != 0 {
        return Err(ApiError::new(
            codes::INVALID_ARGUMENT,
            "base64 payload length must be a multiple of 4",
        ));
    }
    let mut out = Vec::with_capacity((trimmed.len() / 4) * 3);
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c0 = b64_val(bytes[i])?;
        let c1 = b64_val(bytes[i + 1])?;
        let p2 = bytes[i + 2] == b'=';
        let p3 = bytes[i + 3] == b'=';
        if p2 && !p3 {
            return Err(ApiError::new(
                codes::INVALID_ARGUMENT,
                "invalid base64 padding",
            ));
        }
        if (p2 || p3) && i + 4 != bytes.len() {
            return Err(ApiError::new(
                codes::INVALID_ARGUMENT,
                "base64 padding only permitted in final quartet",
            ));
        }
        let c2 = if p2 { 0 } else { b64_val(bytes[i + 2])? };
        let c3 = if p3 { 0 } else { b64_val(bytes[i + 3])? };
        let n = ((c0 as u32) << 18) | ((c1 as u32) << 12) | ((c2 as u32) << 6) | (c3 as u32);
        out.push(((n >> 16) & 0xFF) as u8);
        if !p2 {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if !p3 {
            out.push((n & 0xFF) as u8);
        }
        i += 4;
    }
    Ok(out)
}

fn b64_val(b: u8) -> Result<u8, ApiError> {
    match b {
        b'A'..=b'Z' => Ok(b - b'A'),
        b'a'..=b'z' => Ok(b - b'a' + 26),
        b'0'..=b'9' => Ok(b - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(ApiError::new(
            codes::INVALID_ARGUMENT,
            "invalid base64 character",
        )),
    }
}

pub(crate) fn json_escape(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let code = c as u32;
                out.push_str(&format!("\\u{code:04x}"));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn parse_bounded_wire_json(raw: &str, limits: &BoundaryLimits) -> Result<JsonValue, ApiError> {
    if raw.len() > limits.max_request_bytes {
        return Err(ApiError::limit_exceeded(
            "maxRequestBytes",
            limits.max_request_bytes,
            raw.len(),
        ));
    }
    let codec_limits = CodecLimits {
        max_payload_bytes: limits.max_request_bytes,
        max_json_depth: limits.max_payload_depth,
        max_block_text_bytes: limits.max_request_bytes,
        ..CodecLimits::default()
    };
    parse_json_bounded(raw, &codec_limits).map_err(|e| {
        if e.code() == "DOC-LIMIT-EXCEEDED"
            || e.code() == "SER-MAX-DEPTH"
            || e.code() == "SER-LIMIT-EXCEEDED"
        {
            ApiError::new(codes::LIMIT_EXCEEDED, e.to_string())
        } else {
            ApiError::new(codes::INVALID_ARGUMENT, e.to_string())
        }
    })
}

fn ensure_known_keys(
    obj: &BTreeMap<String, JsonValue>,
    allowed: &[&str],
    ctx: &str,
) -> Result<(), ApiError> {
    for k in obj.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(ApiError::invalid_arg(format!("{ctx}: unknown field '{k}'")));
        }
    }
    Ok(())
}

fn req_str<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    key: &str,
    ctx: &str,
) -> Result<&'a str, ApiError> {
    obj.get(key)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| ApiError::invalid_arg(format!("{ctx}: missing or non-string '{key}'")))
}

fn parse_u64_decimal_str(s: &str, field: &str) -> Result<u64, ApiError> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ApiError::invalid_arg(format!(
            "{field}: expected base-10 unsigned integer string, got '{s}'"
        )));
    }
    s.parse::<u64>()
        .map_err(|_| ApiError::invalid_arg(format!("{field}: integer overflow for u64 '{s}'")))
}

fn parse_block_id_str(val: Option<&JsonValue>, field: &str) -> Result<BlockId, ApiError> {
    let s = val.and_then(JsonValue::as_str).ok_or_else(|| {
        ApiError::invalid_arg(format!(
            "{field}: BlockId must be encoded as decimal string (BND-014)"
        ))
    })?;
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ApiError::new(
            codes::ID_INVALID_FORMAT,
            format!("{field}: invalid BlockId string '{s}'"),
        ));
    }
    let raw = s
        .parse::<u128>()
        .map_err(|_| ApiError::new(codes::ID_INVALID_FORMAT, format!("{field}: overflow '{s}'")))?;
    BlockId::new(raw).map_err(ApiError::from)
}

fn parse_u32_int(val: Option<&JsonValue>, field: &str) -> Result<u32, ApiError> {
    let n = val
        .and_then(JsonValue::as_i64)
        .ok_or_else(|| ApiError::invalid_arg(format!("{field}: expected non-negative integer")))?;
    u32::try_from(n)
        .map_err(|_| ApiError::invalid_arg(format!("{field}: integer {n} out of u32 range")))
}

/// Decodes a [`HostHello`] with strict unknown-key rejection (`BND-013`, `BND-016`).
pub fn decode_host_hello(raw: &str, limits: &BoundaryLimits) -> Result<HostHello, ApiError> {
    let val = parse_bounded_wire_json(raw, limits)?;
    let obj = val
        .as_object()
        .ok_or_else(|| ApiError::invalid_arg("HostHello must be a JSON object"))?;
    ensure_known_keys(
        obj,
        &[
            "supportedProtocols",
            "contractBuildHash",
            "hostPlatform",
            "requestedCapabilities",
        ],
        "HostHello",
    )?;
    let protos_arr = obj
        .get("supportedProtocols")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| ApiError::invalid_arg("HostHello.supportedProtocols must be an array"))?;
    if protos_arr.is_empty() {
        return Err(ApiError::invalid_arg(
            "HostHello.supportedProtocols must not be empty",
        ));
    }
    let mut supported_protocols = Vec::with_capacity(protos_arr.len());
    for item in protos_arr {
        let s = item
            .as_str()
            .ok_or_else(|| ApiError::invalid_arg("supportedProtocols items must be strings"))?;
        supported_protocols.push(s.to_owned());
    }
    let contract_build_hash = req_str(obj, "contractBuildHash", "HostHello")?.to_owned();
    if contract_build_hash.len() > limits.max_identifier_bytes || contract_build_hash.contains('\0')
    {
        return Err(ApiError::invalid_arg(
            "contractBuildHash exceeds maxIdentifierBytes or contains NUL",
        ));
    }
    let host_platform = HostPlatform::parse(req_str(obj, "hostPlatform", "HostHello")?)?;
    let mut requested_capabilities = Vec::new();
    if let Some(caps_val) = obj.get("requestedCapabilities") {
        let arr = caps_val.as_array().ok_or_else(|| {
            ApiError::invalid_arg("HostHello.requestedCapabilities must be an array")
        })?;
        for c in arr {
            let s = c
                .as_str()
                .ok_or_else(|| ApiError::invalid_arg("capability name must be a string"))?;
            requested_capabilities.push(s.to_owned());
        }
    }
    Ok(HostHello {
        supported_protocols,
        contract_build_hash,
        host_platform,
        requested_capabilities,
    })
}

/// Encodes [`HostHello`] deterministically (`BND-012`).
#[must_use]
pub fn encode_host_hello_canonical(hello: &HostHello) -> String {
    let mut out = String::from("{\"contractBuildHash\":");
    json_escape(&hello.contract_build_hash, &mut out);
    out.push_str(",\"hostPlatform\":");
    json_escape(hello.host_platform.as_str(), &mut out);
    out.push_str(",\"requestedCapabilities\":[");
    for (i, c) in hello.requested_capabilities.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json_escape(c, &mut out);
    }
    out.push_str("],\"supportedProtocols\":[");
    for (i, p) in hello.supported_protocols.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json_escape(p, &mut out);
    }
    out.push_str("]}");
    out
}

/// Encodes [`CoreHello`] deterministically (`BND-012`).
#[must_use]
pub fn encode_core_hello_canonical(hello: &CoreHello) -> String {
    let mut out = String::from("{\"capabilities\":[");
    for (i, c) in hello.capabilities.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json_escape(c, &mut out);
    }
    out.push_str("],\"contractBuildHash\":");
    json_escape(&hello.contract_build_hash, &mut out);
    out.push_str(",\"limits\":");
    encode_limits_json(&hello.limits, &mut out);
    out.push_str(",\"sdkVersion\":");
    json_escape(&hello.sdk_version, &mut out);
    out.push_str(",\"selectedProtocol\":");
    json_escape(&hello.selected_protocol, &mut out);
    out.push('}');
    out
}

/// Forward-compatible [`CoreHello`] decoder ignoring unknown minor-version fields (`BND-013`).
pub fn decode_core_hello_forward_compat(
    raw: &str,
    limits: &BoundaryLimits,
) -> Result<CoreHello, ApiError> {
    let val = parse_bounded_wire_json(raw, limits)?;
    let obj = val
        .as_object()
        .ok_or_else(|| ApiError::invalid_arg("CoreHello must be an object"))?;
    let selected_protocol = req_str(obj, "selectedProtocol", "CoreHello")?.to_owned();
    let contract_build_hash = req_str(obj, "contractBuildHash", "CoreHello")?.to_owned();
    let sdk_version = req_str(obj, "sdkVersion", "CoreHello")?.to_owned();
    let caps_arr = obj
        .get("capabilities")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| ApiError::invalid_arg("CoreHello.capabilities must be an array"))?;
    let mut capabilities = Vec::with_capacity(caps_arr.len());
    for item in caps_arr {
        capabilities.push(
            item.as_str()
                .ok_or_else(|| ApiError::invalid_arg("capability must be string"))?
                .to_owned(),
        );
    }
    let lim_obj = obj
        .get("limits")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| ApiError::invalid_arg("CoreHello.limits must be an object"))?;
    let parsed_limits = decode_limits_partial(lim_obj, BoundaryLimits::default())?;
    Ok(CoreHello {
        selected_protocol,
        contract_build_hash,
        sdk_version,
        capabilities,
        limits: parsed_limits,
    })
}

fn encode_limits_json(lim: &BoundaryLimits, out: &mut String) {
    out.push_str(&format!(
        "{{\"maxCallbackResultBytes\":{},\"maxEditorsPerProcess\":{},\"maxIdentifierBytes\":{},\"maxPayloadDepth\":{},\"maxPendingEventBytes\":{},\"maxPendingEvents\":{},\"maxRequestBytes\":{},\"maxRequestsPerBatch\":{}}}",
        lim.max_callback_result_bytes,
        lim.max_editors_per_process,
        lim.max_identifier_bytes,
        lim.max_payload_depth,
        lim.max_pending_event_bytes,
        lim.max_pending_events,
        lim.max_request_bytes,
        lim.max_requests_per_batch
    ));
}

fn decode_limits_partial(
    obj: &BTreeMap<String, JsonValue>,
    mut base: BoundaryLimits,
) -> Result<BoundaryLimits, ApiError> {
    let get_usize = |k: &str| -> Result<Option<usize>, ApiError> {
        let Some(v) = obj.get(k) else {
            return Ok(None);
        };
        let n = v
            .as_i64()
            .ok_or_else(|| ApiError::invalid_arg(format!("limits.{k} must be an integer")))?;
        usize::try_from(n)
            .map(Some)
            .map_err(|_| ApiError::invalid_arg(format!("limits.{k} must be non-negative")))
    };
    if let Some(v) = get_usize("maxRequestBytes")? {
        base.max_request_bytes = v;
    }
    if let Some(v) = get_usize("maxRequestsPerBatch")? {
        base.max_requests_per_batch = v;
    }
    if let Some(v) = get_usize("maxPayloadDepth")? {
        base.max_payload_depth = v;
    }
    if let Some(v) = get_usize("maxPendingEvents")? {
        base.max_pending_events = v;
    }
    if let Some(v) = get_usize("maxPendingEventBytes")? {
        base.max_pending_event_bytes = v;
    }
    if let Some(v) = get_usize("maxEditorsPerProcess")? {
        base.max_editors_per_process = v;
    }
    if let Some(v) = get_usize("maxIdentifierBytes")? {
        base.max_identifier_bytes = v;
    }
    if let Some(v) = get_usize("maxCallbackResultBytes")? {
        base.max_callback_result_bytes = v;
    }
    base.validate()?;
    Ok(base)
}

/// Decodes [`CreateConfig`] with strict unknown-key rejection (`BND-013`, `BND-016`).
pub fn decode_create_config(raw: &str, limits: &BoundaryLimits) -> Result<CreateConfig, ApiError> {
    let val = parse_bounded_wire_json(raw, limits)?;
    let obj = val
        .as_object()
        .ok_or_else(|| ApiError::invalid_arg("CreateConfig must be an object"))?;
    ensure_known_keys(
        obj,
        &[
            "protocol",
            "documentJson",
            "documentBytesBase64",
            "loadMode",
            "offsetUnit",
            "themeMode",
            "editorMode",
            "seed",
            "initialClockMs",
            "enableInputRules",
            "limits",
            "extensions",
            "conflictPolicy",
            "extensionPlatform",
            "includeBuiltinDogfood",
            "preserveUnknownBlocks",
        ],
        "CreateConfig",
    )?;
    let protocol = req_str(obj, "protocol", "CreateConfig")?.to_owned();
    let document_json = match obj.get("documentJson") {
        None | Some(JsonValue::Null) => None,
        Some(v) => Some(
            v.as_str()
                .ok_or_else(|| ApiError::invalid_arg("documentJson must be string"))?
                .to_owned(),
        ),
    };
    let document_bytes = match obj.get("documentBytesBase64") {
        None | Some(JsonValue::Null) => None,
        Some(v) => {
            let b64 = v
                .as_str()
                .ok_or_else(|| ApiError::invalid_arg("documentBytesBase64 must be string"))?;
            Some(base64_decode(b64)?)
        }
    };
    if document_json.is_some() && document_bytes.is_some() {
        return Err(ApiError::invalid_arg(
            "CreateConfig cannot specify both documentJson and documentBytesBase64",
        ));
    }
    let load_mode = match obj.get("loadMode").and_then(JsonValue::as_str) {
        None | Some("strict") => LoadModeWire::Strict,
        Some("recover") => LoadModeWire::Recover,
        Some(other) => return Err(ApiError::invalid_arg(format!("unknown loadMode '{other}'"))),
    };
    let offset_unit = match obj.get("offsetUnit").and_then(JsonValue::as_str) {
        None => WireUnit::Utf16,
        Some(s) => WireUnit::parse(s)?,
    };
    let theme_mode = match obj.get("themeMode").and_then(JsonValue::as_str) {
        None | Some("light") => ThemeMode::Light,
        Some("dark") => ThemeMode::Dark,
        Some("high-contrast") => ThemeMode::HighContrast,
        Some(other) => {
            return Err(ApiError::invalid_arg(format!(
                "unknown themeMode '{other}'"
            )))
        }
    };
    let editor_mode = match obj.get("editorMode").and_then(JsonValue::as_str) {
        None | Some("editable") => EditorMode::Editable,
        Some("readOnly") => EditorMode::ReadOnly,
        Some(other) => {
            return Err(ApiError::invalid_arg(format!(
                "unknown editorMode '{other}'"
            )))
        }
    };
    let seed = match obj.get("seed") {
        None | Some(JsonValue::Null) => None,
        Some(v) => {
            let s = v.as_str().ok_or_else(|| {
                ApiError::invalid_arg("CreateConfig.seed must be decimal string (BND-014)")
            })?;
            Some(parse_u64_decimal_str(s, "CreateConfig.seed")?)
        }
    };
    let initial_clock_ms = match obj.get("initialClockMs") {
        None | Some(JsonValue::Null) => None,
        Some(v) => {
            let s = v.as_str().ok_or_else(|| {
                ApiError::invalid_arg(
                    "CreateConfig.initialClockMs must be decimal string (BND-014)",
                )
            })?;
            Some(parse_u64_decimal_str(s, "CreateConfig.initialClockMs")?)
        }
    };
    let enable_input_rules = obj
        .get("enableInputRules")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false);
    let limits_override = match obj.get("limits") {
        None | Some(JsonValue::Null) => None,
        Some(v) => {
            let lim_obj = v
                .as_object()
                .ok_or_else(|| ApiError::invalid_arg("CreateConfig.limits must be an object"))?;
            ensure_known_keys(
                lim_obj,
                &[
                    "maxRequestBytes",
                    "maxRequestsPerBatch",
                    "maxPayloadDepth",
                    "maxPendingEvents",
                    "maxPendingEventBytes",
                    "maxEditorsPerProcess",
                    "maxIdentifierBytes",
                    "maxCallbackResultBytes",
                ],
                "CreateConfig.limits",
            )?;
            Some(decode_limits_partial(lim_obj, *limits)?)
        }
    };
    let mut extensions = Vec::new();
    if let Some(v) = obj.get("extensions") {
        if !matches!(v, JsonValue::Null) {
            let arr = v
                .as_array()
                .ok_or_else(|| ApiError::invalid_arg("CreateConfig.extensions must be an array"))?;
            for item in arr {
                match item {
                    JsonValue::String(s) => extensions.push(s.clone()),
                    JsonValue::Object(_) => {
                        let mut s = String::new();
                        encode_json_value_canonical(item, &mut s);
                        extensions.push(s);
                    }
                    _ => {
                        return Err(ApiError::invalid_arg(
                            "CreateConfig.extensions entry must be manifest object or JSON string",
                        ))
                    }
                }
            }
        }
    }
    let conflict_policy = match obj.get("conflictPolicy").and_then(JsonValue::as_str) {
        None | Some("strict") => ConflictPolicy::Strict,
        Some("lenient") => ConflictPolicy::Lenient,
        Some(other) => {
            return Err(ApiError::invalid_arg(format!(
                "unknown conflictPolicy '{other}'"
            )))
        }
    };
    let extension_platform = match obj.get("extensionPlatform").and_then(JsonValue::as_str) {
        None => PlatformTarget::Web,
        Some(s) => PlatformTarget::parse(s)
            .ok_or_else(|| ApiError::invalid_arg(format!("unknown extensionPlatform '{s}'")))?,
    };
    let include_builtin_dogfood = obj
        .get("includeBuiltinDogfood")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false);
    let preserve_unknown_blocks = obj
        .get("preserveUnknownBlocks")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false);
    Ok(CreateConfig {
        protocol,
        document_json,
        document_bytes,
        load_mode,
        offset_unit,
        theme_mode,
        editor_mode,
        seed,
        initial_clock_ms,
        enable_input_rules,
        limits_override,
        extensions,
        conflict_policy,
        extension_platform,
        include_builtin_dogfood,
        preserve_unknown_blocks,
    })
}

/// Encodes [`CreateConfig`] deterministically (`BND-012`).
#[must_use]
pub fn encode_create_config_canonical(cfg: &CreateConfig) -> String {
    let mut out = String::from("{");
    let mut first = true;
    let push_key = |k: &str, first: &mut bool, out: &mut String| {
        if !*first {
            out.push(',');
        }
        *first = false;
        json_escape(k, out);
        out.push(':');
    };
    if cfg.conflict_policy != ConflictPolicy::Strict {
        push_key("conflictPolicy", &mut first, &mut out);
        json_escape(cfg.conflict_policy.as_str(), &mut out);
    }
    if let Some(bytes) = &cfg.document_bytes {
        push_key("documentBytesBase64", &mut first, &mut out);
        json_escape(&base64_encode(bytes), &mut out);
    }
    if let Some(doc) = &cfg.document_json {
        push_key("documentJson", &mut first, &mut out);
        json_escape(doc, &mut out);
    }
    push_key("editorMode", &mut first, &mut out);
    json_escape(
        match cfg.editor_mode {
            EditorMode::Editable => "editable",
            EditorMode::ReadOnly => "readOnly",
        },
        &mut out,
    );
    push_key("enableInputRules", &mut first, &mut out);
    out.push_str(if cfg.enable_input_rules {
        "true"
    } else {
        "false"
    });
    if cfg.extension_platform != PlatformTarget::Web {
        push_key("extensionPlatform", &mut first, &mut out);
        json_escape(cfg.extension_platform.as_str(), &mut out);
    }
    if !cfg.extensions.is_empty() {
        push_key("extensions", &mut first, &mut out);
        out.push('[');
        for (i, raw_m) in cfg.extensions.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            json_escape(raw_m, &mut out);
        }
        out.push(']');
    }
    if cfg.include_builtin_dogfood {
        push_key("includeBuiltinDogfood", &mut first, &mut out);
        out.push_str("true");
    }
    if let Some(ms) = cfg.initial_clock_ms {
        push_key("initialClockMs", &mut first, &mut out);
        json_escape(&ms.to_string(), &mut out);
    }
    if let Some(lim) = &cfg.limits_override {
        push_key("limits", &mut first, &mut out);
        encode_limits_json(lim, &mut out);
    }
    push_key("loadMode", &mut first, &mut out);
    json_escape(cfg.load_mode.as_str(), &mut out);
    push_key("offsetUnit", &mut first, &mut out);
    json_escape(cfg.offset_unit.as_str(), &mut out);
    if cfg.preserve_unknown_blocks {
        push_key("preserveUnknownBlocks", &mut first, &mut out);
        out.push_str("true");
    }
    push_key("protocol", &mut first, &mut out);
    json_escape(&cfg.protocol, &mut out);
    if let Some(seed) = cfg.seed {
        push_key("seed", &mut first, &mut out);
        json_escape(&seed.to_string(), &mut out);
    }
    push_key("themeMode", &mut first, &mut out);
    json_escape(cfg.theme_mode.as_str(), &mut out);
    out.push('}');
    out
}

/// Decodes a [`BatchEnvelope`] enforcing byte, depth, and batch-length limits pre-allocation (`BND-016`).
pub fn decode_batch_envelope(
    raw: &str,
    limits: &BoundaryLimits,
) -> Result<BatchEnvelope, ApiError> {
    let val = parse_bounded_wire_json(raw, limits)?;
    let obj = val
        .as_object()
        .ok_or_else(|| ApiError::invalid_arg("BatchEnvelope must be a JSON object"))?;
    ensure_known_keys(
        obj,
        &["protocol", "batchId", "onError", "hostInfo", "requests"],
        "BatchEnvelope",
    )?;
    let protocol = req_str(obj, "protocol", "BatchEnvelope")?.to_owned();
    let batch_id = req_str(obj, "batchId", "BatchEnvelope")?.to_owned();
    if batch_id.is_empty()
        || batch_id.len() > limits.max_identifier_bytes
        || batch_id.contains('\0')
    {
        return Err(ApiError::invalid_arg(
            "BatchEnvelope.batchId must be 1..=maxIdentifierBytes bytes without NUL",
        ));
    }
    let on_error = match req_str(obj, "onError", "BatchEnvelope")? {
        "continue" => BatchFailurePolicy::Continue,
        "stop" => BatchFailurePolicy::Stop,
        other => {
            return Err(ApiError::invalid_arg(format!(
                "BatchEnvelope.onError invalid value '{other}'"
            )))
        }
    };
    let host_info = match obj.get("hostInfo") {
        None | Some(JsonValue::Null) => None,
        Some(v) => {
            let h = v
                .as_object()
                .ok_or_else(|| ApiError::invalid_arg("BatchEnvelope.hostInfo must be an object"))?;
            ensure_known_keys(h, &["timestampMs"], "BatchEnvelope.hostInfo")?;
            let timestamp_ms = match h.get("timestampMs") {
                None | Some(JsonValue::Null) => None,
                Some(ts) => {
                    let s = ts.as_str().ok_or_else(|| {
                        ApiError::invalid_arg("hostInfo.timestampMs must be decimal string")
                    })?;
                    Some(parse_u64_decimal_str(s, "hostInfo.timestampMs")?)
                }
            };
            Some(HostInfoWire { timestamp_ms })
        }
    };
    let reqs_arr = obj
        .get("requests")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| ApiError::invalid_arg("BatchEnvelope.requests must be an array"))?;
    if reqs_arr.len() > limits.max_requests_per_batch {
        return Err(ApiError::limit_exceeded(
            "maxRequestsPerBatch",
            limits.max_requests_per_batch,
            reqs_arr.len(),
        ));
    }
    let mut requests = Vec::with_capacity(reqs_arr.len());
    let mut total_reqs = 0usize;
    for r in reqs_arr {
        requests.push(decode_request_obj(r, limits, &mut total_reqs, 0)?);
    }
    Ok(BatchEnvelope {
        protocol,
        batch_id,
        on_error,
        host_info,
        requests,
    })
}

fn decode_request_obj(
    val: &JsonValue,
    limits: &BoundaryLimits,
    total_reqs: &mut usize,
    group_depth: usize,
) -> Result<ProtocolRequest, ApiError> {
    *total_reqs = total_reqs.saturating_add(1);
    if *total_reqs > limits.max_requests_per_batch {
        return Err(ApiError::limit_exceeded(
            "maxRequestsPerBatch",
            limits.max_requests_per_batch,
            *total_reqs,
        ));
    }
    if group_depth > 8 {
        return Err(ApiError::limit_exceeded("maxGroupDepth", 8, group_depth));
    }
    let obj = val
        .as_object()
        .ok_or_else(|| ApiError::invalid_arg("request item must be an object"))?;
    ensure_known_keys(obj, &["kind", "payload"], "ProtocolRequest")?;
    let kind = req_str(obj, "kind", "ProtocolRequest")?;
    let empty = BTreeMap::new();
    let payload = match obj.get("payload") {
        None | Some(JsonValue::Null) => &empty,
        Some(v) => v
            .as_object()
            .ok_or_else(|| ApiError::invalid_arg("ProtocolRequest.payload must be an object"))?,
    };

    match kind {
        "load_document" | "replace_document" => {
            ensure_known_keys(
                payload,
                &["documentJson", "documentBytesBase64", "mode", "cancelToken"],
                kind,
            )?;
            let doc_json = if let Some(b64) = payload
                .get("documentBytesBase64")
                .and_then(JsonValue::as_str)
            {
                let bytes = base64_decode(b64)?;
                String::from_utf8(bytes).map_err(|_| {
                    ApiError::invalid_arg("documentBytesBase64 is not valid UTF-8 JSON")
                })?
            } else {
                req_str(payload, "documentJson", kind)?.to_owned()
            };
            let mode = match payload.get("mode").and_then(JsonValue::as_str) {
                None | Some("strict") => LoadModeWire::Strict,
                Some("recover") => LoadModeWire::Recover,
                Some(other) => {
                    return Err(ApiError::invalid_arg(format!(
                        "unknown load mode '{other}'"
                    )))
                }
            };
            let cancel_token = payload
                .get("cancelToken")
                .and_then(JsonValue::as_str)
                .map(str::to_owned);
            if kind == "load_document" {
                Ok(ProtocolRequest::LoadDocument {
                    document_json: doc_json,
                    mode,
                    cancel_token,
                })
            } else {
                Ok(ProtocolRequest::ReplaceDocument {
                    document_json: doc_json,
                    mode,
                    cancel_token,
                })
            }
        }
        "export_document" => {
            ensure_known_keys(
                payload,
                &["includeFingerprint", "cancelToken"],
                "export_document",
            )?;
            let include_fingerprint = payload
                .get("includeFingerprint")
                .and_then(JsonValue::as_bool)
                .unwrap_or(false);
            let cancel_token = payload
                .get("cancelToken")
                .and_then(JsonValue::as_str)
                .map(str::to_owned);
            Ok(ProtocolRequest::ExportDocument {
                include_fingerprint,
                cancel_token,
            })
        }
        "command" => {
            let cmd = decode_command_payload(payload)?;
            Ok(ProtocolRequest::Command { command: cmd })
        }
        "move_caret_layout" => {
            ensure_known_keys(payload, &["direction"], "move_caret_layout")?;
            let direction = req_str(payload, "direction", "move_caret_layout")?.to_owned();
            Ok(ProtocolRequest::MoveCaretLayout { direction })
        }
        "intent" => {
            let (intent, unit_override) = decode_intent_payload(payload)?;
            Ok(ProtocolRequest::Intent {
                intent,
                unit_override,
            })
        }
        "set_selection" => {
            ensure_known_keys(
                payload,
                &["selection", "normalizeGrapheme"],
                "set_selection",
            )?;
            let sel_obj = payload
                .get("selection")
                .and_then(JsonValue::as_object)
                .ok_or_else(|| ApiError::invalid_arg("set_selection.selection must be object"))?;
            let selection = decode_wire_selection(sel_obj)?;
            let normalize_grapheme = payload
                .get("normalizeGrapheme")
                .and_then(JsonValue::as_bool)
                .unwrap_or(false);
            Ok(ProtocolRequest::SetSelection {
                selection,
                normalize_grapheme,
            })
        }
        "group" => {
            ensure_known_keys(payload, &["requests"], "group")?;
            let arr = payload
                .get("requests")
                .and_then(JsonValue::as_array)
                .ok_or_else(|| ApiError::invalid_arg("group.requests must be an array"))?;
            let mut sub = Vec::with_capacity(arr.len());
            for item in arr {
                sub.push(decode_request_obj(
                    item,
                    limits,
                    total_reqs,
                    group_depth + 1,
                )?);
            }
            Ok(ProtocolRequest::Group { requests: sub })
        }
        "query_capabilities" => {
            ensure_known_keys(payload, &["commands"], "query_capabilities")?;
            let mut commands = Vec::new();
            if let Some(arr) = payload.get("commands").and_then(JsonValue::as_array) {
                for c in arr {
                    commands.push(
                        c.as_str()
                            .ok_or_else(|| ApiError::invalid_arg("command name must be string"))?
                            .to_owned(),
                    );
                }
            }
            Ok(ProtocolRequest::QueryCapabilities { commands })
        }
        "query_state" => {
            ensure_known_keys(payload, &["slices"], "query_state")?;
            let mut slices = Vec::new();
            if let Some(arr) = payload.get("slices").and_then(JsonValue::as_array) {
                for s in arr {
                    slices.push(
                        s.as_str()
                            .ok_or_else(|| ApiError::invalid_arg("slice name must be string"))?
                            .to_owned(),
                    );
                }
            }
            Ok(ProtocolRequest::QueryState { slices })
        }
        "query_snapshot" => {
            ensure_known_keys(payload, &[], "query_snapshot")?;
            Ok(ProtocolRequest::QuerySnapshot)
        }
        "set_mode" => {
            ensure_known_keys(payload, &["mode"], "set_mode")?;
            let mode = match req_str(payload, "mode", "set_mode")? {
                "editable" => EditorMode::Editable,
                "readOnly" => EditorMode::ReadOnly,
                other => return Err(ApiError::invalid_arg(format!("unknown mode '{other}'"))),
            };
            Ok(ProtocolRequest::SetMode { mode })
        }
        "set_host_info" => {
            ensure_known_keys(payload, &["timestampMs"], "set_host_info")?;
            let ts_str = req_str(payload, "timestampMs", "set_host_info")?;
            let timestamp_ms = parse_u64_decimal_str(ts_str, "set_host_info.timestampMs")?;
            Ok(ProtocolRequest::SetHostInfo { timestamp_ms })
        }
        "cancel" => {
            ensure_known_keys(payload, &["tokenId"], "cancel")?;
            let token_id = req_str(payload, "tokenId", "cancel")?.to_owned();
            if token_id.is_empty()
                || token_id.len() > limits.max_identifier_bytes
                || token_id.contains('\0')
            {
                return Err(ApiError::invalid_arg(
                    "invalid cancel.tokenId length or embedded NUL",
                ));
            }
            Ok(ProtocolRequest::Cancel { token_id })
        }
        "fault_inject" => {
            ensure_known_keys(payload, &["target"], "fault_inject")?;
            let target = match req_str(payload, "target", "fault_inject")? {
                "panic_in_request" => FaultTargetWire::PanicInRequest,
                "panic_mid_render_update" => FaultTargetWire::PanicMidRenderUpdate,
                "force_internal_error" => FaultTargetWire::ForceInternalError,
                "trigger_host_callback_check" => FaultTargetWire::TriggerHostCallbackCheck,
                other => {
                    return Err(ApiError::invalid_arg(format!(
                        "unknown fault_inject target '{other}'"
                    )))
                }
            };
            Ok(ProtocolRequest::FaultInject { target })
        }
        "register_extension" => {
            ensure_known_keys(
                payload,
                &["manifest", "manifestJson", "activate"],
                "register_extension",
            )?;
            let manifest_json =
                if let Some(s) = payload.get("manifestJson").and_then(JsonValue::as_str) {
                    s.to_owned()
                } else if let Some(v) = payload.get("manifest") {
                    match v {
                        JsonValue::String(s) => s.clone(),
                        JsonValue::Object(_) => {
                            let mut s = String::new();
                            encode_json_value_canonical(v, &mut s);
                            s
                        }
                        _ => {
                            return Err(ApiError::invalid_arg(
                                "register_extension.manifest must be object or string",
                            ))
                        }
                    }
                } else {
                    return Err(ApiError::invalid_arg(
                        "register_extension requires manifest or manifestJson",
                    ));
                };
            let activate = payload
                .get("activate")
                .and_then(JsonValue::as_bool)
                .unwrap_or(true);
            Ok(ProtocolRequest::RegisterExtension {
                manifest_json,
                activate,
            })
        }
        "activate_extension"
        | "deactivate_extension"
        | "dispose_extension"
        | "reenable_extension" => {
            ensure_known_keys(payload, &["extensionId"], kind)?;
            let extension_id = req_str(payload, "extensionId", kind)?.to_owned();
            if extension_id.is_empty()
                || extension_id.len() > limits.max_identifier_bytes
                || extension_id.contains('\0')
            {
                return Err(ApiError::invalid_arg("invalid extensionId"));
            }
            match kind {
                "activate_extension" => Ok(ProtocolRequest::ActivateExtension { extension_id }),
                "deactivate_extension" => Ok(ProtocolRequest::DeactivateExtension { extension_id }),
                "dispose_extension" => Ok(ProtocolRequest::DisposeExtension { extension_id }),
                _ => Ok(ProtocolRequest::ReenableExtension { extension_id }),
            }
        }
        "ext_command" => {
            ensure_known_keys(payload, &["commandId", "args"], "ext_command")?;
            let command_id = req_str(payload, "commandId", "ext_command")?.to_owned();
            if command_id.is_empty()
                || command_id.len() > limits.max_identifier_bytes
                || command_id.contains('\0')
            {
                return Err(ApiError::invalid_arg("invalid ext_command.commandId"));
            }
            let args = parse_opt_props(payload.get("args"))?.unwrap_or_default();
            Ok(ProtocolRequest::ExecuteExtensionCommand { command_id, args })
        }
        "query_extensions" => {
            ensure_known_keys(payload, &[], "query_extensions")?;
            Ok(ProtocolRequest::QueryExtensions)
        }
        "query_ui_items" => {
            ensure_known_keys(payload, &[], "query_ui_items")?;
            Ok(ProtocolRequest::QueryUiItems)
        }
        "resolve_keymap" => {
            ensure_known_keys(payload, &["strokes", "platform"], "resolve_keymap")?;
            let platform = match payload.get("platform").and_then(JsonValue::as_str) {
                None | Some("standard") => KeyPlatform::Standard,
                Some("apple") => KeyPlatform::Apple,
                Some(other) => {
                    return Err(ApiError::invalid_arg(format!(
                        "unknown keymap platform '{other}'"
                    )))
                }
            };
            let arr = payload
                .get("strokes")
                .and_then(JsonValue::as_array)
                .ok_or_else(|| ApiError::invalid_arg("resolve_keymap.strokes must be array"))?;
            let mut strokes = Vec::with_capacity(arr.len());
            for item in arr {
                let so = item
                    .as_object()
                    .ok_or_else(|| ApiError::invalid_arg("stroke must be object"))?;
                ensure_known_keys(so, &["key", "ctrl", "meta", "alt", "shift"], "KeyStroke")?;
                strokes.push(KeyStroke {
                    key: req_str(so, "key", "KeyStroke")?.to_owned(),
                    ctrl: so.get("ctrl").and_then(JsonValue::as_bool).unwrap_or(false),
                    meta: so.get("meta").and_then(JsonValue::as_bool).unwrap_or(false),
                    alt: so.get("alt").and_then(JsonValue::as_bool).unwrap_or(false),
                    shift: so
                        .get("shift")
                        .and_then(JsonValue::as_bool)
                        .unwrap_or(false),
                });
            }
            Ok(ProtocolRequest::ResolveKeymap { strokes, platform })
        }
        other => Err(ApiError::invalid_arg(format!(
            "unknown ProtocolRequest kind '{other}'"
        ))),
    }
}

fn decode_wire_offset(val: Option<&JsonValue>, field: &str) -> Result<WireOffset, ApiError> {
    let obj = val
        .and_then(JsonValue::as_object)
        .ok_or_else(|| ApiError::invalid_arg(format!("{field}: expected WireOffset object")))?;
    ensure_known_keys(obj, &["unit", "value"], field)?;
    let unit = WireUnit::parse(req_str(obj, "unit", field)?)?;
    let value = parse_u32_int(obj.get("value"), field)?;
    Ok(WireOffset { unit, value })
}

fn decode_wire_position(val: Option<&JsonValue>, field: &str) -> Result<WirePosition, ApiError> {
    let obj = val
        .and_then(JsonValue::as_object)
        .ok_or_else(|| ApiError::invalid_arg(format!("{field}: expected WirePosition object")))?;
    ensure_known_keys(obj, &["blockId", "offset"], field)?;
    let block_id = parse_block_id_str(obj.get("blockId"), field)?;
    let offset = decode_wire_offset(obj.get("offset"), field)?;
    Ok(WirePosition { block_id, offset })
}

fn decode_wire_selection(obj: &BTreeMap<String, JsonValue>) -> Result<WireSelection, ApiError> {
    let kind = req_str(obj, "kind", "WireSelection")?;
    match kind {
        "none" => {
            ensure_known_keys(obj, &["kind"], "WireSelection.none")?;
            Ok(WireSelection::None)
        }
        "collapsed" => {
            ensure_known_keys(obj, &["kind", "position"], "WireSelection.collapsed")?;
            Ok(WireSelection::Collapsed(decode_wire_position(
                obj.get("position"),
                "WireSelection.collapsed.position",
            )?))
        }
        "range" => {
            ensure_known_keys(obj, &["kind", "anchor", "focus"], "WireSelection.range")?;
            Ok(WireSelection::Range {
                anchor: decode_wire_position(obj.get("anchor"), "WireSelection.range.anchor")?,
                focus: decode_wire_position(obj.get("focus"), "WireSelection.range.focus")?,
            })
        }
        "blocks" => {
            ensure_known_keys(obj, &["kind", "blockIds"], "WireSelection.blocks")?;
            let arr = obj
                .get("blockIds")
                .and_then(JsonValue::as_array)
                .ok_or_else(|| ApiError::invalid_arg("blockIds must be an array"))?;
            let mut ids = Vec::with_capacity(arr.len());
            for item in arr {
                ids.push(parse_block_id_str(Some(item), "WireSelection.blocks.id")?);
            }
            Ok(WireSelection::Blocks(ids))
        }
        other => Err(ApiError::invalid_arg(format!(
            "unknown WireSelection kind '{other}'"
        ))),
    }
}

fn parse_mark_kind(s: &str) -> Result<MarkKind, ApiError> {
    match s {
        "bold" | "Bold" => Ok(MarkKind::Bold),
        "italic" | "Italic" => Ok(MarkKind::Italic),
        "underline" | "Underline" => Ok(MarkKind::Underline),
        "strikethrough" | "Strikethrough" => Ok(MarkKind::Strikethrough),
        "code" | "Code" | "inlineCode" => Ok(MarkKind::InlineCode),
        "link" | "Link" => Ok(MarkKind::Link),
        "textColor" | "TextColor" => Ok(MarkKind::TextColor),
        "highlight" | "Highlight" => Ok(MarkKind::Highlight),
        other => Err(ApiError::invalid_arg(format!(
            "unknown mark kind '{other}'"
        ))),
    }
}

fn parse_mark_obj(obj: &BTreeMap<String, JsonValue>) -> Result<Mark, ApiError> {
    let kind = req_str(obj, "kind", "Mark")?;
    match kind {
        "bold" | "Bold" => Ok(Mark::Bold),
        "italic" | "Italic" => Ok(Mark::Italic),
        "underline" | "Underline" => Ok(Mark::Underline),
        "strikethrough" | "Strikethrough" => Ok(Mark::Strikethrough),
        "code" | "Code" | "inlineCode" => Ok(Mark::InlineCode),
        "link" | "Link" => {
            let href = req_str(obj, "href", "Mark.Link")?;
            let title = obj
                .get("title")
                .and_then(JsonValue::as_str)
                .map(str::to_owned);
            Mark::link(href, title).map_err(ApiError::from)
        }
        "textColor" | "TextColor" => {
            let c = req_str(obj, "color", "Mark.TextColor")?;
            Mark::text_color(c).map_err(ApiError::from)
        }
        "highlight" | "Highlight" => {
            let c = req_str(obj, "color", "Mark.Highlight")?;
            Mark::highlight(c).map_err(ApiError::from)
        }
        other => Err(ApiError::invalid_arg(format!("unknown mark '{other}'"))),
    }
}

fn parse_opt_props(val: Option<&JsonValue>) -> Result<Option<PropertyMap>, ApiError> {
    match val {
        None | Some(JsonValue::Null) => Ok(None),
        Some(v) => Ok(Some(json_to_prop_map(v)?)),
    }
}

fn json_to_prop_map(val: &JsonValue) -> Result<PropertyMap, ApiError> {
    let obj = val
        .as_object()
        .ok_or_else(|| ApiError::invalid_arg("properties must be an object"))?;
    let mut map = PropertyMap::new();
    for (k, v) in obj {
        map.insert(k.clone(), json_to_prop_val(v)?);
    }
    Ok(map)
}

fn json_to_prop_val(val: &JsonValue) -> Result<PropertyValue, ApiError> {
    match val {
        JsonValue::Null => Ok(PropertyValue::Null),
        JsonValue::Bool(b) => Ok(PropertyValue::Bool(*b)),
        JsonValue::Int(n) => Ok(PropertyValue::Int(*n)),
        JsonValue::Float(f) => Ok(PropertyValue::Float(*f)),
        JsonValue::String(s) => Ok(PropertyValue::String(s.clone())),
        JsonValue::Array(arr) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                out.push(json_to_prop_val(item)?);
            }
            Ok(PropertyValue::List(out))
        }
        JsonValue::Object(obj) => {
            let mut m = PropertyMap::new();
            for (k, v) in obj {
                m.insert(k.clone(), json_to_prop_val(v)?);
            }
            Ok(PropertyValue::Map(m))
        }
    }
}

fn parse_parent_id(val: Option<&JsonValue>) -> Result<ParentId, ApiError> {
    match val {
        None | Some(JsonValue::Null) => Ok(ParentId::Root),
        Some(v) => Ok(ParentId::Block(parse_block_id_str(Some(v), "parentId")?)),
    }
}

fn parse_child_policy(val: Option<&JsonValue>) -> Result<ChildConversionPolicy, ApiError> {
    match val.and_then(JsonValue::as_str) {
        None | Some("rejectIfDisallowed") | Some("RejectIfDisallowed") => {
            Ok(ChildConversionPolicy::RejectIfDisallowed)
        }
        Some("liftToParent") | Some("LiftToParent") => Ok(ChildConversionPolicy::LiftToParent),
        Some("cascadeDelete") | Some("CascadeDelete") => Ok(ChildConversionPolicy::CascadeDelete),
        Some(other) => Err(ApiError::invalid_arg(format!(
            "unknown childPolicy '{other}'"
        ))),
    }
}

fn decode_command_payload(obj: &BTreeMap<String, JsonValue>) -> Result<Command, ApiError> {
    let name = req_str(obj, "name", "command")?;
    match name {
        "InsertText" => {
            ensure_known_keys(obj, &["name", "text"], "Command.InsertText")?;
            Ok(Command::InsertText {
                text: req_str(obj, "text", "Command.InsertText")?.to_owned(),
            })
        }
        "DeleteBackward" => {
            ensure_known_keys(obj, &["name"], "Command.DeleteBackward")?;
            Ok(Command::DeleteBackward)
        }
        "DeleteForward" => {
            ensure_known_keys(obj, &["name"], "Command.DeleteForward")?;
            Ok(Command::DeleteForward)
        }
        "ToggleMark" => {
            ensure_known_keys(obj, &["name", "mark"], "Command.ToggleMark")?;
            Ok(Command::ToggleMark {
                mark: parse_mark_kind(req_str(obj, "mark", "Command.ToggleMark")?)?,
            })
        }
        "ApplyMark" => {
            ensure_known_keys(obj, &["name", "mark"], "Command.ApplyMark")?;
            let m_obj = obj
                .get("mark")
                .and_then(JsonValue::as_object)
                .ok_or_else(|| ApiError::invalid_arg("ApplyMark.mark must be an object"))?;
            Ok(Command::ApplyMark {
                mark: parse_mark_obj(m_obj)?,
            })
        }
        "RemoveMark" => {
            ensure_known_keys(obj, &["name", "mark"], "Command.RemoveMark")?;
            Ok(Command::RemoveMark {
                mark: parse_mark_kind(req_str(obj, "mark", "Command.RemoveMark")?)?,
            })
        }
        "ApplyLink" => {
            ensure_known_keys(obj, &["name", "href", "title"], "Command.ApplyLink")?;
            Ok(Command::ApplyLink {
                href: req_str(obj, "href", "Command.ApplyLink")?.to_owned(),
                title: obj
                    .get("title")
                    .and_then(JsonValue::as_str)
                    .map(str::to_owned),
            })
        }
        "RemoveLink" => {
            ensure_known_keys(obj, &["name"], "Command.RemoveLink")?;
            Ok(Command::RemoveLink)
        }
        "InsertBlockBefore" => {
            ensure_known_keys(
                obj,
                &["name", "targetBlockId", "blockType", "properties"],
                "Command.InsertBlockBefore",
            )?;
            let target_block_id = match obj.get("targetBlockId") {
                None | Some(JsonValue::Null) => None,
                v => Some(parse_block_id_str(v, "targetBlockId")?),
            };
            let block_type =
                BlockTypeId::new(req_str(obj, "blockType", "Command.InsertBlockBefore")?)
                    .map_err(ApiError::from)?;
            Ok(Command::InsertBlockBefore {
                target_block_id,
                block_type,
                properties: parse_opt_props(obj.get("properties"))?,
            })
        }
        "InsertBlockAfter" => {
            ensure_known_keys(
                obj,
                &["name", "blockType", "properties"],
                "Command.InsertBlockAfter",
            )?;
            let block_type =
                BlockTypeId::new(req_str(obj, "blockType", "Command.InsertBlockAfter")?)
                    .map_err(ApiError::from)?;
            Ok(Command::InsertBlockAfter {
                block_type,
                properties: parse_opt_props(obj.get("properties"))?,
            })
        }
        "InsertBlockAfterTarget" => {
            ensure_known_keys(
                obj,
                &["name", "targetBlockId", "blockType", "properties"],
                "Command.InsertBlockAfterTarget",
            )?;
            let target_block_id = parse_block_id_str(obj.get("targetBlockId"), "targetBlockId")?;
            let block_type =
                BlockTypeId::new(req_str(obj, "blockType", "Command.InsertBlockAfterTarget")?)
                    .map_err(ApiError::from)?;
            Ok(Command::InsertBlockAfterTarget {
                target_block_id,
                block_type,
                properties: parse_opt_props(obj.get("properties"))?,
            })
        }
        "InsertChildBlock" => {
            ensure_known_keys(
                obj,
                &["name", "parentBlockId", "blockType", "properties"],
                "Command.InsertChildBlock",
            )?;
            let parent_block_id = parse_block_id_str(obj.get("parentBlockId"), "parentBlockId")?;
            let block_type =
                BlockTypeId::new(req_str(obj, "blockType", "Command.InsertChildBlock")?)
                    .map_err(ApiError::from)?;
            Ok(Command::InsertChildBlock {
                parent_block_id,
                block_type,
                properties: parse_opt_props(obj.get("properties"))?,
            })
        }
        "DeleteSelectionOrBlock" => {
            ensure_known_keys(obj, &["name"], "Command.DeleteSelectionOrBlock")?;
            Ok(Command::DeleteSelectionOrBlock)
        }
        "DeleteBlocks" | "DuplicateBlocks" => {
            ensure_known_keys(obj, &["name", "blockIds"], name)?;
            let arr = obj
                .get("blockIds")
                .and_then(JsonValue::as_array)
                .ok_or_else(|| ApiError::invalid_arg("blockIds must be an array"))?;
            let mut block_ids = Vec::with_capacity(arr.len());
            for item in arr {
                block_ids.push(parse_block_id_str(Some(item), "blockId")?);
            }
            if name == "DeleteBlocks" {
                Ok(Command::DeleteBlocks { block_ids })
            } else {
                Ok(Command::DuplicateBlocks { block_ids })
            }
        }
        "SplitBlockAtSelection" => {
            ensure_known_keys(obj, &["name"], "Command.SplitBlockAtSelection")?;
            Ok(Command::SplitBlockAtSelection)
        }
        "MergeWithPreviousBlock" => {
            ensure_known_keys(obj, &["name"], "Command.MergeWithPreviousBlock")?;
            Ok(Command::MergeWithPreviousBlock)
        }
        "MoveBlock" => {
            ensure_known_keys(
                obj,
                &["name", "blockId", "newParent", "afterSibling"],
                "Command.MoveBlock",
            )?;
            let block_id = parse_block_id_str(obj.get("blockId"), "blockId")?;
            let new_parent = parse_parent_id(obj.get("newParent"))?;
            let after_sibling = match obj.get("afterSibling") {
                None | Some(JsonValue::Null) => None,
                v => Some(parse_block_id_str(v, "afterSibling")?),
            };
            Ok(Command::MoveBlock {
                block_id,
                new_parent,
                after_sibling,
            })
        }
        "MoveBlockUp" => {
            ensure_known_keys(obj, &["name", "blockId"], "Command.MoveBlockUp")?;
            Ok(Command::MoveBlockUp {
                block_id: parse_block_id_str(obj.get("blockId"), "blockId")?,
            })
        }
        "MoveBlockDown" => {
            ensure_known_keys(obj, &["name", "blockId"], "Command.MoveBlockDown")?;
            Ok(Command::MoveBlockDown {
                block_id: parse_block_id_str(obj.get("blockId"), "blockId")?,
            })
        }
        "ChangeBlockType" => {
            ensure_known_keys(
                obj,
                &["name", "blockId", "newType", "newProperties", "childPolicy"],
                "Command.ChangeBlockType",
            )?;
            let block_id = parse_block_id_str(obj.get("blockId"), "blockId")?;
            let new_type = BlockTypeId::new(req_str(obj, "newType", "Command.ChangeBlockType")?)
                .map_err(ApiError::from)?;
            Ok(Command::ChangeBlockType {
                block_id,
                new_type,
                new_properties: parse_opt_props(obj.get("newProperties"))?,
                child_policy: parse_child_policy(obj.get("childPolicy"))?,
            })
        }
        "IndentBlock" => {
            ensure_known_keys(obj, &["name", "blockId"], "Command.IndentBlock")?;
            Ok(Command::IndentBlock {
                block_id: parse_block_id_str(obj.get("blockId"), "blockId")?,
            })
        }
        "OutdentBlock" => {
            ensure_known_keys(obj, &["name", "blockId"], "Command.OutdentBlock")?;
            Ok(Command::OutdentBlock {
                block_id: parse_block_id_str(obj.get("blockId"), "blockId")?,
            })
        }
        "ToggleTodo" => {
            ensure_known_keys(obj, &["name", "blockId"], "Command.ToggleTodo")?;
            Ok(Command::ToggleTodo {
                block_id: parse_block_id_str(obj.get("blockId"), "blockId")?,
            })
        }
        "ToggleCollapse" => {
            ensure_known_keys(obj, &["name", "blockId"], "Command.ToggleCollapse")?;
            Ok(Command::ToggleCollapse {
                block_id: parse_block_id_str(obj.get("blockId"), "blockId")?,
            })
        }
        "InsertInlineNode" => {
            ensure_known_keys(obj, &["name", "kind", "attrs"], "Command.InsertInlineNode")?;
            let kind = req_str(obj, "kind", "Command.InsertInlineNode")?.to_owned();
            let mut attrs: InlineAttrs = BTreeMap::new();
            if let Some(a_obj) = obj.get("attrs").and_then(JsonValue::as_object) {
                for (k, v) in a_obj {
                    let s = v.as_str().ok_or_else(|| {
                        ApiError::invalid_arg("InsertInlineNode.attrs values must be strings")
                    })?;
                    attrs.insert(
                        k.clone(),
                        ravz_doc::richtext::InlineAttrValue::String(s.to_owned()),
                    );
                }
            }
            Ok(Command::InsertInlineNode { kind, attrs })
        }
        "UpdateBlockProperties" => {
            ensure_known_keys(
                obj,
                &["name", "blockId", "patch"],
                "Command.UpdateBlockProperties",
            )?;
            let block_id = parse_block_id_str(obj.get("blockId"), "blockId")?;
            let patch = obj
                .get("patch")
                .ok_or_else(|| ApiError::invalid_arg("missing patch object"))?;
            Ok(Command::UpdateBlockProperties {
                block_id,
                patch: json_to_prop_map(patch)?,
            })
        }
        "UpdateBlockContent" => {
            ensure_known_keys(
                obj,
                &["name", "blockId", "plainText"],
                "Command.UpdateBlockContent",
            )?;
            let block_id = parse_block_id_str(obj.get("blockId"), "blockId")?;
            let plain = req_str(obj, "plainText", "Command.UpdateBlockContent")?;
            Ok(Command::UpdateBlockContent {
                block_id,
                content: RichText::plain(plain),
            })
        }
        "UpdateDocumentMetadata" => {
            ensure_known_keys(obj, &["name", "patch"], "Command.UpdateDocumentMetadata")?;
            let patch = obj
                .get("patch")
                .ok_or_else(|| ApiError::invalid_arg("missing patch object"))?;
            Ok(Command::UpdateDocumentMetadata {
                patch: json_to_prop_map(patch)?,
            })
        }
        "Undo" => {
            ensure_known_keys(obj, &["name"], "Command.Undo")?;
            Ok(Command::Undo)
        }
        "Redo" => {
            ensure_known_keys(obj, &["name"], "Command.Redo")?;
            Ok(Command::Redo)
        }
        "ExecuteSlashCommand" => {
            ensure_known_keys(
                obj,
                &[
                    "name",
                    "blockId",
                    "slashStartUtf16",
                    "slashEndUtf16",
                    "blockType",
                    "properties",
                    "customCommand",
                    "customArgs",
                ],
                "Command.ExecuteSlashCommand",
            )?;
            let block_id = parse_block_id_str(obj.get("blockId"), "blockId")?;
            let slash_start_utf16 = obj
                .get("slashStartUtf16")
                .and_then(JsonValue::as_i64)
                .and_then(|v| usize::try_from(v).ok())
                .ok_or_else(|| {
                    ApiError::invalid_arg("slashStartUtf16 must be non-negative integer")
                })?;
            let slash_end_utf16 = obj
                .get("slashEndUtf16")
                .and_then(JsonValue::as_i64)
                .and_then(|v| usize::try_from(v).ok())
                .ok_or_else(|| {
                    ApiError::invalid_arg("slashEndUtf16 must be non-negative integer")
                })?;
            let block_type = match obj.get("blockType") {
                None | Some(JsonValue::Null) => None,
                Some(v) => {
                    let s = v.as_str().ok_or_else(|| {
                        ApiError::invalid_arg("ExecuteSlashCommand.blockType must be a string")
                    })?;
                    Some(BlockTypeId::new(s).map_err(ApiError::from)?)
                }
            };
            let custom_command = match obj.get("customCommand") {
                None | Some(JsonValue::Null) => None,
                Some(v) => Some(
                    v.as_str()
                        .ok_or_else(|| {
                            ApiError::invalid_arg(
                                "ExecuteSlashCommand.customCommand must be a string",
                            )
                        })?
                        .to_owned(),
                ),
            };
            let custom_args = match obj.get("customArgs") {
                None | Some(JsonValue::Null) => PropertyMap::new(),
                Some(v) => json_to_prop_map(v)?,
            };
            Ok(Command::ExecuteSlashCommand {
                block_id,
                slash_start_utf16,
                slash_end_utf16,
                block_type,
                properties: parse_opt_props(obj.get("properties"))?,
                custom_command,
                custom_args,
            })
        }
        "Custom" => {
            ensure_known_keys(obj, &["name", "customName", "args"], "Command.Custom")?;
            let custom_name = req_str(obj, "customName", "Command.Custom")?.to_owned();
            let args = match obj.get("args") {
                None | Some(JsonValue::Null) => PropertyMap::new(),
                Some(v) => json_to_prop_map(v)?,
            };
            Ok(Command::Custom {
                name: custom_name,
                args,
            })
        }
        other => Err(ApiError::invalid_arg(format!("unknown command '{other}'"))),
    }
}

fn parse_delete_unit(val: Option<&JsonValue>) -> Result<DeleteUnit, ApiError> {
    match val.and_then(JsonValue::as_str) {
        None | Some("grapheme") => Ok(DeleteUnit::Grapheme),
        Some("word") => Ok(DeleteUnit::Word),
        Some("line") => Ok(DeleteUnit::Line),
        Some(other) => Err(ApiError::invalid_arg(format!(
            "unknown delete unit '{other}'"
        ))),
    }
}

type IntentUnitOverride = Option<(WirePosition, Option<WireOffset>)>;

fn decode_intent_payload(
    obj: &BTreeMap<String, JsonValue>,
) -> Result<(InputIntent, IntentUnitOverride), ApiError> {
    let kind = req_str(obj, "intentKind", "intent")?;
    match kind {
        "insert_text" => {
            ensure_known_keys(obj, &["intentKind", "text"], "Intent.insert_text")?;
            Ok((
                InputIntent::InsertText {
                    text: req_str(obj, "text", "Intent.insert_text")?.to_owned(),
                },
                None,
            ))
        }
        "delete_backward" => {
            ensure_known_keys(obj, &["intentKind", "unit"], "Intent.delete_backward")?;
            Ok((
                InputIntent::DeleteBackward {
                    unit: parse_delete_unit(obj.get("unit"))?,
                },
                None,
            ))
        }
        "delete_forward" => {
            ensure_known_keys(obj, &["intentKind", "unit"], "Intent.delete_forward")?;
            Ok((
                InputIntent::DeleteForward {
                    unit: parse_delete_unit(obj.get("unit"))?,
                },
                None,
            ))
        }
        "insert_paragraph" => {
            ensure_known_keys(obj, &["intentKind"], "Intent.insert_paragraph")?;
            Ok((InputIntent::InsertParagraph, None))
        }
        "insert_hard_break" => {
            ensure_known_keys(obj, &["intentKind"], "Intent.insert_hard_break")?;
            Ok((InputIntent::InsertHardBreak, None))
        }
        "replace_range" => {
            ensure_known_keys(
                obj,
                &["intentKind", "blockId", "start", "end", "text"],
                "Intent.replace_range",
            )?;
            let block_id = parse_block_id_str(obj.get("blockId"), "replace_range.blockId")?;
            let start = decode_wire_offset(obj.get("start"), "replace_range.start")?;
            let end = decode_wire_offset(obj.get("end"), "replace_range.end")?;
            if start.unit != end.unit {
                return Err(ApiError::invalid_arg(
                    "replace_range start and end offsets must use the same unit",
                ));
            }
            let text = req_str(obj, "text", "replace_range")?.to_owned();
            Ok((
                InputIntent::ReplaceRange {
                    block_id,
                    start_utf16: start.value as usize,
                    end_utf16: end.value as usize,
                    text,
                },
                Some((
                    WirePosition {
                        block_id,
                        offset: start,
                    },
                    Some(end),
                )),
            ))
        }
        "start_composition" => {
            ensure_known_keys(
                obj,
                &["intentKind", "blockId", "offset"],
                "Intent.start_composition",
            )?;
            let block_id = parse_block_id_str(obj.get("blockId"), "start_composition.blockId")?;
            let offset = decode_wire_offset(obj.get("offset"), "start_composition.offset")?;
            Ok((
                InputIntent::StartComposition {
                    block_id,
                    offset_utf16: offset.value as usize,
                },
                Some((WirePosition { block_id, offset }, None)),
            ))
        }
        "update_composition" => {
            ensure_known_keys(
                obj,
                &["intentKind", "text", "selectionUtf16"],
                "Intent.update_composition",
            )?;
            let text = req_str(obj, "text", "update_composition")?.to_owned();
            let sel = parse_u32_int(obj.get("selectionUtf16"), "selectionUtf16")? as usize;
            Ok((
                InputIntent::UpdateComposition {
                    text,
                    selection_utf16: sel,
                },
                None,
            ))
        }
        "commit_composition" => {
            ensure_known_keys(
                obj,
                &["intentKind", "finalText"],
                "Intent.commit_composition",
            )?;
            Ok((
                InputIntent::CommitComposition {
                    final_text: req_str(obj, "finalText", "commit_composition")?.to_owned(),
                },
                None,
            ))
        }
        "cancel_composition" => {
            ensure_known_keys(obj, &["intentKind"], "Intent.cancel_composition")?;
            Ok((InputIntent::CancelComposition, None))
        }
        "paste_plain_text" => {
            ensure_known_keys(obj, &["intentKind", "text"], "Intent.paste_plain_text")?;
            Ok((
                InputIntent::PastePlainText {
                    text: req_str(obj, "text", "paste_plain_text")?.to_owned(),
                },
                None,
            ))
        }
        "paste_slice" => {
            ensure_known_keys(obj, &["intentKind", "sliceJson"], "Intent.paste_slice")?;
            let raw_slice = req_str(obj, "sliceJson", "paste_slice")?;
            let builtins = ravz_doc::BlockRegistry::with_builtins();
            let slice = decode_slice_json(raw_slice, &builtins, &CodecLimits::default())
                .map_err(ApiError::from)?;
            Ok((InputIntent::PasteSlice { slice }, None))
        }
        other => Err(ApiError::invalid_arg(format!(
            "unknown intentKind '{other}'"
        ))),
    }
}

/// Encodes [`ApiError`] as canonical deterministic JSON matching `error.schema.json`.
#[must_use]
pub fn encode_api_error_json(err: &ApiError) -> String {
    let mut out = String::from("{\"code\":");
    json_escape(err.code.id, &mut out);
    out.push_str(",\"context\":{");
    for (i, (k, v)) in err.context.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json_escape(k, &mut out);
        out.push(':');
        json_escape(v, &mut out);
    }
    out.push_str("},\"errorClass\":");
    json_escape(err.error_class_str(), &mut out);
    out.push_str(",\"message\":");
    json_escape(&err.message, &mut out);
    out.push('}');
    out
}

fn decode_api_error_obj(obj: &BTreeMap<String, JsonValue>) -> Result<ApiError, ApiError> {
    let code_str = req_str(obj, "code", "BoundaryError")?;
    let code = lookup_registered_code(code_str);
    let message = obj
        .get("message")
        .and_then(JsonValue::as_str)
        .unwrap_or("")
        .to_owned();
    let mut context = BTreeMap::new();
    if let Some(c_obj) = obj.get("context").and_then(JsonValue::as_object) {
        for (k, v) in c_obj {
            if let Some(s) = v.as_str() {
                context.insert(k.clone(), s.to_owned());
            }
        }
    }
    Ok(ApiError {
        code,
        message,
        context,
    })
}

/// Encodes [`BatchResult`] into canonical deterministic JSON (`BND-012`, `BND-014`).
#[must_use]
pub fn encode_batch_result_canonical(res: &BatchResult) -> String {
    let mut out = String::from("{\"batchId\":");
    json_escape(&res.batch_id, &mut out);
    out.push_str(",\"envelopeError\":");
    match &res.envelope_error {
        None => out.push_str("null"),
        Some(err) => out.push_str(&encode_api_error_json(err)),
    }
    out.push_str(",\"events\":[");
    for (i, ev) in res.events.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        encode_event_into(ev, &mut out);
    }
    out.push_str("],\"protocol\":");
    json_escape(&res.protocol, &mut out);
    out.push_str(",\"replayed\":");
    out.push_str(if res.replayed { "true" } else { "false" });
    out.push_str(",\"results\":[");
    for (i, r) in res.results.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        match r {
            RequestResult::Ok { data_json } => {
                out.push_str("{\"data\":");
                out.push_str(data_json);
                out.push_str(",\"status\":\"ok\"}");
            }
            RequestResult::NotApplicable { reason } => {
                out.push_str("{\"data\":{\"reason\":");
                json_escape(reason, &mut out);
                out.push_str("},\"status\":\"not_applicable\"}");
            }
            RequestResult::Rejected { error } => {
                out.push_str("{\"error\":");
                out.push_str(&encode_api_error_json(error));
                out.push_str(",\"status\":\"rejected\"}");
            }
            RequestResult::Error { error } => {
                out.push_str("{\"error\":");
                out.push_str(&encode_api_error_json(error));
                out.push_str(",\"status\":\"error\"}");
            }
            RequestResult::Skipped => {
                out.push_str("{\"status\":\"skipped\"}");
            }
        }
    }
    out.push_str("],\"sliceFlags\":");
    encode_slice_flags_into(&res.slice_flags, &mut out);
    out.push_str(",\"slices\":");
    encode_slices_into(&res.slices, &mut out);
    out.push('}');
    out
}

fn encode_event_into(ev: &BoundaryEvent, out: &mut String) {
    out.push_str("{\"epoch\":");
    json_escape(&ev.epoch.to_string(), out);
    out.push_str(",\"kind\":");
    json_escape(ev.kind.as_str(), out);
    out.push_str(",\"payload\":");
    out.push_str(&ev.payload_json);
    out.push_str(",\"revision\":");
    json_escape(&ev.revision.to_string(), out);
    out.push_str(",\"seq\":");
    json_escape(&ev.seq.to_string(), out);
    out.push('}');
}

#[must_use]
pub fn encode_drain_events_canonical(events: &[BoundaryEvent]) -> String {
    let mut out = String::from("{\"events\":[");
    for (i, ev) in events.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        encode_event_into(ev, &mut out);
    }
    out.push_str("]}");
    out
}

fn encode_slice_flags_into(flags: &SliceFlags, out: &mut String) {
    out.push_str(&format!(
        "{{\"capabilities\":{},\"composition\":{},\"history\":{},\"metadata\":{},\"mode\":{},\"selection\":{}}}",
        flags.capabilities,
        flags.composition,
        flags.history,
        flags.metadata,
        flags.mode,
        flags.selection
    ));
}

fn encode_slices_into(slices: &StateSlices, out: &mut String) {
    out.push('{');
    let mut first = true;
    let mut key = |k: &str, out: &mut String| {
        if !first {
            out.push(',');
        }
        first = false;
        json_escape(k, out);
        out.push(':');
    };
    if let Some(cap) = &slices.capabilities_json {
        key("capabilities", out);
        out.push_str(cap);
    }
    if let Some(comp) = &slices.composition_json {
        key("composition", out);
        out.push_str(comp);
    }
    if let Some(hist) = &slices.history_json {
        key("history", out);
        out.push_str(hist);
    }
    if let Some(meta) = &slices.metadata_props {
        key("metadata", out);
        encode_prop_map_into(meta, out);
    }
    if let Some(mode) = slices.mode {
        key("mode", out);
        json_escape(
            match mode {
                EditorMode::Editable => "editable",
                EditorMode::ReadOnly => "readOnly",
            },
            out,
        );
    }
    if let Some(sel) = &slices.selection_json {
        key("selection", out);
        out.push_str(sel);
    }
    out.push('}');
}

pub(crate) fn encode_prop_map_into(map: &PropertyMap, out: &mut String) {
    out.push('{');
    for (i, (k, v)) in map.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json_escape(k, out);
        out.push(':');
        encode_prop_val_into(v, out);
    }
    out.push('}');
}

fn encode_prop_val_into(val: &PropertyValue, out: &mut String) {
    match val {
        PropertyValue::Null => out.push_str("null"),
        PropertyValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        PropertyValue::Int(n) => {
            if n.unsigned_abs() > 9_007_199_254_740_991 {
                json_escape(&n.to_string(), out);
            } else {
                out.push_str(&n.to_string());
            }
        }
        PropertyValue::Float(f) => json_escape(&f.as_f64().to_string(), out),
        PropertyValue::String(s) => json_escape(s, out),
        PropertyValue::List(arr) => {
            out.push('[');
            for (i, item) in arr.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                encode_prop_val_into(item, out);
            }
            out.push(']');
        }
        PropertyValue::Map(m) => encode_prop_map_into(m, out),
    }
}

pub(crate) fn encode_json_value_canonical(val: &JsonValue, out: &mut String) {
    match val {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Int(n) => out.push_str(&n.to_string()),
        JsonValue::Float(f) => json_escape(&f.as_f64().to_string(), out),
        JsonValue::String(s) => json_escape(s, out),
        JsonValue::Array(arr) => {
            out.push('[');
            for (i, item) in arr.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                encode_json_value_canonical(item, out);
            }
            out.push(']');
        }
        JsonValue::Object(obj) => {
            out.push('{');
            for (i, (k, v)) in obj.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                json_escape(k, out);
                out.push(':');
                encode_json_value_canonical(v, out);
            }
            out.push('}');
        }
    }
}

/// Encodes [`BatchEnvelope`] deterministically for round-trip property verification (`BND-013`).
#[must_use]
pub fn encode_batch_envelope_canonical(env: &BatchEnvelope) -> String {
    let mut out = String::from("{\"batchId\":");
    json_escape(&env.batch_id, &mut out);
    if let Some(hi) = &env.host_info {
        if let Some(ts) = hi.timestamp_ms {
            out.push_str(",\"hostInfo\":{\"timestampMs\":");
            json_escape(&ts.to_string(), &mut out);
            out.push('}');
        }
    }
    out.push_str(",\"onError\":");
    json_escape(env.on_error.as_str(), &mut out);
    out.push_str(",\"protocol\":");
    json_escape(&env.protocol, &mut out);
    out.push_str(",\"requests\":[");
    for (i, r) in env.requests.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        encode_request_canonical(r, &mut out);
    }
    out.push_str("]}");
    out
}

fn encode_request_canonical(req: &ProtocolRequest, out: &mut String) {
    match req {
        ProtocolRequest::QuerySnapshot => {
            out.push_str("{\"kind\":\"query_snapshot\",\"payload\":{}}");
        }
        ProtocolRequest::SetMode { mode } => {
            out.push_str("{\"kind\":\"set_mode\",\"payload\":{\"mode\":");
            json_escape(
                match mode {
                    EditorMode::Editable => "editable",
                    EditorMode::ReadOnly => "readOnly",
                },
                out,
            );
            out.push_str("}}");
        }
        ProtocolRequest::SetHostInfo { timestamp_ms } => {
            out.push_str("{\"kind\":\"set_host_info\",\"payload\":{\"timestampMs\":");
            json_escape(&timestamp_ms.to_string(), out);
            out.push_str("}}");
        }
        ProtocolRequest::Cancel { token_id } => {
            out.push_str("{\"kind\":\"cancel\",\"payload\":{\"tokenId\":");
            json_escape(token_id, out);
            out.push_str("}}");
        }
        ProtocolRequest::ExportDocument {
            include_fingerprint,
            cancel_token,
        } => {
            out.push_str("{\"kind\":\"export_document\",\"payload\":{");
            if let Some(tok) = cancel_token {
                out.push_str("\"cancelToken\":");
                json_escape(tok, out);
                out.push(',');
            }
            out.push_str("\"includeFingerprint\":");
            out.push_str(if *include_fingerprint {
                "true"
            } else {
                "false"
            });
            out.push_str("}}");
        }
        ProtocolRequest::LoadDocument {
            document_json,
            mode,
            cancel_token,
        } => {
            out.push_str("{\"kind\":\"load_document\",\"payload\":{");
            if let Some(tok) = cancel_token {
                out.push_str("\"cancelToken\":");
                json_escape(tok, out);
                out.push(',');
            }
            out.push_str("\"documentJson\":");
            json_escape(document_json, out);
            out.push_str(",\"mode\":");
            json_escape(mode.as_str(), out);
            out.push_str("}}");
        }
        ProtocolRequest::ReplaceDocument {
            document_json,
            mode,
            cancel_token,
        } => {
            out.push_str("{\"kind\":\"replace_document\",\"payload\":{");
            if let Some(tok) = cancel_token {
                out.push_str("\"cancelToken\":");
                json_escape(tok, out);
                out.push(',');
            }
            out.push_str("\"documentJson\":");
            json_escape(document_json, out);
            out.push_str(",\"mode\":");
            json_escape(mode.as_str(), out);
            out.push_str("}}");
        }
        ProtocolRequest::QueryCapabilities { commands } => {
            out.push_str("{\"kind\":\"query_capabilities\",\"payload\":{\"commands\":[");
            for (i, c) in commands.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                json_escape(c, out);
            }
            out.push_str("]}}");
        }
        ProtocolRequest::QueryState { slices } => {
            out.push_str("{\"kind\":\"query_state\",\"payload\":{\"slices\":[");
            for (i, s) in slices.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                json_escape(s, out);
            }
            out.push_str("]}}");
        }
        ProtocolRequest::Group { requests } => {
            out.push_str("{\"kind\":\"group\",\"payload\":{\"requests\":[");
            for (i, sub) in requests.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                encode_request_canonical(sub, out);
            }
            out.push_str("]}}");
        }
        ProtocolRequest::Command { command } => {
            out.push_str("{\"kind\":\"command\",\"payload\":");
            encode_command_canonical(command, out);
            out.push('}');
        }
        ProtocolRequest::MoveCaretLayout { direction } => {
            out.push_str("{\"kind\":\"move_caret_layout\",\"payload\":{\"direction\":");
            json_escape(direction, out);
            out.push_str("}}");
        }
        ProtocolRequest::Intent {
            intent,
            unit_override,
        } => {
            out.push_str("{\"kind\":\"intent\",\"payload\":");
            encode_intent_canonical(intent, unit_override.as_ref(), out);
            out.push('}');
        }
        ProtocolRequest::SetSelection {
            selection,
            normalize_grapheme,
        } => {
            out.push_str("{\"kind\":\"set_selection\",\"payload\":{\"normalizeGrapheme\":");
            out.push_str(if *normalize_grapheme { "true" } else { "false" });
            out.push_str(",\"selection\":");
            encode_wire_selection_canonical(selection, out);
            out.push_str("}}");
        }
        ProtocolRequest::FaultInject { target } => {
            out.push_str("{\"kind\":\"fault_inject\",\"payload\":{\"target\":");
            json_escape(
                match target {
                    FaultTargetWire::PanicInRequest => "panic_in_request",
                    FaultTargetWire::PanicMidRenderUpdate => "panic_mid_render_update",
                    FaultTargetWire::ForceInternalError => "force_internal_error",
                    FaultTargetWire::TriggerHostCallbackCheck => "trigger_host_callback_check",
                },
                out,
            );
            out.push_str("}}");
        }
        ProtocolRequest::RegisterExtension {
            manifest_json,
            activate,
        } => {
            out.push_str("{\"kind\":\"register_extension\",\"payload\":{\"activate\":");
            out.push_str(if *activate { "true" } else { "false" });
            out.push_str(",\"manifestJson\":");
            json_escape(manifest_json, out);
            out.push_str("}}");
        }
        ProtocolRequest::ActivateExtension { extension_id } => {
            out.push_str("{\"kind\":\"activate_extension\",\"payload\":{\"extensionId\":");
            json_escape(extension_id, out);
            out.push_str("}}");
        }
        ProtocolRequest::DeactivateExtension { extension_id } => {
            out.push_str("{\"kind\":\"deactivate_extension\",\"payload\":{\"extensionId\":");
            json_escape(extension_id, out);
            out.push_str("}}");
        }
        ProtocolRequest::DisposeExtension { extension_id } => {
            out.push_str("{\"kind\":\"dispose_extension\",\"payload\":{\"extensionId\":");
            json_escape(extension_id, out);
            out.push_str("}}");
        }
        ProtocolRequest::ReenableExtension { extension_id } => {
            out.push_str("{\"kind\":\"reenable_extension\",\"payload\":{\"extensionId\":");
            json_escape(extension_id, out);
            out.push_str("}}");
        }
        ProtocolRequest::ExecuteExtensionCommand { command_id, args } => {
            out.push_str("{\"kind\":\"ext_command\",\"payload\":{\"args\":");
            encode_prop_map_into(args, out);
            out.push_str(",\"commandId\":");
            json_escape(command_id, out);
            out.push_str("}}");
        }
        ProtocolRequest::QueryExtensions => {
            out.push_str("{\"kind\":\"query_extensions\",\"payload\":{}}");
        }
        ProtocolRequest::QueryUiItems => {
            out.push_str("{\"kind\":\"query_ui_items\",\"payload\":{}}");
        }
        ProtocolRequest::ResolveKeymap { strokes, platform } => {
            out.push_str("{\"kind\":\"resolve_keymap\",\"payload\":{\"platform\":");
            json_escape(
                match platform {
                    KeyPlatform::Apple => "apple",
                    KeyPlatform::Standard => "standard",
                },
                out,
            );
            out.push_str(",\"strokes\":[");
            for (i, st) in strokes.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str("{\"alt\":");
                out.push_str(if st.alt { "true" } else { "false" });
                out.push_str(",\"ctrl\":");
                out.push_str(if st.ctrl { "true" } else { "false" });
                out.push_str(",\"key\":");
                json_escape(&st.key, out);
                out.push_str(",\"meta\":");
                out.push_str(if st.meta { "true" } else { "false" });
                out.push_str(",\"shift\":");
                out.push_str(if st.shift { "true" } else { "false" });
                out.push('}');
            }
            out.push_str("]}}");
        }
    }
}

fn encode_command_canonical(cmd: &Command, out: &mut String) {
    match cmd {
        Command::InsertText { text } => {
            out.push_str("{\"name\":\"InsertText\",\"text\":");
            json_escape(text, out);
            out.push('}');
        }
        Command::DeleteBackward => out.push_str("{\"name\":\"DeleteBackward\"}"),
        Command::DeleteForward => out.push_str("{\"name\":\"DeleteForward\"}"),
        Command::ToggleMark { mark } => {
            out.push_str("{\"mark\":");
            json_escape(mark_kind_str(*mark), out);
            out.push_str(",\"name\":\"ToggleMark\"}");
        }
        Command::Undo => out.push_str("{\"name\":\"Undo\"}"),
        Command::Redo => out.push_str("{\"name\":\"Redo\"}"),
        Command::SplitBlockAtSelection => out.push_str("{\"name\":\"SplitBlockAtSelection\"}"),
        Command::MergeWithPreviousBlock => out.push_str("{\"name\":\"MergeWithPreviousBlock\"}"),
        Command::DeleteSelectionOrBlock => out.push_str("{\"name\":\"DeleteSelectionOrBlock\"}"),
        Command::RemoveLink => out.push_str("{\"name\":\"RemoveLink\"}"),
        Command::InsertBlockAfter {
            block_type,
            properties,
        } => {
            out.push_str("{\"blockType\":");
            json_escape(block_type.as_str(), out);
            out.push_str(",\"name\":\"InsertBlockAfter\"");
            if let Some(p) = properties {
                out.push_str(",\"properties\":");
                encode_prop_map_into(p, out);
            }
            out.push('}');
        }
        other => {
            out.push_str("{\"name\":");
            json_escape(other.name(), out);
            out.push('}');
        }
    }
}

const fn mark_kind_str(m: MarkKind) -> &'static str {
    m.as_str()
}

fn encode_intent_canonical(
    intent: &InputIntent,
    override_pos: Option<&(WirePosition, Option<WireOffset>)>,
    out: &mut String,
) {
    match intent {
        InputIntent::InsertText { text } => {
            out.push_str("{\"intentKind\":\"insert_text\",\"text\":");
            json_escape(text, out);
            out.push('}');
        }
        InputIntent::DeleteBackward { unit } => {
            out.push_str("{\"intentKind\":\"delete_backward\",\"unit\":");
            json_escape(delete_unit_str(*unit), out);
            out.push('}');
        }
        InputIntent::DeleteForward { unit } => {
            out.push_str("{\"intentKind\":\"delete_forward\",\"unit\":");
            json_escape(delete_unit_str(*unit), out);
            out.push('}');
        }
        InputIntent::InsertParagraph => out.push_str("{\"intentKind\":\"insert_paragraph\"}"),
        InputIntent::InsertHardBreak => out.push_str("{\"intentKind\":\"insert_hard_break\"}"),
        InputIntent::ReplaceRange {
            block_id,
            start_utf16,
            end_utf16,
            text,
        } => {
            let (s_off, e_off) = match override_pos {
                Some((pos, Some(end))) => (pos.offset, *end),
                _ => (
                    WireOffset {
                        unit: WireUnit::Utf16,
                        value: *start_utf16 as u32,
                    },
                    WireOffset {
                        unit: WireUnit::Utf16,
                        value: *end_utf16 as u32,
                    },
                ),
            };
            out.push_str("{\"blockId\":");
            json_escape(&block_id.as_u128().to_string(), out);
            out.push_str(",\"end\":");
            encode_wire_offset_into(&e_off, out);
            out.push_str(",\"intentKind\":\"replace_range\",\"start\":");
            encode_wire_offset_into(&s_off, out);
            out.push_str(",\"text\":");
            json_escape(text, out);
            out.push('}');
        }
        InputIntent::StartComposition {
            block_id,
            offset_utf16,
        } => {
            let off = match override_pos {
                Some((pos, _)) => pos.offset,
                None => WireOffset {
                    unit: WireUnit::Utf16,
                    value: *offset_utf16 as u32,
                },
            };
            out.push_str("{\"blockId\":");
            json_escape(&block_id.as_u128().to_string(), out);
            out.push_str(",\"intentKind\":\"start_composition\",\"offset\":");
            encode_wire_offset_into(&off, out);
            out.push('}');
        }
        InputIntent::UpdateComposition {
            text,
            selection_utf16,
        } => {
            out.push_str(&format!(
                "{{\"intentKind\":\"update_composition\",\"selectionUtf16\":{selection_utf16},\"text\":"
            ));
            json_escape(text, out);
            out.push('}');
        }
        InputIntent::CommitComposition { final_text } => {
            out.push_str("{\"finalText\":");
            json_escape(final_text, out);
            out.push_str(",\"intentKind\":\"commit_composition\"}");
        }
        InputIntent::CancelComposition => out.push_str("{\"intentKind\":\"cancel_composition\"}"),
        InputIntent::PastePlainText { text } => {
            out.push_str("{\"intentKind\":\"paste_plain_text\",\"text\":");
            json_escape(text, out);
            out.push('}');
        }
        InputIntent::PasteSlice { slice } => {
            let builtins = ravz_doc::BlockRegistry::with_builtins();
            let s_json = ravz_editor::encode_slice_json(slice, &builtins).unwrap_or_default();
            out.push_str("{\"intentKind\":\"paste_slice\",\"sliceJson\":");
            json_escape(&s_json, out);
            out.push('}');
        }
    }
}

const fn delete_unit_str(u: DeleteUnit) -> &'static str {
    match u {
        DeleteUnit::Grapheme => "grapheme",
        DeleteUnit::Word => "word",
        DeleteUnit::Line => "line",
    }
}

fn encode_wire_offset_into(off: &WireOffset, out: &mut String) {
    out.push_str("{\"unit\":");
    json_escape(off.unit.as_str(), out);
    out.push_str(&format!(",\"value\":{}}}", off.value));
}

fn encode_wire_pos_into(pos: &WirePosition, out: &mut String) {
    out.push_str("{\"blockId\":");
    json_escape(&pos.block_id.as_u128().to_string(), out);
    out.push_str(",\"offset\":");
    encode_wire_offset_into(&pos.offset, out);
    out.push('}');
}

fn encode_wire_selection_canonical(sel: &WireSelection, out: &mut String) {
    match sel {
        WireSelection::None => out.push_str("{\"kind\":\"none\"}"),
        WireSelection::Collapsed(p) => {
            out.push_str("{\"kind\":\"collapsed\",\"position\":");
            encode_wire_pos_into(p, out);
            out.push('}');
        }
        WireSelection::Range { anchor, focus } => {
            out.push_str("{\"anchor\":");
            encode_wire_pos_into(anchor, out);
            out.push_str(",\"focus\":");
            encode_wire_pos_into(focus, out);
            out.push_str(",\"kind\":\"range\"}");
        }
        WireSelection::Blocks(ids) => {
            out.push_str("{\"blockIds\":[");
            for (i, id) in ids.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                json_escape(&id.as_u128().to_string(), out);
            }
            out.push_str("],\"kind\":\"blocks\"}");
        }
    }
}

/// Forward-compatible [`BatchResult`] decoder ignoring unknown fields (`BND-013`).
pub fn decode_batch_result_forward_compat(
    raw: &str,
    limits: &BoundaryLimits,
) -> Result<BatchResult, ApiError> {
    let val = parse_bounded_wire_json(raw, limits)?;
    let obj = val
        .as_object()
        .ok_or_else(|| ApiError::invalid_arg("BatchResult must be an object"))?;
    let protocol = req_str(obj, "protocol", "BatchResult")?.to_owned();
    let batch_id = req_str(obj, "batchId", "BatchResult")?.to_owned();
    let replayed = obj
        .get("replayed")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false);
    let envelope_error = match obj.get("envelopeError") {
        None | Some(JsonValue::Null) => None,
        Some(v) => Some(decode_api_error_obj(v.as_object().ok_or_else(|| {
            ApiError::invalid_arg("envelopeError must be object")
        })?)?),
    };
    let res_arr = obj
        .get("results")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| ApiError::invalid_arg("results must be array"))?;
    let mut results = Vec::with_capacity(res_arr.len());
    for item in res_arr {
        let r_obj = item
            .as_object()
            .ok_or_else(|| ApiError::invalid_arg("result item must be object"))?;
        match req_str(r_obj, "status", "RequestResult")? {
            "ok" => {
                let mut data_json = String::new();
                if let Some(d) = r_obj.get("data") {
                    encode_json_value_canonical(d, &mut data_json);
                } else {
                    data_json.push_str("{}");
                }
                results.push(RequestResult::Ok { data_json });
            }
            "not_applicable" => {
                let reason = r_obj
                    .get("data")
                    .and_then(JsonValue::as_object)
                    .and_then(|d| d.get("reason"))
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_owned();
                results.push(RequestResult::NotApplicable { reason });
            }
            "rejected" => {
                let e_obj = r_obj
                    .get("error")
                    .and_then(JsonValue::as_object)
                    .ok_or_else(|| ApiError::invalid_arg("rejected missing error"))?;
                results.push(RequestResult::Rejected {
                    error: decode_api_error_obj(e_obj)?,
                });
            }
            "error" => {
                let e_obj = r_obj
                    .get("error")
                    .and_then(JsonValue::as_object)
                    .ok_or_else(|| ApiError::invalid_arg("error result missing error"))?;
                results.push(RequestResult::Error {
                    error: decode_api_error_obj(e_obj)?,
                });
            }
            "skipped" => results.push(RequestResult::Skipped),
            other => {
                return Err(ApiError::invalid_arg(format!(
                    "unknown RequestResult status '{other}'"
                )))
            }
        }
    }
    let ev_arr = obj
        .get("events")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| ApiError::invalid_arg("events must be array"))?;
    let mut events = Vec::with_capacity(ev_arr.len());
    for ev_item in ev_arr {
        let ev_obj = ev_item
            .as_object()
            .ok_or_else(|| ApiError::invalid_arg("event must be object"))?;
        let epoch = parse_u64_decimal_str(req_str(ev_obj, "epoch", "BoundaryEvent")?, "epoch")?;
        let seq = parse_u64_decimal_str(req_str(ev_obj, "seq", "BoundaryEvent")?, "seq")?;
        let revision =
            parse_u64_decimal_str(req_str(ev_obj, "revision", "BoundaryEvent")?, "revision")?;
        let kind = match req_str(ev_obj, "kind", "BoundaryEvent")? {
            "snapshot" => BoundaryEventKind::Snapshot,
            "patch" => BoundaryEventKind::Patch,
            "slice_update" => BoundaryEventKind::SliceUpdate,
            "resync_required" => BoundaryEventKind::ResyncRequired,
            other => {
                return Err(ApiError::invalid_arg(format!(
                    "unknown event kind '{other}'"
                )))
            }
        };
        let mut payload_json = String::new();
        if let Some(p) = ev_obj.get("payload") {
            encode_json_value_canonical(p, &mut payload_json);
        } else {
            payload_json.push_str("{}");
        }
        events.push(BoundaryEvent {
            epoch,
            seq,
            revision,
            kind,
            payload_json,
        });
    }
    let sf_obj = obj
        .get("sliceFlags")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| ApiError::invalid_arg("sliceFlags must be object"))?;
    let slice_flags = SliceFlags {
        selection: sf_obj
            .get("selection")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false),
        mode: sf_obj
            .get("mode")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false),
        capabilities: sf_obj
            .get("capabilities")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false),
        metadata: sf_obj
            .get("metadata")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false),
        composition: sf_obj
            .get("composition")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false),
        history: sf_obj
            .get("history")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false),
    };
    let mut slices = StateSlices::default();
    if let Some(sl_obj) = obj.get("slices").and_then(JsonValue::as_object) {
        if let Some(v) = sl_obj.get("selection") {
            let mut s = String::new();
            encode_json_value_canonical(v, &mut s);
            slices.selection_json = Some(s);
        }
        if let Some(m) = sl_obj.get("mode").and_then(JsonValue::as_str) {
            slices.mode = Some(if m == "readOnly" {
                EditorMode::ReadOnly
            } else {
                EditorMode::Editable
            });
        }
        if let Some(v) = sl_obj.get("capabilities") {
            let mut s = String::new();
            encode_json_value_canonical(v, &mut s);
            slices.capabilities_json = Some(s);
        }
        if let Some(v) = sl_obj.get("metadata") {
            slices.metadata_props = Some(json_to_prop_map(v)?);
        }
        if let Some(v) = sl_obj.get("composition") {
            let mut s = String::new();
            encode_json_value_canonical(v, &mut s);
            slices.composition_json = Some(s);
        }
        if let Some(v) = sl_obj.get("history") {
            let mut s = String::new();
            encode_json_value_canonical(v, &mut s);
            slices.history_json = Some(s);
        }
    }
    Ok(BatchResult {
        protocol,
        batch_id,
        replayed,
        envelope_error,
        results,
        events,
        slices,
        slice_flags,
    })
}
