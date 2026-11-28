//! Platform-neutral selection projection (`SelectionView`) and lazy `fragments()` iterator
//! (`§8.4`, `REN-017`, `ADR R09`, `ADR R11`).

use std::collections::HashSet;

use ravz_doc::kernel::{Selection, SelectionDirection};
use ravz_doc::{codes, BlockId, Document, ParentId};

use crate::config::{OffsetUnit, RenderLimits};
use crate::error::RenderError;
use crate::views::{ContentMapping, ViewClass, ViewRegistry};

/// Caret line-wrap / BiDi boundary affinity (`§8.4`, `§12.4`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub enum CaretAffinity {
    /// Associates caret with the preceding character / end of the wrapped visual line.
    Upstream,
    /// Associates caret with the following character / start of the next visual line.
    #[default]
    Downstream,
}

impl CaretAffinity {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Upstream => "upstream",
            Self::Downstream => "downstream",
        }
    }

    pub fn from_wire_str(raw: &str) -> Result<Self, RenderError> {
        match raw {
            "upstream" => Ok(Self::Upstream),
            "downstream" => Ok(Self::Downstream),
            other => Err(RenderError::InvalidArgument {
                detail: format!("unknown caret affinity {other:?}"),
            }),
        }
    }
}

/// Block-addressed endpoint inside [`SelectionView::Range`] (`offset` in declared [`OffsetUnit`]).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SelectionEndpoint {
    pub block_id: BlockId,
    pub offset: u32,
}

/// Inert data projection of `ravz-editor`'s selection (`§8.4`, `REN-017`).
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub enum SelectionView {
    #[default]
    None,
    Caret {
        block_id: BlockId,
        offset: u32,
        affinity: CaretAffinity,
    },
    Range {
        anchor: SelectionEndpoint,
        focus: SelectionEndpoint,
        direction: SelectionDirection,
    },
    /// Multi-block or contiguous block selection in document pre-order.
    Blocks(Vec<BlockId>),
    /// Single non-text leaf, island, or placeholder selected as an atomic node (`§8.4`).
    Node { block_id: BlockId },
}

/// Per-block selection slice yielded lazily by [`SelectionView::fragments`] (`§8.4`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SelectionFragment {
    pub block_id: BlockId,
    pub start: u32,
    pub end: u32,
    pub unit: OffsetUnit,
    pub is_node_selected: bool,
}

