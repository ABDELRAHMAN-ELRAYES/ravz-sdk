//! Render engine configuration, host offset units, Q26.6 fixed-point coordinates, link-scheme
//! classification policy, resource limits, and platform capability declarations.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ravz_doc::{
    codes, scalar_to_utf16, scalar_to_utf8, utf16_to_scalar, utf16_to_utf8, utf8_to_scalar,
    utf8_to_utf16, BlockId, Diagnostic, DiagnosticSeverity, Limits, Meter, ScalarOffset,
    Utf16Offset, Utf8Offset, MAX_NESTING_DEPTH,
};
use ravz_editor::EditorMode;

use crate::error::RenderError;

/// Scale factor for [`FixedPx`]: 64 fixed-point subdivisions per logical pixel (`Q26.6`).
pub const FIXED_PX_SCALE: i32 = 64;

/// Maximum URL byte length inspected during link classification (`REN-015`).
pub const MAX_RENDER_URL_BYTES: usize = 4_096;

/// Signed 32-bit `Q26.6` fixed-point coordinate in `1/64` of a logical (density-independent) pixel.
///
/// Contracts forbid IEEE-754 floats; `FixedPx` represents coordinates in `-33,554,432 ..= +33,554,431.984375`
/// logical pixels with exact cross-platform integer arithmetic (`ADR R04`, `ADR R11`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub struct FixedPx(pub i32);

impl FixedPx {
    pub const ZERO: Self = Self(0);

    #[must_use]
    pub const fn from_raw_64ths(raw: i32) -> Self {
        Self(raw)
    }

    /// Converts whole logical pixels into `Q26.6` fixed-point units using checked multiplication.
    pub const fn from_whole_px(px: i32) -> Option<Self> {
        match px.checked_mul(FIXED_PX_SCALE) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }

    #[must_use]
    pub const fn raw_64ths(self) -> i32 {
        self.0
    }

    #[must_use]
    pub const fn floor_px(self) -> i32 {
        self.0.div_euclid(FIXED_PX_SCALE)
    }

    #[must_use]
    pub const fn checked_add(self, rhs: Self) -> Option<Self> {
        match self.0.checked_add(rhs.0) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }

    #[must_use]
    pub const fn checked_sub(self, rhs: Self) -> Option<Self> {
        match self.0.checked_sub(rhs.0) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }
}

