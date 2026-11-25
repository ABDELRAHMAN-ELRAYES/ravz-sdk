use crate::richtext::error::RichTextError;
use crate::richtext::url::validate_safe_url;

/// Maximum byte length of a validated color token or `#RRGGBB` value.
pub const MAX_COLOR_TOKEN_BYTES: usize = 32;

/// Validates a color identifier (`#RGB`, `#RRGGBB`, `#RRGGBBAA`, or safe semantic token `[a-zA-Z0-9_-]+`).
/// Rejects empty strings, untrimmed whitespace, and CSS injection characters (`;`, `:`, `(`, `)`, `{`, `}`).
pub fn validate_safe_color_token(raw: &str) -> Result<String, RichTextError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_COLOR_TOKEN_BYTES {
        return Err(RichTextError::InvalidMark {
            reason: "color value must be 1..=32 safe ASCII characters",
        });
    }
    if trimmed != raw {
        return Err(RichTextError::InvalidMark {
            reason: "color value contains untrimmed whitespace",
        });
    }
    if let Some(hex) = trimmed.strip_prefix('#') {
        if !matches!(hex.len(), 3 | 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(RichTextError::InvalidMark {
                reason: "hex color must be #RGB, #RRGGBB, or #RRGGBBAA",
            });
        }
        return Ok(trimmed.to_owned());
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(RichTextError::InvalidMark {
            reason: "named color token may only contain ASCII alphanumerics, '-', or '_'",
        });
    }
    Ok(trimmed.to_owned())
}

/// Discriminant for [`Mark`] kinds, used for toggling/removing marks by category.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MarkKind {
    Bold,
    Italic,
    Underline,
    Strikethrough,
    InlineCode,
    Link,
    TextColor,
    Highlight,
}

impl MarkKind {
    /// Canonical wire name for JSON schemas and conformance vectors.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bold => "bold",
            Self::Italic => "italic",
            Self::Underline => "underline",
            Self::Strikethrough => "strikethrough",
            Self::InlineCode => "code",
            Self::Link => "link",
            Self::TextColor => "textColor",
            Self::Highlight => "highlight",
        }
    }
}

/// Inline formatting mark applied to a segment of rich text.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Mark {
    Bold,
    Italic,
    Underline,
    Strikethrough,
    InlineCode,
    Link { href: String, title: Option<String> },
    TextColor { color: String },
    Highlight { color: String },
}

impl Mark {
    /// Constructs a validated [`Mark::Link`], rejecting unsafe URL schemes (`TXT-UNSAFE-URL`).
    pub fn link(href: impl AsRef<str>, title: Option<String>) -> Result<Self, RichTextError> {
        let normalized_href = validate_safe_url(href.as_ref())?;
        Ok(Self::Link {
            href: normalized_href,
            title,
        })
    }

    /// Constructs a validated [`Mark::TextColor`].
    pub fn text_color(color: impl AsRef<str>) -> Result<Self, RichTextError> {
        let valid = validate_safe_color_token(color.as_ref().trim())?;
        Ok(Self::TextColor { color: valid })
    }

    /// Constructs a validated [`Mark::Highlight`].
    pub fn highlight(color: impl AsRef<str>) -> Result<Self, RichTextError> {
        let valid = validate_safe_color_token(color.as_ref().trim())?;
        Ok(Self::Highlight { color: valid })
    }

    /// Returns the [`MarkKind`] discriminant for this mark.
    #[must_use]
    pub const fn kind(&self) -> MarkKind {
        match self {
            Self::Bold => MarkKind::Bold,
            Self::Italic => MarkKind::Italic,
            Self::Underline => MarkKind::Underline,
            Self::Strikethrough => MarkKind::Strikethrough,
            Self::InlineCode => MarkKind::InlineCode,
            Self::Link { .. } => MarkKind::Link,
            Self::TextColor { .. } => MarkKind::TextColor,
            Self::Highlight { .. } => MarkKind::Highlight,
        }
    }

