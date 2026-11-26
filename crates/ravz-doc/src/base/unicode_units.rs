use std::fmt;

use crate::richtext::{
    utf16_len, utf16_to_utf8_offset, utf8_to_utf16_offset, validate_utf8_boundary, RichTextError,
};

/// Pinned Unicode Character Database version for extended grapheme cluster tables (`UAX #29`).
pub const UNICODE_DATA_VERSION: &str = "15.1.0";

/// Explicit UTF-8 byte offset (`u32`, width-independent across 32-bit WASM and 64-bit native).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub struct Utf8Offset(u32);

impl Utf8Offset {
    pub const ZERO: Self = Self(0);

    #[must_use]
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    /// Converts `usize` into [`Utf8Offset`], rejecting values `> u32::MAX` (`32-bit/64-bit` parity).
    pub fn from_usize(offset: usize) -> Result<Self, RichTextError> {
        u32::try_from(offset)
            .map(Self)
            .map_err(|_| RichTextError::InvalidUtf8Boundary {
                offset,
                len: u32::MAX as usize,
            })
    }

    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self.0
    }

    #[must_use]
    pub const fn as_usize(self) -> usize {
        self.0 as usize
    }

    #[must_use]
    pub const fn checked_add(self, delta: u32) -> Option<Self> {
        match self.0.checked_add(delta) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }

    #[must_use]
    pub const fn checked_sub(self, delta: u32) -> Option<Self> {
        match self.0.checked_sub(delta) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }
}

impl fmt::Display for Utf8Offset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Explicit Unicode scalar-value (`char`) offset (`u32`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub struct ScalarOffset(u32);

impl ScalarOffset {
    pub const ZERO: Self = Self(0);

    #[must_use]
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub fn from_usize(offset: usize) -> Result<Self, RichTextError> {
        u32::try_from(offset)
            .map(Self)
            .map_err(|_| RichTextError::RangeOutOfBounds {
                start: offset,
                end: offset,
                len: u32::MAX as usize,
            })
    }

    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self.0
    }

    #[must_use]
    pub const fn as_usize(self) -> usize {
        self.0 as usize
    }

    #[must_use]
    pub const fn checked_add(self, delta: u32) -> Option<Self> {
        match self.0.checked_add(delta) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }

    #[must_use]
    pub const fn checked_sub(self, delta: u32) -> Option<Self> {
        match self.0.checked_sub(delta) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }
}

impl fmt::Display for ScalarOffset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Explicit UTF-16 code-unit offset (`u32`) for JS (`DOM` / `JSI`) and Apple `NSString` bridges.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub struct Utf16Offset(u32);

impl Utf16Offset {
    pub const ZERO: Self = Self(0);

    #[must_use]
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub fn from_usize(offset: usize) -> Result<Self, RichTextError> {
        u32::try_from(offset)
            .map(Self)
            .map_err(|_| RichTextError::InvalidUtf16Offset {
                utf16_offset: offset,
                utf16_len: u32::MAX as usize,
            })
    }

    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self.0
    }

    #[must_use]
    pub const fn as_usize(self) -> usize {
        self.0 as usize
    }

    #[must_use]
    pub const fn checked_add(self, delta: u32) -> Option<Self> {
        match self.0.checked_add(delta) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }

    #[must_use]
    pub const fn checked_sub(self, delta: u32) -> Option<Self> {
        match self.0.checked_sub(delta) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }
}

impl fmt::Display for Utf16Offset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Converts a validated [`Utf8Offset`] in `s` to [`Utf16Offset`].
pub fn utf8_to_utf16(s: &str, offset: Utf8Offset) -> Result<Utf16Offset, RichTextError> {
    let raw = utf8_to_utf16_offset(s, offset.as_usize())?;
    Utf16Offset::from_usize(raw)
}

/// Converts a validated [`Utf16Offset`] in `s` to [`Utf8Offset`], rejecting mid-surrogate offsets.
pub fn utf16_to_utf8(s: &str, offset: Utf16Offset) -> Result<Utf8Offset, RichTextError> {
    let raw = utf16_to_utf8_offset(s, offset.as_usize())?;
    Utf8Offset::from_usize(raw)
}

/// Converts a validated [`Utf8Offset`] in `s` to [`ScalarOffset`].
pub fn utf8_to_scalar(s: &str, offset: Utf8Offset) -> Result<ScalarOffset, RichTextError> {
    let byte_idx = offset.as_usize();
    validate_utf8_boundary(s, byte_idx)?;
    let prefix = s
        .get(..byte_idx)
        .ok_or(RichTextError::InvalidUtf8Boundary {
            offset: byte_idx,
            len: s.len(),
        })?;
    ScalarOffset::from_usize(prefix.chars().count())
}

/// Converts a [`ScalarOffset`] in `s` to [`Utf8Offset`].
pub fn scalar_to_utf8(s: &str, offset: ScalarOffset) -> Result<Utf8Offset, RichTextError> {
    let target = offset.as_usize();
    let mut cur_scalars = 0usize;
    for (byte_idx, _) in s.char_indices() {
        if cur_scalars == target {
            return Utf8Offset::from_usize(byte_idx);
        }
        cur_scalars += 1;
    }
    if cur_scalars == target {
        Utf8Offset::from_usize(s.len())
    } else {
        Err(RichTextError::RangeOutOfBounds {
            start: target,
            end: target,
            len: cur_scalars,
        })
    }
}

/// Converts a [`ScalarOffset`] in `s` to [`Utf16Offset`].
pub fn scalar_to_utf16(s: &str, offset: ScalarOffset) -> Result<Utf16Offset, RichTextError> {
    let u8_off = scalar_to_utf8(s, offset)?;
    let prefix = s
        .get(..u8_off.as_usize())
        .ok_or(RichTextError::InvalidUtf8Boundary {
            offset: u8_off.as_usize(),
            len: s.len(),
        })?;
    Utf16Offset::from_usize(utf16_len(prefix))
}

/// Converts a [`Utf16Offset`] in `s` to [`ScalarOffset`], rejecting mid-surrogate offsets.
pub fn utf16_to_scalar(s: &str, offset: Utf16Offset) -> Result<ScalarOffset, RichTextError> {
    let u8_off = utf16_to_utf8(s, offset)?;
    utf8_to_scalar(s, u8_off)
}
