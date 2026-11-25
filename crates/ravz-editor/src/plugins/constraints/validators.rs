use ravz_doc::richtext::{validate_safe_url, InlineAttrValue, InlineAttrs};
use ravz_doc::{
    DocumentError, FiniteF64, InlineNodeValidator, PropertyMap, PropertyValidator, PropertyValue,
};

use super::{PropertyConstraint, PropertyFieldSpec};

impl PropertyFieldSpec {
    pub fn validate_property_value(
        &self,
        owner_type: &str,
        value: Option<&PropertyValue>,
    ) -> Result<(), DocumentError> {
        let Some(val) = value else {
            if self.required {
                return Err(DocumentError::InvalidProperty {
                    type_id: owner_type.to_owned(),
                    property: self.name.clone(),
                    reason: "required custom property is missing",
                });
            }
            return Ok(());
        };

        if matches!(val, PropertyValue::Null) && !self.required {
            return Ok(());
        }

        match (&self.constraint, val) {
            (PropertyConstraint::Boolean { .. }, PropertyValue::Bool(_)) => Ok(()),
            (PropertyConstraint::Integer { min, max, .. }, PropertyValue::Int(n)) => {
                if let Some(lo) = min {
                    if n < lo {
                        return Err(DocumentError::InvalidProperty {
                            type_id: owner_type.to_owned(),
                            property: self.name.clone(),
                            reason: "integer property below declared min",
                        });
                    }
                }
                if let Some(hi) = max {
                    if n > hi {
                        return Err(DocumentError::InvalidProperty {
                            type_id: owner_type.to_owned(),
                            property: self.name.clone(),
                            reason: "integer property above declared max",
                        });
                    }
                }
                Ok(())
            }
            (PropertyConstraint::Float { min, max, .. }, PropertyValue::Float(f)) => {
                if let Some(lo) = min {
                    if f < lo {
                        return Err(DocumentError::InvalidProperty {
                            type_id: owner_type.to_owned(),
                            property: self.name.clone(),
                            reason: "float property below declared min",
                        });
                    }
                }
                if let Some(hi) = max {
                    if f > hi {
                        return Err(DocumentError::InvalidProperty {
                            type_id: owner_type.to_owned(),
                            property: self.name.clone(),
                            reason: "float property above declared max",
                        });
                    }
                }
                Ok(())
            }
            (PropertyConstraint::Float { min, max, .. }, PropertyValue::Int(n)) => {
                let Some(f) = FiniteF64::new(*n as f64) else {
                    return Err(DocumentError::InvalidProperty {
                        type_id: owner_type.to_owned(),
                        property: self.name.clone(),
                        reason: "numeric property is non-finite",
                    });
                };
                if let Some(lo) = min {
                    if f < *lo {
                        return Err(DocumentError::InvalidProperty {
                            type_id: owner_type.to_owned(),
                            property: self.name.clone(),
                            reason: "float property below declared min",
                        });
                    }
                }
                if let Some(hi) = max {
                    if f > *hi {
                        return Err(DocumentError::InvalidProperty {
                            type_id: owner_type.to_owned(),
                            property: self.name.clone(),
                            reason: "float property above declared max",
                        });
                    }
                }
                Ok(())
            }
            (PropertyConstraint::String { max_bytes, .. }, PropertyValue::String(s)) => {
                if s.len() > *max_bytes {
                    return Err(DocumentError::InvalidProperty {
                        type_id: owner_type.to_owned(),
                        property: self.name.clone(),
                        reason: "string property exceeds max_bytes",
                    });
                }
                Ok(())
            }
            (PropertyConstraint::Enum { allowed, .. }, PropertyValue::String(s)) => {
                if !allowed.iter().any(|a| a == s) {
                    return Err(DocumentError::InvalidProperty {
                        type_id: owner_type.to_owned(),
                        property: self.name.clone(),
                        reason: "enum property value is not in allowed list",
                    });
                }
                Ok(())
            }
            (PropertyConstraint::SafeUrl { required, .. }, PropertyValue::String(s)) => {
                if s.trim().is_empty() && !*required {
                    return Ok(());
                }
                let normalized = validate_safe_url(s)?;
                if &normalized != s {
                    return Err(DocumentError::RichText(
                        ravz_doc::richtext::RichTextError::UnsafeUrl {
                            url: s.clone(),
                            reason: "url contains untrimmed whitespace",
                        },
                    ));
                }
                Ok(())
            }
            _ => Err(DocumentError::InvalidProperty {
                type_id: owner_type.to_owned(),
                property: self.name.clone(),
                reason: "property value type does not match declarative constraint",
            }),
        }
    }

    pub fn validate_inline_attr_value(
        &self,
        inline_kind: &str,
        value: Option<&InlineAttrValue>,
    ) -> Result<(), DocumentError> {
        let converted = value.map(|v| match v {
            InlineAttrValue::Bool(b) => PropertyValue::Bool(*b),
            InlineAttrValue::Int(n) => PropertyValue::Int(*n),
            InlineAttrValue::Float(f) => PropertyValue::Float(*f),
            InlineAttrValue::String(s) => PropertyValue::String(s.clone()),
        });
        self.validate_property_value(inline_kind, converted.as_ref())
    }
}

/// Pure-`std` runtime validator implementing [`PropertyValidator`] from declarative fields.
#[derive(Clone, Debug)]
pub struct DeclarativePropertyValidator {
    pub owner_type: String,
    pub fields: Vec<PropertyFieldSpec>,
}

impl PropertyValidator for DeclarativePropertyValidator {
    fn default_properties(&self) -> PropertyMap {
        let mut map = PropertyMap::new();
        for field in &self.fields {
            if let Some(v) = field.default_property_value() {
                map.insert(field.name.clone(), v);
            }
        }
        map
    }

    fn validate(&self, props: &PropertyMap) -> Result<(), DocumentError> {
        for field in &self.fields {
            field.validate_property_value(&self.owner_type, props.get(&field.name))?;
        }
        for key in props.keys() {
            if !self.fields.iter().any(|f| &f.name == key) {
                return Err(DocumentError::InvalidProperty {
                    type_id: self.owner_type.clone(),
                    property: key.clone(),
                    reason: "undeclared property on declarative custom block",
                });
            }
        }
        Ok(())
    }
}

/// Pure-`std` runtime attribute validator implementing [`InlineNodeValidator`] (`ADR-X04`).
#[derive(Clone, Debug)]
pub struct DeclarativeInlineValidator {
    pub kind_name: String,
    pub attributes: Vec<PropertyFieldSpec>,
}

impl InlineNodeValidator for DeclarativeInlineValidator {
    fn kind(&self) -> &str {
        &self.kind_name
    }

    fn validate_attrs(&self, attrs: &InlineAttrs) -> Result<(), DocumentError> {
        for field in &self.attributes {
            field.validate_inline_attr_value(&self.kind_name, attrs.get(&field.name))?;
        }
        for key in attrs.keys() {
            if !self.attributes.iter().any(|f| &f.name == key) {
                return Err(DocumentError::InvalidProperty {
                    type_id: self.kind_name.clone(),
                    property: key.clone(),
                    reason: "undeclared attribute on declarative custom inline node",
                });
            }
        }
        Ok(())
    }
}
