use std::collections::BTreeMap;

use crate::richtext::FiniteF64;

use crate::model::error::DocumentError;

use super::CodecLimits;

/// Pure-`std` JSON AST produced by our iterative, depth-bounded JSON parser.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(FiniteF64),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

impl Drop for JsonValue {
    fn drop(&mut self) {
        let mut stack: Vec<JsonValue> = Vec::new();
        match self {
            Self::Array(items) => stack.append(items),
            Self::Object(map) => {
                let taken = std::mem::take(map);
                for (_, v) in taken {
                    stack.push(v);
                }
            }
            _ => return,
        }
        while let Some(mut val) = stack.pop() {
            match &mut val {
                Self::Array(items) => stack.append(items),
                Self::Object(map) => {
                    let taken = std::mem::take(map);
                    for (_, v) in taken {
                        stack.push(v);
                    }
                }
                _ => {}
            }
        }
    }
}

impl JsonValue {
    #[must_use]
    pub fn as_object(&self) -> Option<&BTreeMap<String, JsonValue>> {
        match self {
            Self::Object(map) => Some(map),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(n) => Some(*n),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Int(n) => Some(*n as f64),
            Self::Float(f) => Some(f.as_f64()),
            _ => None,
        }
    }
}

// ============================================================================
// Iterative Stack-Based JSON Parser (Zero Call-Stack Recursion Over Input Depth)
// ============================================================================

enum ContainerFrame {
    Array {
        items: Vec<JsonValue>,
        expect_value_or_end: bool,
        need_comma_or_end: bool,
    },
    Object {
        map: BTreeMap<String, JsonValue>,
        pending_key: Option<String>,
        expect_key_or_end: bool,
        need_comma_or_end: bool,
    },
}

