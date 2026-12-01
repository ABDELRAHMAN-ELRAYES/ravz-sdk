use crate::ravz_doc::DocumentError;
use crate::ravz_editor::plugins::ExtensionError;
use crate::ravz_editor::EditorError;

/// FFI boundary status codes matching `RavzStatus` in `include/ravz_ffi.h`.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RavzStatus {
    Ok = 0,
    InvalidArg = 1,
    EditorError = 2,
    InternalPanic = 3,
}

/// Errors originating at or crossing the C-ABI FFI boundary (`FFI-*`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FfiError {
    /// `FFI-NULL-POINTER`: Required C pointer was null.
    NullPointer(&'static str),
    /// `FFI-INVALID-UTF8`: Byte slice was not valid UTF-8.
    InvalidUtf8(&'static str),
    /// `FFI-INVALID-WIRE`: Wire JSON or FFI payload structure was malformed.
    InvalidWire(String),
    /// `FFI-PAYLOAD-TOO-LARGE`: Input payload exceeded FFI byte ceiling.
    PayloadTooLarge { len: usize, max: usize },
    /// `FFI-INVALID-MODE`: Mode byte was not `0` (`Editable`) or `1` (`ReadOnly`).
    InvalidMode(u8),
    /// `FFI-PANIC-CAUGHT`: Rust panic trapped by `std::panic::catch_unwind`.
    PanicCaught,
    /// Domain error from Pillar 1 / Pillar 2 crates preserving canonical taxonomy codes.
    Editor(EditorError),
}

impl FfiError {
    #[must_use]
    pub const fn status(&self) -> RavzStatus {
        match self {
            Self::NullPointer(_)
            | Self::InvalidUtf8(_)
            | Self::InvalidWire(_)
            | Self::PayloadTooLarge { .. }
            | Self::InvalidMode(_) => RavzStatus::InvalidArg,
            Self::PanicCaught => RavzStatus::InternalPanic,
            Self::Editor(_) => RavzStatus::EditorError,
        }
    }

    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::NullPointer(_) => "FFI-NULL-POINTER",
            Self::InvalidUtf8(_) => "FFI-INVALID-UTF8",
            Self::InvalidWire(_) => "FFI-INVALID-WIRE",
            Self::PayloadTooLarge { .. } => "FFI-PAYLOAD-TOO-LARGE",
            Self::InvalidMode(_) => "FFI-INVALID-MODE",
            Self::PanicCaught => "FFI-PANIC-CAUGHT",
            Self::Editor(e) => e.code(),
        }
    }

    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::NullPointer(name) => format!("null pointer passed for '{name}'"),
            Self::InvalidUtf8(name) => format!("input '{name}' is not valid UTF-8"),
            Self::InvalidWire(reason) => reason.clone(),
            Self::PayloadTooLarge { len, max } => {
                format!("payload size {len} exceeds FFI limit {max}")
            }
            Self::InvalidMode(code) => {
                format!("invalid editor mode code {code}; expected 0 (Editable) or 1 (ReadOnly)")
            }
            Self::PanicCaught => "internal panic trapped at FFI boundary".to_owned(),
            Self::Editor(e) => e.to_string(),
        }
    }

    #[must_use]
    pub fn to_error_json(&self) -> Vec<u8> {
        encode_error_json(self.code(), &self.message())
    }
}

impl From<EditorError> for FfiError {
    fn from(value: EditorError) -> Self {
        Self::Editor(value)
    }
}

impl From<DocumentError> for FfiError {
    fn from(value: DocumentError) -> Self {
        Self::Editor(EditorError::Document(value))
    }
}

impl From<ExtensionError> for FfiError {
    fn from(value: ExtensionError) -> Self {
        Self::Editor(EditorError::Extension(value))
    }
}

#[must_use]
pub fn encode_error_json(code: &str, message: &str) -> Vec<u8> {
    let mut out = String::with_capacity(code.len() + message.len() + 32);
    out.push_str("{\"code\":");
    push_json_escaped(&mut out, code);
    out.push_str(",\"message\":");
    push_json_escaped(&mut out, message);
    out.push('}');
    out.into_bytes()
}

pub fn push_json_escaped(out: &mut String, s: &str) {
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
                let hex = [
                    b'\\',
                    b'u',
                    b'0',
                    b'0',
                    HEX[((code >> 4) & 0xF) as usize],
                    HEX[(code & 0xF) as usize],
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
