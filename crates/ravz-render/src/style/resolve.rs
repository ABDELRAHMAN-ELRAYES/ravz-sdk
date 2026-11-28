//! Pure, deterministic style-role resolver producing integer (`FixedPx`) and canonical string
//! values across `light`, `dark`, and `high-contrast` modes (`ADR R08`).

use ravz_doc::{codes, Diagnostic, DiagnosticSeverity};

use crate::config::{FixedPx, ThemeMode};
use crate::style::roles::{find_role_spec, RoleSpec};
use crate::style::tokens::{lookup_semantic_token, RawTokenValue};

/// Resolved style record produced by [`resolve_role`].
///
/// Contains zero floating-point numbers: all lengths use `Q26.6` [`FixedPx`] (`1/64` logical px).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ResolvedStyle {
    pub requested_role: String,
    pub resolved_role: &'static str,
    pub mode: ThemeMode,
    pub text_color: String,
    pub surface_color: String,
    pub border_color: Option<String>,
    pub font_family: String,
    pub font_size: FixedPx,
    pub line_height: FixedPx,
    pub spacing: FixedPx,
    pub radius: FixedPx,
    pub used_fallback: bool,
}

/// Resolves `role_key` in `mode` against the generated `contracts/tokens/tokens.json` seed table.
///
/// Unknown role keys deterministically fall back to `"block.generic"` (or `"decoration.ext"` if
/// prefixed with `"decoration."`) and return a `REN-012` warning [`Diagnostic`] rather than failing.
#[must_use]
pub fn resolve_role(role_key: &str, mode: ThemeMode) -> (ResolvedStyle, Option<Diagnostic>) {
    let (spec, used_fallback, diag) = match find_role_spec(role_key) {
        Some(s) => (s, false, None),
        None => {
            let fallback_key = if role_key.starts_with("decoration.") {
                "decoration.ext"
            } else if role_key.starts_with("inline.") {
                "inline.unknown"
            } else {
                "block.generic"
            };
            let fallback = find_role_spec(fallback_key).unwrap_or(&FALLBACK_DEFAULT_SPEC);
            let d = Diagnostic {
                code: codes::REN_012.as_str(),
                severity: DiagnosticSeverity::Warning,
                block_id: None,
                detail: format!(
                    "unknown style role {:?}; fell back to {:?}",
                    role_key, fallback.key
                ),
            };
            (fallback, true, Some(d))
        }
    };

    let style = resolve_from_spec(role_key, spec, mode, used_fallback);
    (style, diag)
}

fn resolve_from_spec(
    requested_role: &str,
    spec: &'static RoleSpec,
    mode: ThemeMode,
    used_fallback: bool,
) -> ResolvedStyle {
    let text_color = resolve_text_token(mode, spec.text_color_token, "#0F172A");
    let surface_color = resolve_text_token(mode, spec.surface_token, "#FFFFFF");
    let border_color = spec
        .border_token
        .map(|tok| resolve_text_token(mode, tok, "#CBD5E1"));
    let font_family = resolve_text_token(
        mode,
        spec.font_family_token,
        "system-ui, -apple-system, sans-serif",
    );
    let font_size = resolve_px_token(mode, spec.font_size_token, FixedPx::from_raw_64ths(16 * 64));
    let line_height = resolve_px_token(
        mode,
        spec.line_height_token,
        FixedPx::from_raw_64ths(24 * 64),
    );
    let spacing = resolve_px_token(mode, spec.spacing_token, FixedPx::from_raw_64ths(8 * 64));
    let radius = spec.radius_token.map_or(FixedPx::ZERO, |tok| {
        resolve_px_token(mode, tok, FixedPx::ZERO)
    });

    ResolvedStyle {
        requested_role: requested_role.to_owned(),
        resolved_role: spec.key,
        mode,
        text_color,
        surface_color,
        border_color,
        font_family,
        font_size,
        line_height,
        spacing,
        radius,
        used_fallback,
    }
}

fn resolve_text_token(mode: ThemeMode, key: &str, default: &str) -> String {
    match lookup_semantic_token(mode, key).map(|e| e.value) {
        Some(RawTokenValue::Text(s)) => s.to_owned(),
        _ => default.to_owned(),
    }
}

fn resolve_px_token(mode: ThemeMode, key: &str, default: FixedPx) -> FixedPx {
    match lookup_semantic_token(mode, key).map(|e| e.value) {
        Some(RawTokenValue::FixedPx64(raw)) => FixedPx::from_raw_64ths(raw),
        _ => default,
    }
}

const FALLBACK_DEFAULT_SPEC: RoleSpec = RoleSpec {
    key: "block.generic",
    category: "block",
    text_color_token: "textPrimary",
    surface_token: "surface",
    border_token: None,
    font_family_token: "fontFamilySans",
    font_size_token: "bodyFontSize",
    line_height_token: "bodyLineHeight",
    spacing_token: "blockGap",
    radius_token: None,
    fallback_role: None,
    non_style_state_carrier: "semantics.role=group",
};
