use std::collections::{BTreeMap, BTreeSet};

use crate::{BlockId, ParentId};

/// Per-block UTF-8 byte edit descriptor recorded in applied order inside a [`ChangeSet`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TextEditDescriptor {
    pub offset: usize,
    pub deleted_len: usize,
    pub inserted_len: usize,
}

/// Per-block UTF-8 byte mark-change range recorded inside a [`ChangeSet`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MarkChangeDescriptor {
    pub start: usize,
    pub end: usize,
}

/// Semantic classification of a committed transaction or state change (`§4.5`).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum TransactionKind {
    #[default]
    StateOnly,
    TextInsert,
    TextDelete,
    Formatting,
    BlockInsert,
    BlockDelete,
    BlockMove,
    BlockTransform,
    PropertyUpdate,
    MetadataUpdate,
    Paste,
    Undo,
    Redo,
    DocumentReplace,
}

impl TransactionKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StateOnly => "stateOnly",
            Self::TextInsert => "textInsert",
            Self::TextDelete => "textDelete",
            Self::Formatting => "formatting",
            Self::BlockInsert => "blockInsert",
            Self::BlockDelete => "blockDelete",
            Self::BlockMove => "blockMove",
            Self::BlockTransform => "blockTransform",
            Self::PropertyUpdate => "propertyUpdate",
            Self::MetadataUpdate => "metadataUpdate",
            Self::Paste => "paste",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::DocumentReplace => "documentReplace",
        }
    }
}

/// Source trigger of a transaction or state update (`§4.5`).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum TransactionOrigin {
    #[default]
    Command,
    Input,
    SlashCommand,
    DragDrop,
    Clipboard,
    History,
    Api,
    Selection,
    Remote,
}

impl TransactionOrigin {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::Input => "input",
            Self::SlashCommand => "slashCommand",
            Self::DragDrop => "dragDrop",
            Self::Clipboard => "clipboard",
            Self::History => "history",
            Self::Api => "api",
            Self::Selection => "selection",
            Self::Remote => "remote",
        }
    }
}

/// Granular delta produced on every committed transaction (`ChangeSet` for Pillar 3 FFI & UI store).
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct ChangeSet {
    pub revision: u64,
    pub kind: TransactionKind,
    pub origin: TransactionOrigin,
    pub inserted_blocks: Vec<BlockId>,
    pub updated_blocks: Vec<BlockId>,
    pub deleted_blocks: Vec<BlockId>,
    pub moved_blocks: Vec<BlockId>,
    pub affected_parents: Vec<ParentId>,
    pub text_edits: BTreeMap<BlockId, Vec<TextEditDescriptor>>,
    pub mark_changes: BTreeMap<BlockId, Vec<MarkChangeDescriptor>>,
    pub metadata_changed: bool,
    pub selection_changed: bool,
    pub active_marks_changed: bool,
    pub history_changed: bool,
    pub composition_changed: bool,
}

impl ChangeSet {
    /// Returns `true` if any block structure, content, parent ordering, or document metadata changed.
    #[must_use]
    pub fn has_document_changes(&self) -> bool {
        !self.inserted_blocks.is_empty()
            || !self.updated_blocks.is_empty()
            || !self.deleted_blocks.is_empty()
            || !self.moved_blocks.is_empty()
            || !self.affected_parents.is_empty()
            || self.metadata_changed
    }
}

/// Deterministic incremental builder ensuring disjoint, sorted `ChangeSet` block lists.
#[derive(Default, Debug)]
pub struct ChangeSetBuilder {
    inserted: BTreeSet<BlockId>,
    updated: BTreeSet<BlockId>,
    deleted: BTreeSet<BlockId>,
    moved: BTreeSet<BlockId>,
    affected_parents: BTreeSet<ParentId>,
    text_edits: BTreeMap<BlockId, Vec<TextEditDescriptor>>,
    mark_changes: BTreeMap<BlockId, Vec<MarkChangeDescriptor>>,
    metadata_changed: bool,
}

impl ChangeSetBuilder {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_inserted(&mut self, id: BlockId) {
        self.deleted.remove(&id);
        self.inserted.insert(id);
    }

    pub fn record_updated(&mut self, id: BlockId) {
        self.updated.insert(id);
    }

    pub fn record_moved(&mut self, id: BlockId) {
        self.moved.insert(id);
    }

    pub fn record_deleted(&mut self, id: BlockId) {
        self.text_edits.remove(&id);
        self.mark_changes.remove(&id);
        if self.inserted.remove(&id) {
            self.updated.remove(&id);
            self.moved.remove(&id);
            return;
        }
        self.updated.remove(&id);
        self.moved.remove(&id);
        self.deleted.insert(id);
    }

    pub fn record_text_edit(
        &mut self,
        id: BlockId,
        offset: usize,
        deleted_len: usize,
        inserted_len: usize,
    ) {
        if deleted_len == 0 && inserted_len == 0 {
            return;
        }
        self.text_edits
            .entry(id)
            .or_default()
            .push(TextEditDescriptor {
                offset,
                deleted_len,
                inserted_len,
            });
    }

    pub fn record_mark_change(&mut self, id: BlockId, start: usize, end: usize) {
        if start == end {
            return;
        }
        self.mark_changes
            .entry(id)
            .or_default()
            .push(MarkChangeDescriptor { start, end });
    }

    pub fn record_parent(&mut self, parent: ParentId) {
        self.affected_parents.insert(parent);
    }

    pub fn record_metadata_changed(&mut self) {
        self.metadata_changed = true;
    }

    #[must_use]
    pub fn touched_blocks(&self) -> Vec<BlockId> {
        let mut all = BTreeSet::new();
        all.extend(&self.inserted);
        all.extend(&self.updated);
        all.extend(&self.moved);
        all.extend(&self.deleted);
        all.into_iter().collect()
    }

    #[must_use]
    pub fn touched_parents(&self) -> Vec<ParentId> {
        self.affected_parents.iter().copied().collect()
    }

    #[must_use]
    pub fn finish(
        self,
        revision: u64,
        selection_changed: bool,
        active_marks_changed: bool,
        history_changed: bool,
        composition_changed: bool,
    ) -> ChangeSet {
        let deleted = self.deleted;
        let inserted = self.inserted;
        let moved: BTreeSet<BlockId> = self
            .moved
            .into_iter()
            .filter(|id| !inserted.contains(id) && !deleted.contains(id))
            .collect();
        let updated: BTreeSet<BlockId> = self
            .updated
            .into_iter()
            .filter(|id| !inserted.contains(id) && !deleted.contains(id))
            .collect();

        let mut text_edits = self.text_edits;
        text_edits.retain(|id, edits| !deleted.contains(id) && !edits.is_empty());
        let mut mark_changes = self.mark_changes;
        mark_changes.retain(|id, ranges| !deleted.contains(id) && !ranges.is_empty());

        ChangeSet {
            revision,
            kind: TransactionKind::StateOnly,
            origin: TransactionOrigin::Command,
            inserted_blocks: inserted.into_iter().collect(),
            updated_blocks: updated.into_iter().collect(),
            deleted_blocks: deleted.into_iter().collect(),
            moved_blocks: moved.into_iter().collect(),
            affected_parents: self.affected_parents.into_iter().collect(),
            text_edits,
            mark_changes,
            metadata_changed: self.metadata_changed,
            selection_changed,
            active_marks_changed,
            history_changed,
            composition_changed,
        }
    }
}
