//! Extension semantic version and restricted API range grammar (`Phase 5 §7.4`, `ADR-X05`).
//!
//! Implemented once in Rust with zero backtracking or host-dependent parsing.

use std::fmt;

use ravz_doc::codes;

use crate::diagnostics::ExtDiag;

/// Current integer Extension API Version (`contracts/versions.json` `extensionAbiVersion`).
/// Increments ONLY when extension-facing contracts break (`ADR-X05`).
pub const CURRENT_EXTENSION_API_VERSION: u32 = 1;

/// Current minor feature level within [`CURRENT_EXTENSION_API_VERSION`].
pub const CURRENT_EXTENSION_API_MINOR: u32 = 0;

/// Strict three-component semantic version (`MAJOR.MINOR.PATCH`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SemVer {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl SemVer {
    #[must_use]
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        let s = raw.trim();
        let mut parts = s.split('.');
        let major = parse_u32_strict(parts.next().ok_or("missing major")?)?;
        let minor = parse_u32_strict(parts.next().ok_or("missing minor")?)?;
        let patch = parse_u32_strict(parts.next().ok_or("missing patch")?)?;
        if parts.next().is_some() {
            return Err("semver must have exactly 3 components (MAJOR.MINOR.PATCH)".to_owned());
        }
        Ok(Self {
            major,
            minor,
            patch,
        })
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Restricted, deterministic version range (`[min_inclusive, max_exclusive)`).
///
/// Supported forms:
/// - Single API integer or `MAJOR.MINOR`: `"1"`, `"1.0"` -> `>=1.0.0 <2.0.0`
/// - Caret: `"^1.0.0"` or `"^1.2"` -> `>=1.2.0 <2.0.0` (or for `0.y.z`: `>=0.y.z <0.(y+1).0`)
/// - Tilde: `"~1.2.3"` -> `>=1.2.3 <1.3.0`
/// - Exact: `"=1.2.3"` or `"1.2.3"` -> `>=1.2.3 <=1.2.3`
/// - Explicit comparator pair: `">=1.0.0 <2.0.0"` or `">=1 <2"`
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct VersionRange {
    raw: String,
    min_inc: SemVer,
    max_exc: Option<SemVer>,
    max_inc: Option<SemVer>,
}

impl VersionRange {
    pub fn parse(raw: &str, owner_ext: &str) -> Result<Self, ExtDiag> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.len() > 64 {
            return Err(ExtDiag::error(
                codes::EXT_001,
                owner_ext,
                "version range must be 1..=64 ASCII characters",
            ));
        }
        if !trimmed.is_ascii() || trimmed.contains('*') || trimmed.contains("||") {
            return Err(ExtDiag::error(
                codes::EXT_001,
                owner_ext,
                format!("unsupported wildcard or disjunction in range '{trimmed}'"),
            ));
        }

        if let Some(rest) = trimmed.strip_prefix('^') {
            let base = parse_partial_semver(rest)
                .map_err(|e| ExtDiag::error(codes::EXT_001, owner_ext, e))?;
            let upper = if base.major == 0 {
                SemVer::new(0, base.minor.saturating_add(1), 0)
            } else {
                SemVer::new(base.major.saturating_add(1), 0, 0)
            };
            return Ok(Self {
                raw: trimmed.to_owned(),
                min_inc: base,
                max_exc: Some(upper),
                max_inc: None,
            });
        }

        if let Some(rest) = trimmed.strip_prefix('~') {
            let base = parse_partial_semver(rest)
                .map_err(|e| ExtDiag::error(codes::EXT_001, owner_ext, e))?;
            let upper = SemVer::new(base.major, base.minor.saturating_add(1), 0);
            return Ok(Self {
                raw: trimmed.to_owned(),
                min_inc: base,
                max_exc: Some(upper),
                max_inc: None,
            });
        }

        if let Some(rest) = trimmed.strip_prefix('=') {
            let exact = parse_partial_semver(rest)
                .map_err(|e| ExtDiag::error(codes::EXT_001, owner_ext, e))?;
            return Ok(Self {
                raw: trimmed.to_owned(),
                min_inc: exact,
                max_exc: None,
                max_inc: Some(exact),
            });
        }