/// Projects `selection` into [`SelectionView`] in `unit`, validating block existence and offset
/// boundaries (`REN-010`, `REN-017`).
pub fn project_selection(
    doc: &Document,
    views: &ViewRegistry,
    selection: &Selection,
    unit: OffsetUnit,
    affinity: CaretAffinity,
) -> Result<SelectionView, RenderError> {
    match selection {
        Selection::None => Ok(SelectionView::None),
        Selection::Collapsed(pos) => {
            let Some(block) = doc.block(pos.block_id) else {
                return Err(RenderError::InvalidSelection {
                    detail: format!("caret references missing block {}", pos.block_id),
                });
            };
            let plain = block.content.to_plain_text();
            let off =
                unit.from_utf8(&plain, pos.offset)
                    .map_err(|e| RenderError::InvalidSelection {
                        detail: format!("caret offset invalid on block {}: {e}", pos.block_id),
                    })?;
            Ok(SelectionView::Caret {
                block_id: pos.block_id,
                offset: off,
                affinity,
            })
        }
        Selection::TextRange {
            anchor,
            focus,
            direction,
        } => {
            let Some(ab) = doc.block(anchor.block_id) else {
                return Err(RenderError::InvalidSelection {
                    detail: format!("range anchor references missing block {}", anchor.block_id),
                });
            };
            let Some(fb) = doc.block(focus.block_id) else {
                return Err(RenderError::InvalidSelection {
                    detail: format!("range focus references missing block {}", focus.block_id),
                });
            };
            let a_plain = ab.content.to_plain_text();
            let f_plain = fb.content.to_plain_text();
            let a_off = unit.from_utf8(&a_plain, anchor.offset).map_err(|e| {
                RenderError::InvalidSelection {
                    detail: format!("range anchor offset invalid: {e}"),
                }
            })?;
            let f_off = unit.from_utf8(&f_plain, focus.offset).map_err(|e| {
                RenderError::InvalidSelection {
                    detail: format!("range focus offset invalid: {e}"),
                }
            })?;
            Ok(SelectionView::Range {
                anchor: SelectionEndpoint {
                    block_id: anchor.block_id,
                    offset: a_off,
                },
                focus: SelectionEndpoint {
                    block_id: focus.block_id,
                    offset: f_off,
                },
                direction: *direction,
            })
        }
        Selection::Block(ids) => {
            if ids.is_empty() {
                return Ok(SelectionView::None);
            }
            for &id in ids {
                if doc.block(id).is_none() {
                    return Err(RenderError::InvalidSelection {
                        detail: format!("block selection references missing block {id}"),
                    });
                }
            }
            if ids.len() == 1 {
                let id = ids[0];
                if is_node_selectable_block(doc, views, id) {
                    return Ok(SelectionView::Node { block_id: id });
                }
            }
            // Emit selected block IDs in canonical document pre-order (`§8.4`).
            let wanted: HashSet<BlockId> = ids.iter().copied().collect();
            let ordered: Vec<BlockId> = doc
                .traverse_preorder()
                .into_iter()
                .filter(|id| wanted.contains(id))
                .collect();
            Ok(SelectionView::Blocks(ordered))
        }
    }
}

fn is_node_selectable_block(doc: &Document, views: &ViewRegistry, id: BlockId) -> bool {
    let Some(block) = doc.block(id) else {
        return false;
    };
    match views.get(&block.block_type) {
        None => true, // Placeholder block is selectable as a node (`§10.4`)
        Some(spec) => {
            matches!(
                spec.view_class,
                ViewClass::Island | ViewClass::Leaf | ViewClass::Placeholder
            ) || spec.content_mapping == ContentMapping::None
        }
    }
}

impl SelectionView {
    /// Returns a lazy iterator of [`SelectionFragment`]s in document pre-order (`§8.4`).
    ///
    /// Constructing `SelectionView::Range` for Select-All on a 100k-block document is `O(1)`;
    /// `fragments` walks the iterative pre-order stack on demand up to `limits.max_fragments` (`REN-028`).
    pub fn fragments<'a>(
        &'a self,
        doc: &'a Document,
        views: &'a ViewRegistry,
        unit: OffsetUnit,
        limits: &'a RenderLimits,
    ) -> Result<SelectionFragmentsIter<'a>, RenderError> {
        SelectionFragmentsIter::new(self, doc, views, unit, limits)
    }
}

/// Lazy iterative document-order fragment stream produced by [`SelectionView::fragments`].
#[derive(Debug)]
pub struct SelectionFragmentsIter<'a> {
    doc: &'a Document,
    views: &'a ViewRegistry,
    unit: OffsetUnit,
    max_fragments: usize,
    emitted: usize,
    mode: FragMode,
    stack: Vec<BlockId>,
}

#[derive(Debug)]
enum FragMode {
    Empty,
    Single(Option<SelectionFragment>),
    BlockList {
        remaining: std::vec::IntoIter<BlockId>,
    },
    RangeWalk {
        start_ep: SelectionEndpoint,
        end_ep: SelectionEndpoint,
        in_range: bool,
        done: bool,
    },
}

