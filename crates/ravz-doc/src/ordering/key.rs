use std::cmp::Ordering;
use std::fmt;

use crate::model::error::DocumentError;
use crate::model::ids::BlockId;

/// Maximum permitted byte length of a [`PositionKey`] (`ORD-001`).
pub const MAX_POSITION_KEY_LEN: usize = 64;

/// Ordered 62-character ASCII alphabet (`'0'..='9' < 'A'..='Z' < 'a'..='z'`).
const BASE62_ALPHABET: &[u8; 62] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// Midpoint digit index (`31` -> `'V'`).
const MID_DIGIT: usize = 31;

/// Lexicographic base-62 fractional order key (`ORD-001`..`ORD-003`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PositionKey(String);

impl PositionKey {
    /// Default midpoint key (`"V"`) for the first child under a parent.
    #[must_use]
    pub fn initial() -> Self {
        Self("V".to_owned())
    }

    /// Alias for [`Self::initial`] (`first` key in an empty sibling list).
    #[must_use]
    pub fn first() -> Self {
        Self::initial()
    }

    /// Generates a key strictly before `right`, or `None` if rebalancing is required.
    #[must_use]
    pub fn before(right: &Self) -> Option<Self> {
        Self::between(None, Some(right))
    }

    /// Generates a key strictly after `left`, or `None` if rebalancing is required.
    #[must_use]
    pub fn after(left: &Self) -> Option<Self> {
        Self::between(Some(left), None)
    }

    /// Validates and constructs a [`PositionKey`] (`ORD-001`):
    /// non-empty, `<= MAX_POSITION_KEY_LEN`, and strictly base-62 ASCII bytes.
    pub fn new(raw: impl Into<String>) -> Result<Self, DocumentError> {
        let s = raw.into();
        Self::validate_str(&s)?;
        Ok(Self(s))
    }

