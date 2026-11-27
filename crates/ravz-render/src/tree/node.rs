//! Structurally shared `RenderTree` and `BlockNode` model with iterative `Drop` (`§6.1`, `ADR R07`).

use std::fmt;
use std::sync::Arc;

use ravz_doc::richtext::InlineAttrs;
use ravz_doc::BlockId;
use ravz_editor::EditorMode;

use crate::config::{LinkClassification, OffsetUnit, ThemeMode};
use crate::derive::{DerivedTableGrid, Marker, TablePos};
use crate::ports::a11y::Semantics;
use crate::session::RenderEpoch;
use crate::style::{BlockRole, StyleSet, TOKEN_CONTRACT_VERSION};
use crate::views::{
    Attrs, ChildrenLayoutHint, IslandDescriptor, PlaceholderDescriptor, ViewClass,
};

/// Shared, immutable handle to a [`BlockNode`] (`ADR R07` structural sharing).
///
/// Unchanged subtrees share `Arc` pointers across epochs (`O(1)` clone, `Send + Sync`).
pub type BlockNodeHandle = Arc<BlockNode>;

const _: fn() = || {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<RenderTree>();
    assert_send_sync::<BlockNodeHandle>();
};

/// Fixed slot discriminator for deterministic derived helper identifiers (`REN-003`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RenderSlot {
    Marker,
    TableRow(u32),
    TableCell { row: u32, col: u32 },
}

/// Deterministic identifier for every primary block or derived helper node in [`RenderTree`] (`REN-003`).
///
/// Identity depends exclusively on `BlockId` (and fixed `RenderSlot`), never on sibling index or text.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RenderId {
    Block(BlockId),
    Derived { block_id: BlockId, slot: RenderSlot },
}

impl fmt::Display for RenderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Block(id) => write!(f, "b:{id}"),
            Self::Derived {
                block_id,
                slot: RenderSlot::Marker,
            } => write!(f, "b:{block_id}:marker"),
            Self::Derived {
                block_id,
                slot: RenderSlot::TableRow(r),
            } => write!(f, "b:{block_id}:row:{r}"),
            Self::Derived {
                block_id,
                slot: RenderSlot::TableCell { row, col },
            } => write!(f, "b:{block_id}:cell:{row}:{col}"),
        }
    }
}

/// Classified link metadata attached to a [`Run`] (`REN-015`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LinkRef {
    pub href: String,
    pub title: Option<String>,
    pub classification: LinkClassification,
}

/// Inline atom metadata attached to an atomic [`Run`] (`\u{FFFC}` = 3 UTF-8 bytes / 1 UTF-16 unit).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AtomRef {
    pub kind: String,
    pub is_known: bool,
    pub label: String,
    pub attrs: InlineAttrs,
}

/// Canonical inline run inside `Content::Rich` (`REN-007`, `REN-008`).
///
/// `text` uses `Arc<str>` so large text runs share immutable backing storage without per-epoch string
/// copies (`ADR R07`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Run {
    pub text: Arc<str>,
    pub styles: StyleSet,
    pub link: Option<LinkRef>,
    pub atom: Option<AtomRef>,
    pub is_hard_break: bool,
}

impl Run {
    #[must_use]
    pub fn plain_text_segment(text: impl Into<Arc<str>>) -> Self {
        Self {
            text: text.into(),
            styles: StyleSet::new(),
            link: None,
            atom: None,
            is_hard_break: false,
        }
    }

    #[must_use]
    pub fn can_merge_with(&self, next: &Self) -> bool {
        !self.is_hard_break
            && !next.is_hard_break
            && self.atom.is_none()
            && next.atom.is_none()
            && self.styles == next.styles
            && self.link == next.link
    }
}

/// Inline content payload of a [`BlockNode`] (`§6.1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Content {
    None,
    Plain(Arc<str>),
    Rich(Vec<Run>),
}

impl Content {
    /// Extracts the lossless canonical UTF-8 text projection (`REN-008`).
    #[must_use]
    pub fn to_canonical_text(&self) -> String {
        match self {
            Self::None => String::new(),
            Self::Plain(s) => (**s).to_owned(),
            Self::Rich(runs) => {
                let cap: usize = runs.iter().map(|r| r.text.len()).sum();
                let mut out = String::with_capacity(cap);
                for run in runs {
                    out.push_str(&run.text);
                }
                out
            }
        }
    }

    #[must_use]
    pub fn len_utf8(&self) -> usize {
        match self {
            Self::None => 0,
            Self::Plain(s) => s.len(),
            Self::Rich(runs) => runs.iter().map(|r| r.text.len()).sum(),
        }
    }

    /// Checks `REN-007`: no empty runs, adjacent mergeable text runs merged, styles canonical.
    #[must_use]
    pub fn is_canonical(&self) -> bool {
        match self {
            Self::None | Self::Plain(_) => true,
            Self::Rich(runs) => {
                for (i, r) in runs.iter().enumerate() {
                    if r.text.is_empty() || !r.styles.is_canonical() {
                        return false;
                    }
                    if let Some(next) = runs.get(i + 1) {
                        if r.can_merge_with(next) {
                            return false;
                        }
                    }
                }
                true
            }
        }
    }
}