/// Parses a UTF-8 string into a [`JsonValue`] using an explicit heap stack bounded by
/// `limits.max_json_depth` (`SER-001`). Never recurses over nested JSON containers.
pub fn parse_json_bounded(input: &str, limits: &CodecLimits) -> Result<JsonValue, DocumentError> {
    if input.len() > limits.max_payload_bytes {
        return Err(DocumentError::SerializationLimitExceeded {
            limit_name: "max_payload_bytes",
            limit: limits.max_payload_bytes,
        });
    }

    let bytes = input.as_bytes();
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Err(malformed(0, "UTF-8 byte-order mark (BOM) is not permitted"));
    }
    let mut pos = 0usize;
    let mut stack: Vec<ContainerFrame> = Vec::new();
    let mut root_value: Option<JsonValue> = None;

    loop {
        skip_ws(bytes, &mut pos);

        // First handle container-specific structural state transitions before reading a general value.
        if let Some(top) = stack.last_mut() {
            match top {
                ContainerFrame::Array {
                    expect_value_or_end,
                    need_comma_or_end,
                    ..
                } => {
                    if *need_comma_or_end {
                        match bytes.get(pos).copied() {
                            Some(b',') => {
                                pos += 1;
                                *need_comma_or_end = false;
                                *expect_value_or_end = false;
                                skip_ws(bytes, &mut pos);
                            }
                            Some(b']') => {
                                pos += 1;
                                if let Some(ContainerFrame::Array { items, .. }) = stack.pop() {
                                    attach_completed_value(
                                        JsonValue::Array(items),
                                        &mut stack,
                                        &mut root_value,
                                    )?;
                                }
                                if stack.is_empty() {
                                    break;
                                }
                                continue;
                            }
                            _ => {
                                return Err(malformed(pos, "expected ',' or ']' in JSON array"));
                            }
                        }
                    } else if *expect_value_or_end && bytes.get(pos) == Some(&b']') {
                        pos += 1;
                        if let Some(ContainerFrame::Array { items, .. }) = stack.pop() {
                            attach_completed_value(
                                JsonValue::Array(items),
                                &mut stack,
                                &mut root_value,
                            )?;
                        }
                        if stack.is_empty() {
                            break;
                        }
                        continue;
                    }
                }
                ContainerFrame::Object {
                    pending_key,
                    expect_key_or_end,
                    need_comma_or_end,
                    ..
                } => {
                    if *need_comma_or_end {
                        match bytes.get(pos).copied() {
                            Some(b',') => {
                                pos += 1;
                                *need_comma_or_end = false;
                                *expect_key_or_end = false;
                                skip_ws(bytes, &mut pos);
                                let key = parse_json_string(input, bytes, &mut pos)?;
                                skip_ws(bytes, &mut pos);
                                if bytes.get(pos) != Some(&b':') {
                                    return Err(malformed(
                                        pos,
                                        "expected ':' after JSON object key",
                                    ));
                                }
                                pos += 1;
                                *pending_key = Some(key);
                                skip_ws(bytes, &mut pos);
                            }
                            Some(b'}') => {
                                pos += 1;
                                if let Some(ContainerFrame::Object { map, .. }) = stack.pop() {
                                    attach_completed_value(
                                        JsonValue::Object(map),
                                        &mut stack,
                                        &mut root_value,
                                    )?;
                                }
                                if stack.is_empty() {
                                    break;
                                }
                                continue;
                            }
                            _ => {
                                return Err(malformed(pos, "expected ',' or '}' in JSON object"));
                            }
                        }
                    } else if pending_key.is_none() {
                        if *expect_key_or_end && bytes.get(pos) == Some(&b'}') {
                            pos += 1;
                            if let Some(ContainerFrame::Object { map, .. }) = stack.pop() {
                                attach_completed_value(
                                    JsonValue::Object(map),
                                    &mut stack,
                                    &mut root_value,
                                )?;
                            }
                            if stack.is_empty() {
                                break;
                            }
                            continue;
                        }
                        let key = parse_json_string(input, bytes, &mut pos)?;
                        skip_ws(bytes, &mut pos);
                        if bytes.get(pos) != Some(&b':') {
                            return Err(malformed(pos, "expected ':' after JSON object key"));
                        }
                        pos += 1;
                        *pending_key = Some(key);
                        *expect_key_or_end = false;
                        skip_ws(bytes, &mut pos);
                    }
                }
            }
        }

        // Parse next JSON value token at `pos`.
        let Some(&b) = bytes.get(pos) else {
            return Err(malformed(pos, "unexpected end of JSON input"));
        };

        match b {
            b'[' => {
                if stack.len() + 1 > limits.max_json_depth {
                    return Err(DocumentError::SerializationLimitExceeded {
                        limit_name: "max_json_depth",
                        limit: limits.max_json_depth,
                    });
                }
                pos += 1;
                stack.push(ContainerFrame::Array {
                    items: Vec::new(),
                    expect_value_or_end: true,
                    need_comma_or_end: false,
                });
            }
            b'{' => {
                if stack.len() + 1 > limits.max_json_depth {
                    return Err(DocumentError::SerializationLimitExceeded {
                        limit_name: "max_json_depth",
                        limit: limits.max_json_depth,
                    });
                }
                pos += 1;
                stack.push(ContainerFrame::Object {
                    map: BTreeMap::new(),
                    pending_key: None,
                    expect_key_or_end: true,
                    need_comma_or_end: false,
                });
            }
            b'"' => {
                let s = parse_json_string(input, bytes, &mut pos)?;
                attach_completed_value(JsonValue::String(s), &mut stack, &mut root_value)?;
                if stack.is_empty() {
                    break;
                }
            }
            b't' => {
                expect_literal(bytes, &mut pos, b"true")?;
                attach_completed_value(JsonValue::Bool(true), &mut stack, &mut root_value)?;
                if stack.is_empty() {
                    break;
                }
            }
            b'f' => {
                expect_literal(bytes, &mut pos, b"false")?;
                attach_completed_value(JsonValue::Bool(false), &mut stack, &mut root_value)?;
                if stack.is_empty() {
                    break;
                }
            }
            b'n' => {
                expect_literal(bytes, &mut pos, b"null")?;
                attach_completed_value(JsonValue::Null, &mut stack, &mut root_value)?;
                if stack.is_empty() {
                    break;
                }
            }
            b'-' | b'0'..=b'9' => {
                let num = parse_json_number(input, bytes, &mut pos)?;
                attach_completed_value(num, &mut stack, &mut root_value)?;
                if stack.is_empty() {
                    break;
                }
            }
            _ => {
                return Err(malformed(pos, "unexpected token in JSON value"));
            }
        }
    }

    skip_ws(bytes, &mut pos);
    if pos != bytes.len() {
        return Err(malformed(pos, "trailing characters after root JSON value"));
    }

    root_value.ok_or_else(|| malformed(pos, "missing root JSON value"))
}

