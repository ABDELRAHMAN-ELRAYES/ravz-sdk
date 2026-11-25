use crate::richtext::error::RichTextError;

/// Maximum permitted length in bytes for a validated URL or URI.
pub const MAX_URL_BYTES: usize = 4096;

/// Default safe URL schemes permitted by the SDK.
pub const DEFAULT_ALLOWED_SCHEMES: &[&str] = &["https", "http", "mailto", "tel"];

/// Validates and normalizes (trims outer ASCII whitespace) a URL against the default safe allowlist.
///
/// Rejects:
/// - Empty strings or strings exceeding [`MAX_URL_BYTES`].
/// - Any ASCII control characters (`0x00..=0x1F` or `0x7F`) inside the trimmed URL.
/// - Protocol-relative `//` URLs.
/// - Dangerous executable/scriptable schemes (`javascript:`, `vbscript:`, `data:text/html`, `data:`, etc.).
pub fn validate_safe_url(raw: &str) -> Result<String, RichTextError> {
    validate_url_with_schemes(raw, DEFAULT_ALLOWED_SCHEMES)
}

/// Validates a URL against a caller-supplied scheme allowlist while unconditionally blocking
/// scriptable schemes (`javascript`, `vbscript`, and `data`).
pub fn validate_url_with_schemes(
    raw: &str,
    allowed_schemes: &[&str],
) -> Result<String, RichTextError> {
    let trimmed = raw.trim_matches(|c: char| c.is_ascii_whitespace());
    if trimmed.is_empty() {
        return Err(RichTextError::UnsafeUrl {
            url: raw.to_owned(),
            reason: "URL must not be empty",
        });
    }
    if trimmed.len() > MAX_URL_BYTES {
        return Err(RichTextError::UnsafeUrl {
            url: raw.chars().take(64).collect(),
            reason: "URL exceeds maximum byte length",
        });
    }
    if trimmed.bytes().any(|b| b <= 0x1F || b == 0x7F) {
        return Err(RichTextError::UnsafeUrl {
            url: raw.to_owned(),
            reason: "URL contains ASCII control characters",
        });
    }

    // Protocol-relative URLs (`//example.com`) are rejected as ambiguous.
    if trimmed.starts_with("//") {
        return Err(RichTextError::UnsafeUrl {
            url: trimmed.to_owned(),
            reason: "protocol-relative URLs are disallowed",
        });
    }

    // Explicit safe relative references (`/path`, `./path`, `../path`, `#anchor`, `?query`).
    if trimmed.starts_with('/')
        || trimmed.starts_with("./")
        || trimmed.starts_with("../")
        || trimmed.starts_with('#')
        || trimmed.starts_with('?')
    {
        return Ok(trimmed.to_owned());
    }

    let Some(colon_idx) = trimmed.find(':') else {
        return Err(RichTextError::UnsafeUrl {
            url: trimmed.to_owned(),
            reason: "URL must specify an allowed scheme or explicit relative prefix",
        });
    };

    let scheme = &trimmed[..colon_idx];
    let remainder = &trimmed[colon_idx + 1..];

    if !is_valid_scheme_syntax(scheme) {
        return Err(RichTextError::UnsafeUrl {
            url: trimmed.to_owned(),
            reason: "invalid URL scheme syntax",
        });
    }

    let lower_scheme = scheme.to_ascii_lowercase();

    // Unconditionally block scriptable and inline-HTML schemes regardless of custom allowlists.
    if lower_scheme == "javascript" || lower_scheme == "vbscript" || lower_scheme == "data" {
        return Err(RichTextError::UnsafeUrl {
            url: trimmed.to_owned(),
            reason: "executable or data URI scheme is forbidden",
        });
    }

    let is_allowed = allowed_schemes
        .iter()
        .any(|allowed| allowed.eq_ignore_ascii_case(&lower_scheme));
    if !is_allowed {
        return Err(RichTextError::UnsafeUrl {
            url: trimmed.to_owned(),
            reason: "URL scheme is not in the safe allowlist",
        });
    }

    if (lower_scheme == "http" || lower_scheme == "https")
        && !remainder
            .strip_prefix("//")
            .is_some_and(|after_slashes| !after_slashes.is_empty())
    {
        return Err(RichTextError::UnsafeUrl {
            url: trimmed.to_owned(),
            reason: "http/https URL must include '//' and a host",
        });
    }

    if remainder.is_empty() {
        return Err(RichTextError::UnsafeUrl {
            url: trimmed.to_owned(),
            reason: "URL scheme body must not be empty",
        });
    }

    Ok(trimmed.to_owned())
}

fn is_valid_scheme_syntax(scheme: &str) -> bool {
    let mut bytes = scheme.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}