impl fmt::Display for FixedPx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Declared offset coordinate unit emitted in patches, decorations, selection views, and geometry (`ADR R11`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub enum OffsetUnit {
    /// Canonical UTF-8 byte offsets (`ravz-doc` native unit).
    Utf8,
    /// UTF-16 code-unit offsets (Web DOM, JavaScript/JSI, Android `Spannable`, Apple `NSString`, Dart).
    #[default]
    Utf16,
    /// Unicode scalar value (`char`) offsets.
    Scalar,
}

impl OffsetUnit {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Utf8 => "utf8",
            Self::Utf16 => "utf16",
            Self::Scalar => "scalar",
        }
    }

    pub fn from_wire_str(raw: &str) -> Result<Self, RenderError> {
        match raw {
            "utf8" => Ok(Self::Utf8),
            "utf16" => Ok(Self::Utf16),
            "scalar" => Ok(Self::Scalar),
            other => Err(RenderError::InvalidArgument {
                detail: format!("unsupported offset unit {other:?}"),
            }),
        }
    }

    /// Total length of `canonical_text` measured in `self`, checked to fit `u32` (`32-bit` parity).
    pub fn measure_text(self, canonical_text: &str) -> Result<u32, RenderError> {
        let u8_end = Utf8Offset::from_usize(canonical_text.len()).map_err(|_| {
            RenderError::InvalidOffset {
                unit: self,
                offset: u32::MAX,
                detail: "text byte length exceeds u32::MAX".to_owned(),
            }
        })?;
        self.from_utf8(canonical_text, u8_end.as_usize())
    }

    /// Converts a validated canonical UTF-8 byte offset in `canonical_text` into `self` (`REN-010`).
    pub fn from_utf8(self, canonical_text: &str, utf8_offset: usize) -> Result<u32, RenderError> {
        let u8_off =
            Utf8Offset::from_usize(utf8_offset).map_err(|_| RenderError::InvalidOffset {
                unit: self,
                offset: u32::MAX,
                detail: format!("UTF-8 offset {utf8_offset} exceeds u32::MAX"),
            })?;
        match self {
            Self::Utf8 => {
                ravz_doc::richtext::validate_utf8_boundary(canonical_text, utf8_offset).map_err(
                    |_| RenderError::InvalidOffset {
                        unit: Self::Utf8,
                        offset: u8_off.as_u32(),
                        detail: format!(
                            "offset {utf8_offset} is not a valid UTF-8 scalar boundary (len {})",
                            canonical_text.len()
                        ),
                    },
                )?;
                Ok(u8_off.as_u32())
            }
            Self::Utf16 => utf8_to_utf16(canonical_text, u8_off)
                .map(Utf16Offset::as_u32)
                .map_err(|_| RenderError::InvalidOffset {
                    unit: Self::Utf16,
                    offset: u8_off.as_u32(),
                    detail: format!("UTF-8 offset {utf8_offset} failed UTF-16 conversion"),
                }),
            Self::Scalar => utf8_to_scalar(canonical_text, u8_off)
                .map(ScalarOffset::as_u32)
                .map_err(|_| RenderError::InvalidOffset {
                    unit: Self::Scalar,
                    offset: u8_off.as_u32(),
                    detail: format!("UTF-8 offset {utf8_offset} failed scalar conversion"),
                }),
        }
    }

    /// Converts a host-supplied offset in `self` back to a canonical UTF-8 byte offset,
    /// rejecting mid-scalar or mid-surrogate positions (`REN-010`).
    pub fn to_utf8(self, canonical_text: &str, host_offset: u32) -> Result<usize, RenderError> {
        match self {
            Self::Utf8 => {
                let raw = host_offset as usize;
                ravz_doc::richtext::validate_utf8_boundary(canonical_text, raw).map_err(|_| {
                    RenderError::InvalidOffset {
                        unit: Self::Utf8,
                        offset: host_offset,
                        detail: format!(
                            "UTF-8 offset {host_offset} is out of bounds or mid-codepoint"
                        ),
                    }
                })?;
                Ok(raw)
            }
            Self::Utf16 => utf16_to_utf8(canonical_text, Utf16Offset::new(host_offset))
                .map(Utf8Offset::as_usize)
                .map_err(|_| RenderError::InvalidOffset {
                    unit: Self::Utf16,
                    offset: host_offset,
                    detail: format!(
                        "UTF-16 offset {host_offset} is out of bounds or mid-surrogate"
                    ),
                }),
            Self::Scalar => scalar_to_utf8(canonical_text, ScalarOffset::new(host_offset))
                .map(Utf8Offset::as_usize)
                .map_err(|_| RenderError::InvalidOffset {
                    unit: Self::Scalar,
                    offset: host_offset,
                    detail: format!("scalar offset {host_offset} exceeds scalar length"),
                }),
        }
    }

    /// Converts `offset` directly from `src_unit` to `dst_unit` over `canonical_text` (`REN-010`).
    pub fn convert(
        canonical_text: &str,
        offset: u32,
        src_unit: Self,
        dst_unit: Self,
    ) -> Result<u32, RenderError> {
        if src_unit == dst_unit {
            let _ = src_unit.to_utf8(canonical_text, offset)?;
            return Ok(offset);
        }
        match (src_unit, dst_unit) {
            (Self::Scalar, Self::Utf16) => {
                scalar_to_utf16(canonical_text, ScalarOffset::new(offset))
                    .map(Utf16Offset::as_u32)
                    .map_err(|_| RenderError::InvalidOffset {
                        unit: src_unit,
                        offset,
                        detail: "scalar_to_utf16 conversion out of bounds".to_owned(),
                    })
            }
            (Self::Utf16, Self::Scalar) => {
                utf16_to_scalar(canonical_text, Utf16Offset::new(offset))
                    .map(ScalarOffset::as_u32)
                    .map_err(|_| RenderError::InvalidOffset {
                        unit: src_unit,
                        offset,
                        detail: "utf16_to_scalar conversion mid-surrogate or out of bounds"
                            .to_owned(),
                    })
            }
            _ => {
                let u8_off = src_unit.to_utf8(canonical_text, offset)?;
                dst_unit.from_utf8(canonical_text, u8_off)
            }
        }
    }
}

