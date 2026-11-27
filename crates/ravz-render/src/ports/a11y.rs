//! Platform-neutral accessibility semantics (`§11`, `ADR R05`, `REN-006`).

use ravz_doc::{Block, PropertyValue};

use crate::derive::{DerivedTableGrid, ListItemDerived, TablePos};
use crate::style::DecorationRole;
use crate::views::{AttrKey, AttrValue, Attrs, ViewClass, ViewSpec};

/// Closed accessibility semantic role vocabulary (`contracts/a11y/semantics.json`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum A11yRole {
    Document,
    Paragraph,
    Heading,
    ListItem,
    CheckboxItem,
    Disclosure,
    Blockquote,
    Note,
    CodeBlock,
    Separator,
    Image,
    Attachment,
    Bookmark,
    Table,
    Row,
    Cell,
    ColumnHeader,
    RowHeader,
    Link,
    Island,
    Group,
    Unsupported,
    DecorativeHidden,
}

impl A11yRole {
    pub const ALL: &[Self] = &[
        Self::Document,
        Self::Paragraph,
        Self::Heading,
        Self::ListItem,
        Self::CheckboxItem,
        Self::Disclosure,
        Self::Blockquote,
        Self::Note,
        Self::CodeBlock,
        Self::Separator,
        Self::Image,
        Self::Attachment,
        Self::Bookmark,
        Self::Table,
        Self::Row,
        Self::Cell,
        Self::ColumnHeader,
        Self::RowHeader,
        Self::Link,
        Self::Island,
        Self::Group,
        Self::Unsupported,
        Self::DecorativeHidden,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Paragraph => "paragraph",
            Self::Heading => "heading",
            Self::ListItem => "listItem",
            Self::CheckboxItem => "checkboxItem",
            Self::Disclosure => "disclosure",
            Self::Blockquote => "blockquote",
            Self::Note => "note",
            Self::CodeBlock => "codeBlock",
            Self::Separator => "separator",
            Self::Image => "image",
            Self::Attachment => "attachment",
            Self::Bookmark => "bookmark",
            Self::Table => "table",
            Self::Row => "row",
            Self::Cell => "cell",
            Self::ColumnHeader => "columnHeader",
            Self::RowHeader => "rowHeader",
            Self::Link => "link",
            Self::Island => "island",
            Self::Group => "group",
            Self::Unsupported => "unsupported",
            Self::DecorativeHidden => "decorativeHidden",
        }
    }
}

/// Logical writing direction hint carried on [`Semantics`] (`§7.6`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub enum DirectionHint {
    #[default]
    Auto,
    Ltr,
    Rtl,
}

impl DirectionHint {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Ltr => "ltr",
            Self::Rtl => "rtl",
        }
    }
}

/// Assistive-technology actions exposed on a node (`§11.2`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum A11yAction {
    ToggleCheckbox,
    ExpandCollapse,
    ActivateLink,
    ActivateIsland,
    FocusNode,
}

impl A11yAction {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ToggleCheckbox => "toggleCheckbox",
            Self::ExpandCollapse => "expandCollapse",
            Self::ActivateLink => "activateLink",
            Self::ActivateIsland => "activateIsland",
            Self::FocusNode => "focusNode",
        }
    }
}

/// Semantic state flags carried on [`Semantics`] (`§11.2`, `REN-006`).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct A11yState {
    pub checked: Option<bool>,
    pub expanded: Option<bool>,
    pub read_only: bool,
    pub selected: bool,
    pub disabled: bool,
}

/// Table coordinate metadata exposed inside [`Semantics`] (`§11.2`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct A11yTableSemantics {
    pub row_index: Option<u32>,
    pub col_index: Option<u32>,
    pub row_count: u32,
    pub col_count: u32,
    pub row_span: u32,
    pub col_span: u32,
}

/// Complete platform-neutral accessibility semantics for one render node (`§11.2`, `ADR R05`).
///
/// Normative reading order: **document pre-order** (`RenderTree::root` depth-first traversal).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Semantics {
    pub role: A11yRole,
    pub name: Option<String>,
    pub description: Option<String>,
    pub state: A11yState,
    pub level: Option<u16>,
    pub pos_in_set: Option<u32>,
    pub set_size: Option<u32>,
    pub table: Option<A11yTableSemantics>,
    pub direction: DirectionHint,
    pub language: Option<String>,
    pub actions: Vec<A11yAction>,
}

/// Accessibility exposure policy for transient decorations (`§8.2`, `§11.5`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DecorationA11yPolicy {
    /// Hidden from assistive technology (default for remote cursors, remote selections, and passive search matches).
    Hidden,
    /// Exposed with a bounded plain-text semantic hint (default for diagnostics and active search match).
    Described { hint: String },
}

impl DecorationA11yPolicy {
    #[must_use]
    pub fn default_for_role(role: &DecorationRole, explicit_hint: Option<&str>) -> Self {
        if let Some(h) = explicit_hint {
            if !h.trim().is_empty() {
                return Self::Described {
                    hint: truncate_str(h, 256),
                };
            }
        }
        match role {
            DecorationRole::SearchActiveMatch => Self::Described {
                hint: "active search match".to_owned(),
            },
            DecorationRole::DiagnosticError => Self::Described {
                hint: "diagnostic error".to_owned(),
            },
            DecorationRole::DiagnosticWarning => Self::Described {
                hint: "diagnostic warning".to_owned(),
            },
            DecorationRole::DiagnosticInfo => Self::Described {
                hint: "diagnostic information".to_owned(),
            },
            DecorationRole::SearchMatch
            | DecorationRole::RemoteCursor
            | DecorationRole::RemoteSelection
            | DecorationRole::CustomNamespaced(_) => Self::Hidden,
        }
    }
}

