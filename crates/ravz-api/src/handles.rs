//! Generational, never-reused process-unique editor handle registry (`§7.3`, `ADR-B07`, `BND-006`..`008`).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::errors::ApiError;

/// Opaque 64-bit editor handle identifier (`0` is reserved as invalid sentinel; never reused).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct HandleId(u64);

impl HandleId {
    pub fn from_raw(raw: u64) -> Result<Self, ApiError> {
        if raw == 0 {
            return Err(ApiError::invalid_arg("HandleId(0) is reserved and invalid"));
        }
        Ok(Self(raw))
    }

    pub fn from_wire_str(s: &str) -> Result<Self, ApiError> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(ApiError::invalid_arg(format!(
                "invalid HandleId string '{s}'"
            )));
        }
        let raw = s
            .parse::<u64>()
            .map_err(|_| ApiError::invalid_arg(format!("HandleId overflow '{s}'")))?;
        Self::from_raw(raw)
    }

    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for HandleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Synchronized per-editor slot enforcing:
/// 1. Serialized per-editor execution across threads (`ADR-B02`, `H-A5`).
/// 2. Zero locks held during host callbacks (`BND-007`).
/// 3. Immediate `REENTRANT_CALL` rejection if a callback re-enters the same editor (`BND-008`).
/// 4. Safe deferred disposal if `dispose()` is called while a callback is running (`§11`).
pub struct EditorSlot<T> {
    pub id: HandleId,
    in_callback: AtomicBool,
    pending_dispose: AtomicBool,
    disposed: AtomicBool,
    state: Mutex<Option<T>>,
}

impl<T: fmt::Debug> fmt::Debug for EditorSlot<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EditorSlot")
            .field("id", &self.id)
            .field("in_callback", &self.in_callback.load(Ordering::Acquire))
            .field("disposed", &self.disposed.load(Ordering::Acquire))
            .finish()
    }
}

impl<T> EditorSlot<T> {
    fn new(id: HandleId, initial: T) -> Self {
        Self {
            id,
            in_callback: AtomicBool::new(false),
            pending_dispose: AtomicBool::new(false),
            disposed: AtomicBool::new(false),
            state: Mutex::new(Some(initial)),
        }
    }

    #[must_use]
    pub fn is_in_callback(&self) -> bool {
        self.in_callback.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn is_disposed(&self) -> bool {
        self.disposed.load(Ordering::Acquire)
    }

    /// Acquires exclusive access to `T` when no callback is active, rejecting same-editor
    /// reentrancy with `REENTRANT_CALL` (`BND-008`) and disposed handles with `DISPOSED` (`BND-006`).
    pub fn with_locked<R, F>(&self, f: F) -> Result<R, ApiError>
    where
        F: FnOnce(&mut T) -> Result<R, ApiError>,
    {
        if self.in_callback.load(Ordering::Acquire) {
            return Err(ApiError::reentrant_call(self.id.as_u64()));
        }
        if self.disposed.load(Ordering::Acquire) {
            return Err(ApiError::disposed(self.id.as_u64()));
        }
        let mut guard = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if self.disposed.load(Ordering::Acquire) {
            return Err(ApiError::disposed(self.id.as_u64()));
        }
        let Some(inner) = guard.as_mut() else {
            return Err(ApiError::disposed(self.id.as_u64()));
        };
        f(inner)
    }

    /// Invokes a host callback `cb` with ZERO `Mutex` locks held (`BND-007`) while marking
    /// `in_callback = true` so reentrant calls into this same slot immediately return
    /// `REENTRANT_CALL` (`BND-008`). If `dispose()` was requested during `cb`, finalizes disposal
    /// upon return.
    pub fn invoke_unlocked_callback<R, F>(&self, cb: F) -> Result<R, ApiError>
    where
        F: FnOnce() -> Result<R, ApiError>,
    {
        if self
            .in_callback
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(ApiError::reentrant_call(self.id.as_u64()));
        }
        let result = cb();
        self.in_callback.store(false, Ordering::Release);
        if self.pending_dispose.swap(false, Ordering::AcqRel) {
            self.finalize_dispose();
            return Err(ApiError::disposed(self.id.as_u64()));
        }
        result
    }