impl<'a> SelectionFragmentsIter<'a> {
    fn new(
        view: &'a SelectionView,
        doc: &'a Document,
        views: &'a ViewRegistry,
        unit: OffsetUnit,
        limits: &'a RenderLimits,
    ) -> Result<Self, RenderError> {
        match view {
            SelectionView::None | SelectionView::Caret { .. } => Ok(Self {
                doc,
                views,
                unit,
                max_fragments: limits.max_fragments,
                emitted: 0,
                mode: FragMode::Empty,
                stack: Vec::new(),
            }),
            SelectionView::Node { block_id } => {
                let Some(b) = doc.block(*block_id) else {
                    return Err(RenderError::InvalidSelection {
                        detail: format!("node selection block {} missing", block_id),
                    });
                };
                let end = unit.measure_text(&b.content.to_plain_text())?;
                Ok(Self {
                    doc,
                    views,
                    unit,
                    max_fragments: limits.max_fragments,
                    emitted: 0,
                    mode: FragMode::Single(Some(SelectionFragment {
                        block_id: *block_id,
                        start: 0,
                        end,
                        unit,
                        is_node_selected: true,
                    })),
                    stack: Vec::new(),
                })
            }
            SelectionView::Blocks(ids) => Ok(Self {
                doc,
                views,
                unit,
                max_fragments: limits.max_fragments,
                emitted: 0,
                mode: FragMode::BlockList {
                    remaining: ids.clone().into_iter(),
                },
                stack: Vec::new(),
            }),
            SelectionView::Range { anchor, focus, .. } => {
                if anchor.block_id == focus.block_id {
                    let Some(b) = doc.block(anchor.block_id) else {
                        return Err(RenderError::InvalidSelection {
                            detail: format!("range block {} missing", anchor.block_id),
                        });
                    };
                    let plain = b.content.to_plain_text();
                    let _ = unit.to_utf8(&plain, anchor.offset)?;
                    let _ = unit.to_utf8(&plain, focus.offset)?;
                    let (s, e) = if anchor.offset <= focus.offset {
                        (anchor.offset, focus.offset)
                    } else {
                        (focus.offset, anchor.offset)
                    };
                    let is_node = is_node_selectable_block(doc, views, anchor.block_id);
                    return Ok(Self {
                        doc,
                        views,
                        unit,
                        max_fragments: limits.max_fragments,
                        emitted: 0,
                        mode: FragMode::Single(Some(SelectionFragment {
                            block_id: anchor.block_id,
                            start: s,
                            end: e,
                            unit,
                            is_node_selected: is_node,
                        })),
                        stack: Vec::new(),
                    });
                }

                // Determine document pre-order between anchor.block_id and focus.block_id iteratively.
                let (start_ep, end_ep) = order_endpoints_preorder(doc, *anchor, *focus)?;
                let stack: Vec<BlockId> = doc.root_block_ids().iter().rev().copied().collect();
                Ok(Self {
                    doc,
                    views,
                    unit,
                    max_fragments: limits.max_fragments,
                    emitted: 0,
                    mode: FragMode::RangeWalk {
                        start_ep,
                        end_ep,
                        in_range: false,
                        done: false,
                    },
                    stack,
                })
            }
        }
    }
}

