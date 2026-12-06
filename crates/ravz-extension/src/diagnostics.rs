//! Structured extension diagnostics (`EXT-*`): stable code, ids only, never document content.

use std::fmt;

use ravz_doc::{codes, Code};

/// Diagnostic severity. Errors fail the operation; warnings are reported and the operation proceeds.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct ExtDiagInner {
    code: Code,
    severity: Severity,
    extension: String,
    contribution: Option<String>,
    related_extension: Option<String>,
    message: String,
}

/// One structured diagnostic (`8` bytes on stack via boxed payload).
/// Carries extension and contribution identifiers and a short diagnostic message; it never carries
/// document content or extension-supplied free text beyond validated identifiers.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtDiag(Box<ExtDiagInner>);

impl ExtDiag {
    #[must_use]
    pub fn error(code: Code, extension: impl Into<String>, message: impl Into<String>) -> Self {
        Self(Box::new(ExtDiagInner {
            code,
            severity: Severity::Error,
            extension: extension.into(),
            contribution: None,
            related_extension: None,
            message: message.into(),
        }))
    }

    #[must_use]
    pub fn warning(code: Code, extension: impl Into<String>, message: impl Into<String>) -> Self {
        Self(Box::new(ExtDiagInner {
            code,
            severity: Severity::Warning,
            extension: extension.into(),
            contribution: None,
            related_extension: None,
            message: message.into(),
        }))
    }

    #[must_use]
    pub fn with_contribution(mut self, id: impl Into<String>) -> Self {
        self.0.contribution = Some(id.into());
        self
    }

    #[must_use]
    pub fn with_related(mut self, other: impl Into<String>) -> Self {
        self.0.related_extension = Some(other.into());
        self
    }

    #[must_use]
    pub fn code(&self) -> Code {
        self.0.code
    }

    #[must_use]
    pub fn code_str(&self) -> &'static str {
        self.0.code.id
    }

    #[must_use]
    pub fn severity(&self) -> Severity {
        self.0.severity
    }

    #[must_use]
    pub fn extension(&self) -> &str {
        &self.0.extension
    }

    #[must_use]
    pub fn contribution(&self) -> Option<&str> {
        self.0.contribution.as_deref()
    }

    #[must_use]
    pub fn related_extension(&self) -> Option<&str> {
        self.0.related_extension.as_deref()
    }

    #[must_use]
    pub fn message(&self) -> &str {
        &self.0.message
    }

    /// Canonical single-line rendering used by conformance vectors (`code|severity|ext|contribution|related`).
    #[must_use]
    pub fn canonical(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}",
            self.0.code.id,
            match self.0.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
            },
            self.0.extension,
            self.0.contribution.as_deref().unwrap_or("-"),
            self.0.related_extension.as_deref().unwrap_or("-"),
        )
    }
}

impl fmt::Display for ExtDiag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}] {}: {}",
            self.0.code.id, self.0.extension, self.0.message
        )
    }
}

impl std::error::Error for ExtDiag {}

/// Bounded diagnostic collector. Overflow is recorded once as `LIM-EXT-DIAGNOSTICS`.
#[derive(Clone, Debug)]
pub struct DiagnosticSink {
    items: Vec<ExtDiag>,
    max: usize,
    truncated: bool,
}

impl DiagnosticSink {
    #[must_use]
    pub fn new(max: usize) -> Self {
        Self {
            items: Vec::new(),
            max,
            truncated: false,
        }
    }

    pub fn push(&mut self, d: ExtDiag) {
        if self.items.len() < self.max {
            self.items.push(d);
        } else if !self.truncated {
            self.truncated = true;
            self.items.push(ExtDiag::warning(
                codes::LIM_EXT_DIAGNOSTICS,
                "-",
                "diagnostic collection truncated",
            ));
        }
    }

    pub fn extend(&mut self, ds: impl IntoIterator<Item = ExtDiag>) {
        for d in ds {
            self.push(d);
        }
    }

    #[must_use]
    pub fn items(&self) -> &[ExtDiag] {
        &self.items
    }

    #[must_use]
    pub fn into_vec(self) -> Vec<ExtDiag> {
        self.items
    }

    pub fn take(&mut self) -> Vec<ExtDiag> {
        self.truncated = false;
        std::mem::take(&mut self.items)
    }

    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.items.iter().any(|d| d.severity() == Severity::Error)
    }
}