fn attach_completed_value(
    val: JsonValue,
    stack: &mut [ContainerFrame],
    root: &mut Option<JsonValue>,
) -> Result<(), DocumentError> {
    if let Some(parent) = stack.last_mut() {
        match parent {
            ContainerFrame::Array {
                items,
                expect_value_or_end,
                need_comma_or_end,
            } => {
                items.push(val);
                *expect_value_or_end = false;
                *need_comma_or_end = true;
            }
            ContainerFrame::Object {
                map,
                pending_key,
                need_comma_or_end,
                ..
            } => {
                let key = pending_key
                    .take()
                    .ok_or_else(|| malformed(0, "internal parser state missing object key"))?;
                if map.insert(key, val).is_some() {
                    return Err(malformed(0, "duplicate key in JSON object"));
                }
                *need_comma_or_end = true;
            }
        }
    } else {
        *root = Some(val);
    }
    Ok(())
}

fn skip_ws(bytes: &[u8], pos: &mut usize) {
    while let Some(&b) = bytes.get(*pos) {
        if matches!(b, b' ' | b'\t' | b'\n' | b'\r') {
            *pos += 1;
        } else {
            break;
        }
    }
}

fn expect_literal(bytes: &[u8], pos: &mut usize, lit: &[u8]) -> Result<(), DocumentError> {
    let end = pos.saturating_add(lit.len());
    if bytes.get(*pos..end) == Some(lit) {
        *pos = end;
        Ok(())
    } else {
        Err(malformed(*pos, "invalid JSON literal"))
    }
}

fn parse_json_number(
    input: &str,
    bytes: &[u8],
    pos: &mut usize,
) -> Result<JsonValue, DocumentError> {
    let start = *pos;
    if bytes.get(*pos) == Some(&b'-') {
        *pos += 1;
    }
    let digits_start = *pos;
    match bytes.get(*pos).copied() {
        Some(b'0') => {
            *pos += 1;
            if bytes.get(*pos).is_some_and(u8::is_ascii_digit) {
                return Err(malformed(
                    *pos,
                    "leading zeros are forbidden in JSON numbers",
                ));
            }
        }
        Some(b'1'..=b'9') => {
            while bytes.get(*pos).is_some_and(u8::is_ascii_digit) {
                *pos += 1;
            }
        }
        _ => return Err(malformed(*pos, "expected digit in JSON number")),
    }
    if *pos == digits_start {
        return Err(malformed(start, "empty JSON number"));
    }

    let mut is_float = false;
    if bytes.get(*pos) == Some(&b'.') {
        is_float = true;
        *pos += 1;
        let frac_start = *pos;
        while bytes.get(*pos).is_some_and(u8::is_ascii_digit) {
            *pos += 1;
        }
        if *pos == frac_start {
            return Err(malformed(*pos, "expected fractional digits after '.'"));
        }
    }
    if matches!(bytes.get(*pos), Some(b'e' | b'E')) {
        is_float = true;
        *pos += 1;
        if matches!(bytes.get(*pos), Some(b'+' | b'-')) {
            *pos += 1;
        }
        let exp_start = *pos;
        while bytes.get(*pos).is_some_and(u8::is_ascii_digit) {
            *pos += 1;
        }
        if *pos == exp_start {
            return Err(malformed(*pos, "expected exponent digits in JSON number"));
        }
    }

    let slice = input
        .get(start..*pos)
        .ok_or_else(|| malformed(start, "invalid UTF-8 slice in number"))?;
    if is_float {
        let parsed = slice
            .parse::<f64>()
            .map_err(|_| malformed(start, "invalid floating-point number"))?;
        let finite = FiniteF64::new(parsed)
            .ok_or_else(|| malformed(start, "non-finite floating-point number"))?;
        Ok(JsonValue::Float(finite))
    } else {
        let n = slice
            .parse::<i64>()
            .map_err(|_| malformed(start, "JSON integer out of i64 range"))?;
        Ok(JsonValue::Int(n))
    }
}