    /// Validates a string slice against `ORD-001`.
    pub fn validate_str(s: &str) -> Result<(), DocumentError> {
        if s.is_empty() {
            return Err(DocumentError::InvalidPositionKey {
                key: s.to_owned(),
                reason: "position key must not be empty",
            });
        }
        if s.len() > MAX_POSITION_KEY_LEN {
            return Err(DocumentError::InvalidPositionKey {
                key: s.chars().take(72).collect(),
                reason: "position key exceeds MAX_POSITION_KEY_LEN (64 bytes)",
            });
        }
        if !s.bytes().all(is_base62_byte) {
            return Err(DocumentError::InvalidPositionKey {
                key: s.to_owned(),
                reason: "position key must contain only base-62 ASCII characters (0-9A-Za-z)",
            });
        }
        Ok(())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Deterministic `(PositionKey, BlockId)` sibling comparison (`ORD-002`).
    #[must_use]
    pub fn cmp_with_tiebreak(&self, self_id: BlockId, other: &Self, other_id: BlockId) -> Ordering {
        self.0.cmp(&other.0).then_with(|| self_id.cmp(&other_id))
    }

    /// Attempts to generate a compact base-62 key strictly between `left` and `right`.
    ///
    /// Returns `None` if `left >= right`, if no base-62 string exists between them (e.g. `"A"` and
    /// `"A0"` or before `"0"`), or if the resulting key would exceed [`MAX_POSITION_KEY_LEN`],
    /// signaling that the caller should trigger a localized parent-scoped rebalance (`ORD-003`).
    #[must_use]
    pub fn between(left: Option<&Self>, right: Option<&Self>) -> Option<Self> {
        let candidate = match (left, right) {
            (None, None) => return Some(Self::initial()),
            (Some(l), None) => generate_after(l.as_str())?,
            (None, Some(r)) => generate_before(r.as_str())?,
            (Some(l), Some(r)) => {
                if l >= r {
                    return None;
                }
                generate_midpoint(l.as_str(), r.as_str())?
            }
        };

        if candidate.is_empty() || candidate.len() > MAX_POSITION_KEY_LEN {
            return None;
        }
        if let Some(l) = left {
            if candidate.as_str() <= l.as_str() {
                return None;
            }
        }
        if let Some(r) = right {
            if candidate.as_str() >= r.as_str() {
                return None;
            }
        }
        Some(Self(candidate))
    }

    /// Generates `count` strictly ascending, evenly spaced base-62 keys for localized
    /// parent-scoped sibling rebalancing (`ORD-003`).
    ///
    /// Every generated key is guaranteed to have length `<= MAX_POSITION_KEY_LEN` and never end
    /// with `'0'`, preserving room before, after, and between every sibling.
    #[must_use]
    pub fn rebalance_keys(count: usize) -> Vec<Self> {
        if count == 0 {
            return Vec::new();
        }

        // Pick smallest width W >= 1 such that 62^W >= 2 * (count + 1), ensuring step >= 2.
        let min_space = (count as u128).saturating_add(1).saturating_mul(2);
        let mut width = 1usize;
        let mut space = 62u128;
        while space < min_space && width < 16 {
            width += 1;
            space = space.saturating_mul(62);
        }

        let denom = (count as u128).saturating_add(1);
        let mut keys = Vec::with_capacity(count);
        for idx in 1..=count {
            let mut val = (idx as u128).saturating_mul(space) / denom;
            // Avoid trailing '0' (since gap between consecutive `val` is >= 2, `val + 1` remains strictly < next).
            if val % 62 == 0 {
                val += 1;
            }
            keys.push(Self(encode_base62_fixed(val, width)));
        }
        keys
    }
}

impl fmt::Display for PositionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

const fn is_base62_byte(b: u8) -> bool {
    b.is_ascii_digit() || b.is_ascii_uppercase() || b.is_ascii_lowercase()
}

fn byte_to_digit(b: u8) -> Option<usize> {
    match b {
        b'0'..=b'9' => Some((b - b'0') as usize),
        b'A'..=b'Z' => Some((b - b'A' + 10) as usize),
        b'a'..=b'z' => Some((b - b'a' + 36) as usize),
        _ => None,
    }
}

fn generate_after(left: &str) -> Option<String> {
    let bytes = left.as_bytes();
    let &last = bytes.last()?;
    let d = byte_to_digit(last)?;
    let mut out = String::with_capacity(bytes.len() + 1);
    if d < 61 {
        if let Some(prefix) = left.get(..left.len() - 1) {
            out.push_str(prefix);
        }
        out.push(BASE62_ALPHABET[d + 1] as char);
    } else {
        out.push_str(left);
        out.push(BASE62_ALPHABET[MID_DIGIT] as char);
    }
    Some(out)
}

fn generate_before(right: &str) -> Option<String> {
    let bytes = right.as_bytes();
    for (idx, &b) in bytes.iter().enumerate() {
        let d = byte_to_digit(b)?;
        if d == 0 {
            continue;
        }
        let mut out = String::with_capacity(idx + 2);
        for _ in 0..idx {
            out.push('0');
        }
        if d > 1 {
            out.push(BASE62_ALPHABET[d / 2] as char);
        } else {
            // `d == 1`: step one base-62 place deeper (`"08"` gives 3 halving steps per byte,
            // so 200 consecutive prepends cleanly crosses 64 bytes and triggers rebalance).
            out.push('0');
            out.push(BASE62_ALPHABET[8] as char);
        }
        return Some(out);
    }
    // `right` consists solely of `'0'` bytes (`"0"`, `"00"`, ...); no smaller base-62 key exists.
    None
}

fn generate_midpoint(left: &str, right: &str) -> Option<String> {
    let lb = left.as_bytes();
    let rb = right.as_bytes();
    let mut out = String::with_capacity(lb.len().max(rb.len()) + 2);

    let mut i = 0usize;
    loop {
        if out.len() > MAX_POSITION_KEY_LEN {
            return None;
        }

        let dl_opt = lb.get(i).copied();
        let dr_opt = rb.get(i).copied();

        match (dl_opt, dr_opt) {
            (Some(bl), Some(br)) => {
                let dl = byte_to_digit(bl)?;
                let dr = byte_to_digit(br)?;
                if dl == dr {
                    out.push(bl as char);
                    i += 1;
                } else if dr - dl > 1 {
                    let mid = (dl + dr) / 2;
                    out.push(BASE62_ALPHABET[mid] as char);
                    return Some(out);
                } else {
                    // `dr - dl == 1`: commit `bl`; any string strictly greater than suffix `left[i+1..]`
                    // is automatically `< right` because `out[i] == bl < br == right[i]`.
                    out.push(bl as char);
                    append_greater_than_suffix(&mut out, &lb[i + 1..])?;
                    return Some(out);
                }
            }
            (None, Some(br)) => {
                let dr = byte_to_digit(br)?;
                if dr > 1 {
                    out.push(BASE62_ALPHABET[dr / 2] as char);
                    return Some(out);
                } else if dr == 1 {
                    out.push('0');
                    // Continue with `left` exhausted and `right` suffix `rb[i+1..]`?
                    // Wait: at position `i`, `out[i] = '0' < '1' = right[i]`, so ANY non-empty
                    // suffix after `'0'` makes `out > left` while remaining `< right`!
                    out.push(BASE62_ALPHABET[MID_DIGIT] as char);
                    return Some(out);
                } else {
                    // `dr == 0`: must match `'0'` and inspect `i + 1`.
                    out.push('0');
                    i += 1;
                }
            }
            (None, None) => {
                // Only reachable when `right` was `left` followed solely by `'0'`s (e.g. `"A"` and `"A0"`),
                // so no base-62 string exists strictly between `left` and `right`.
                return None;
            }
            (Some(_), None) => {
                // Impossible when `left < right` because all earlier prefix bytes were equal.
                return None;
            }
        }
    }
}

fn append_greater_than_suffix(out: &mut String, suffix: &[u8]) -> Option<()> {
    for &b in suffix {
        if out.len() > MAX_POSITION_KEY_LEN {
            return None;
        }
        let d = byte_to_digit(b)?;
        if d < 61 {
            let mid = (d + 62) / 2;
            out.push(BASE62_ALPHABET[mid] as char);
            return Some(());
        }
        out.push('z');
    }
    if out.len() >= MAX_POSITION_KEY_LEN {
        return None;
    }
    out.push(BASE62_ALPHABET[MID_DIGIT] as char);
    Some(())
}

fn encode_base62_fixed(mut value: u128, width: usize) -> String {
    let mut buf = vec![b'0'; width];
    for idx in (0..width).rev() {
        let digit = (value % 62) as usize;
        buf[idx] = BASE62_ALPHABET[digit];
        value /= 62;
    }
    String::from_utf8(buf).unwrap_or_else(|_| "V".to_owned())
}
