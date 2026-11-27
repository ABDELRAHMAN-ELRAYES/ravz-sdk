//! Closed block, inline, and decoration style-role vocabularies (`REN-012`, `ADR R08`).

use ravz_doc::richtext::{Mark, MarkSet};

/// Closed block-level style roles (`contracts/style/roles.json`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum BlockRole {
    Paragraph,
    Heading1,
    Heading2,
    Heading3,
    BulletListItem,
    NumberedListItem,
    TodoItem,
    Quote,
    Callout,
    Toggle,
    Divider,
    Image,
    File,
    CodeBlock,
    Bookmark,
    Table,
    TableRow,
    TableCell,
    Island,
    UnsupportedPlaceholder,
    GenericBlock,
}

impl BlockRole {
    pub const ALL: &[Self] = &[
        Self::Paragraph,
        Self::Heading1,
        Self::Heading2,
        Self::Heading3,
        Self::BulletListItem,
        Self::NumberedListItem,
        Self::TodoItem,
        Self::Quote,
        Self::Callout,
        Self::Toggle,
        Self::Divider,
        Self::Image,
        Self::File,
        Self::CodeBlock,
        Self::Bookmark,
        Self::Table,
        Self::TableRow,
        Self::TableCell,
        Self::Island,
        Self::UnsupportedPlaceholder,
        Self::GenericBlock,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Paragraph => "block.paragraph",
            Self::Heading1 => "block.heading.1",
            Self::Heading2 => "block.heading.2",
            Self::Heading3 => "block.heading.3",
            Self::BulletListItem => "block.list.bullet",
            Self::NumberedListItem => "block.list.numbered",
            Self::TodoItem => "block.list.todo",
            Self::Quote => "block.quote",
            Self::Callout => "block.callout",
            Self::Toggle => "block.toggle",
            Self::Divider => "block.divider",
            Self::Image => "block.image",
            Self::File => "block.file",
            Self::CodeBlock => "block.code",
            Self::Bookmark => "block.bookmark",
            Self::Table => "block.table",
            Self::TableRow => "block.table.row",
            Self::TableCell => "block.table.cell",
            Self::Island => "block.island",
            Self::UnsupportedPlaceholder => "block.unsupported",
            Self::GenericBlock => "block.generic",
        }
    }

    #[must_use]
    pub fn from_wire_str(raw: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|r| r.as_str() == raw)
    }
}

/// Closed inline mark style roles (`contracts/style/roles.json`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum InlineRole {
    Bold,
    Italic,
    Underline,
    Strikethrough,
    InlineCode,
    Link,
    TextColor,
    Highlight,
    UnknownMark,
}

impl InlineRole {
    pub const ALL: &[Self] = &[
        Self::Bold,
        Self::Italic,
        Self::Underline,
        Self::Strikethrough,
        Self::InlineCode,
        Self::Link,
        Self::TextColor,
        Self::Highlight,
        Self::UnknownMark,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bold => "inline.bold",
            Self::Italic => "inline.italic",
            Self::Underline => "inline.underline",
            Self::Strikethrough => "inline.strikethrough",
            Self::InlineCode => "inline.code",
            Self::Link => "inline.link",
            Self::TextColor => "inline.textColor",
            Self::Highlight => "inline.highlight",
            Self::UnknownMark => "inline.unknown",
        }
    }
}

/// Closed decoration style roles (`contracts/style/roles.json`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DecorationRole {
    SearchMatch,
    SearchActiveMatch,
    DiagnosticError,
    DiagnosticWarning,
    DiagnosticInfo,
    RemoteCursor,
    RemoteSelection,
    /// Validated `<namespace>.<name>` extension decoration role (`decoration.ext`).
    CustomNamespaced(String),
}

impl DecorationRole {
    #[must_use]
    pub fn role_key(&self) -> &str {
        match self {
            Self::SearchMatch => "decoration.search.match",
            Self::SearchActiveMatch => "decoration.search.active",
            Self::DiagnosticError => "decoration.diagnostic.error",
            Self::DiagnosticWarning => "decoration.diagnostic.warning",
            Self::DiagnosticInfo => "decoration.diagnostic.info",
            Self::RemoteCursor => "decoration.remote.cursor",
            Self::RemoteSelection => "decoration.remote.selection",
            Self::CustomNamespaced(_) => "decoration.ext",
        }
    }

