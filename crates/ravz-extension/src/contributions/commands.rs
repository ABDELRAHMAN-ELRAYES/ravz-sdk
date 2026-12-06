//! Command contributions: declarative templates (`T1`, stable) and handler references
//! (`T2`, experimental) (`Phase 5 §9.2`).

use ravz_doc::{codes, PropertyMap};
use ravz_editor::plugins::PropertyFieldSpec;

use crate::contributions::schema::validate_namespaced_contribution_id;
use crate::contributions::templates::{CommandTemplate, WhenCondition};
use crate::diagnostics::ExtDiag;
use crate::limits::ExtensionLimits;

/// Execution backing of a contributed command (`§9.2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CommandExecKind {
    /// Portable declarative template evaluated purely in Rust (`T1`, stable candidate).
    Template(CommandTemplate),
    /// Reference to a named host handler declared in `manifest.handlers` (`T2`, experimental).
    Handler { handler_name: String },
    /// First-party built-in command alias (used exclusively by `ravz.builtins` dogfooding in `§8.6`).
    BuiltinAlias { builtin_name: String },
}

/// Complete command contribution specification (`§9.2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtCommandSpec {
    pub id: String,
    pub params: Vec<PropertyFieldSpec>,
    pub when: WhenCondition,
    pub active_when: Option<WhenCondition>,
    pub exec: CommandExecKind,
}

impl ExtCommandSpec {
    pub fn validate(
        &self,
        ext_id: &str,
        first_party: bool,
        declared_handlers: &[String],
        limits: &ExtensionLimits,
    ) -> Result<(), ExtDiag> {
        validate_namespaced_contribution_id(ext_id, &self.id, first_party)?;
        self.when.validate(ext_id, 0)?;
        if let Some(aw) = &self.active_when {
            aw.validate(ext_id, 0)?;
        }
        for p in &self.params {
            p.validate_definition(&self.id).map_err(|e| {
                ExtDiag::error(codes::EXT_008, ext_id, e.to_string()).with_contribution(&self.id)
            })?;
        }
        match &self.exec {
            CommandExecKind::Template(tpl) => {
                tpl.validate(ext_id, &self.id, &self.params, limits)?;
            }
            CommandExecKind::Handler { handler_name } => {
                if handler_name.trim().is_empty()
                    || !declared_handlers.iter().any(|h| h == handler_name)
                {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        format!(
                            "command '{}' references undeclared handler '{handler_name}'",
                            self.id
                        ),
                    )
                    .with_contribution(&self.id));
                }
            }
            CommandExecKind::BuiltinAlias { builtin_name } => {
                if !first_party || builtin_name.trim().is_empty() {
                    return Err(ExtDiag::error(
                        codes::EXT_009,
                        ext_id,
                        "BuiltinAlias is reserved for first-party ravz.builtins registration",
                    )
                    .with_contribution(&self.id));
                }
            }
        }
        Ok(())
    }

    /// Validates runtime command `args` against `self.params`, populating defaults for omitted fields.
    pub fn validate_and_fill_args(&self, args: &PropertyMap) -> Result<PropertyMap, String> {
        for key in args.keys() {
            if !self.params.iter().any(|p| &p.name == key) {
                return Err(format!(
                    "unknown parameter '{key}' for command '{}'",
                    self.id
                ));
            }
        }
        let mut out = PropertyMap::new();
        for p in &self.params {
            match args.get(&p.name) {
                Some(v) => {
                    p.validate_property_value(&self.id, Some(v))
                        .map_err(|e| e.to_string())?;
                    out.insert(p.name.clone(), v.clone());
                }
                None => {
                    if p.required {
                        return Err(format!(
                            "missing required parameter '{}' for command '{}'",
                            p.name, self.id
                        ));
                    }
                    if let Some(def) = p.default_property_value() {
                        out.insert(p.name.clone(), def);
                    }
                }
            }
        }
        Ok(out)
    }
}