/// Active theme mode corresponding to `contracts/tokens/tokens.json` (`ADR S03`, `ADR R08`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
    HighContrast,
}

impl ThemeMode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::HighContrast => "high-contrast",
        }
    }

    pub fn from_wire_str(raw: &str) -> Result<Self, RenderError> {
        match raw {
            "light" => Ok(Self::Light),
            "dark" => Ok(Self::Dark),
            "high-contrast" => Ok(Self::HighContrast),
            other => Err(RenderError::InvalidArgument {
                detail: format!("unknown theme mode {other:?}"),
            }),
        }
    }
}

/// Destination safety classification attached to rendered links and bookmark URLs (`REN-015`, `ADR R12`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum LinkClassification {
    /// Destination matches allowlisted scheme or permitted explicit relative path.
    Safe,
    /// Destination is malformed, protocol-relative, contains control bytes, or uses a banned scheme (`javascript:`, `data:`, `vbscript:`, `file:`). Inert on all platforms.
    Unsafe,
    /// Syntactically valid URI whose scheme is neither banned nor allowlisted. Inert unless host policy explicitly enables it.
    Unknown,
}

impl LinkClassification {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Safe => "safe",
            Self::Unsafe => "unsafe",
            Self::Unknown => "unknown",
        }
    }

    #[must_use]
    pub const fn is_inert(self) -> bool {
        !matches!(self, Self::Safe)
    }
}

/// Configurable URL scheme allowlist policy governing [`LinkClassification`] (`ADR R12`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LinkPolicy {
    pub allowed_schemes: Vec<String>,
    pub allow_relative: bool,
}

impl Default for LinkPolicy {
    fn default() -> Self {
        Self {
            allowed_schemes: vec![
                "https".to_owned(),
                "http".to_owned(),
                "mailto".to_owned(),
                "tel".to_owned(),
            ],
            allow_relative: true,
        }
    }
}

impl LinkPolicy {
    /// Classifies `raw` without performing any network I/O or external resolution (`REN-015`).
    #[must_use]
    pub fn classify(&self, raw: &str) -> LinkClassification {
        let trimmed = raw.trim_matches(|c: char| c.is_ascii_whitespace());
        if trimmed.is_empty() || trimmed != raw || trimmed.len() > MAX_RENDER_URL_BYTES {
            return LinkClassification::Unsafe;
        }
        if trimmed.bytes().any(|b| b <= 0x1F || b == 0x7F) {
            return LinkClassification::Unsafe;
        }
        if trimmed.starts_with("//") {
            return LinkClassification::Unsafe;
        }
        if trimmed.starts_with('/')
            || trimmed.starts_with("./")
            || trimmed.starts_with("../")
            || trimmed.starts_with('#')
            || trimmed.starts_with('?')
        {
            return if self.allow_relative {
                LinkClassification::Safe
            } else {
                LinkClassification::Unknown
            };
        }

        let Some(colon_idx) = trimmed.find(':') else {
            return LinkClassification::Unsafe;
        };
        let scheme = &trimmed[..colon_idx];
        let remainder = &trimmed[colon_idx + 1..];
        if remainder.is_empty() || !is_valid_scheme(scheme) {
            return LinkClassification::Unsafe;
        }

        let lower = scheme.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "javascript" | "vbscript" | "data" | "file" | "blob"
        ) {
            return LinkClassification::Unsafe;
        }
        if (lower == "http" || lower == "https")
            && !remainder
                .strip_prefix("//")
                .is_some_and(|after| !after.is_empty())
        {
            return LinkClassification::Unsafe;
        }

