//! Public boundary error taxonomy (`§10.1`, `ADR-B04`) with stable registered [`Code`]s.

use std::collections::BTreeMap;
use std::fmt;

use ravz_doc::{codes, Code, DocumentError, ErrorClass, ALL_CODES};
use ravz_editor::EditorError;
use ravz_render::RenderError;

/// Structured boundary error crossing `ravz-api` to any language binding (`BND-011`..`BND-013`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ApiError {
    pub code: Code,
    pub message: String,
    pub context: BTreeMap<String, String>,
}

impl ApiError {
    #[must_use]
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            context: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn with_ctx(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.context.insert(key.into(), value.into());
        self
    }

    #[must_use]
    pub fn invalid_arg(detail: impl Into<String>) -> Self {
        Self::new(codes::INVALID_ARGUMENT, detail)
    }

    #[must_use]
    pub fn limit_exceeded(limit_name: &str, limit: usize, actual: usize) -> Self {
        Self::new(
            codes::LIMIT_EXCEEDED,
            format!("{limit_name} exceeded (limit={limit}, actual={actual})"),
        )
        .with_ctx("limit", limit_name)
        .with_ctx("ceiling", limit.to_string())
        .with_ctx("actual", actual.to_string())
    }

    #[must_use]
    pub fn disposed(handle_raw: u64) -> Self {
        Self::new(codes::DISPOSED, "editor handle has been disposed")
            .with_ctx("handle", handle_raw.to_string())
    }

    #[must_use]
    pub fn faulted(handle_raw: u64, cause_code: &str) -> Self {
        Self::new(
            codes::EDITOR_FAULTED,
            "editor handle is in Faulted state; only recovery queries, export attempt, drain, and dispose are allowed",
        )
        .with_ctx("handle", handle_raw.to_string())
        .with_ctx("faultCause", cause_code)
    }

    #[must_use]
    pub fn reentrant_call(handle_raw: u64) -> Self {
        Self::new(
            codes::REENTRANT_CALL,
            "reentrant call into the same active editor during a host callback is forbidden",
        )
        .with_ctx("handle", handle_raw.to_string())
    }

    #[must_use]
    pub fn host_callback_failed(service: &str, detail: impl Into<String>) -> Self {
        Self::new(codes::HOST_CALLBACK_FAILED, detail).with_ctx("service", service)
    }

    #[must_use]
    pub fn internal_panic(detail: impl Into<String>) -> Self {
        Self::new(codes::INTERNAL_PANIC, detail)
    }

    #[must_use]
    pub const fn error_class_str(&self) -> &'static str {
        error_class_to_str(self.code.class)
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code.id, self.message)
    }
}

impl std::error::Error for ApiError {}

#[must_use]
pub const fn error_class_to_str(cls: ErrorClass) -> &'static str {
    match cls {
        ErrorClass::Syntax => "syntax",
        ErrorClass::Semantic => "semantic",
        ErrorClass::Unsupported => "unsupported",
        ErrorClass::Limit => "limit",
        ErrorClass::Security => "security",
        ErrorClass::Internal => "internal",
    }
}

#[must_use]
pub fn lookup_registered_code(code_str: &str) -> Code {
    for c in ALL_CODES {
        if c.id == code_str {
            return *c;
        }
    }
    codes::INVALID_ARGUMENT
}

impl From<DocumentError> for ApiError {
    fn from(err: DocumentError) -> Self {
        let code = lookup_registered_code(err.code());
        Self::new(code, err.to_string())
    }
}

impl From<ravz_doc::richtext::RichTextError> for ApiError {
    fn from(err: ravz_doc::richtext::RichTextError) -> Self {
        let code = lookup_registered_code(err.code());
        Self::new(code, err.to_string())
    }
}

impl From<EditorError> for ApiError {
    fn from(err: EditorError) -> Self {
        let code = lookup_registered_code(err.code());
        Self::new(code, err.to_string())
    }
}

impl From<RenderError> for ApiError {
    fn from(err: RenderError) -> Self {
        let code = err.code();
        Self::new(code, err.to_string())
    }
}

/// Returns `true` when an [`EditorError`] represents a benign non-applicable user gesture
/// (`not_applicable` result status in `§6.4`) rather than a rejected/error call.
#[must_use]
pub const fn is_not_applicable_editor_error(err: &EditorError) -> bool {
    matches!(
        err,
        EditorError::CannotExecute { .. }
            | EditorError::History(ravz_editor::history::HistoryError::NothingToUndo)
            | EditorError::History(ravz_editor::history::HistoryError::NothingToRedo)
    )
}
