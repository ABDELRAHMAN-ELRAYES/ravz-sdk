//! Thread-safe immutable [`EditorSnapshot`], canonical [`EditorStateDump`], and bounded
//! [`RecentChangeLog`] (`changes_since`, `ADR-E01` & `ADR-E12`).

use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

use ravz_doc::kernel::{ChangeSet, Selection};
use ravz_doc::richtext::MarkSet;
use ravz_doc::{
    compute_document_fingerprint, encode_document, BlockId, DocumentSnapshot, Fingerprint, ParentId,
};

use crate::error::EditorError;
use crate::input::composition::CompositionState;
use crate::plugins::{Decoration, DecorationSet};
use crate::selection::anchors::{AnchorRecord, AnchorTable};
use crate::state::{EditorMode, EditorState};

/// Default retained revisions inside [`RecentChangeLog`] (`EDT-RESYNC-REQUIRED` when exceeded).
pub const DEFAULT_MAX_CHANGE_LOG: usize = 256;

#[derive(Clone, Debug)]
struct EditorSnapshotInner {
    document: DocumentSnapshot,
    selection: Selection,
    stored_marks: MarkSet,
    composition: Option<CompositionState>,
    decorations: DecorationSet,
    mode: EditorMode,
    revision: u64,
    can_undo: bool,
    can_redo: bool,
    undo_len: usize,
    redo_len: usize,
}

/// Immutable, `O(1)`-cloneable, `Send + Sync` snapshot of [`EditorState`].
///
/// **Retention note:** Holding onto an old [`EditorSnapshot`] retains its underlying `Arc`
/// allocation (showing its own historical document and selection); callers should drop snapshots
/// once rendered or diffed so old document states are freed promptly.
#[derive(Clone, Debug)]
pub struct EditorSnapshot {
    inner: Arc<EditorSnapshotInner>,
}

const _: fn() = || {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<EditorSnapshot>();
};

impl EditorSnapshot {
    #[must_use]
    pub fn capture(state: &EditorState) -> Self {
        Self {
            inner: Arc::new(EditorSnapshotInner {
                document: DocumentSnapshot::capture(&state.doc),
                selection: state.selection.clone(),
                stored_marks: state.stored_marks.clone(),
                composition: state.composition.clone(),
                decorations: state.decorations.clone(),
                mode: state.mode,
                revision: state.revision,
                can_undo: state.history.can_undo(),
                can_redo: state.history.can_redo(),
                undo_len: state.history.undo_len(),
                redo_len: state.history.redo_len(),
            }),
        }
    }

    #[must_use]
    pub fn document(&self) -> &DocumentSnapshot {
        &self.inner.document
    }

    #[must_use]
    pub fn selection(&self) -> &Selection {
        &self.inner.selection
    }

    #[must_use]
    pub fn stored_marks(&self) -> &MarkSet {
        &self.inner.stored_marks
    }

    #[must_use]
    pub fn composition(&self) -> Option<&CompositionState> {
        self.inner.composition.as_ref()
    }

    #[must_use]
    pub fn decorations(&self) -> &DecorationSet {
        &self.inner.decorations
    }

    #[must_use]
    pub fn mode(&self) -> EditorMode {
        self.inner.mode
    }

    #[must_use]
    pub fn revision(&self) -> u64 {
        self.inner.revision
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.inner.can_undo
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.inner.can_redo
    }

    #[must_use]
    pub fn undo_len(&self) -> usize {
        self.inner.undo_len
    }

    #[must_use]
    pub fn redo_len(&self) -> usize {
        self.inner.redo_len
    }
}

/// Canonical, bit-comparable dump of ALL [`EditorState`] components used to prove all-or-nothing
/// dispatch atomicity (Section 10.7).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EditorStateDump {
    pub document_fingerprint: Fingerprint,
    pub document_json: String,
    pub selection: Selection,
    pub stored_marks: MarkSet,
    pub anchors: Vec<AnchorRecord>,
    pub decorations: Vec<Decoration>,
    pub undo_len: usize,
    pub redo_len: usize,
    pub history_bytes: usize,
    pub composition: Option<CompositionState>,
    pub mode: EditorMode,
    pub revision: u64,
}

