use std::fmt;

/// Stable error taxonomy for `ravz-doc` (`TXT-*` codes).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RichTextError {
    /// `TXT-INVALID-UTF8-BOUNDARY`: Offset does not fall on a valid UTF-8 character boundary.
    InvalidUtf8Boundary { offset: usize, len: usize },
    /// `TXT-INVALID-UTF16-OFFSET`: UTF-16 offset is out of range or splits a surrogate pair.
    InvalidUtf16Offset {
        utf16_offset: usize,
        utf16_len: usize,
    },
    /// `TXT-RANGE-OUT-OF-BOUNDS`: Byte range `start..end` is inverted or exceeds content length.
    RangeOutOfBounds {
        start: usize,
        end: usize,
        len: usize,
    },
    /// `TXT-GRAPHEME-BOUNDARY`: Byte offset does not align with an extended grapheme boundary.
    GraphemeBoundary { offset: usize, len: usize },
    /// `TXT-UNSAFE-URL`: URL is empty, malformed, contains control bytes, or uses a disallowed scheme.
    UnsafeUrl { url: String, reason: &'static str },
    /// `TXT-INVALID-INLINE-NODE`: Inline node kind or attributes failed validation.
    InvalidInlineNode { reason: &'static str },
    /// `TXT-PLAIN-TEXT-VIOLATION`: Rich marks or inline nodes found where plain text is required.
    PlainTextViolation { reason: &'static str },
    /// `TXT-INVALID-MARK`: Mark payload (such as color token or hex string) failed validation.
    InvalidMark { reason: &'static str },
    /// `TXT-NUL-BYTE`: NUL byte (`U+0000`) is forbidden inside text runs.
    NulByte { offset: usize },
}

impl RichTextError {
    /// Canonical stable string error code for FFI, serialization, and conformance vectors.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::InvalidUtf8Boundary { .. } => "TXT-INVALID-UTF8-BOUNDARY",
            Self::InvalidUtf16Offset { .. } => "TXT-INVALID-UTF16-OFFSET",
            Self::RangeOutOfBounds { .. } => "TXT-RANGE-OUT-OF-BOUNDS",
            Self::GraphemeBoundary { .. } => "TXT-GRAPHEME-BOUNDARY",
            Self::UnsafeUrl { .. } => "TXT-UNSAFE-URL",
            Self::InvalidInlineNode { .. } => "TXT-INVALID-INLINE-NODE",
            Self::PlainTextViolation { .. } => "TXT-PLAIN-TEXT-VIOLATION",
            Self::InvalidMark { .. } => "TXT-INVALID-MARK",
            Self::NulByte { .. } => "TXT-NUL-BYTE",
        }
    }
}

impl fmt::Display for RichTextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUtf8Boundary { offset, len } => write!(
                f,
                "[{}] byte offset {} is not a valid UTF-8 character boundary (len={})",
                self.code(),
                offset,
                len
            ),
            Self::InvalidUtf16Offset {
                utf16_offset,
                utf16_len,
            } => write!(
                f,
                "[{}] UTF-16 offset {} is out of bounds or splits a surrogate pair (utf16_len={})",
                self.code(),
                utf16_offset,
                utf16_len
            ),
            Self::RangeOutOfBounds { start, end, len } => write!(
                f,
                "[{}] invalid byte range {}..{} for length {}",
                self.code(),
                start,
                end,
                len
            ),
            Self::GraphemeBoundary { offset, len } => write!(
                f,
                "[{}] byte offset {} splits an extended grapheme cluster (len={})",
                self.code(),
                offset,
                len
            ),
            Self::UnsafeUrl { url, reason } => write!(
                f,
                "[{}] unsafe or invalid URL {:?}: {}",
                self.code(),
                url,
                reason
            ),
            Self::InvalidInlineNode { reason } => {
                write!(f, "[{}] invalid inline node: {}", self.code(), reason)
            }
            Self::PlainTextViolation { reason } => {
                write!(
                    f,
                    "[{}] plain-text constraint violated: {}",
                    self.code(),
                    reason
                )
            }
            Self::InvalidMark { reason } => {
                write!(f, "[{}] invalid mark: {}", self.code(), reason)
            }
            Self::NulByte { offset } => {
                write!(
                    f,
                    "[{}] forbidden NUL byte (U+0000) at byte offset {}",
                    self.code(),
                    offset
                )
            }
        }
    }
}

impl std::error::Error for RichTextError {}
