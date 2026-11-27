//! Native island block specifications and untrusted property snapshots (`§10.3`, `ADR R06`).

use ravz_doc::{PropertyMap, PropertyValue};

use crate::config::RenderMeter;
use crate::error::RenderError;
use crate::style::BlockRole;

/// Integer-only intrinsic/layout size policy declared by an island view (`§10.3`, zero floats).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SizePolicy {
    /// Platform view determines intrinsic size and pushes height via `BlockMetricsReport`.
    Intrinsic,
    /// Fixed logical pixel dimensions (`width_px > 0`, `height_px > 0`).
    Fixed { width_px: u32, height_px: u32 },
    /// Exact integer aspect ratio (`num > 0`, `den > 0`).
    AspectRatio { num: u32, den: u32 },
    /// Fills available inline content width with a minimum height in logical pixels.
    Fill { min_height_px: u32 },
}

impl SizePolicy {
    #[must_use]
    pub const fn is_valid(self) -> bool {
        match self {
            Self::Intrinsic | Self::Fill { .. } => true,
            Self::Fixed {
                width_px,
                height_px,
            } => width_px > 0 && height_px > 0,
            Self::AspectRatio { num, den } => num > 0 && den > 0,
        }
    }
}

/// Interaction capabilities declared for a native island (`§10.3`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub struct IslandInteraction {
    pub focusable: bool,
    pub selectable_as_node: bool,
    pub has_rich_text_slots: bool,
}

/// Mandatory fallback representation used by platforms that do not support an island kind (`§10.3`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct IslandFallback {
    pub placeholder_text: String,
    pub role: BlockRole,
}

/// Declarative registration payload for an island kind inside [`crate::views::ViewSpec`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IslandSpec {
    pub size_policy: SizePolicy,
    pub interaction: IslandInteraction,
    /// Document property key supplying the accessible name/label (if any).
    pub accessible_label_prop: Option<String>,
    pub fallback: IslandFallback,
}

impl IslandSpec {
    pub fn validate(&self) -> Result<(), RenderError> {
        if !self.size_policy.is_valid() {
            return Err(RenderError::InvalidViewRegistry {
                detail: "island size_policy dimensions and aspect ratio terms must be > 0"
                    .to_owned(),
            });
        }
        if self.fallback.placeholder_text.trim().is_empty() {
            return Err(RenderError::InvalidViewRegistry {
                detail: "island fallback placeholder_text must be non-empty".to_owned(),
            });
        }
        if let Some(prop) = &self.accessible_label_prop {
            if prop.trim().is_empty() {
                return Err(RenderError::InvalidViewRegistry {
                    detail: "island accessible_label_prop must be non-empty when set".to_owned(),
                });
            }
        }
        Ok(())
    }
}

/// Rendered island payload attached to a `ViewClass::Island` [`crate::tree::BlockNode`].
///
/// `untrusted_props_json` is explicitly tagged `untrusted: true` in contracts (`§16.2`) so host
/// platform renderers never treat opaque extension properties as engine-sanitized markup.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IslandDescriptor {
    pub kind: String,
    pub untrusted: bool,
    pub untrusted_props_json: String,
    pub size_policy: SizePolicy,
    pub interaction: IslandInteraction,
    pub accessible_label: Option<String>,
    pub fallback: IslandFallback,
}

impl IslandDescriptor {
    pub fn from_block(
        kind: &str,
        props: &PropertyMap,
        spec: &IslandSpec,
        meter: &mut RenderMeter<'_>,
    ) -> Result<Self, RenderError> {
        let untrusted_props_json = encode_untrusted_props_canonical(props);
        meter.check_island_bytes(untrusted_props_json.len())?;

        let accessible_label = match &spec.accessible_label_prop {
            Some(prop_key) => match props.get(prop_key) {
                Some(PropertyValue::String(s)) => {
                    meter.check_attr_bytes(s.len())?;
                    Some(s.clone())
                }
                _ => None,
            },
            None => None,
        };

        Ok(Self {
            kind: kind.to_owned(),
            untrusted: true,
            untrusted_props_json,
            size_policy: spec.size_policy,
            interaction: spec.interaction,
            accessible_label,
            fallback: spec.fallback.clone(),
        })
    }
}

/// Deterministic canonical JSON serializer for opaque island properties (no floats; floats converted
/// to fixed-point integer ratios or string representations so contracts stay float-free).
#[must_use]
pub fn encode_untrusted_props_canonical(props: &PropertyMap) -> String {
    let mut out = String::from("{");
    for (idx, (k, v)) in props.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_escaped_json_str(&mut out, k);
        out.push(':');
        encode_prop_val(&mut out, v);
    }
    out.push('}');
    out
}

fn encode_prop_val(out: &mut String, v: &PropertyValue) {
    const MAX_JS_SAFE_INT: i64 = 9_007_199_254_740_991;
    const MIN_JS_SAFE_INT: i64 = -9_007_199_254_740_991;
    match v {
        PropertyValue::Null => out.push_str("null"),
        PropertyValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        PropertyValue::Int(n) => {
            if (*n > MAX_JS_SAFE_INT) || (*n < MIN_JS_SAFE_INT) {
                push_escaped_json_str(out, &n.to_string());
            } else {
                out.push_str(&n.to_string());
            }
        }
        PropertyValue::Float(f) => {
            // Represent floats as canonical decimal strings to keep JSON contracts float-free.
            push_escaped_json_str(out, &f.to_string());
        }
        PropertyValue::String(s) => push_escaped_json_str(out, s),
        PropertyValue::List(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                encode_prop_val(out, item);
            }
            out.push(']');
        }
        PropertyValue::Map(map) => {
            out.push('{');
            for (i, (k, val)) in map.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                push_escaped_json_str(out, k);
                out.push(':');
                encode_prop_val(out, val);
            }
            out.push('}');
        }
    }
}

pub(crate) fn push_escaped_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || (c as u32) == 0x7F => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