impl Iterator for SelectionFragmentsIter<'_> {
    type Item = Result<SelectionFragment, RenderError>;

    fn next(&mut self) -> Option<Self::Item> {
        let item_res = match &mut self.mode {
            FragMode::Empty => return None,
            FragMode::Single(slot) => {
                let frag = slot.take()?;
                Ok(frag)
            }
            FragMode::BlockList { remaining } => {
                let bid = remaining.next()?;
                let Some(b) = self.doc.block(bid) else {
                    return Some(Err(RenderError::InvalidSelection {
                        detail: format!("block {bid} missing during fragment iteration"),
                    }));
                };
                match self.unit.measure_text(&b.content.to_plain_text()) {
                    Ok(end) => Ok(SelectionFragment {
                        block_id: bid,
                        start: 0,
                        end,
                        unit: self.unit,
                        is_node_selected: is_node_selectable_block(self.doc, self.views, bid),
                    }),
                    Err(e) => Err(e),
                }
            }
            FragMode::RangeWalk {
                start_ep,
                end_ep,
                in_range,
                done,
            } => {
                if *done {
                    return None;
                }
                loop {
                    let bid = self.stack.pop()?;
                    let children = self.doc.children_of(ParentId::Block(bid));
                    for &ch in children.iter().rev() {
                        self.stack.push(ch);
                    }

                    if bid == start_ep.block_id {
                        *in_range = true;
                    }
                    if !*in_range {
                        continue;
                    }
                    if bid == end_ep.block_id {
                        *done = true;
                    }
                    let Some(b) = self.doc.block(bid) else {
                        return Some(Err(RenderError::InvalidSelection {
                            detail: format!("block {bid} missing during range walk"),
                        }));
                    };
                    let plain = b.content.to_plain_text();
                    let len_u = match self.unit.measure_text(&plain) {
                        Ok(l) => l,
                        Err(e) => return Some(Err(e)),
                    };
                    let start = if bid == start_ep.block_id {
                        if let Err(e) = self.unit.to_utf8(&plain, start_ep.offset) {
                            return Some(Err(e));
                        }
                        start_ep.offset
                    } else {
                        0
                    };
                    let end = if bid == end_ep.block_id {
                        if let Err(e) = self.unit.to_utf8(&plain, end_ep.offset) {
                            return Some(Err(e));
                        }
                        end_ep.offset
                    } else {
                        len_u
                    };
                    let is_node = is_node_selectable_block(self.doc, self.views, bid);
                    break Ok(SelectionFragment {
                        block_id: bid,
                        start,
                        end,
                        unit: self.unit,
                        is_node_selected: is_node,
                    });
                }
            }
        };

        match item_res {
            Ok(frag) => {
                let next_count = self.emitted.saturating_add(1);
                if next_count > self.max_fragments {
                    return Some(Err(RenderError::LimitExceeded {
                        code: codes::REN_028,
                        limit_name: "max_fragments",
                        limit: self.max_fragments,
                        actual: next_count,
                    }));
                }
                self.emitted = next_count;
                Some(Ok(frag))
            }
            Err(e) => Some(Err(e)),
        }
    }
}

fn order_endpoints_preorder(
    doc: &Document,
    a: SelectionEndpoint,
    b: SelectionEndpoint,
) -> Result<(SelectionEndpoint, SelectionEndpoint), RenderError> {
    if doc.block(a.block_id).is_none() {
        return Err(RenderError::InvalidSelection {
            detail: format!("selection endpoint block {} missing", a.block_id),
        });
    }
    if doc.block(b.block_id).is_none() {
        return Err(RenderError::InvalidSelection {
            detail: format!("selection endpoint block {} missing", b.block_id),
        });
    }
    // Compare ancestor chains via O(depth) lowest-common-ancestor sibling comparison (no O(N) full walk!).
    let chain_a = ancestor_chain_from_root(doc, a.block_id);
    let chain_b = ancestor_chain_from_root(doc, b.block_id);
    let min_len = chain_a.len().min(chain_b.len());
    for i in 0..min_len {
        if chain_a[i] != chain_b[i] {
            let ca = doc.block(chain_a[i]);
            let cb = doc.block(chain_b[i]);
            if let (Some(ba), Some(bb)) = (ca, cb) {
                if (&ba.position, ba.id) <= (&bb.position, bb.id) {
                    return Ok((a, b));
                }
                return Ok((b, a));
            }
        }
    }
    // One is an ancestor of the other: shorter chain comes first in pre-order!
    if chain_a.len() <= chain_b.len() {
        Ok((a, b))
    } else {
        Ok((b, a))
    }
}

fn ancestor_chain_from_root(doc: &Document, mut cur: BlockId) -> Vec<BlockId> {
    let mut chain = vec![cur];
    let mut guard = 0usize;
    while let Some(b) = doc.block(cur) {
        guard += 1;
        if guard > 128 {
            break;
        }
        match b.parent_id {
            ParentId::Root => break,
            ParentId::Block(pid) => {
                chain.push(pid);
                cur = pid;
            }
        }
    }
    chain.reverse();
    chain
}
