use std::collections::VecDeque;

use crate::commands::Command;
use crate::history::Clock;
use crate::state::ports::TelemetryEvent;
use ravz_doc::kernel::ChangeSet;
use ravz_doc::IdGenerator;

use super::EditorEngine;

/// Bounded FIFO queue collecting follow-up [`Command`]s requested by [`ChangeSubscriber`]s during
/// a notification round (`Section 10.5`).
#[derive(Default, Debug)]
pub struct DeferredCommandQueue {
    commands: VecDeque<Command>,
    max_len: usize,
    overflowed: bool,
}

impl DeferredCommandQueue {
    #[must_use]
    pub const fn new(max_len: usize) -> Self {
        Self {
            commands: VecDeque::new(),
            max_len,
            overflowed: false,
        }
    }

    pub fn defer(&mut self, command: Command) -> bool {
        if self.commands.len() >= self.max_len {
            self.overflowed = true;
            return false;
        }
        self.commands.push_back(command);
        true
    }
}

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

/// Synchronous change-notification port (`Stage 2 §14`, Section 10.5).
pub trait ChangeSubscriber: Send {
    fn topics(&self) -> SubscriberTopics;
    fn on_change(&mut self, change_set: &ChangeSet);

    /// Optional hook allowing a subscriber to enqueue deferred follow-up commands without
    /// re-entrantly borrowing [`EditorEngine`]. Defaults to [`Self::on_change`].
    fn on_change_with_defer(
        &mut self,
        change_set: &ChangeSet,
        _defer_queue: &mut DeferredCommandQueue,
    ) {
        self.on_change(change_set);
    }
}

impl<G: IdGenerator, C: Clock> EditorEngine<G, C> {
    pub(super) fn notify(&mut self, cs: &ChangeSet) {
        let max_deferred = self.state.config.max_deferred_commands;
        let mut queue = DeferredCommandQueue::new(max_deferred);
        for sub in &mut self.subscribers {
            if sub.topics().matches(cs) {
                sub.on_change_with_defer(cs, &mut queue);
            }
        }
        if queue.overflowed {
            self.telemetry
                .emit(&TelemetryEvent::SubscriberDeferredOverflow {
                    limit: max_deferred,
                });
        }
        while let Some(cmd) = queue.commands.pop_front() {
            let _ = self.dispatch_command(cmd);
        }
    }
}
