//! Deterministic conflict detection and resolution (`Strict` vs `Lenient`, `Phase 5 §10`).
//!
//! Nothing is ever silently overwritten: every collision emits a structured [`ExtDiag`] naming
//! both extensions and the contested identifier/chord/pattern.

use ravz_doc::codes;

use crate::diagnostics::{DiagnosticSink, ExtDiag};

/// Conflict resolution policy (`§10.2`).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
#[non_exhaustive]
pub enum ConflictPolicy {
    /// Any collision fails activation of the later extension in resolved order (`§10.2` default).
    #[default]
    Strict,
    /// Earlier extension in resolved order keeps the contested slot; the loser's conflicting
    /// contribution is skipped and a structured warning diagnostic is emitted.
    Lenient,
}

impl ConflictPolicy {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "strict" => Some(Self::Strict),
            "lenient" => Some(Self::Lenient),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Strict => "strict",
            Self::Lenient => "lenient",
        }
    }
}

/// Kind of contribution collision (`§10.1`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConflictKind {
    /// Duplicate block, inline atom, mark, command, or UI item name (`EXT-009`).
    Name,
    /// Identical chord sequence in overlapping context (`EXT-010`).
    Shortcut,
    /// Identical input-rule trigger pattern (`EXT-011`).
    InputRule,
}

/// Records a detected collision according to `policy`:
/// - Returns `Err(ExtDiag)` under [`ConflictPolicy::Strict`] (aborting atomic activation of `loser_ext`).
/// - Pushes a warning diagnostic onto `sink` and returns `Ok(false)` under [`ConflictPolicy::Lenient`]
///   (meaning `loser_ext` skips this contribution while `winner_ext` stays).
pub fn handle_conflict(
    policy: ConflictPolicy,
    kind: ConflictKind,
    winner_ext: &str,
    loser_ext: &str,
    contested_key: &str,
    sink: &mut DiagnosticSink,
) -> Result<bool, ExtDiag> {
    let code = match kind {
        ConflictKind::Name => codes::EXT_009,
        ConflictKind::Shortcut => codes::EXT_010,
        ConflictKind::InputRule => codes::EXT_011,
    };
    let msg = format!(
        "conflict on '{contested_key}': '{winner_ext}' wins over '{loser_ext}' ({})",
        policy.as_str()
    );
    match policy {
        ConflictPolicy::Strict => {
            let diag = ExtDiag::error(code, loser_ext, msg)
                .with_contribution(contested_key)
                .with_related(winner_ext);
            sink.push(diag.clone());
            Err(diag)
        }
        ConflictPolicy::Lenient => {
            sink.push(
                ExtDiag::warning(code, loser_ext, msg)
                    .with_contribution(contested_key)
                    .with_related(winner_ext),
            );
            Ok(false)
        }
    }
}
