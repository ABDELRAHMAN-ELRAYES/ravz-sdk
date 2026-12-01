//! Sequenced snapshot, patch, and slice event stream with coalescing & resync bounds (`§8`, `BND-003`..`005`).

use std::collections::VecDeque;

use crate::protocol::{BoundaryEvent, BoundaryEventKind, BoundaryLimits};

/// Manages monotonic `(epoch, seq)` numbering and bounded deferred event buffering per editor.
#[derive(Clone, Debug)]
pub struct EventStreamManager {
    current_epoch: u64,
    next_seq: u64,
    pending_buffer: VecDeque<BoundaryEvent>,
    pending_bytes: usize,
    overflowed_requires_resync: bool,
    max_pending_events: usize,
    max_pending_event_bytes: usize,
}

impl EventStreamManager {
    #[must_use]
    pub fn new(limits: &BoundaryLimits) -> Self {
        Self {
            current_epoch: 0,
            next_seq: 1,
            pending_buffer: VecDeque::new(),
            pending_bytes: 0,
            overflowed_requires_resync: false,
            max_pending_events: limits.max_pending_events,
            max_pending_event_bytes: limits.max_pending_event_bytes,
        }
    }

    #[must_use]
    pub const fn current_epoch(&self) -> u64 {
        self.current_epoch
    }

    #[must_use]
    pub const fn next_seq(&self) -> u64 {
        self.next_seq
    }

    #[must_use]
    pub const fn requires_resync(&self) -> bool {
        self.overflowed_requires_resync
    }

    /// Starts the next monotonic boundary epoch (`1, 2, 3, ...`), resetting `seq` to `1` and
    /// clearing stale pending events (`BND-003`, `§8.2`, `§8.5`).
    pub fn begin_next_epoch_with_snapshot(
        &mut self,
        revision: u64,
        snapshot_payload_json: String,
    ) -> BoundaryEvent {
        self.current_epoch = self.current_epoch.saturating_add(1);
        self.next_seq = 2;
        self.pending_buffer.clear();
        self.pending_bytes = 0;
        self.overflowed_requires_resync = false;
        BoundaryEvent {
            epoch: self.current_epoch,
            seq: 1,
            revision,
            kind: BoundaryEventKind::Snapshot,
            payload_json: snapshot_payload_json,
        }
    }

    /// Appends the next sequential event in the current epoch (`BND-003`).
    pub fn emit_in_current_epoch(
        &mut self,
        revision: u64,
        kind: BoundaryEventKind,
        payload_json: String,
    ) -> BoundaryEvent {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        BoundaryEvent {
            epoch: self.current_epoch,
            seq,
            revision,
            kind,
            payload_json,
        }
    }

    /// Enqueues events into the bounded deferred drain queue (used when a host stages background
    /// or unconsumed events), applying latest-wins `slice_update` coalescing (`BND-005`) before
    /// tripping `RESYNC_REQUIRED` on overflow (`§8.4`).
    pub fn enqueue_pending(&mut self, incoming: Vec<BoundaryEvent>, current_revision: u64) {
        if self.overflowed_requires_resync {
            return;
        }
        for ev in incoming {
            self.pending_bytes = self.pending_bytes.saturating_add(ev.payload_json.len());
            self.pending_buffer.push_back(ev);
        }
        if self.pending_buffer.len() > self.max_pending_events
            || self.pending_bytes > self.max_pending_event_bytes
        {
            self.coalesce_pending_slices();
        }
        if self.pending_buffer.len() > self.max_pending_events
            || self.pending_bytes > self.max_pending_event_bytes
        {
            self.pending_buffer.clear();
            self.pending_bytes = 0;
            self.overflowed_requires_resync = true;
            let resync_ev = BoundaryEvent {
                epoch: self.current_epoch,
                seq: self.next_seq,
                revision: current_revision,
                kind: BoundaryEventKind::ResyncRequired,
                payload_json: "{\"code\":\"RESYNC_REQUIRED\",\"reason\":\"pending event buffer exceeded configured ceiling\"}".to_owned(),
            };
            self.next_seq = self.next_seq.saturating_add(1);
            self.pending_bytes = resync_ev.payload_json.len();
            self.pending_buffer.push_back(resync_ev);
        }
    }

    /// Coalesces consecutive or superseded `SliceUpdate` events (latest-wins) while keeping all
    /// `Snapshot` and `Patch` events in exact order (`BND-005`).
    pub fn coalesce_pending_slices(&mut self) {
        let mut last_slice_idx: Option<usize> = None;
        for (idx, ev) in self.pending_buffer.iter().enumerate() {
            if ev.kind == BoundaryEventKind::SliceUpdate {
                last_slice_idx = Some(idx);
            }
        }
        let Some(keep_idx) = last_slice_idx else {
            return;
        };
        let mut rebuilt = VecDeque::with_capacity(self.pending_buffer.len());
        let mut bytes = 0usize;
        for (idx, ev) in self.pending_buffer.drain(..).enumerate() {
            if ev.kind == BoundaryEventKind::SliceUpdate && idx != keep_idx {
                continue;
            }
            bytes = bytes.saturating_add(ev.payload_json.len());
            rebuilt.push_back(ev);
        }
        self.pending_buffer = rebuilt;
        self.pending_bytes = bytes;
    }

    /// Drains any buffered events in sequence order (`§8.3`).
    pub fn drain_pending(&mut self) -> Vec<BoundaryEvent> {
        self.pending_bytes = 0;
        self.pending_buffer.drain(..).collect()
    }
}