/// Derives [`Semantics`] for a registered block view (`REN-006`).
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn derive_block_semantics(
    block: &Block,
    spec: &ViewSpec,
    attrs: &Attrs,
    nesting_depth: u16,
    list_derived: Option<ListItemDerived>,
    container_table_pos: Option<TablePos>,
    matrix_grid: Option<&DerivedTableGrid>,
    toggle_override: Option<bool>,
    editable: bool,
    island_label: Option<&str>,
) -> Semantics {
    let mut role = spec.semantics_role;
    if let Some(tp) = container_table_pos {
        if role == A11yRole::Cell {
            if tp.is_header_row {
                role = A11yRole::ColumnHeader;
            } else if tp.is_header_col {
                role = A11yRole::RowHeader;
            }
        }
    }

    let name = island_label
        .map(|s| truncate_str(s, 1_024))
        .or_else(|| spec.name_attr.and_then(|k| extract_attr_text(attrs, k)));
    let description = spec
        .description_attr
        .and_then(|k| extract_attr_text(attrs, k));

    let checked = if role == A11yRole::CheckboxItem {
        Some(match attrs.get(&AttrKey::Checked) {
            Some(AttrValue::Bool(b)) => *b,
            _ => false,
        })
    } else {
        None
    };

    let expanded = if role == A11yRole::Disclosure {
        let collapsed_default = match attrs.get(&AttrKey::Collapsed) {
            Some(AttrValue::Bool(b)) => *b,
            _ => false,
        };
        Some(toggle_override.unwrap_or(!collapsed_default))
    } else {
        None
    };

    let level = if role == A11yRole::Heading {
        let h = match attrs.get(&AttrKey::HeadingLevel) {
            Some(AttrValue::Int(n)) => u16::try_from((*n).clamp(1, 6)).unwrap_or(1),
            _ => 1,
        };
        Some(h)
    } else if nesting_depth > 1 || list_derived.is_some() {
        Some(nesting_depth)
    } else {
        None
    };

    let (pos_in_set, set_size) = match list_derived {
        Some(ld) => (Some(ld.pos_in_set), Some(ld.set_size)),
        None => (None, None),
    };

    let table = if let Some(grid) = matrix_grid {
        Some(A11yTableSemantics {
            row_index: None,
            col_index: None,
            row_count: grid.row_count,
            col_count: grid.col_count,
            row_span: 1,
            col_span: 1,
        })
    } else {
        container_table_pos.map(|tp| A11yTableSemantics {
            row_index: Some(tp.row_index),
            col_index: if role == A11yRole::Row {
                None
            } else {
                Some(tp.col_index)
            },
            row_count: tp.row_count,
            col_count: tp.col_count,
            row_span: tp.row_span,
            col_span: tp.col_span,
        })
    };

    let (direction, language) = extract_dir_and_lang(block);

    let mut actions = Vec::new();
    if role == A11yRole::CheckboxItem && editable {
        actions.push(A11yAction::ToggleCheckbox);
    }
    if role == A11yRole::Disclosure {
        actions.push(A11yAction::ExpandCollapse);
    }
    if role == A11yRole::Bookmark {
        if let Some(AttrValue::ClassifiedUrl { safety, .. }) = attrs.get(&AttrKey::Uri) {
            if !safety.is_inert() {
                actions.push(A11yAction::ActivateLink);
            }
        }
    }
    if spec.view_class == ViewClass::Island {
        if let Some(isl) = &spec.island {
            if isl.interaction.focusable {
                actions.push(A11yAction::FocusNode);
                actions.push(A11yAction::ActivateIsland);
            }
        }
    }
    actions.sort();
    actions.dedup();

    Semantics {
        role,
        name,
        description,
        state: A11yState {
            checked,
            expanded,
            read_only: !editable,
            selected: false,
            disabled: false,
        },
        level,
        pos_in_set,
        set_size,
        table,
        direction,
        language,
        actions,
    }
}

/// Derives [`Semantics`] for an unknown/placeholder block (`§10.4`, `REN-006`, `REN-009`).
#[must_use]
pub fn derive_placeholder_semantics(
    block: &Block,
    bounded_kind_label: &str,
    nesting_depth: u16,
) -> Semantics {
    let (direction, language) = extract_dir_and_lang(block);
    Semantics {
        role: A11yRole::Unsupported,
        name: Some(format!("Unsupported block ({bounded_kind_label})")),
        description: None,
        state: A11yState {
            checked: None,
            expanded: None,
            read_only: true,
            selected: false,
            disabled: false,
        },
        level: if nesting_depth > 1 {
            Some(nesting_depth)
        } else {
            None
        },
        pos_in_set: None,
        set_size: None,
        table: None,
        direction,
        language,
        actions: vec![A11yAction::FocusNode],
    }
}

fn extract_attr_text(attrs: &Attrs, key: AttrKey) -> Option<String> {
    match attrs.get(&key) {
        Some(AttrValue::BoundedText(s) | AttrValue::Enum(s) | AttrValue::AssetRef(s)) => {
            Some(s.clone())
        }
        _ => None,
    }
}

fn extract_dir_and_lang(block: &Block) -> (DirectionHint, Option<String>) {
    let dir = match block.properties.get("dir") {
        Some(PropertyValue::String(s)) if s.eq_ignore_ascii_case("rtl") => DirectionHint::Rtl,
        Some(PropertyValue::String(s)) if s.eq_ignore_ascii_case("ltr") => DirectionHint::Ltr,
        _ => DirectionHint::Auto,
    };
    let lang = match block.properties.get("lang") {
        Some(PropertyValue::String(s)) if !s.trim().is_empty() && s.len() <= 35 => {
            Some(s.clone())
        }
        _ => None,
    };
    (dir, lang)
}

fn truncate_str(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_owned()
}