        if self
            .allowed_schemes
            .iter()
            .any(|s| s.eq_ignore_ascii_case(&lower))
        {
            LinkClassification::Safe
        } else {
            LinkClassification::Unknown
        }
    }
}

fn is_valid_scheme(scheme: &str) -> bool {
    let mut bytes = scheme.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

/// Resource ceilings for rendering, patching, decoration merging, and projections (`ADR R12`).
///
/// All defaults are **PROVISIONAL** (justified against the 100k-block corpus; ratified in Phase 11).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RenderLimits {
    pub max_nodes: usize,
    pub max_depth: usize,
    pub max_runs_per_block: usize,
    pub max_decorations_per_set: usize,
    pub max_decorations_per_block: usize,
    pub max_segments_per_block: usize,
    pub max_ops_per_update: usize,
    pub max_update_bytes: usize,
    pub max_attr_bytes: usize,
    pub max_island_prop_bytes: usize,
    pub max_diagnostics: usize,
    pub max_fragments: usize,
}

impl Default for RenderLimits {
    fn default() -> Self {
        Self {
            max_nodes: 100_000,
            max_depth: MAX_NESTING_DEPTH,
            max_runs_per_block: 16_384,
            max_decorations_per_set: 16_384,
            max_decorations_per_block: 1_024,
            max_segments_per_block: 16_384,
            max_ops_per_update: 16_384,
            max_update_bytes: 16 * 1024 * 1024,
            max_attr_bytes: 16_384,
            max_island_prop_bytes: 65_536,
            max_diagnostics: 256,
            max_fragments: 100_000,
        }
    }
}

impl RenderLimits {
    #[must_use]
    pub const fn hard_ceilings() -> Self {
        Self {
            max_nodes: 500_000,
            max_depth: 64,
            max_runs_per_block: 65_536,
            max_decorations_per_set: 131_072,
            max_decorations_per_block: 8_192,
            max_segments_per_block: 65_536,
            max_ops_per_update: 131_072,
            max_update_bytes: 128 * 1024 * 1024,
            max_attr_bytes: 262_144,
            max_island_prop_bytes: 1_048_576,
            max_diagnostics: 4_096,
            max_fragments: 500_000,
        }
    }

    /// Validates that every limit is `>= 1` and `<= Self::hard_ceilings()`.
    pub fn validate(&self) -> Result<(), RenderError> {
        let ceil = Self::hard_ceilings();
        let rows = [
            ("max_nodes", self.max_nodes, ceil.max_nodes, codes::REN_019),
            ("max_depth", self.max_depth, ceil.max_depth, codes::REN_020),
            (
                "max_runs_per_block",
                self.max_runs_per_block,
                ceil.max_runs_per_block,
                codes::REN_021,
            ),
            (
                "max_decorations_per_set",
                self.max_decorations_per_set,
                ceil.max_decorations_per_set,
                codes::REN_022,
            ),
            (
                "max_decorations_per_block",
                self.max_decorations_per_block,
                ceil.max_decorations_per_block,
                codes::REN_022,
            ),
            (
                "max_segments_per_block",
                self.max_segments_per_block,
                ceil.max_segments_per_block,
                codes::REN_023,
            ),
            (
                "max_ops_per_update",
                self.max_ops_per_update,
                ceil.max_ops_per_update,
                codes::REN_024,
            ),
            (
                "max_update_bytes",
                self.max_update_bytes,
                ceil.max_update_bytes,
                codes::REN_025,
            ),
            (
                "max_attr_bytes",
                self.max_attr_bytes,
                ceil.max_attr_bytes,
                codes::REN_026,
            ),
            (
                "max_island_prop_bytes",
                self.max_island_prop_bytes,
                ceil.max_island_prop_bytes,
                codes::REN_027,
            ),
            (
                "max_diagnostics",
                self.max_diagnostics,
                ceil.max_diagnostics,
                codes::REN_028,
            ),
            (
                "max_fragments",
                self.max_fragments,
                ceil.max_fragments,
                codes::REN_028,
            ),
        ];
        for (name, val, max_val, code) in rows {
            if val == 0 || val > max_val {
                return Err(RenderError::LimitExceeded {
                    code,
                    limit_name: name,
                    limit: max_val,
                    actual: val,
                });
            }
        }
        Ok(())
    }