    #[must_use]
    pub fn custom_key(&self) -> Option<&str> {
        match self {
            Self::CustomNamespaced(k) => Some(k.as_str()),
            _ => None,
        }
    }

    /// Maps an editor decoration `kind` string into a closed [`DecorationRole`].
    #[must_use]
    pub fn from_decoration_kind(kind: &str) -> Self {
        match kind {
            "search.match" | "decoration.search.match" => Self::SearchMatch,
            "search.active" | "decoration.search.active" => Self::SearchActiveMatch,
            "diagnostic.error" | "decoration.diagnostic.error" => Self::DiagnosticError,
            "diagnostic.warning" | "decoration.diagnostic.warning" => Self::DiagnosticWarning,
            "diagnostic.info" | "decoration.diagnostic.info" => Self::DiagnosticInfo,
            "presence.cursor" | "remote.cursor" | "decoration.remote.cursor" => Self::RemoteCursor,
            "presence.selection" | "remote.selection" | "decoration.remote.selection" => {
                Self::RemoteSelection
            }
            other => {
                let sanitized = if is_safe_namespaced_key(other) {
                    other.to_owned()
                } else {
                    "ext.unknown".to_owned()
                };
                Self::CustomNamespaced(sanitized)
            }
        }
    }
}

fn is_safe_namespaced_key(s: &str) -> bool {
    if s.is_empty() || s.len() > 64 {
        return false;
    }
    let Some((ns, name)) = s.split_once('.') else {
        return false;
    };
    !ns.is_empty()
        && !name.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

/// Canonical inline style reference attached to a [`crate::tree::Run`] (`REN-007`, `REN-012`).
///
/// Variant declaration order matches [`ravz_doc::richtext::MarkKind`] canonical sort order.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum StyleRef {
    Bold,
    Italic,
    Underline,
    Strikethrough,
    InlineCode,
    Link,
    TextColor { color_token: String },
    Highlight { color_token: String },
    UnknownMark { key: String },
}

impl StyleRef {
    #[must_use]
    pub const fn role(&self) -> InlineRole {
        match self {
            Self::Bold => InlineRole::Bold,
            Self::Italic => InlineRole::Italic,
            Self::Underline => InlineRole::Underline,
            Self::Strikethrough => InlineRole::Strikethrough,
            Self::InlineCode => InlineRole::InlineCode,
            Self::Link => InlineRole::Link,
            Self::TextColor { .. } => InlineRole::TextColor,
            Self::Highlight { .. } => InlineRole::Highlight,
            Self::UnknownMark { .. } => InlineRole::UnknownMark,
        }
    }

    #[must_use]
    pub fn from_doc_mark(mark: &Mark) -> Self {
        match mark {
            Mark::Bold => Self::Bold,
            Mark::Italic => Self::Italic,
            Mark::Underline => Self::Underline,
            Mark::Strikethrough => Self::Strikethrough,
            Mark::InlineCode => Self::InlineCode,
            Mark::Link { .. } => Self::Link,
            Mark::TextColor { color } => Self::TextColor {
                color_token: color.clone(),
            },
            Mark::Highlight { color } => Self::Highlight {
                color_token: color.clone(),
            },
        }
    }
}

/// Canonically sorted, deduplicated set of [`StyleRef`]s on an inline run (`REN-007`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub struct StyleSet {
    items: Vec<StyleRef>,
}

impl StyleSet {
    #[must_use]
    pub const fn new() -> Self {
        Self { items: Vec::new() }
    }

    #[must_use]
    pub fn from_mark_set(marks: &MarkSet) -> Self {
        let mut items: Vec<StyleRef> = marks.iter().map(StyleRef::from_doc_mark).collect();
        items.sort();
        items.dedup_by(|a, b| a.role() == b.role() && a == b);
        Self { items }
    }

    #[must_use]
    pub fn from_vec_canonical(mut items: Vec<StyleRef>) -> Self {
        items.sort();
        items.dedup();
        Self { items }
    }

    pub fn insert(&mut self, style: StyleRef) {
        let role = style.role();
        if role != InlineRole::UnknownMark {
            self.items.retain(|existing| existing.role() != role);
        } else {
            self.items.retain(|existing| existing != &style);
        }
        self.items.push(style);
        self.items.sort();
    }