impl EditorStateDump {
    pub fn capture(state: &EditorState, anchors: &AnchorTable) -> Result<Self, EditorError> {
        let document_json = encode_document(&state.doc)?;
        let document_fingerprint = compute_document_fingerprint(&state.doc)?;
        Ok(Self {
            document_fingerprint,
            document_json,
            selection: state.selection.clone(),
            stored_marks: state.stored_marks.clone(),
            anchors: anchors.records(),
            decorations: state.decorations.all().to_vec(),
            undo_len: state.history.undo_len(),
            redo_len: state.history.redo_len(),
            history_bytes: state.history.tracked_bytes(),
            composition: state.composition.clone(),
            mode: state.mode,
            revision: state.revision,
        })
    }
}

/// Aggregated change summary returned by [`RecentChangeLog::changes_since`].
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct ChangeSummary {
    pub from_revision: u64,
    pub to_revision: u64,
    pub touched_blocks: Vec<BlockId>,
    pub deleted_blocks: Vec<BlockId>,
    pub affected_parents: Vec<ParentId>,
    pub metadata_changed: bool,
    pub selection_changed: bool,
    pub marks_changed: bool,
    pub mode_changed: bool,
    pub composition_changed: bool,
    pub decorations_changed: bool,
    pub history_changed: bool,
}

#[derive(Clone, Debug)]
struct RetainedChange {
    revision: u64,
    change_set: ChangeSet,
    mode_changed: bool,
    decorations_changed: bool,
}

/// Bounded ring buffer of recent commits supporting FFI/reconnecting `changes_since(rev)` queries.
#[derive(Clone, Debug)]
pub struct RecentChangeLog {
    entries: VecDeque<RetainedChange>,
    max_entries: usize,
    min_valid_revision: u64,
}

impl Default for RecentChangeLog {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_CHANGE_LOG)
    }
}

impl RecentChangeLog {
    #[must_use]
    pub const fn new(max_entries: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            max_entries,
            min_valid_revision: 0,
        }
    }

    pub fn force_resync_before(&mut self, current_revision: u64) {
        self.entries.clear();
        self.min_valid_revision = current_revision;
    }

    pub fn record(&mut self, change_set: ChangeSet, mode_changed: bool, decorations_changed: bool) {
        if self.max_entries == 0 {
            self.min_valid_revision = change_set.revision;
            return;
        }
        if self.entries.len() >= self.max_entries {
            if let Some(evicted) = self.entries.pop_front() {
                self.min_valid_revision = evicted.revision;
            }
        }
        self.entries.push_back(RetainedChange {
            revision: change_set.revision,
            change_set,
            mode_changed,
            decorations_changed,
        });
    }

    pub fn changes_since(
        &self,
        since_revision: u64,
        current_revision: u64,
    ) -> Result<ChangeSummary, EditorError> {
        if since_revision > current_revision || since_revision < self.min_valid_revision {
            return Err(EditorError::ResyncRequired {
                requested_revision: since_revision,
                oldest_retained_revision: self.min_valid_revision,
                current_revision,
            });
        }
        if since_revision == current_revision {
            return Ok(ChangeSummary {
                from_revision: since_revision,
                to_revision: current_revision,
                ..ChangeSummary::default()
            });
        }

        let mut touched = BTreeSet::new();
        let mut deleted = BTreeSet::new();
        let mut parents = BTreeSet::new();
        let mut summary = ChangeSummary {
            from_revision: since_revision,
            to_revision: current_revision,
            ..ChangeSummary::default()
        };

        for item in &self.entries {
            if item.revision <= since_revision {
                continue;
            }
            let cs = &item.change_set;
            for &id in &cs.inserted_blocks {
                deleted.remove(&id);
                touched.insert(id);
            }
            for &id in &cs.updated_blocks {
                if !deleted.contains(&id) {
                    touched.insert(id);
                }
            }
            for &id in &cs.moved_blocks {
                if !deleted.contains(&id) {
                    touched.insert(id);
                }
            }
            for &id in &cs.deleted_blocks {
                touched.remove(&id);
                deleted.insert(id);
            }
            parents.extend(cs.affected_parents.iter().copied());
            summary.metadata_changed |= cs.metadata_changed;
            summary.selection_changed |= cs.selection_changed;
            summary.marks_changed |= cs.active_marks_changed;
            summary.history_changed |= cs.history_changed;
            summary.composition_changed |= cs.composition_changed;
            summary.mode_changed |= item.mode_changed;
            summary.decorations_changed |= item.decorations_changed;
        }

        summary.touched_blocks = touched.into_iter().collect();
        summary.deleted_blocks = deleted.into_iter().collect();
        summary.affected_parents = parents.into_iter().collect();
        Ok(summary)
    }
}
