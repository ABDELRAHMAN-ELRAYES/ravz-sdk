use crate::richtext::{validate_safe_color_token, validate_safe_url, InlineAttrValue, InlineAttrs};

use crate::model::block::{MediaRef, PropertyMap, PropertyValue};
use crate::model::error::DocumentError;

use super::builtins::builtin;
use super::{InlineNodeValidator, PropertyValidator};

fn reject_unknown_keys(
    type_id: &'static str,
    props: &PropertyMap,
    allowed: &[&str],
) -> Result<(), DocumentError> {
    for key in props.keys() {
        if !allowed.iter().any(|k| k == key) {
            return Err(DocumentError::InvalidProperty {
                type_id: type_id.to_owned(),
                property: key.clone(),
                reason: "unexpected property key for block schema",
            });
        }
    }
    Ok(())
}

fn validate_optional_block_colors(
    type_id: &'static str,
    props: &PropertyMap,
) -> Result<(), DocumentError> {
    for key in ["text_color", "background_color"] {
        match props.get(key) {
            None | Some(PropertyValue::Null) => {}
            Some(PropertyValue::String(s)) if s.is_empty() => {}
            Some(PropertyValue::String(s)) => {
                validate_safe_color_token(s).map_err(|_| DocumentError::InvalidProperty {
                    type_id: type_id.to_owned(),
                    property: key.to_owned(),
                    reason: "color must be a safe token or hex color",
                })?;
            }
            _ => {
                return Err(DocumentError::InvalidProperty {
                    type_id: type_id.to_owned(),
                    property: key.to_owned(),
                    reason: "color property must be a string or null",
                });
            }
        }
    }
    Ok(())
}

#[derive(Debug)]
pub(super) struct EmptyPropertyValidator {
    pub type_id: &'static str,
}

impl PropertyValidator for EmptyPropertyValidator {
    fn default_properties(&self) -> PropertyMap {
        PropertyMap::new()
    }

    fn validate(&self, props: &PropertyMap) -> Result<(), DocumentError> {
        reject_unknown_keys(self.type_id, props, &["text_color", "background_color"])?;
        validate_optional_block_colors(self.type_id, props)
    }
}

#[derive(Debug)]
pub(super) struct HeadingPropertyValidator;

impl PropertyValidator for HeadingPropertyValidator {
    fn default_properties(&self) -> PropertyMap {
        let mut m = PropertyMap::new();
        m.insert("level".to_owned(), PropertyValue::Int(1));
        m
    }

    fn validate(&self, props: &PropertyMap) -> Result<(), DocumentError> {
        reject_unknown_keys(
            builtin::HEADING,
            props,
            &["level", "text_color", "background_color"],
        )?;
        validate_optional_block_colors(builtin::HEADING, props)?;
        match props.get("level") {
            Some(PropertyValue::Int(1..=3)) => Ok(()),
            _ => Err(DocumentError::InvalidProperty {
                type_id: builtin::HEADING.to_owned(),
                property: "level".to_owned(),
                reason: "heading level is required and must be 1, 2, or 3",
            }),
        }
    }
}

#[derive(Debug)]
pub(super) struct NumberedListPropertyValidator;

impl PropertyValidator for NumberedListPropertyValidator {
    fn default_properties(&self) -> PropertyMap {
        PropertyMap::new()
    }

    fn validate(&self, props: &PropertyMap) -> Result<(), DocumentError> {
        reject_unknown_keys(
            builtin::NUMBERED_LIST_ITEM,
            props,
            &["start", "text_color", "background_color"],
        )?;
        validate_optional_block_colors(builtin::NUMBERED_LIST_ITEM, props)?;
        match props.get("start") {
            None | Some(PropertyValue::Null) => Ok(()),
            Some(PropertyValue::Int(n)) if *n >= 1 && *n <= i64::from(u32::MAX) => Ok(()),
            _ => Err(DocumentError::InvalidProperty {
                type_id: builtin::NUMBERED_LIST_ITEM.to_owned(),
                property: "start".to_owned(),
                reason: "optional start must be an integer in 1..=u32::MAX",
            }),
        }
    }
}

#[derive(Debug)]
pub(super) struct TodoPropertyValidator;

impl PropertyValidator for TodoPropertyValidator {
    fn default_properties(&self) -> PropertyMap {
        let mut m = PropertyMap::new();
        m.insert("checked".to_owned(), PropertyValue::Bool(false));
        m
    }