/// Active IME composition annotation delivered as context data (`§8.5`, never suppresses patches).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CompositionAnnotation {
    pub block_id: BlockId,
    pub range_start: u32,
    pub range_end: u32,
    pub composing_text: String,
    pub unit: OffsetUnit,
}

/// Tree-level context carried alongside [`RenderTree`] (`§6.1`, `§8.5`, `§9.8`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TreeContext {
    pub theme_mode: ThemeMode,
    pub token_contract_version: u32,
    pub editor_mode: EditorMode,
    pub editable: bool,
    pub offset_unit: OffsetUnit,
    pub view_registry_fingerprint: String,
    pub composition: Option<CompositionAnnotation>,
}

impl Default for TreeContext {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Light,
            token_contract_version: TOKEN_CONTRACT_VERSION,
            editor_mode: EditorMode::Editable,
            editable: true,
            offset_unit: OffsetUnit::Utf16,
            view_registry_fingerprint: String::new(),
            composition: None,
        }
    }
}

/// Platform-neutral render node representing one document block (`§6.1`).
///
/// Implements an **iterative `Drop`** (`§16.4` rule 2) so dropping arbitrarily deep trees never
/// overflows small OS/WASM thread stacks.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BlockNode {
    pub id: BlockId,
    pub kind: String,
    pub class: ViewClass,
    pub role: BlockRole,
    pub children_layout: ChildrenLayoutHint,
    pub nesting_depth: u16,
    pub attrs: Attrs,
    pub content: Content,
    pub marker: Option<Marker>,
    pub table: Option<TablePos>,
    pub table_grid: Option<DerivedTableGrid>,
    pub island: Option<IslandDescriptor>,
    pub placeholder: Option<PlaceholderDescriptor>,
    pub semantics: Semantics,
    pub editable: bool,
    pub children: Vec<BlockNodeHandle>,
}

impl Drop for BlockNode {
    fn drop(&mut self) {
        if self.children.is_empty() {
            return;
        }
        let mut stack: Vec<BlockNodeHandle> = std::mem::take(&mut self.children);
        while let Some(handle) = stack.pop() {
            if let Ok(mut owned) = Arc::try_unwrap(handle) {
                if !owned.children.is_empty() {
                    stack.append(&mut owned.children);
                }
                // `owned.children` is now empty, so dropping `owned` at end of scope uses O(1) stack!
            }
        }
    }
}

/// Complete platform-neutral render tree at a specific [`RenderEpoch`] (`§6.1`).
///
/// Contains **zero** embedded selections, transient decorations, pixel heights, or resolved colors.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RenderTree {
    pub epoch: RenderEpoch,
    pub root: Vec<BlockNodeHandle>,
    pub context: TreeContext,
}

impl RenderTree {
    /// Iterative pre-order walk yielding every `&BlockNode` in document order (`REN-002`).
    #[must_use]
    pub fn preorder_nodes(&self) -> Vec<&BlockNode> {
        let mut out = Vec::new();
        let mut stack: Vec<&BlockNode> = self.root.iter().rev().map(Arc::as_ref).collect();
        while let Some(node) = stack.pop() {
            out.push(node);
            for child in node.children.iter().rev() {
                stack.push(child.as_ref());
            }
        }
        out
    }

    #[must_use]
    pub fn node_count(&self) -> usize {
        self.preorder_nodes().len()
    }

    /// Iterative lookup of a [`BlockNodeHandle`] by [`BlockId`].
    #[must_use]
    pub fn find_block(&self, target: BlockId) -> Option<&BlockNodeHandle> {
        let mut stack: Vec<&BlockNodeHandle> = self.root.iter().rev().collect();
        while let Some(handle) = stack.pop() {
            if handle.id == target {
                return Some(handle);
            }
            for child in handle.children.iter().rev() {
                stack.push(child);
            }
        }
        None
    }

    /// Collects all unique [`RenderId`]s (block nodes + derived marker/table slot nodes) in pre-order (`REN-003`).
    #[must_use]
    pub fn all_render_ids(&self) -> Vec<RenderId> {
        let mut ids = Vec::new();
        for node in self.preorder_nodes() {
            ids.push(RenderId::Block(node.id));
            if node.marker.is_some() {
                ids.push(RenderId::Derived {
                    block_id: node.id,
                    slot: RenderSlot::Marker,
                });
            }
            if let Some(grid) = &node.table_grid {
                for row in &grid.rows {
                    ids.push(RenderId::Derived {
                        block_id: node.id,
                        slot: RenderSlot::TableRow(row.row_index),
                    });
                    for cell in &row.cells {
                        ids.push(RenderId::Derived {
                            block_id: node.id,
                            slot: RenderSlot::TableCell {
                                row: row.row_index,
                                col: cell.pos.col_index,
                            },
                        });
                    }
                }
            }
        }
        ids
    }
}

impl Drop for RenderTree {
    fn drop(&mut self) {
        if self.root.is_empty() {
            return;
        }
        let mut stack: Vec<BlockNodeHandle> = std::mem::take(&mut self.root);
        while let Some(handle) = stack.pop() {
            if let Ok(mut owned) = Arc::try_unwrap(handle) {
                if !owned.children.is_empty() {
                    stack.append(&mut owned.children);
                }
            }
        }
    }
}