        if trimmed.contains(' ') {
            let tokens: Vec<&str> = trimmed.split_whitespace().collect();
            if tokens.len() != 2 {
                return Err(ExtDiag::error(
                    codes::EXT_001,
                    owner_ext,
                    format!("compound range '{trimmed}' must have exactly two comparators"),
                ));
            }
            let min_str = tokens[0].strip_prefix(">=").ok_or_else(|| {
                ExtDiag::error(
                    codes::EXT_001,
                    owner_ext,
                    "first comparator must start with '>='",
                )
            })?;
            let min_inc = parse_partial_semver(min_str)
                .map_err(|e| ExtDiag::error(codes::EXT_001, owner_ext, e))?;
            if let Some(le_str) = tokens[1].strip_prefix("<=") {
                let max_inc = parse_partial_semver(le_str)
                    .map_err(|e| ExtDiag::error(codes::EXT_001, owner_ext, e))?;
                if max_inc < min_inc {
                    return Err(ExtDiag::error(
                        codes::EXT_001,
                        owner_ext,
                        "empty version range (max < min)",
                    ));
                }
                return Ok(Self {
                    raw: trimmed.to_owned(),
                    min_inc,
                    max_exc: None,
                    max_inc: Some(max_inc),
                });
            }
            if let Some(lt_str) = tokens[1].strip_prefix('<') {
                let max_exc = parse_partial_semver(lt_str)
                    .map_err(|e| ExtDiag::error(codes::EXT_001, owner_ext, e))?;
                if max_exc <= min_inc {
                    return Err(ExtDiag::error(
                        codes::EXT_001,
                        owner_ext,
                        "empty version range (max <= min)",
                    ));
                }
                return Ok(Self {
                    raw: trimmed.to_owned(),
                    min_inc,
                    max_exc: Some(max_exc),
                    max_inc: None,
                });
            }
            return Err(ExtDiag::error(
                codes::EXT_001,
                owner_ext,
                "second comparator must start with '<' or '<='",
            ));
        }

        if let Some(ge_str) = trimmed.strip_prefix(">=") {
            let min_inc = parse_partial_semver(ge_str)
                .map_err(|e| ExtDiag::error(codes::EXT_001, owner_ext, e))?;
            return Ok(Self {
                raw: trimmed.to_owned(),
                min_inc,
                max_exc: None,
                max_inc: None,
            });
        }

        // Plain integer "1" or "1.0" means compatible major `>=1.0.0 <2.0.0`; full "1.2.3" is exact.
        let dot_count = trimmed.bytes().filter(|b| *b == b'.').count();
        if dot_count < 2 {
            let base = parse_partial_semver(trimmed)
                .map_err(|e| ExtDiag::error(codes::EXT_001, owner_ext, e))?;
            let upper = SemVer::new(base.major.saturating_add(1), 0, 0);
            Ok(Self {
                raw: trimmed.to_owned(),
                min_inc: base,
                max_exc: Some(upper),
                max_inc: None,
            })
        } else {
            let exact =
                SemVer::parse(trimmed).map_err(|e| ExtDiag::error(codes::EXT_001, owner_ext, e))?;
            Ok(Self {
                raw: trimmed.to_owned(),
                min_inc: exact,
                max_exc: None,
                max_inc: Some(exact),
            })
        }
    }

    #[must_use]
    pub fn raw(&self) -> &str {
        &self.raw
    }

    #[must_use]
    pub fn matches(&self, v: SemVer) -> bool {
        if v < self.min_inc {
            return false;
        }
        if let Some(max_e) = self.max_exc {
            if v >= max_e {
                return false;
            }
        }
        if let Some(max_i) = self.max_inc {
            if v > max_i {
                return false;
            }
        }
        true
    }

    #[must_use]
    pub fn matches_current_extension_api(&self) -> bool {
        self.matches(SemVer::new(
            CURRENT_EXTENSION_API_VERSION,
            CURRENT_EXTENSION_API_MINOR,
            0,
        ))
    }
}

fn parse_partial_semver(raw: &str) -> Result<SemVer, String> {
    let parts: Vec<&str> = raw.trim().split('.').collect();
    match parts.len() {
        1 => Ok(SemVer::new(parse_u32_strict(parts[0])?, 0, 0)),
        2 => Ok(SemVer::new(
            parse_u32_strict(parts[0])?,
            parse_u32_strict(parts[1])?,
            0,
        )),
        3 => SemVer::parse(raw),
        _ => Err(format!("invalid version specifier '{raw}'")),
    }
}

fn parse_u32_strict(s: &str) -> Result<u32, String> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("invalid numeric version component '{s}'"));
    }
    if s.len() > 1 && s.starts_with('0') {
        return Err(format!("leading zeros forbidden in version '{s}'"));
    }
    s.parse::<u32>()
        .map_err(|_| format!("version component overflow '{s}'"))
}