    fn validate(&self, props: &PropertyMap) -> Result<(), DocumentError> {
        reject_unknown_keys(
            builtin::TODO_ITEM,
            props,
            &["checked", "text_color", "background_color"],
        )?;
        validate_optional_block_colors(builtin::TODO_ITEM, props)?;
        match props.get("checked") {
            Some(PropertyValue::Bool(_)) => Ok(()),
            _ => Err(DocumentError::InvalidProperty {
                type_id: builtin::TODO_ITEM.to_owned(),
                property: "checked".to_owned(),
                reason: "checked boolean property is required",
            }),
        }
    }
}

#[derive(Debug)]
pub(super) struct CalloutPropertyValidator;

impl PropertyValidator for CalloutPropertyValidator {
    fn default_properties(&self) -> PropertyMap {
        let mut m = PropertyMap::new();
        m.insert("tone".to_owned(), PropertyValue::String("info".to_owned()));
        m
    }

    fn validate(&self, props: &PropertyMap) -> Result<(), DocumentError> {
        reject_unknown_keys(
            builtin::CALLOUT,
            props,
            &["icon", "tone", "text_color", "background_color"],
        )?;
        validate_optional_block_colors(builtin::CALLOUT, props)?;
        match props.get("tone") {
            Some(PropertyValue::String(s)) if !s.trim().is_empty() => {}
            _ => {
                return Err(DocumentError::InvalidProperty {
                    type_id: builtin::CALLOUT.to_owned(),
                    property: "tone".to_owned(),
                    reason: "tone must be a non-empty string",
                });
            }
        }
        match props.get("icon") {
            None | Some(PropertyValue::Null) => Ok(()),
            Some(PropertyValue::String(s)) if !s.is_empty() => Ok(()),
            _ => Err(DocumentError::InvalidProperty {
                type_id: builtin::CALLOUT.to_owned(),
                property: "icon".to_owned(),
                reason: "optional icon must be a non-empty string or null",
            }),
        }
    }
}

#[derive(Debug)]
pub(super) struct TogglePropertyValidator;

impl PropertyValidator for TogglePropertyValidator {
    fn default_properties(&self) -> PropertyMap {
        let mut m = PropertyMap::new();
        m.insert("collapsed_default".to_owned(), PropertyValue::Bool(false));
        m
    }

    fn validate(&self, props: &PropertyMap) -> Result<(), DocumentError> {
        reject_unknown_keys(
            builtin::TOGGLE,
            props,
            &["collapsed_default", "text_color", "background_color"],
        )?;
        validate_optional_block_colors(builtin::TOGGLE, props)?;
        match props.get("collapsed_default") {
            Some(PropertyValue::Bool(_)) => Ok(()),
            _ => Err(DocumentError::InvalidProperty {
                type_id: builtin::TOGGLE.to_owned(),
                property: "collapsed_default".to_owned(),
                reason: "collapsed_default boolean property is required",
            }),
        }
    }
}

#[derive(Debug)]
pub(super) struct ImagePropertyValidator;

impl PropertyValidator for ImagePropertyValidator {
    fn default_properties(&self) -> PropertyMap {
        let mut m = PropertyMap::new();
        m.insert("alt".to_owned(), PropertyValue::String(String::new()));
        m.insert(
            "asset_id".to_owned(),
            PropertyValue::String("pending-image".to_owned()),
        );
        m
    }

