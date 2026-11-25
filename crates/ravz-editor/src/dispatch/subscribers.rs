use crate::history::Clock;
use ravz_doc::kernel::ChangeSet;
use ravz_doc::IdGenerator;

use super::EditorEngine;

/// Topic filter mask controlling which [`ChangeSet`] events trigger a [`ChangeSubscriber`].
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct SubscriberTopics {
    pub blocks: bool,
    pub structure: bool,
    pub selection: bool,
    pub marks: bool,
    pub history: bool,
    pub composition: bool,
}

impl SubscriberTopics {
    #[must_use]
    pub const fn all() -> Self {
        Self {
            blocks: true,
            structure: true,
            selection: true,
            marks: true,
            history: true,
            composition: true,
        }
    }

    #[must_use]
    pub fn matches(self, cs: &ChangeSet) -> bool {
        (self.blocks
            && (!cs.inserted_blocks.is_empty()
                || !cs.updated_blocks.is_empty()
                || !cs.deleted_blocks.is_empty()
                || !cs.moved_blocks.is_empty()))
            || (self.structure && !cs.affected_parents.is_empty())
            || (self.selection && cs.selection_changed)
            || (self.marks && cs.active_marks_changed)
            || (self.history && cs.history_changed)
            || (self.composition && cs.composition_changed)
    }
}

/// Synchronous change-notification port (`Stage 2 §14`).
pub trait ChangeSubscriber {
    fn topics(&self) -> SubscriberTopics;
    fn on_change(&mut self, change_set: &ChangeSet);
}

impl<G: IdGenerator, C: Clock> EditorEngine<G, C> {
    pub(super) fn notify(&mut self, cs: &ChangeSet) {
        for sub in &mut self.subscribers {
            if sub.topics().matches(cs) {
                sub.on_change(cs);
            }
        }
    }
}
