//! Declarative property and inline-attribute constraint schemas and validators (`ADR-X01`).

mod validators;

use ravz_doc::richtext::validate_safe_url;
use ravz_doc::{DocumentError, FiniteF64, PropertyValue};

use crate::plugins::error::ExtensionError;

pub use validators::{DeclarativeInlineValidator, DeclarativePropertyValidator};

/// Normative cross-FFI extension manifest ABI version (`contracts/versions.json`).
pub const EXTENSION_ABI_VERSION: u32 = 1;

/// Maximum custom blocks permitted in one editor manifest (`EXT-ABI-BOUNDED`).
pub const MAX_CUSTOM_BLOCKS: usize = 128;
/// Maximum custom inline node types permitted in one editor manifest (`EXT-ABI-BOUNDED`).
pub const MAX_CUSTOM_INLINES: usize = 64;
/// Maximum custom commands permitted in one editor manifest (`EXT-ABI-BOUNDED`).
pub const MAX_CUSTOM_COMMANDS: usize = 128;
/// Maximum property or attribute fields per block/inline schema (`EXT-ABI-BOUNDED`).
pub const MAX_PROPS_PER_SPEC: usize = 32;
/// Maximum variants in a declarative `Enum` constraint (`EXT-ABI-BOUNDED`).
pub const MAX_ENUM_VARIANTS: usize = 64;
/// Maximum raw byte length of a serialized JSON extension manifest (`512 KiB`).
pub const MAX_MANIFEST_BYTES: usize = 512 * 1024;
/// Maximum permitted string byte limit on a single `PropertyConstraint::String` field.
pub const MAX_PROP_STRING_BYTES: usize = 64 * 1024;

/// Declarative property/attribute validation rule evaluated safely inside pure Rust `std` (`ADR-X01`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PropertyConstraint {
    Boolean {
        default: bool,
    },
    Integer {
        min: Option<i64>,
        max: Option<i64>,
        default: i64,
    },
    Float {
        min: Option<FiniteF64>,
        max: Option<FiniteF64>,
        default: FiniteF64,
    },
    String {
        max_bytes: usize,
        default: String,
    },
    Enum {
        allowed: Vec<String>,
        default: String,
    },
    SafeUrl {
        required: bool,
        default: Option<String>,
    },
}

/// Named field rule inside a [`crate::plugins::declarative::CustomBlockSpec`] or [`crate::plugins::declarative::CustomInlineSpec`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PropertyFieldSpec {
    pub name: String,
    pub required: bool,
    pub constraint: PropertyConstraint,
}

impl PropertyFieldSpec {
    /// Verifies that the field definition and its default value satisfy its own constraints.
    pub fn validate_definition(&self, owner_id: &str) -> Result<(), ExtensionError> {
        if self.name.trim().is_empty() {
            return Err(ExtensionError::InvalidSchema {
                id: owner_id.to_owned(),
                reason: "property field name must not be empty".to_owned(),
            });
        }
        match &self.constraint {
            PropertyConstraint::Boolean { .. } => Ok(()),
            PropertyConstraint::Integer { min, max, default } => {
                if let (Some(lo), Some(hi)) = (min, max) {
                    if lo > hi {
                        return Err(ExtensionError::InvalidSchema {
                            id: owner_id.to_owned(),
                            reason: format!("integer field {:?} has min > max", self.name),
                        });
                    }
                }
                if let Some(lo) = min {
                    if default < lo {
                        return Err(ExtensionError::InvalidSchema {
                            id: owner_id.to_owned(),
                            reason: format!("integer field {:?} default < min", self.name),
                        });
                    }
                }
                if let Some(hi) = max {
                    if default > hi {
                        return Err(ExtensionError::InvalidSchema {
                            id: owner_id.to_owned(),
                            reason: format!("integer field {:?} default > max", self.name),
                        });
                    }
                }
                Ok(())
            }
            PropertyConstraint::Float { min, max, default } => {
                if let (Some(lo), Some(hi)) = (min, max) {
                    if lo > hi {
                        return Err(ExtensionError::InvalidSchema {
                            id: owner_id.to_owned(),
                            reason: format!("float field {:?} has min > max", self.name),
                        });
                    }
                }
                if let Some(lo) = min {
                    if default < lo {
                        return Err(ExtensionError::InvalidSchema {
                            id: owner_id.to_owned(),
                            reason: format!("float field {:?} default < min", self.name),
                        });
                    }
                }
                if let Some(hi) = max {
                    if default > hi {
                        return Err(ExtensionError::InvalidSchema {
                            id: owner_id.to_owned(),
                            reason: format!("float field {:?} default > max", self.name),
                        });
                    }
                }
                Ok(())
            }
            PropertyConstraint::String { max_bytes, default } => {
                if *max_bytes > MAX_PROP_STRING_BYTES {
                    return Err(ExtensionError::AbiBounded {
                        limit_name: "MAX_PROP_STRING_BYTES",
                        limit: MAX_PROP_STRING_BYTES,
                    });
                }
                if default.len() > *max_bytes {
                    return Err(ExtensionError::InvalidSchema {
                        id: owner_id.to_owned(),
                        reason: format!(
                            "string field {:?} default length exceeds max_bytes",
                            self.name
                        ),
                    });
                }
                Ok(())
            }
            PropertyConstraint::Enum { allowed, default } => {
                if allowed.is_empty() {
                    return Err(ExtensionError::InvalidSchema {
                        id: owner_id.to_owned(),
                        reason: format!(
                            "enum field {:?} must list at least 1 allowed value",
                            self.name
                        ),
                    });
                }
                if allowed.len() > MAX_ENUM_VARIANTS {
                    return Err(ExtensionError::AbiBounded {
                        limit_name: "MAX_ENUM_VARIANTS",
                        limit: MAX_ENUM_VARIANTS,
                    });
                }
                if !allowed.iter().any(|v| v == default) {
                    return Err(ExtensionError::InvalidSchema {
                        id: owner_id.to_owned(),
                        reason: format!(
                            "enum field {:?} default {:?} is not in allowed list",
                            self.name, default
                        ),
                    });
                }
                Ok(())
            }
            PropertyConstraint::SafeUrl { required, default } => {
                if let Some(url) = default {
                    validate_safe_url(url).map_err(|cause| ExtensionError::RegistrationFailed {
                        id: owner_id.to_owned(),
                        cause: DocumentError::RichText(cause),
                    })?;
                } else if *required {
                    return Err(ExtensionError::InvalidSchema {
                        id: owner_id.to_owned(),
                        reason: format!(
                            "required SafeUrl field {:?} must specify a safe default URL",
                            self.name
                        ),
                    });
                }
                Ok(())
            }
        }
    }

    #[must_use]
    pub fn default_property_value(&self) -> Option<PropertyValue> {
        match &self.constraint {
            PropertyConstraint::Boolean { default } => Some(PropertyValue::Bool(*default)),
            PropertyConstraint::Integer { default, .. } => Some(PropertyValue::Int(*default)),
            PropertyConstraint::Float { default, .. } => Some(PropertyValue::Float(*default)),
            PropertyConstraint::String { default, .. } => {
                Some(PropertyValue::String(default.clone()))
            }
            PropertyConstraint::Enum { default, .. } => {
                Some(PropertyValue::String(default.clone()))
            }
            PropertyConstraint::SafeUrl { default, .. } => {
                default.as_ref().map(|u| PropertyValue::String(u.clone()))
            }
        }
    }
}