    fn validate(&self, props: &PropertyMap) -> Result<(), DocumentError> {
        reject_unknown_keys(
            builtin::IMAGE,
            props,
            &[
                "asset_id",
                "uri",
                "alt",
                "caption",
                "width",
                "height",
                "aspect_ratio",
            ],
        )?;
        let asset_id = extract_opt_string(builtin::IMAGE, props, "asset_id")?;
        let uri = extract_opt_string(builtin::IMAGE, props, "uri")?;
        MediaRef { asset_id, uri }.validate(builtin::IMAGE)?;

        match props.get("alt") {
            Some(PropertyValue::String(_)) => {}
            _ => {
                return Err(DocumentError::InvalidProperty {
                    type_id: builtin::IMAGE.to_owned(),
                    property: "alt".to_owned(),
                    reason: "alt string property is required",
                });
            }
        }
        let _ = extract_opt_string(builtin::IMAGE, props, "caption")?;

        for dim in ["width", "height"] {
            match props.get(dim) {
                None | Some(PropertyValue::Null) => {}
                Some(PropertyValue::Int(v)) if *v > 0 => {}
                _ => {
                    return Err(DocumentError::InvalidProperty {
                        type_id: builtin::IMAGE.to_owned(),
                        property: dim.to_owned(),
                        reason: "optional image dimension must be a positive integer",
                    });
                }
            }
        }
        match props.get("aspect_ratio") {
            None | Some(PropertyValue::Null) => {}
            Some(PropertyValue::Float(f)) if f.as_f64() > 0.0 => {}
            Some(PropertyValue::Int(v)) if *v > 0 => {}
            _ => {
                return Err(DocumentError::InvalidProperty {
                    type_id: builtin::IMAGE.to_owned(),
                    property: "aspect_ratio".to_owned(),
                    reason: "optional aspect_ratio must be a positive number",
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
pub(super) struct FilePropertyValidator;

impl PropertyValidator for FilePropertyValidator {
    fn default_properties(&self) -> PropertyMap {
        let mut m = PropertyMap::new();
        m.insert(
            "file_name".to_owned(),
            PropertyValue::String("attachment.bin".to_owned()),
        );
        m.insert("byte_size".to_owned(), PropertyValue::Int(0));
        m.insert(
            "mime".to_owned(),
            PropertyValue::String("application/octet-stream".to_owned()),
        );
        m.insert(
            "asset_id".to_owned(),
            PropertyValue::String("pending-asset".to_owned()),
        );
        m
    }

    fn validate(&self, props: &PropertyMap) -> Result<(), DocumentError> {
        reject_unknown_keys(
            builtin::FILE,
            props,
            &[
                "asset_id",
                "uri",
                "file_name",
                "byte_size",
                "mime",
                "caption",
            ],
        )?;
        let asset_id = extract_opt_string(builtin::FILE, props, "asset_id")?;
        let uri = extract_opt_string(builtin::FILE, props, "uri")?;
        MediaRef { asset_id, uri }.validate(builtin::FILE)?;
        let _ = extract_opt_string(builtin::FILE, props, "caption")?;

        for req_str in ["file_name", "mime"] {
            match props.get(req_str) {
                Some(PropertyValue::String(s)) if !s.trim().is_empty() => {}
                _ => {
                    return Err(DocumentError::InvalidProperty {
                        type_id: builtin::FILE.to_owned(),
                        property: req_str.to_owned(),
                        reason: "required non-empty string property missing or invalid",
                    });
                }
            }
        }
        match props.get("byte_size") {
            Some(PropertyValue::Int(v)) if *v >= 0 => Ok(()),
            _ => Err(DocumentError::InvalidProperty {
                type_id: builtin::FILE.to_owned(),
                property: "byte_size".to_owned(),
                reason: "byte_size must be a non-negative integer",
            }),
        }
    }
}

#[derive(Debug)]
pub(super) struct CodePropertyValidator;

impl PropertyValidator for CodePropertyValidator {
    fn default_properties(&self) -> PropertyMap {
        let mut m = PropertyMap::new();
        m.insert(
            "language".to_owned(),
            PropertyValue::String("plain".to_owned()),
        );
        m
    }

    fn validate(&self, props: &PropertyMap) -> Result<(), DocumentError> {
        reject_unknown_keys(
            builtin::CODE,
            props,
            &["language", "caption", "text_color", "background_color"],
        )?;
        validate_optional_block_colors(builtin::CODE, props)?;
        let _ = extract_opt_string(builtin::CODE, props, "caption")?;
        match props.get("language") {
            Some(PropertyValue::String(_)) => Ok(()),
            _ => Err(DocumentError::InvalidProperty {
                type_id: builtin::CODE.to_owned(),
                property: "language".to_owned(),
                reason: "language string property is required",
            }),
        }
    }
}

#[derive(Debug)]
pub(super) struct BookmarkPropertyValidator;

impl PropertyValidator for BookmarkPropertyValidator {
    fn default_properties(&self) -> PropertyMap {
        let mut m = PropertyMap::new();
        m.insert(
            "url".to_owned(),
            PropertyValue::String("https://example.com".to_owned()),
        );
        m
    }

    fn validate(&self, props: &PropertyMap) -> Result<(), DocumentError> {
        reject_unknown_keys(
            builtin::BOOKMARK,
            props,
            &["url", "title", "description", "site_name"],
        )?;
        match props.get("url") {
            Some(PropertyValue::String(u)) => {
                let normalized = validate_safe_url(u)?;
                if &normalized != u {
                    return Err(DocumentError::RichText(
                        crate::richtext::RichTextError::UnsafeUrl {
                            url: u.clone(),
                            reason: "bookmark url contains untrimmed whitespace",
                        },
                    ));
                }
            }
            _ => {
                return Err(DocumentError::InvalidProperty {
                    type_id: builtin::BOOKMARK.to_owned(),
                    property: "url".to_owned(),
                    reason: "bookmark requires a safe string 'url'",
                });
            }
        }
        let _ = extract_opt_string(builtin::BOOKMARK, props, "title")?;
        let _ = extract_opt_string(builtin::BOOKMARK, props, "description")?;
        let _ = extract_opt_string(builtin::BOOKMARK, props, "site_name")?;
        Ok(())
    }
}

pub const MAX_TABLE_COLUMNS: usize = 32;
pub const MAX_TABLE_ROWS: usize = 512;

#[derive(Debug)]
pub(super) struct TablePropertyValidator;

impl PropertyValidator for TablePropertyValidator {
    fn default_properties(&self) -> PropertyMap {
        let mut m = PropertyMap::new();
        m.insert("columns".to_owned(), PropertyValue::Int(2));
        m.insert("has_header_row".to_owned(), PropertyValue::Bool(true));
        m.insert(
            "rows".to_owned(),
            PropertyValue::List(vec![
                PropertyValue::List(vec![
                    PropertyValue::String(String::new()),
                    PropertyValue::String(String::new()),
                ]),
                PropertyValue::List(vec![
                    PropertyValue::String(String::new()),
                    PropertyValue::String(String::new()),
                ]),
            ]),
        );
        m
    }

    fn validate(&self, props: &PropertyMap) -> Result<(), DocumentError> {
        reject_unknown_keys(
            builtin::TABLE,
            props,
            &[
                "columns",
                "has_header_row",
                "rows",
                "column_widths",
                "column_alignments",
                "column_valignments",
                "column_colors",
                "row_colors",
            ],
        )?;
        let cols = match props.get("columns") {
            Some(PropertyValue::Int(c))
                if *c >= 1 && usize::try_from(*c).is_ok_and(|u| u <= MAX_TABLE_COLUMNS) =>
            {
                usize::try_from(*c).unwrap_or(1)
            }
            _ => {
                return Err(DocumentError::InvalidProperty {
                    type_id: builtin::TABLE.to_owned(),
                    property: "columns".to_owned(),
                    reason: "table 'columns' is required and must be in 1..=32",
                });
            }
        };
        match props.get("has_header_row") {
            Some(PropertyValue::Bool(_)) => {}
            _ => {
                return Err(DocumentError::InvalidProperty {
                    type_id: builtin::TABLE.to_owned(),
                    property: "has_header_row".to_owned(),
                    reason: "table 'has_header_row' boolean property is required",
                });
            }
        }
        let Some(PropertyValue::List(rows)) = props.get("rows") else {
            return Err(DocumentError::InvalidProperty {
                type_id: builtin::TABLE.to_owned(),
                property: "rows".to_owned(),
                reason: "table 'rows' must be a non-empty list of string row arrays",
            });
        };
        if rows.is_empty() || rows.len() > MAX_TABLE_ROWS {
            return Err(DocumentError::InvalidProperty {
                type_id: builtin::TABLE.to_owned(),
                property: "rows".to_owned(),
                reason: "table 'rows' length must be in 1..=512",
            });
        }
        for row_val in rows {
            let PropertyValue::List(cells) = row_val else {
                return Err(DocumentError::InvalidProperty {
                    type_id: builtin::TABLE.to_owned(),
                    property: "rows".to_owned(),
                    reason: "every table row must be an array of string cells",
                });
            };
            if cells.len() != cols {
                return Err(DocumentError::InvalidProperty {
                    type_id: builtin::TABLE.to_owned(),
                    property: "rows".to_owned(),
                    reason: "every table row length must match 'columns'",
                });
            }
            for cell in cells {
                if !matches!(cell, PropertyValue::String(_)) {
                    return Err(DocumentError::InvalidProperty {
                        type_id: builtin::TABLE.to_owned(),
                        property: "rows".to_owned(),
                        reason: "table cell value must be a string",
                    });
                }
            }
        }
        if let Some(PropertyValue::List(widths)) = props.get("column_widths") {
            if widths.len() != cols {
                return Err(DocumentError::InvalidProperty {
                    type_id: builtin::TABLE.to_owned(),
                    property: "column_widths".to_owned(),
                    reason: "column_widths length must match columns",
                });
            }
            for w in widths {
                match w {
                    PropertyValue::Int(px) if (60..=1200).contains(px) => {}
                    _ => {
                        return Err(DocumentError::InvalidProperty {
                            type_id: builtin::TABLE.to_owned(),
                            property: "column_widths".to_owned(),
                            reason: "each column width must be an integer in 60..=1200",
                        });
                    }
                }
            }
        }
        if let Some(PropertyValue::List(aligns)) = props.get("column_alignments") {
            if aligns.len() != cols {
                return Err(DocumentError::InvalidProperty {
                    type_id: builtin::TABLE.to_owned(),
                    property: "column_alignments".to_owned(),
                    reason: "column_alignments length must match columns",
                });
            }
            for a in aligns {
                match a {
                    PropertyValue::String(s)
                        if matches!(s.as_str(), "left" | "center" | "right") => {}
                    _ => {
                        return Err(DocumentError::InvalidProperty {
                            type_id: builtin::TABLE.to_owned(),
                            property: "column_alignments".to_owned(),
                            reason: "column alignment must be 'left', 'center', or 'right'",
                        });
                    }
                }
            }
        }
        if let Some(PropertyValue::List(valigns)) = props.get("column_valignments") {
            if valigns.len() != cols {
                return Err(DocumentError::InvalidProperty {
                    type_id: builtin::TABLE.to_owned(),
                    property: "column_valignments".to_owned(),
                    reason: "column_valignments length must match columns",
                });
            }
            for a in valigns {
                match a {
                    PropertyValue::String(s)
                        if matches!(s.as_str(), "top" | "middle" | "bottom") => {}
                    _ => {
                        return Err(DocumentError::InvalidProperty {
                            type_id: builtin::TABLE.to_owned(),
                            property: "column_valignments".to_owned(),
                            reason:
                                "column vertical alignment must be 'top', 'middle', or 'bottom'",
                        });
                    }
                }
            }
        }
        for (key, expected_len) in [("column_colors", cols), ("row_colors", rows.len())] {
            if let Some(PropertyValue::List(entries)) = props.get(key) {
                if entries.len() != expected_len {
                    return Err(DocumentError::InvalidProperty {
                        type_id: builtin::TABLE.to_owned(),
                        property: key.to_owned(),
                        reason: "table color metadata length must match axis count",
                    });
                }
                for entry in entries {
                    let PropertyValue::String(raw) = entry else {
                        return Err(DocumentError::InvalidProperty {
                            type_id: builtin::TABLE.to_owned(),
                            property: key.to_owned(),
                            reason: "table color metadata entries must be strings",
                        });
                    };
                    if !raw.is_empty() {
                        for part in raw.split('|') {
                            let token = part
                                .strip_prefix("text:")
                                .or_else(|| part.strip_prefix("bg:"))
                                .unwrap_or(part);
                            if !token.is_empty() {
                                validate_safe_color_token(token).map_err(|_| {
                                    DocumentError::InvalidProperty {
                                        type_id: builtin::TABLE.to_owned(),
                                        property: key.to_owned(),
                                        reason: "invalid table color token",
                                    }
                                })?;
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
pub(super) struct MentionInlineValidator;

impl InlineNodeValidator for MentionInlineValidator {
    fn kind(&self) -> &str {
        builtin::INLINE_MENTION
    }

    fn validate_attrs(&self, attrs: &InlineAttrs) -> Result<(), DocumentError> {
        for key in attrs.keys() {
            if !matches!(key.as_str(), "id" | "label" | "entity_type") {
                return Err(DocumentError::InvalidProperty {
                    type_id: builtin::INLINE_MENTION.to_owned(),
                    property: key.clone(),
                    reason: "unexpected attribute on inline.mention",
                });
            }
        }
        for req in ["id", "label"] {
            match attrs.get(req) {
                Some(InlineAttrValue::String(s)) if !s.trim().is_empty() => {}
                _ => {
                    return Err(DocumentError::InvalidProperty {
                        type_id: builtin::INLINE_MENTION.to_owned(),
                        property: req.to_owned(),
                        reason: "inline.mention requires non-empty string 'id' and 'label'",
                    });
                }
            }
        }
        if let Some(et) = attrs.get("entity_type") {
            match et {
                InlineAttrValue::String(s)
                    if matches!(s.as_str(), "user" | "page" | "date" | "tag") => {}
                _ => {
                    return Err(DocumentError::InvalidProperty {
                        type_id: builtin::INLINE_MENTION.to_owned(),
                        property: "entity_type".to_owned(),
                        reason: "optional entity_type must be 'user', 'page', 'date', or 'tag'",
                    });
                }
            }
        }
        Ok(())
    }
}

fn extract_opt_string(
    type_id: &'static str,
    props: &PropertyMap,
    key: &'static str,
) -> Result<Option<String>, DocumentError> {
    match props.get(key) {
        None | Some(PropertyValue::Null) => Ok(None),
        Some(PropertyValue::String(s)) => Ok(Some(s.clone())),
        _ => Err(DocumentError::InvalidProperty {
            type_id: type_id.to_owned(),
            property: key.to_owned(),
            reason: "property must be a string or null",
        }),
    }
}