    /// Projects shared document bounds into `ravz_doc::Limits` so `ravz_doc::Meter` shares one counter.
    #[must_use]
    pub fn to_doc_limits(&self) -> Limits {
        let ceil = Limits::hard_ceilings();
        Limits {
            max_document_bytes: ceil.max_document_bytes,
            max_blocks: self.max_nodes.min(ceil.max_blocks),
            max_depth: self.max_depth.min(ceil.max_depth),
            max_block_text_bytes: ceil.max_block_text_bytes,
            max_runs_per_block: self.max_runs_per_block.min(ceil.max_runs_per_block),
            max_marks_per_run: ceil.max_marks_per_run,
            max_props_per_block: ceil.max_props_per_block,
            max_ops_per_tx: ceil.max_ops_per_tx,
            max_json_depth: ceil.max_json_depth,
            max_extension_bytes: self.max_island_prop_bytes.min(ceil.max_extension_bytes),
            max_diagnostics: self.max_diagnostics.min(ceil.max_diagnostics),
        }
    }
}

/// Resource tracker pairing `ravz_doc::Meter` with render-specific counters (`§16.3`).
#[derive(Debug)]
pub struct RenderMeter<'a> {
    base: &'a mut Meter,
    limits: RenderLimits,
    nodes_used: usize,
    ops_used: usize,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> RenderMeter<'a> {
    pub fn new(base: &'a mut Meter, limits: RenderLimits) -> Result<Self, RenderError> {
        limits.validate()?;
        Ok(Self {
            base,
            limits,
            nodes_used: 0,
            ops_used: 0,
            diagnostics: Vec::new(),
        })
    }

    #[must_use]
    pub const fn limits(&self) -> &RenderLimits {
        &self.limits
    }

    pub fn charge_node(&mut self) -> Result<(), RenderError> {
        let next = self.nodes_used.saturating_add(1);
        if next > self.limits.max_nodes {
            return Err(RenderError::LimitExceeded {
                code: codes::REN_019,
                limit_name: "max_nodes",
                limit: self.limits.max_nodes,
                actual: next,
            });
        }
        let _ = self.base.charge_blocks(1);
        self.nodes_used = next;
        Ok(())
    }

    pub fn check_depth(&self, depth: usize) -> Result<(), RenderError> {
        if depth > self.limits.max_depth {
            return Err(RenderError::LimitExceeded {
                code: codes::REN_020,
                limit_name: "max_depth",
                limit: self.limits.max_depth,
                actual: depth,
            });
        }
        Ok(())
    }

    pub fn check_runs(&self, count: usize) -> Result<(), RenderError> {
        if count > self.limits.max_runs_per_block {
            return Err(RenderError::LimitExceeded {
                code: codes::REN_021,
                limit_name: "max_runs_per_block",
                limit: self.limits.max_runs_per_block,
                actual: count,
            });
        }
        Ok(())
    }

    pub fn check_ops(&mut self, add: usize) -> Result<(), RenderError> {
        let next = self.ops_used.saturating_add(add);
        if next > self.limits.max_ops_per_update {
            return Err(RenderError::LimitExceeded {
                code: codes::REN_024,
                limit_name: "max_ops_per_update",
                limit: self.limits.max_ops_per_update,
                actual: next,
            });
        }
        self.ops_used = next;
        Ok(())
    }

    pub fn check_update_bytes(&mut self, bytes: usize) -> Result<(), RenderError> {
        if bytes > self.limits.max_update_bytes {
            return Err(RenderError::LimitExceeded {
                code: codes::REN_025,
                limit_name: "max_update_bytes",
                limit: self.limits.max_update_bytes,
                actual: bytes,
            });
        }
        let _ = self.base.charge_bytes(bytes);
        Ok(())
    }

    pub fn check_attr_bytes(&self, bytes: usize) -> Result<(), RenderError> {
        if bytes > self.limits.max_attr_bytes {
            return Err(RenderError::LimitExceeded {
                code: codes::REN_026,
                limit_name: "max_attr_bytes",
                limit: self.limits.max_attr_bytes,
                actual: bytes,
            });
        }
        Ok(())
    }

    pub fn check_island_bytes(&mut self, bytes: usize) -> Result<(), RenderError> {
        if bytes > self.limits.max_island_prop_bytes {
            return Err(RenderError::LimitExceeded {
                code: codes::REN_027,
                limit_name: "max_island_prop_bytes",
                limit: self.limits.max_island_prop_bytes,
                actual: bytes,
            });
        }
        let _ = self.base.charge_extension_bytes(bytes);
        Ok(())
    }

    pub fn push_diagnostic(
        &mut self,
        code: &'static str,
        severity: DiagnosticSeverity,
        block_id: Option<BlockId>,
        detail: String,
    ) -> Result<(), RenderError> {
        if self.diagnostics.len() >= self.limits.max_diagnostics {
            return Err(RenderError::LimitExceeded {
                code: codes::REN_028,
                limit_name: "max_diagnostics",
                limit: self.limits.max_diagnostics,
                actual: self.diagnostics.len().saturating_add(1),
            });
        }
        self.diagnostics.push(Diagnostic {
            code,
            severity,
            block_id,
            detail,
        });
        Ok(())
    }

    #[must_use]
    pub fn into_diagnostics(self) -> Vec<Diagnostic> {
        self.diagnostics
    }
}