    fn finalize_dispose(&self) {
        self.disposed.store(true, Ordering::Release);
        let mut guard = match self.state.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        let _ = guard.take();
    }

    /// Marks the slot disposed (or schedules immediate post-callback disposal if currently inside
    /// a callback on this slot). Idempotent (`BND-006`, `BND-020`).
    pub fn request_dispose(&self) {
        if self.disposed.load(Ordering::Acquire) {
            return;
        }
        if self.in_callback.load(Ordering::Acquire) {
            self.pending_dispose.store(true, Ordering::Release);
            return;
        }
        self.finalize_dispose();
    }
}

struct RegistryInner<T> {
    active: BTreeMap<HandleId, Arc<EditorSlot<T>>>,
}

/// Process-scoped generational handle table (`§7.3`, `O(1)` zero-retention retired check).
pub struct HandleRegistry<T> {
    next_id: AtomicU64,
    max_editors: usize,
    inner: Mutex<RegistryInner<T>>,
}

impl<T: fmt::Debug> fmt::Debug for HandleRegistry<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HandleRegistry")
            .field("next_id", &self.next_id.load(Ordering::Relaxed))
            .field("max_editors", &self.max_editors)
            .finish()
    }
}

impl<T> HandleRegistry<T> {
    #[must_use]
    pub fn new(max_editors: usize) -> Self {
        Self {
            next_id: AtomicU64::new(1),
            max_editors,
            inner: Mutex::new(RegistryInner {
                active: BTreeMap::new(),
            }),
        }
    }

    #[must_use]
    pub fn active_count(&self) -> usize {
        let guard = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.active.len()
    }

    pub fn insert(
        &self,
        value: T,
        ceiling_override: usize,
    ) -> Result<Arc<EditorSlot<T>>, ApiError> {
        let cap = ceiling_override.min(self.max_editors);
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if guard.active.len() >= cap {
            return Err(ApiError::limit_exceeded(
                "maxEditorsPerProcess",
                cap,
                guard.active.len() + 1,
            ));
        }
        let raw = self.next_id.fetch_add(1, Ordering::AcqRel);
        let id = HandleId(raw);
        let slot = Arc::new(EditorSlot::new(id, value));
        guard.active.insert(id, Arc::clone(&slot));
        Ok(slot)
    }

    /// Resolves `id` into an `Arc<EditorSlot<T>>` in `O(log N)` and immediately drops the registry
    /// lock so no global lock is ever held during editor execution or host callbacks (`BND-007`).
    /// Any `id < next_id` absent from `active` was previously created and disposed (`DISPOSED` in
    /// `O(1)` memory with zero tombstones retained, `BND-006` & `BND-020`).
    pub fn get(&self, id: HandleId) -> Result<Arc<EditorSlot<T>>, ApiError> {
        let guard = match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if let Some(slot) = guard.active.get(&id) {
            return Ok(Arc::clone(slot));
        }
        if id.as_u64() < self.next_id.load(Ordering::Acquire) {
            return Err(ApiError::disposed(id.as_u64()));
        }
        Err(ApiError::invalid_arg(format!(
            "unknown or foreign editor handle {}",
            id.as_u64()
        )))
    }

    /// Idempotently disposes `id` (`BND-006`, `BND-020`).
    /// Foreign handles (`>= next_id`) that were never created return `INVALID_ARGUMENT`.
    pub fn dispose(&self, id: HandleId) -> Result<(), ApiError> {
        let slot_opt = {
            let mut guard = match self.inner.lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            if let Some(slot) = guard.active.remove(&id) {
                Some(slot)
            } else if id.as_u64() < self.next_id.load(Ordering::Acquire) {
                return Ok(());
            } else {
                None
            }
        };
        match slot_opt {
            Some(slot) => {
                slot.request_dispose();
                Ok(())
            }
            None => Err(ApiError::invalid_arg(format!(
                "cannot dispose unknown handle {}",
                id.as_u64()
            ))),
        }
    }
}
