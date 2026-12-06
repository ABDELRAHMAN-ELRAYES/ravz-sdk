//! Read-only post-commit event observer declarations (`Phase 5 §9.7`, `T2` experimental).

use ravz_doc::codes;

use crate::contributions::schema::validate_namespaced_contribution_id;
use crate::diagnostics::ExtDiag;

/// Event topic an extension observer can subscribe to (`§9.7`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[non_exhaustive]
pub enum ExtEventTopic {
    Commit,
    SelectionChange,
    Lifecycle,
}

impl ExtEventTopic {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "commit" => Some(Self::Commit),
            "selection_change" => Some(Self::SelectionChange),
            "lifecycle" => Some(Self::Lifecycle),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Commit => "commit",
            Self::SelectionChange => "selection_change",
            Self::Lifecycle => "lifecycle",
        }
    }
}

/// Read-only event subscription declaration (`§9.7`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtEventSubscriptionSpec {
    pub id: String,
    pub topic: ExtEventTopic,
    pub handler_name: String,
}

impl ExtEventSubscriptionSpec {
    pub fn validate(
        &self,
        ext_id: &str,
        first_party: bool,
        declared_handlers: &[String],
    ) -> Result<(), ExtDiag> {
        validate_namespaced_contribution_id(ext_id, &self.id, first_party)?;
        if self.handler_name.trim().is_empty()
            || !declared_handlers.iter().any(|h| h == &self.handler_name)
        {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                format!(
                    "event subscription '{}' references undeclared handler '{}'",
                    self.id, self.handler_name
                ),
            )
            .with_contribution(&self.id));
        }
        Ok(())
    }
}