/// Platform capability declaration (`§10.5`).
///
/// Capabilities are used exclusively for conformance skip checks and diagnostics—they **never**
/// alter the emitted `RenderTree` or `Update` patches.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct PlatformCapabilities {
    pub supported_islands: BTreeSet<String>,
    pub offset_unit: OffsetUnit,
    pub supports_line_boxes: bool,
    pub supports_text_measurement: bool,
}

/// Session and build configuration for `ravz-render`.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct RenderConfig {
    pub offset_unit: OffsetUnit,
    pub link_policy: LinkPolicy,
    pub limits: RenderLimits,
    pub capabilities: PlatformCapabilities,
}

impl RenderConfig {
    #[must_use]
    pub fn with_offset_unit(mut self, unit: OffsetUnit) -> Self {
        self.offset_unit = unit;
        self.capabilities.offset_unit = unit;
        self
    }
}

/// Transient UI toggle expansion overrides keyed by `BlockId` (`true` = expanded, `false` = collapsed).
///
/// When absent from this map, a `core.toggle` block derives its `expanded` state from `!collapsed_default`
/// (`ADR R05`), allowing readers in `EditorMode::ReadOnly` to expand/collapse toggles without mutating history.
pub type ToggleExpansionMap = BTreeMap<BlockId, bool>;

/// Helper computing effective block editability from `EditorMode` and view/schema status (`§8.5`).
#[must_use]
pub const fn compute_block_editable(mode: EditorMode, is_known_editable_kind: bool) -> bool {
    matches!(mode, EditorMode::Editable) && is_known_editable_kind
}
