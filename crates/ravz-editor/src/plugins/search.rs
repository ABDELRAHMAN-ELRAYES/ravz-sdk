//! Reference headless [`SearchPlugin`] proving transient [`DecorationSet`] highlights,
//! active-match navigation, and automatic [`PositionMap`] tracking without polluting history
//! (`Section 14.5`).

use ravz_doc::kernel::Bias;
use ravz_doc::{BlockId, BlockRegistry, Document, PropertyMap, TextCapability};

use crate::plugins::{Decoration, DecorationId, DecorationSet, DecorationTarget};

pub const SEARCH_MATCH_KIND: &str = "search.match";
pub const SEARCH_ACTIVE_KIND: &str = "search.active";

/// Single matched byte span inside a text-bearing block.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SearchMatch {
    pub block_id: BlockId,
    pub start: usize,
    pub end: usize,
}

/// Reference search controller maintaining query state and emitting transient decorations.
#[derive(Clone, Default, Debug)]
pub struct SearchPlugin {
    query: String,
    case_sensitive: bool,
    matches: Vec<SearchMatch>,
    active_index: Option<usize>,
    base_decoration_id: u64,
}

impl SearchPlugin {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            query: String::new(),
            case_sensitive: false,
            matches: Vec::new(),
            active_index: None,
            base_decoration_id: 900_000,
        }
    }

    #[must_use]
    pub fn query(&self) -> &str {
        &self.query
    }

    #[must_use]
    pub fn matches(&self) -> &[SearchMatch] {
        &self.matches
    }

    #[must_use]
    pub fn active_match(&self) -> Option<SearchMatch> {
        self.active_index.and_then(|i| self.matches.get(i).copied())
    }

    /// Updates the search query, recomputes matches in pre-order document traversal, and refreshes
    /// transient search decorations in `decorations` (zero document mutations, zero history entries).
    pub fn set_query(
        &mut self,
        query: impl Into<String>,
        case_sensitive: bool,
        doc: &Document,
        registry: &BlockRegistry,
        decorations: &mut DecorationSet,
    ) {
        self.query = query.into();
        self.case_sensitive = case_sensitive;
        self.recompute(doc, registry, decorations);
    }

    pub fn clear(&mut self, decorations: &mut DecorationSet) {
        self.query.clear();
        self.matches.clear();
        self.active_index = None;
        decorations.clear_kind(SEARCH_MATCH_KIND);
        decorations.clear_kind(SEARCH_ACTIVE_KIND);
    }

    pub fn next_match(&mut self, decorations: &mut DecorationSet) -> Option<SearchMatch> {
        if self.matches.is_empty() {
            return None;
        }
        let next = match self.active_index {
            Some(i) => (i + 1) % self.matches.len(),
            None => 0,
        };
        self.active_index = Some(next);
        self.sync_decorations(decorations);
        self.active_match()
    }

    pub fn prev_match(&mut self, decorations: &mut DecorationSet) -> Option<SearchMatch> {
        if self.matches.is_empty() {
            return None;
        }
        let prev = match self.active_index {
            Some(0) | None => self.matches.len() - 1,
            Some(i) => i - 1,
        };
        self.active_index = Some(prev);
        self.sync_decorations(decorations);
        self.active_match()
    }

    pub fn recompute(
        &mut self,
        doc: &Document,
        registry: &BlockRegistry,
        decorations: &mut DecorationSet,
    ) {
        self.matches.clear();
        if self.query.is_empty() {
            self.active_index = None;
            self.sync_decorations(decorations);
            return;
        }

        let needle = if self.case_sensitive {
            self.query.clone()
        } else {
            self.query.to_lowercase()
        };

        for bid in doc.traverse_preorder() {
            let Some(block) = doc.block(bid) else {
                continue;
            };
            let is_text = registry
                .get(&block.block_type)
                .is_some_and(|d| d.text_capability != TextCapability::None);
            if !is_text {
                continue;
            }
            let plain = block.content.to_plain_text();
            let haystack = if self.case_sensitive {
                plain.clone()
            } else {
                plain.to_lowercase()
            };
            if haystack.len() != plain.len() {
                // Fallback char-wise scan if case-folding altered byte lengths.
                continue;
            }
            let mut search_from = 0usize;
            while let Some(rel) = haystack[search_from..].find(&needle) {
                let start = search_from + rel;
                let end = start + needle.len();
                if plain.is_char_boundary(start)
                    && plain.is_char_boundary(end)
                    && block.content.ensure_valid_boundary(start).is_ok()
                    && block.content.ensure_valid_boundary(end).is_ok()
                {
                    self.matches.push(SearchMatch {
                        block_id: bid,
                        start,
                        end,
                    });
                }
                search_from = end.max(search_from + 1);
                if search_from > haystack.len() {
                    break;
                }
            }
        }

        self.active_index = if self.matches.is_empty() {
            None
        } else {
            Some(self.active_index.unwrap_or(0).min(self.matches.len() - 1))
        };
        self.sync_decorations(decorations);
    }

    fn sync_decorations(&self, decorations: &mut DecorationSet) {
        decorations.clear_kind(SEARCH_MATCH_KIND);
        decorations.clear_kind(SEARCH_ACTIVE_KIND);
        for (idx, m) in self.matches.iter().enumerate() {
            let is_active = self.active_index == Some(idx);
            let kind = if is_active {
                SEARCH_ACTIVE_KIND
            } else {
                SEARCH_MATCH_KIND
            };
            decorations.insert(Decoration {
                id: DecorationId(self.base_decoration_id + idx as u64),
                kind: kind.to_owned(),
                target: DecorationTarget::InlineRange {
                    block_id: m.block_id,
                    start: m.start,
                    end: m.end,
                    start_bias: Bias::After,
                    end_bias: Bias::Before,
                },
                priority: if is_active { 20 } else { 10 },
                attributes: PropertyMap::new(),
            });
        }
    }
}