fn parse_json_string(input: &str, bytes: &[u8], pos: &mut usize) -> Result<String, DocumentError> {
    if bytes.get(*pos) != Some(&b'"') {
        return Err(malformed(*pos, "expected '\"' starting JSON string"));
    }
    *pos += 1;
    let mut out = String::new();
    let mut chunk_start = *pos;

    while let Some(&b) = bytes.get(*pos) {
        if b == b'"' {
            if let Some(chunk) = input.get(chunk_start..*pos) {
                out.push_str(chunk);
            }
            *pos += 1;
            return Ok(out);
        }
        if b < 0x20 {
            return Err(malformed(
                *pos,
                "unescaped control character inside JSON string",
            ));
        }
        if b == b'\\' {
            if let Some(chunk) = input.get(chunk_start..*pos) {
                out.push_str(chunk);
            }
            *pos += 1;
            let esc = bytes
                .get(*pos)
                .copied()
                .ok_or_else(|| malformed(*pos, "unterminated escape in JSON string"))?;
            *pos += 1;
            match esc {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'/' => out.push('/'),
                b'b' => out.push('\u{0008}'),
                b'f' => out.push('\u{000C}'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'u' => {
                    let code_unit = read_hex4(bytes, pos)?;
                    if (0xD800..=0xDBFF).contains(&code_unit) {
                        // High surrogate must be immediately followed by `\uDC00..=\uDFFF`.
                        if bytes.get(*pos..pos.saturating_add(2)) != Some(b"\\u") {
                            return Err(malformed(
                                *pos,
                                "unpaired UTF-16 high surrogate in JSON string",
                            ));
                        }
                        *pos += 2;
                        let low = read_hex4(bytes, pos)?;
                        if !(0xDC00..=0xDFFF).contains(&low) {
                            return Err(malformed(
                                *pos,
                                "invalid UTF-16 low surrogate in JSON string",
                            ));
                        }
                        let cp = 0x10000
                            + (((u32::from(code_unit) - 0xD800) << 10) | (u32::from(low) - 0xDC00));
                        let ch = char::from_u32(cp)
                            .ok_or_else(|| malformed(*pos, "invalid surrogate scalar value"))?;
                        out.push(ch);
                    } else if (0xDC00..=0xDFFF).contains(&code_unit) {
                        return Err(malformed(
                            *pos,
                            "unpaired UTF-16 low surrogate in JSON string",
                        ));
                    } else {
                        let ch = char::from_u32(u32::from(code_unit))
                            .ok_or_else(|| malformed(*pos, "invalid Unicode escape"))?;
                        out.push(ch);
                    }
                }
                _ => {
                    return Err(malformed(
                        *pos - 1,
                        "unknown escape sequence in JSON string",
                    ))
                }
            }
            chunk_start = *pos;
            continue;
        }

        // Advance by complete UTF-8 scalar width (`input` is already valid `&str`).
        let ch_len = input
            .get(*pos..)
            .and_then(|s| s.chars().next())
            .map_or(1, char::len_utf8);
        *pos += ch_len;
    }

    Err(malformed(*pos, "unterminated JSON string"))
}

fn read_hex4(bytes: &[u8], pos: &mut usize) -> Result<u16, DocumentError> {
    let end = pos.saturating_add(4);
    let hex_slice = bytes
        .get(*pos..end)
        .ok_or_else(|| malformed(*pos, "incomplete \\uXXXX escape"))?;
    let mut val = 0u16;
    for &b in hex_slice {
        let digit = match b {
            b'0'..=b'9' => u16::from(b - b'0'),
            b'a'..=b'f' => u16::from(b - b'a' + 10),
            b'A'..=b'F' => u16::from(b - b'A' + 10),
            _ => return Err(malformed(*pos, "non-hex digit in \\uXXXX escape")),
        };
        val = (val << 4) | digit;
    }
    *pos = end;
    Ok(val)
}

pub(super) fn malformed(offset: usize, reason: impl Into<String>) -> DocumentError {
    DocumentError::MalformedJson {
        offset,
        reason: reason.into(),
    }
}
