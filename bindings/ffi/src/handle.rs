use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

use crate::ravz_doc::SeededIdGenerator;
use crate::ravz_editor::history::Clock;
use crate::ravz_editor::EditorEngine;

/// Monotonic or deterministic test clock passed into [`EditorEngine`] across FFI / WASM.
///
/// Note: `bindings/ffi` sits outside pure deterministic `core/` and is permitted `std::time::Instant`
/// on native targets, while using JS-updated atomic milliseconds on `wasm32-unknown-unknown`.
#[derive(Clone, Debug)]
pub enum FfiClock {
    #[cfg(not(target_arch = "wasm32"))]
    Monotonic {
        start: Instant,
    },
    Manual {
        current_ms: Arc<AtomicU64>,
    },
}

impl FfiClock {
    #[must_use]
    pub fn monotonic() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::Monotonic {
                start: Instant::now(),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            Self::Manual {
                current_ms: Arc::new(AtomicU64::new(0)),
            }
        }
    }

    #[must_use]
    pub fn manual(fixed_ms: u64) -> Self {
        Self::Manual {
            current_ms: Arc::new(AtomicU64::new(fixed_ms)),
        }
    }

    pub fn set_millis(&self, ms: u64) {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Monotonic { .. } => {}
            Self::Manual { current_ms } => current_ms.store(ms, Ordering::Relaxed),
        }
    }
}

impl Clock for FfiClock {
    fn now_millis(&self) -> u64 {
        match self {
            #[cfg(not(target_arch = "wasm32"))]
            Self::Monotonic { start } => {
                u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
            }
            Self::Manual { current_ms } => current_ms.load(Ordering::Relaxed),
        }
    }
}

/// Concrete opaque handle owned by FFI callers (`typedef struct RavzEditorHandle RavzEditorHandle;`).
#[derive(Debug)]
pub struct RavzEditorHandle {
    pub engine: EditorEngine<SeededIdGenerator, FfiClock>,
    pub clock: FfiClock,
}

impl RavzEditorHandle {
    #[must_use]
    pub const fn new(engine: EditorEngine<SeededIdGenerator, FfiClock>, clock: FfiClock) -> Self {
        Self { engine, clock }
    }
}
