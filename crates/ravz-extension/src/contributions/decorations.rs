//! Experimental decoration provider declarations (`Phase 5 §9.7`, `experimental` tier).
//!
//! Decorations are transient view-model data (`ravz_editor::plugins::Decoration`) that never enter
//! undo/redo history and never alter persisted document JSON.

use ravz_doc::codes;

use crate::contributions::schema::validate_namespaced_contribution_id;
use crate::diagnostics::ExtDiag;

/// Experimental decoration provider contribution (`§9.7`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtDecorationProviderSpec {
    pub id: String,
    pub handler_name: String,
    pub max_decorations: usize,
}

impl ExtDecorationProviderSpec {
    pub fn validate(
        &self,
        ext_id: &str,
        first_party: bool,
        declared_handlers: &[String],
    ) -> Result<(), ExtDiag> {
        validate_namespaced_contribution_id(ext_id, &self.id, first_party)?;
        if self.max_decorations == 0 || self.max_decorations > 1024 {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                "decoration provider max_decorations must be 1..=1024",
            )
            .with_contribution(&self.id));
        }
        if self.handler_name.trim().is_empty()
            || !declared_handlers.iter().any(|h| h == &self.handler_name)
        {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                format!(
                    "decoration provider '{}' references undeclared handler '{}'",
                    self.id, self.handler_name
                ),
            )
            .with_contribution(&self.id));
        }
        Ok(())
    }
}