    pub fn remove_role(&mut self, role: InlineRole) {
        self.items.retain(|existing| existing.role() != role);
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    #[must_use]
    pub fn as_slice(&self) -> &[StyleRef] {
        &self.items
    }

    #[must_use]
    pub fn is_canonical(&self) -> bool {
        self.items.windows(2).all(|w| {
            let a = &w[0];
            let b = &w[1];
            a < b && (a.role() != b.role() || a.role() == InlineRole::UnknownMark)
        })
    }
}

/// Contract metadata row for a single style role (`contracts/style/roles.json` parity).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RoleSpec {
    pub key: &'static str,
    pub category: &'static str,
    pub text_color_token: &'static str,
    pub surface_token: &'static str,
    pub border_token: Option<&'static str>,
    pub font_family_token: &'static str,
    pub font_size_token: &'static str,
    pub line_height_token: &'static str,
    pub spacing_token: &'static str,
    pub radius_token: Option<&'static str>,
    pub fallback_role: Option<&'static str>,
    /// Non-style semantic state carrier (`REN-006`: state is never carried by style alone).
    pub non_style_state_carrier: &'static str,
}

/// Authoritative role specification table mirrored 1-to-1 in `contracts/style/roles.json`.
pub const ALL_ROLE_SPECS: &[RoleSpec] = &[
    // Block roles (21)
    RoleSpec {
        key: "block.paragraph",
        category: "block",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "blockGap",
        radius_token: None,
        fallback_role: Some("block.generic"),
        non_style_state_carrier: "semantics.role=paragraph",
    },
    RoleSpec {
        key: "block.heading.1",
        category: "block",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "heading1FontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "blockGap",
        radius_token: None,
        fallback_role: Some("block.paragraph"),
        non_style_state_carrier: "semantics.role=heading;semantics.level=1",
    },
    RoleSpec {
        key: "block.heading.2",
        category: "block",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "heading2FontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "blockGap",
        radius_token: None,
        fallback_role: Some("block.paragraph"),
        non_style_state_carrier: "semantics.role=heading;semantics.level=2",
    },
    RoleSpec {
        key: "block.heading.3",
        category: "block",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "heading3FontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "blockGap",
        radius_token: None,
        fallback_role: Some("block.paragraph"),
        non_style_state_carrier: "semantics.role=heading;semantics.level=3",
    },
    RoleSpec {
        key: "block.list.bullet",
        category: "block",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "indentStep",
        radius_token: None,
        fallback_role: Some("block.paragraph"),
        non_style_state_carrier: "semantics.role=listItem;marker.family=bullet",
    },
    RoleSpec {
        key: "block.list.numbered",
        category: "block",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "indentStep",
        radius_token: None,
        fallback_role: Some("block.paragraph"),
        non_style_state_carrier: "semantics.role=listItem;marker.ordinal;semantics.posInSet",
    },
    RoleSpec {
        key: "block.list.todo",
        category: "block",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "indentStep",
        radius_token: None,
        fallback_role: Some("block.list.bullet"),
        non_style_state_carrier: "semantics.role=checkboxItem;semantics.state.checked",
    },
    RoleSpec {
        key: "block.quote",
        category: "block",
        text_color_token: "textMuted",
        surface_token: "surface",
        border_token: Some("borderSubtle"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "indentStep",
        radius_token: None,
        fallback_role: Some("block.generic"),
        non_style_state_carrier: "semantics.role=blockquote",
    },
    RoleSpec {
        key: "block.callout",
        category: "block",
        text_color_token: "textPrimary",
        surface_token: "surfaceMuted",
        border_token: Some("borderSubtle"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "blockGap",
        radius_token: Some("surfaceRadius"),
        fallback_role: Some("block.generic"),
        non_style_state_carrier: "semantics.role=note;attrs.calloutTone",
    },
    RoleSpec {
        key: "block.toggle",
        category: "block",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "indentStep",
        radius_token: None,
        fallback_role: Some("block.generic"),
        non_style_state_carrier: "semantics.role=disclosure;semantics.state.expanded",
    },
    RoleSpec {
        key: "block.divider",
        category: "block",
        text_color_token: "textMuted",
        surface_token: "surface",
        border_token: Some("borderSubtle"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "blockGap",
        radius_token: None,
        fallback_role: Some("block.generic"),
        non_style_state_carrier: "semantics.role=separator",
    },
    RoleSpec {
        key: "block.image",
        category: "block",
        text_color_token: "textMuted",
        surface_token: "surfaceMuted",
        border_token: Some("borderSubtle"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "blockGap",
        radius_token: Some("surfaceRadius"),
        fallback_role: Some("block.generic"),
        non_style_state_carrier: "semantics.role=image;semantics.name=attrs.altText",
    },
    RoleSpec {
        key: "block.file",
        category: "block",
        text_color_token: "textPrimary",
        surface_token: "surfaceMuted",
        border_token: Some("borderSubtle"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "blockGap",
        radius_token: Some("surfaceRadius"),
        fallback_role: Some("block.generic"),
        non_style_state_carrier: "semantics.role=attachment;semantics.name=attrs.fileName",
    },
    RoleSpec {
        key: "block.code",
        category: "block",
        text_color_token: "textPrimary",
        surface_token: "surfaceMuted",
        border_token: Some("borderSubtle"),
        font_family_token: "fontFamilyMono",
        font_size_token: "codeFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "blockGap",
        radius_token: Some("surfaceRadius"),
        fallback_role: Some("block.generic"),
        non_style_state_carrier: "semantics.role=codeBlock;attrs.codeLanguage",
    },
    RoleSpec {
        key: "block.bookmark",
        category: "block",
        text_color_token: "linkText",
        surface_token: "surfaceMuted",
        border_token: Some("borderSubtle"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "blockGap",
        radius_token: Some("surfaceRadius"),
        fallback_role: Some("block.generic"),
        non_style_state_carrier: "semantics.role=bookmark;attrs.uriSafety",
    },
    RoleSpec {
        key: "block.table",
        category: "block",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: Some("borderSubtle"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "blockGap",
        radius_token: None,
        fallback_role: Some("block.generic"),
        non_style_state_carrier: "semantics.role=table;semantics.tableDims",
    },
    RoleSpec {
        key: "block.table.row",
        category: "block",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: Some("borderSubtle"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: None,
        fallback_role: Some("block.generic"),
        non_style_state_carrier: "semantics.role=row;table.rowIndex",
    },
    RoleSpec {
        key: "block.table.cell",
        category: "block",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: Some("borderSubtle"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: None,
        fallback_role: Some("block.paragraph"),
        non_style_state_carrier: "semantics.role=cell|columnHeader;table.colIndex",
    },
    RoleSpec {
        key: "block.island",
        category: "block",
        text_color_token: "textPrimary",
        surface_token: "surfaceMuted",
        border_token: Some("borderSubtle"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "blockGap",
        radius_token: Some("surfaceRadius"),
        fallback_role: Some("block.unsupported"),
        non_style_state_carrier: "semantics.role=island;island.accessibleLabel",
    },
    RoleSpec {
        key: "block.unsupported",
        category: "block",
        text_color_token: "textMuted",
        surface_token: "surfaceMuted",
        border_token: Some("statusWarning"),
        font_family_token: "fontFamilyMono",
        font_size_token: "codeFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "blockGap",
        radius_token: Some("surfaceRadius"),
        fallback_role: Some("block.generic"),
        non_style_state_carrier: "semantics.role=unsupported;semantics.state.readOnly=true",
    },
    RoleSpec {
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
    },
    // Inline roles (9)
    RoleSpec {
        key: "inline.bold",
        category: "inline",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: None,
        fallback_role: None,
        non_style_state_carrier: "typographic-only-no-required-a11y-role",
    },
    RoleSpec {
        key: "inline.italic",
        category: "inline",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: None,
        fallback_role: None,
        non_style_state_carrier: "typographic-only-no-required-a11y-role",
    },
    RoleSpec {
        key: "inline.underline",
        category: "inline",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: None,
        fallback_role: None,
        non_style_state_carrier: "typographic-only-no-required-a11y-role",
    },
    RoleSpec {
        key: "inline.strikethrough",
        category: "inline",
        text_color_token: "textMuted",
        surface_token: "surface",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: None,
        fallback_role: None,
        non_style_state_carrier: "typographic-only-no-required-a11y-role",
    },
    RoleSpec {
        key: "inline.code",
        category: "inline",
        text_color_token: "textPrimary",
        surface_token: "surfaceMuted",
        border_token: Some("borderSubtle"),
        font_family_token: "fontFamilyMono",
        font_size_token: "codeFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: Some("inlineRadius"),
        fallback_role: None,
        non_style_state_carrier: "inline-semantics=code",
    },
    RoleSpec {
        key: "inline.link",
        category: "inline",
        text_color_token: "linkText",
        surface_token: "surface",
        border_token: Some("focusRing"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: None,
        fallback_role: None,
        non_style_state_carrier: "inline-semantics=link;link.classification",
    },
    RoleSpec {
        key: "inline.textColor",
        category: "inline",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: None,
        fallback_role: None,
        non_style_state_carrier: "typographic-only-color-token-carried",
    },
    RoleSpec {
        key: "inline.highlight",
        category: "inline",
        text_color_token: "textPrimary",
        surface_token: "searchMatchBg",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: Some("inlineRadius"),
        fallback_role: None,
        non_style_state_carrier: "typographic-only-highlight-token-carried",
    },
    RoleSpec {
        key: "inline.unknown",
        category: "inline",
        text_color_token: "textPrimary",
        surface_token: "surface",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: None,
        fallback_role: None,
        non_style_state_carrier: "opaque-unknown-mark-preserved",
    },
    // Decoration roles (8)
    RoleSpec {
        key: "decoration.search.match",
        category: "decoration",
        text_color_token: "textPrimary",
        surface_token: "searchMatchBg",
        border_token: None,
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: Some("inlineRadius"),
        fallback_role: Some("decoration.ext"),
        non_style_state_carrier: "a11yPolicy=hidden-by-default-or-hint(search-match)",
    },
    RoleSpec {
        key: "decoration.search.active",
        category: "decoration",
        text_color_token: "textPrimary",
        surface_token: "searchActiveBg",
        border_token: Some("focusRing"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: Some("inlineRadius"),
        fallback_role: Some("decoration.search.match"),
        non_style_state_carrier: "a11yPolicy=described(active-search-match)",
    },
    RoleSpec {
        key: "decoration.diagnostic.error",
        category: "decoration",
        text_color_token: "statusError",
        surface_token: "surface",
        border_token: Some("statusError"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: None,
        fallback_role: Some("decoration.ext"),
        non_style_state_carrier: "a11yPolicy=described(diagnostic-error)",
    },
    RoleSpec {
        key: "decoration.diagnostic.warning",
        category: "decoration",
        text_color_token: "statusWarning",
        surface_token: "surface",
        border_token: Some("statusWarning"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: None,
        fallback_role: Some("decoration.ext"),
        non_style_state_carrier: "a11yPolicy=described(diagnostic-warning)",
    },
    RoleSpec {
        key: "decoration.diagnostic.info",
        category: "decoration",
        text_color_token: "statusInfo",
        surface_token: "surface",
        border_token: Some("statusInfo"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: None,
        fallback_role: Some("decoration.ext"),
        non_style_state_carrier: "a11yPolicy=described(diagnostic-info)",
    },
    RoleSpec {
        key: "decoration.remote.cursor",
        category: "decoration",
        text_color_token: "remoteAccent",
        surface_token: "remoteAccent",
        border_token: Some("remoteAccent"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: None,
        fallback_role: Some("decoration.ext"),
        non_style_state_carrier: "a11yPolicy=hidden",
    },
    RoleSpec {
        key: "decoration.remote.selection",
        category: "decoration",
        text_color_token: "textPrimary",
        surface_token: "selection",
        border_token: Some("remoteAccent"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: None,
        fallback_role: Some("decoration.ext"),
        non_style_state_carrier: "a11yPolicy=hidden",
    },
    RoleSpec {
        key: "decoration.ext",
        category: "decoration",
        text_color_token: "textPrimary",
        surface_token: "surfaceMuted",
        border_token: Some("borderSubtle"),
        font_family_token: "fontFamilySans",
        font_size_token: "bodyFontSize",
        line_height_token: "bodyLineHeight",
        spacing_token: "inlinePad",
        radius_token: Some("inlineRadius"),
        fallback_role: None,
        non_style_state_carrier: "a11yPolicy=hidden-unless-described",
    },
];

/// Looks up a [`RoleSpec`] by role key.
#[must_use]
pub fn find_role_spec(key: &str) -> Option<&'static RoleSpec> {
    ALL_ROLE_SPECS.iter().find(|r| r.key == key)
}
