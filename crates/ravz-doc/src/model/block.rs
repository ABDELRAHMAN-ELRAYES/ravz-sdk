use std::collections::BTreeMap;
use std::fmt;

use crate::richtext::{validate_safe_url, FiniteF64, RichText};

use crate::model::error::DocumentError;
use crate::model::ids::{BlockId, ParentId};
use crate::ordering::PositionKey;

/// Registered block type identifier (e.g., `"core.paragraph"`, `"core.heading"`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct BlockTypeId(String);

impl BlockTypeId {
    pub fn new(raw: impl Into<String>) -> Result<Self, DocumentError> {
        let s = raw.into();
        if s.trim().is_empty() {
            return Err(DocumentError::UnknownBlockType { type_id: s });
        }
        Ok(Self(s))
    }

    #[must_use]
    pub fn from_static(s: &'static str) -> Self {
        Self(s.to_owned())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for BlockTypeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Typed property value stored on a [`Block`] or [`DocumentMetadata`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PropertyValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(FiniteF64),
    String(String),
    List(Vec<PropertyValue>),
    Map(BTreeMap<String, PropertyValue>),
}

/// Deterministic sorted key-value map for block properties.
pub type PropertyMap = BTreeMap<String, PropertyValue>;

/// Host-owned external media reference (`ADR-D07`), validated for URL scheme safety (`TXT-005`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MediaRef {
    pub asset_id: Option<String>,
    pub uri: Option<String>,
}

impl MediaRef {
    /// Validates that at least one of `asset_id` or `uri` is present and that any `uri`
    /// passes the safe URL scheme allowlist (`TXT-UNSAFE-URL`).
    pub fn validate(&self, owner_type: &str) -> Result<(), DocumentError> {
        let has_asset = self
            .asset_id
            .as_ref()
            .is_some_and(|id| !id.trim().is_empty());
        if let Some(asset) = &self.asset_id {
            if asset.trim().is_empty() {
                return Err(DocumentError::InvalidProperty {
                    type_id: owner_type.to_owned(),
                    property: "asset_id".to_owned(),
                    reason: "asset_id must not be empty when provided",
                });
            }
        }

        let has_uri = if let Some(uri) = &self.uri {
            let normalized = validate_safe_url(uri)?;
            if &normalized != uri {
                return Err(DocumentError::RichText(
                    crate::richtext::RichTextError::UnsafeUrl {
                        url: uri.clone(),
                        reason: "media URI contains untrimmed whitespace",
                    },
                ));
            }
            true
        } else {
            false
        };

        if !has_asset && !has_uri {
            return Err(DocumentError::InvalidProperty {
                type_id: owner_type.to_owned(),
                property: "source".to_owned(),
                reason: "media block requires a non-empty asset_id or safe uri",
            });
        }
        Ok(())
    }
}

/// Canonical block record stored in `Document::blocks`.
///
/// Each block owns its single authoritative `parent_id` and `position` (`ADR-D01`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Block {
    pub id: BlockId,
    pub block_type: BlockTypeId,
    pub parent_id: ParentId,
    pub position: PositionKey,
    pub content: RichText,
    pub properties: PropertyMap,
}

/// Unpositioned payload used when inserting a new block into a [`crate::Document`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NewBlock {
    pub id: Option<BlockId>,
    pub block_type: BlockTypeId,
    pub content: RichText,
    pub properties: Option<PropertyMap>,
}

impl NewBlock {
    #[must_use]
    pub fn paragraph(text: impl Into<String>) -> Self {
        Self {
            id: None,
            block_type: BlockTypeId::from_static("core.paragraph"),
            content: RichText::plain(text),
            properties: None,
        }
    }

    #[must_use]
    pub fn with_id(mut self, id: BlockId) -> Self {
        self.id = Some(id);
        self
    }

    #[must_use]
    pub fn with_properties(mut self, properties: PropertyMap) -> Self {
        self.properties = Some(properties);
        self
    }
}
