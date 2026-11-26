use std::fmt;

use crate::model::error::DocumentError;

/// Unique non-zero 128-bit document identifier (`ID-001`: `0` is reserved).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DocumentId(u128);

impl DocumentId {
    /// Smallest valid [`DocumentId`] (`1`).
    pub const MIN: Self = Self(1);

    /// Constructs a validated [`DocumentId`], rejecting `0` with `ID-ZERO-RESERVED`.
    pub const fn new(raw: u128) -> Result<Self, DocumentError> {
        if raw == 0 {
            Err(DocumentError::ZeroReservedId { kind: "DocumentId" })
        } else {
            Ok(Self(raw))
        }
    }

    #[must_use]
    pub const fn as_u128(self) -> u128 {
        self.0
    }

    /// Canonical 32-character lowercase hexadecimal wire string.
    #[must_use]
    pub fn to_wire_string(self) -> String {
        format!("{:032x}", self.0)
    }

    /// Parses a wire string (1..=32 hex digits, rejecting `0` with `ID-ZERO-RESERVED`).
    pub fn from_wire_str(s: &str) -> Result<Self, DocumentError> {
        let raw = parse_hex_u128(s)?;
        Self::new(raw)
    }
}

impl fmt::Display for DocumentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}

/// Unique, stable, non-zero 128-bit block identifier (`ID-001`: `0` is reserved).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct BlockId(u128);

impl BlockId {
    /// Smallest valid [`BlockId`] (`1`).
    pub const MIN: Self = Self(1);

    /// Constructs a validated [`BlockId`], rejecting `0` with `ID-ZERO-RESERVED`.
    pub const fn new(raw: u128) -> Result<Self, DocumentError> {
        if raw == 0 {
            Err(DocumentError::ZeroReservedId { kind: "BlockId" })
        } else {
            Ok(Self(raw))
        }
    }

    #[must_use]
    pub const fn as_u128(self) -> u128 {
        self.0
    }

    /// Canonical 32-character lowercase hexadecimal wire string.
    #[must_use]
    pub fn to_wire_string(self) -> String {
        format!("{:032x}", self.0)
    }

    /// Parses a wire string (1..=32 hex digits, rejecting `0` with `ID-ZERO-RESERVED`).
    pub fn from_wire_str(s: &str) -> Result<Self, DocumentError> {
        let raw = parse_hex_u128(s)?;
        Self::new(raw)
    }
}

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}

/// Containment parent reference. `ParentId::Root` cannot collide with any [`BlockId`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ParentId {
    Root,
    Block(BlockId),
}

impl ParentId {
    #[must_use]
    pub const fn as_block_id(self) -> Option<BlockId> {
        match self {
            Self::Root => None,
            Self::Block(id) => Some(id),
        }
    }
}

/// Unique, stable, non-zero 128-bit transaction identifier (`ID-001`: `0` is reserved).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TxId(u128);

impl TxId {
    /// Smallest valid [`TxId`] (`1`).
    pub const MIN: Self = Self(1);

    /// Constructs a validated [`TxId`], rejecting `0` with `ID-ZERO-RESERVED`.
    pub const fn new(raw: u128) -> Result<Self, DocumentError> {
        if raw == 0 {
            Err(DocumentError::ZeroReservedId { kind: "TxId" })
        } else {
            Ok(Self(raw))
        }
    }

    #[must_use]
    pub const fn as_u128(self) -> u128 {
        self.0
    }

    /// Canonical 32-character lowercase hexadecimal wire string.
    #[must_use]
    pub fn to_wire_string(self) -> String {
        format!("{:032x}", self.0)
    }

    /// Parses a wire string (1..=32 hex digits, rejecting `0` with `ID-ZERO-RESERVED`).
    pub fn from_wire_str(s: &str) -> Result<Self, DocumentError> {
        let raw = parse_hex_u128(s)?;
        Self::new(raw)
    }
}

impl fmt::Display for TxId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}

/// Port trait for minting non-zero [`BlockId`], [`DocumentId`], and [`TxId`] values without external RNG crates.
pub trait IdGenerator {
    fn next_block_id(&mut self) -> BlockId;
    fn next_document_id(&mut self) -> DocumentId;

    /// Mints a non-zero [`TxId`]. Default implementation delegates to [`Self::next_block_id`].
    fn next_tx_id(&mut self) -> TxId {
        match TxId::new(self.next_block_id().as_u128()) {
            Ok(id) => id,
            Err(_) => TxId::MIN,
        }
    }
}

/// Pure-`std` SplitMix64-backed 128-bit [`IdGenerator`] seeded by caller-supplied entropy.
#[derive(Clone, Debug)]
pub struct SeededIdGenerator {
    state_hi: u64,
    state_lo: u64,
}

impl SeededIdGenerator {
    #[must_use]
    pub const fn new(seed_hi: u64, seed_lo: u64) -> Self {
        Self {
            state_hi: seed_hi ^ 0x9E37_79B9_7F4A_7C15,
            state_lo: seed_lo ^ 0xBF58_476D_1CE4_E5B9,
        }
    }

    fn next_non_zero_u128(&mut self) -> u128 {
        loop {
            let hi = splitmix64(&mut self.state_hi);
            let lo = splitmix64(&mut self.state_lo);
            let combined = (u128::from(hi) << 64) | u128::from(lo);
            if combined != 0 {
                return combined;
            }
        }
    }
}

impl IdGenerator for SeededIdGenerator {
    fn next_block_id(&mut self) -> BlockId {
        match BlockId::new(self.next_non_zero_u128()) {
            Ok(id) => id,
            Err(_) => BlockId::MIN,
        }
    }

    fn next_document_id(&mut self) -> DocumentId {
        match DocumentId::new(self.next_non_zero_u128()) {
            Ok(id) => id,
            Err(_) => DocumentId::MIN,
        }
    }

    fn next_tx_id(&mut self) -> TxId {
        match TxId::new(self.next_non_zero_u128()) {
            Ok(id) => id,
            Err(_) => TxId::MIN,
        }
    }
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn parse_hex_u128(s: &str) -> Result<u128, DocumentError> {
    if s.is_empty() || s.len() > 32 {
        return Err(DocumentError::InvalidIdFormat {
            value: s.to_owned(),
            reason: "ID must be 1..=32 hexadecimal characters",
        });
    }
    if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(DocumentError::InvalidIdFormat {
            value: s.to_owned(),
            reason: "ID contains non-hexadecimal characters",
        });
    }
    u128::from_str_radix(s, 16).map_err(|_| DocumentError::InvalidIdFormat {
        value: s.to_owned(),
        reason: "failed to parse hexadecimal u128",
    })
}