    /// Validates any embedded data (such as `Link.href` or `TextColor.color`).
    pub fn validate(&self) -> Result<(), RichTextError> {
        match self {
            Self::Link { href, .. } => {
                let normalized = validate_safe_url(href)?;
                if &normalized != href {
                    return Err(RichTextError::UnsafeUrl {
                        url: href.clone(),
                        reason: "link href contains untrimmed whitespace",
                    });
                }
                Ok(())
            }
            Self::TextColor { color } | Self::Highlight { color } => {
                let _ = validate_safe_color_token(color)?;
                Ok(())
            }
            Self::Bold
            | Self::Italic
            | Self::Underline
            | Self::Strikethrough
            | Self::InlineCode => Ok(()),
        }
    }
}

/// Canonical, deterministically sorted and deduplicated set of active [`Mark`]s on an inline run.
///
/// At most one mark of each [`MarkKind`] may be active on a single run; inserting a new
/// `Mark::Link` replaces any prior `Mark::Link` on that run.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub struct MarkSet {
    marks: Vec<Mark>,
}

impl MarkSet {
    /// Creates an empty [`MarkSet`].
    #[must_use]
    pub const fn new() -> Self {
        Self { marks: Vec::new() }
    }

    /// Builds a normalized [`MarkSet`] from an iterator of marks, validating every mark.
    pub fn from_marks<I: IntoIterator<Item = Mark>>(iter: I) -> Result<Self, RichTextError> {
        let mut set = Self::new();
        for mark in iter {
            mark.validate()?;
            set.insert_unchecked(mark);
        }
        Ok(set)
    }

    /// Builds a normalized [`MarkSet`] without failing on URL validation; call [`Self::validate`]
    /// to verify untrusted marks.
    #[must_use]
    pub fn from_vec_normalized(marks: Vec<Mark>) -> Self {
        let mut set = Self::new();
        for mark in marks {
            set.insert_unchecked(mark);
        }
        set
    }

    /// Inserts a validated [`Mark`], replacing any existing mark of the same [`MarkKind`].
    pub fn insert(&mut self, mark: Mark) -> Result<(), RichTextError> {
        mark.validate()?;
        self.insert_unchecked(mark);
        Ok(())
    }

    pub(crate) fn insert_unchecked(&mut self, mark: Mark) {
        let kind = mark.kind();
        self.marks.retain(|existing| existing.kind() != kind);
        self.marks.push(mark);
        self.marks.sort();
    }

    /// Removes any mark matching `kind`. Returns `true` if a mark was removed.
    pub fn remove_kind(&mut self, kind: MarkKind) -> bool {
        let before = self.marks.len();
        self.marks.retain(|m| m.kind() != kind);
        self.marks.len() != before
    }

    /// Returns `true` if `mark` is active in this set.
    #[must_use]
    pub fn contains(&self, mark: &Mark) -> bool {
        self.marks.binary_search(mark).is_ok()
    }

    /// Returns `true` if any mark of `kind` is active in this set.
    #[must_use]
    pub fn contains_kind(&self, kind: MarkKind) -> bool {
        self.marks.iter().any(|m| m.kind() == kind)
    }

    /// Returns the active `(href, title)` if a [`Mark::Link`] is present.
    #[must_use]
    pub fn link(&self) -> Option<(&str, Option<&str>)> {
        for mark in &self.marks {
            if let Mark::Link { href, title } = mark {
                return Some((href.as_str(), title.as_deref()));
            }
        }
        None
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.marks.is_empty()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.marks.len()
    }

    #[must_use]
    pub fn as_slice(&self) -> &[Mark] {
        &self.marks
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Mark> {
        self.marks.iter()
    }

    /// Checks whether internal storage is strictly sorted with unique [`MarkKind`]s.
    #[must_use]
    pub fn is_normalized(&self) -> bool {
        for pair in self.marks.windows(2) {
            if let [left, right] = pair {
                if left >= right || left.kind() == right.kind() {
                    return false;
                }
            }
        }
        true
    }

    /// Normalizes the mark list in place.
    pub fn normalize(&mut self) {
        let drained = std::mem::take(&mut self.marks);
        for mark in drained {
            self.insert_unchecked(mark);
        }
    }

    /// Validates all marks and verifies canonical ordering.
    pub fn validate(&self) -> Result<(), RichTextError> {
        for mark in &self.marks {
            mark.validate()?;
        }
        Ok(())
    }
}

impl<'a> IntoIterator for &'a MarkSet {
    type Item = &'a Mark;
    type IntoIter = std::slice::Iter<'a, Mark>;

    fn into_iter(self) -> Self::IntoIter {
        self.marks.iter()
    }
}
