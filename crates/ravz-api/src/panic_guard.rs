//! Boundary panic containment fence (`§10.4`, `BND-011`).

use std::any::Any;
use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::errors::ApiError;

/// Executes `f` inside `std::panic::catch_unwind`, converting any panic into an [`ApiError`]
/// carrying `INTERNAL_PANIC` without unwinding across the boundary.
pub fn catch_panic<T, F>(f: F) -> Result<T, ApiError>
where
    F: FnOnce() -> T,
{
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(val) => Ok(val),
        Err(payload) => Err(ApiError::internal_panic(extract_panic_message(payload))),
    }
}

/// Executes a fallible closure inside `catch_unwind`, distinguishing normal `Err(ApiError)`
/// returns (`Ok(Err(e))`) from actual Rust panics (`Err(panic_api_err)`).
pub fn catch_panic_result<T, F>(f: F) -> Result<Result<T, ApiError>, ApiError>
where
    F: FnOnce() -> Result<T, ApiError>,
{
    catch_panic(f)
}

fn extract_panic_message(payload: Box<dyn Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&'static str>() {
        format!("contained Rust panic: {s}")
    } else if let Some(s) = payload.downcast_ref::<String>() {
        format!("contained Rust panic: {s}")
    } else {
        "contained Rust panic (opaque payload)".to_owned()
    }
}
