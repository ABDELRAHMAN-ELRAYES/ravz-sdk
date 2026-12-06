//! Extension manifest types, hostile-input-safe JSON parser, capability checks, and canonical
//! SHA-256 content hashing (`Phase 5 §7`, `EXT-001`..`EXT-008`, `ADR-X01`).

use std::collections::{BTreeMap, BTreeSet};

use ravz_doc::richtext::{InlineAttrValue, InlineAttrs, MarkKind};
use ravz_doc::{
    codes, parse_json_bounded, sha256_hex, BlockTypeId, ChildConstraint, CodecLimits, JsonValue,
    PropertyMap, PropertyValue, TextCapability,
};
use ravz_editor::plugins::{PropertyConstraint, PropertyFieldSpec};
use ravz_render::{
    A11yRole, AttrKey, AttrMapping, AttrTransform, BlockRole, ChildrenLayoutHint, ContentMapping,
    SizePolicy, ViewClass,
};

use crate::compat::{SemVer, VersionRange};
use crate::contributions::{
    CaptureCharClass, ChordSequence, CommandExecKind, CommandTemplate, ExtBlockSpec,
    ExtCommandSpec, ExtDecorationProviderSpec, ExtEventSubscriptionSpec, ExtEventTopic,
    ExtInlineAtomSpec, ExtInputRuleSpec, ExtKeybindingSpec, ExtMarkSpec, ExtNodeViewKind,
    ExtNodeViewSpec, ExtUiItemSpec, InputPattern, InputRuleAction, InsertRelativePos,
    LinearPattern, PlatformTarget, SelectionKindMatch, TemplateStep, UiItemKind, ValueExpr,
    WhenCondition,
};
use crate::diagnostics::ExtDiag;
use crate::limits::ExtensionLimits;
use crate::resolve::{DependencySpec, ResolvableExtension};

/// Declared contribution capability (`§7.3` — contract & review check, NEVER a security permission).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[non_exhaustive]
pub enum Capability {
    Schema,
    Commands,
    Keymaps,
    InputRules,
    UiItems,
    NodeViews,
    Events,
    Decorations,
    Handlers,
}

impl Capability {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "schema" => Some(Self::Schema),
            "commands" => Some(Self::Commands),
            "keymaps" => Some(Self::Keymaps),
            "input_rules" => Some(Self::InputRules),
            "ui_items" => Some(Self::UiItems),
            "node_views" => Some(Self::NodeViews),
            "events" => Some(Self::Events),
            "decorations" => Some(Self::Decorations),
            "handlers" => Some(Self::Handlers),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Schema => "schema",
            Self::Commands => "commands",
            Self::Keymaps => "keymaps",
            Self::InputRules => "input_rules",
            Self::UiItems => "ui_items",
            Self::NodeViews => "node_views",
            Self::Events => "events",
            Self::Decorations => "decorations",
            Self::Handlers => "handlers",
        }
    }

    #[must_use]
    pub const fn is_experimental(self) -> bool {
        matches!(self, Self::Events | Self::Decorations | Self::Handlers)
    }
}

/// Plain-text descriptive metadata (`§7.1`).
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct ExtensionMetadata {
    pub display_name: String,
    pub description: Option<String>,
    pub homepage: Option<String>,
}

/// All contributions owned by an [`ExtensionManifest`] (`§9`).
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct ManifestContributions {
    pub blocks: Vec<ExtBlockSpec>,
    pub inlines: Vec<ExtInlineAtomSpec>,
    pub marks: Vec<ExtMarkSpec>,
    pub commands: Vec<ExtCommandSpec>,
    pub keymaps: Vec<ExtKeybindingSpec>,
    pub input_rules: Vec<ExtInputRuleSpec>,
    pub ui_items: Vec<ExtUiItemSpec>,
    pub node_views: Vec<ExtNodeViewSpec>,
    pub events: Vec<ExtEventSubscriptionSpec>,
    pub decorations: Vec<ExtDecorationProviderSpec>,
}

/// Validated, immutable extension manifest with deterministic SHA-256 `content_hash` (`§7.1`, `§8.3`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtensionManifest {
    pub id: String,
    pub first_party: bool,
    pub version: SemVer,
    pub ravz_api: VersionRange,
    pub uses_experimental: bool,
    pub priority: i32,
    pub platforms: Vec<PlatformTarget>,
    pub capabilities: BTreeSet<Capability>,
    pub dependencies: Vec<DependencySpec>,
    pub handlers: Vec<String>,
    pub metadata: ExtensionMetadata,
    pub contributes: ManifestContributions,
    pub content_hash: String,
}

impl ExtensionManifest {
    /// Parses and validates a third-party JSON extension manifest under `limits`.
    pub fn parse_json(raw: &str, limits: &ExtensionLimits) -> Result<Self, ExtDiag> {
        Self::parse_json_with_policy(raw, limits, false)
    }

    /// Internal entry point allowing first-party `ravz.builtins` dogfooding (`§8.6`).
    pub(crate) fn parse_json_first_party(
        raw: &str,
        limits: &ExtensionLimits,
    ) -> Result<Self, ExtDiag> {
        Self::parse_json_with_policy(raw, limits, true)
    }

    fn parse_json_with_policy(
        raw: &str,
        limits: &ExtensionLimits,
        allow_first_party: bool,
    ) -> Result<Self, ExtDiag> {
        if raw.len() > limits.max_manifest_bytes {
            return Err(ExtDiag::error(
                codes::LIM_EXT_MANIFEST_BYTES,
                "-",
                format!(
                    "manifest size {} exceeds limit {}",
                    raw.len(),
                    limits.max_manifest_bytes
                ),
            ));
        }

        // Pre-scan raw JSON to reject duplicate object keys, forbidden prototype-pollution keys
        // (`__proto__`, `constructor`, `prototype`), and floating-point numbers (`§7.1`, `§19.2`).
        reject_duplicate_or_forbidden_json_keys_and_floats(raw)?;

        let codec_limits = CodecLimits {
            max_payload_bytes: limits.max_manifest_bytes,
            max_blocks: 4096,
            max_json_depth: limits.max_json_depth,
            max_block_text_bytes: limits.max_manifest_bytes,
        };
        let val = parse_json_bounded(raw, &codec_limits).map_err(|e| {
            let code = if e.to_string().contains("depth") {
                codes::LIM_EXT_DEPTH
            } else {
                codes::EXT_001
            };
            ExtDiag::error(code, "-", format!("invalid manifest JSON: {e}"))
        })?;

        let obj = val
            .as_object()
            .ok_or_else(|| ExtDiag::error(codes::EXT_001, "-", "manifest must be a JSON object"))?;

        ensure_known_keys(
            obj,
            &[
                "id",
                "version",
                "ravzApi",
                "usesExperimental",
                "priority",
                "platforms",
                "capabilities",
                "dependencies",
                "handlers",
                "metadata",
                "contributes",
            ],
            "-",
            "manifest",
        )?;

        let id = req_string(obj, "id", "-", limits)?;
        validate_extension_id(&id, allow_first_party)?;

        let ver_str = req_string(obj, "version", &id, limits)?;
        let version = SemVer::parse(&ver_str)
            .map_err(|e| ExtDiag::error(codes::EXT_001, &id, format!("invalid version: {e}")))?;

        let api_str = req_string(obj, "ravzApi", &id, limits)?;
        let ravz_api = VersionRange::parse(&api_str, &id)?;

        let uses_experimental = opt_bool(obj, "usesExperimental", &id)?.unwrap_or(false);
        let priority_i64 = opt_int(obj, "priority", &id)?.unwrap_or(0);
        if !(-1000..=1000).contains(&priority_i64) {
            return Err(ExtDiag::error(
                codes::EXT_001,
                &id,
                "priority must be within -1000..=1000",
            ));
        }
        let priority = priority_i64 as i32;

        let platforms = match obj.get("platforms") {
            None => PlatformTarget::ALL.to_vec(),
            Some(v) => {
                let arr = v.as_array().ok_or_else(|| {
                    ExtDiag::error(codes::EXT_001, &id, "platforms must be an array")
                })?;
                if arr.is_empty() || arr.len() > 8 {
                    return Err(ExtDiag::error(
                        codes::EXT_001,
                        &id,
                        "platforms array must have 1..=8 entries",
                    ));
                }
                let mut out = Vec::with_capacity(arr.len());
                for item in arr {
                    let s = item.as_str().ok_or_else(|| {
                        ExtDiag::error(codes::EXT_001, &id, "platform entry must be string")
                    })?;
                    let p = PlatformTarget::parse(s).ok_or_else(|| {
                        ExtDiag::error(codes::EXT_001, &id, format!("unknown platform '{s}'"))
                    })?;
                    if !out.contains(&p) {
                        out.push(p);
                    }
                }
                out
            }
        };

        let cap_arr = obj
            .get("capabilities")
            .and_then(JsonValue::as_array)
            .ok_or_else(|| ExtDiag::error(codes::EXT_001, &id, "capabilities must be an array"))?;
        let mut capabilities = BTreeSet::new();
        for item in cap_arr {
            let s = item.as_str().ok_or_else(|| {
                ExtDiag::error(codes::EXT_001, &id, "capability entry must be string")
            })?;
            let cap = Capability::parse(s).ok_or_else(|| {
                ExtDiag::error(codes::EXT_001, &id, format!("unknown capability '{s}'"))
            })?;
            capabilities.insert(cap);
        }

        let dependencies = parse_dependencies(obj.get("dependencies"), &id, limits)?;
        let handlers = parse_handlers(obj.get("handlers"), &id, &capabilities, limits)?;
        let metadata = parse_metadata(obj.get("metadata"), &id, limits)?;
        let contributes = parse_contributions(
            obj.get("contributes"),
            &id,
            allow_first_party,
            &capabilities,
            &handlers,
            uses_experimental,
            limits,
        )?;

        // Experimental declaration check (`§7.4`): if any experimental capability/handler/decoration/event
        // is used, `usesExperimental: true` is mandatory.
        let touches_experimental = capabilities.iter().any(|c| c.is_experimental())
            || !handlers.is_empty()
            || !contributes.events.is_empty()
            || !contributes.decorations.is_empty();
        if touches_experimental && !uses_experimental {
            return Err(ExtDiag::error(
                codes::EXT_008,
                &id,
                "manifest uses experimental handlers/events/decorations without setting usesExperimental: true",
            ));
        }

        let canonical_str = canonical_json_value(&val);
        let content_hash = sha256_hex(canonical_str.as_bytes());

        Ok(Self {
            id,
            first_party: allow_first_party,
            version,
            ravz_api,
            uses_experimental,
            priority,
            platforms,
            capabilities,
            dependencies,
            handlers,
            metadata,
            contributes,
            content_hash,
        })
    }

    #[must_use]
    pub fn to_resolvable(&self) -> ResolvableExtension {
        ResolvableExtension {
            id: self.id.clone(),
            version: self.version,
            priority: self.priority,
            dependencies: self.dependencies.clone(),
        }
    }

    #[must_use]
    pub fn touches_schema(&self) -> bool {
        !self.contributes.blocks.is_empty()
            || !self.contributes.inlines.is_empty()
            || !self.contributes.marks.is_empty()
            || !self.contributes.node_views.is_empty()
    }
}

pub fn validate_extension_id(id: &str, allow_first_party: bool) -> Result<(), ExtDiag> {
    if id.is_empty() || id.len() > 64 || !id.is_ascii() {
        return Err(ExtDiag::error(
            codes::EXT_002,
            id,
            "extension id must be 1..=64 ASCII characters",
        ));
    }
    if !allow_first_party
        && (id.starts_with("ravz.")
            || id.starts_with("ravz-")
            || id.starts_with("core.")
            || id.starts_with("inline.")
            || id == "ravz"
            || id == "core")
    {
        return Err(ExtDiag::error(
            codes::EXT_002,
            id,
            format!("extension id '{id}' uses reserved first-party namespace"),
        ));
    }
    let Some((vendor, name)) = id.split_once('.') else {
        return Err(ExtDiag::error(
            codes::EXT_002,
            id,
            "extension id must follow '<vendor>.<name>' format",
        ));
    };
    let valid_seg = |s: &str| {
        !s.is_empty()
            && s.as_bytes()[0].is_ascii_lowercase()
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    };
    if !valid_seg(vendor) || !name.split('.').all(valid_seg) {
        return Err(ExtDiag::error(
            codes::EXT_002,
            id,
            format!("extension id '{id}' has invalid segment syntax"),
        ));
    }
    Ok(())
}

fn parse_dependencies(
    val: Option<&JsonValue>,
    ext_id: &str,
    limits: &ExtensionLimits,
) -> Result<Vec<DependencySpec>, ExtDiag> {
    let Some(v) = val else {
        return Ok(Vec::new());
    };
    let arr = v
        .as_array()
        .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "dependencies must be an array"))?;
    if arr.len() > limits.max_dependencies {
        return Err(ExtDiag::error(
            codes::LIM_EXT_DEPENDENCIES,
            ext_id,
            "too many dependencies declared",
        ));
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let o = item.as_object().ok_or_else(|| {
            ExtDiag::error(codes::EXT_001, ext_id, "dependency entry must be object")
        })?;
        ensure_known_keys(o, &["id", "range", "optional"], ext_id, "dependency")?;
        let dep_id = req_string(o, "id", ext_id, limits)?;
        validate_extension_id(&dep_id, true)?;
        let range_str = req_string(o, "range", ext_id, limits)?;
        let range = VersionRange::parse(&range_str, ext_id)?;
        let optional = opt_bool(o, "optional", ext_id)?.unwrap_or(false);
        out.push(DependencySpec {
            id: dep_id,
            range,
            optional,
        });
    }
    Ok(out)
}

fn parse_handlers(
    val: Option<&JsonValue>,
    ext_id: &str,
    caps: &BTreeSet<Capability>,
    limits: &ExtensionLimits,
) -> Result<Vec<String>, ExtDiag> {
    let Some(v) = val else {
        return Ok(Vec::new());
    };
    let arr = v
        .as_array()
        .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "handlers must be an array"))?;
    if !arr.is_empty() && !caps.contains(&Capability::Handlers) {
        return Err(ExtDiag::error(
            codes::EXT_007,
            ext_id,
            "manifest declares handlers without 'handlers' capability",
        ));
    }
    if arr.len() > limits.max_handlers {
        return Err(ExtDiag::error(
            codes::LIM_EXT_HANDLERS,
            ext_id,
            "too many host handlers declared",
        ));
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let s = item.as_str().ok_or_else(|| {
            ExtDiag::error(codes::EXT_001, ext_id, "handler name must be a string")
        })?;
        if s.trim().is_empty() || s.len() > limits.max_string_bytes || !s.is_ascii() {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                "invalid handler name",
            ));
        }
        if out.iter().any(|h| h == s) {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                format!("duplicate handler name '{s}'"),
            ));
        }
        out.push(s.to_owned());
    }
    Ok(out)
}

fn parse_metadata(
    val: Option<&JsonValue>,
    ext_id: &str,
    limits: &ExtensionLimits,
) -> Result<ExtensionMetadata, ExtDiag> {
    let Some(v) = val else {
        return Ok(ExtensionMetadata {
            display_name: ext_id.to_owned(),
            description: None,
            homepage: None,
        });
    };
    let o = v
        .as_object()
        .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "metadata must be an object"))?;
    ensure_known_keys(
        o,
        &["displayName", "description", "homepage"],
        ext_id,
        "metadata",
    )?;
    let display_name =
        opt_string(o, "displayName", ext_id, limits)?.unwrap_or_else(|| ext_id.to_owned());
    let description = opt_string(o, "description", ext_id, limits)?;
    let homepage = opt_string(o, "homepage", ext_id, limits)?;
    if let Some(hp) = &homepage {
        ravz_doc::richtext::validate_safe_url(hp).map_err(|e| {
            ExtDiag::error(
                codes::EXT_008,
                ext_id,
                format!("unsafe metadata homepage URL: {e}"),
            )
        })?;
    }
    Ok(ExtensionMetadata {
        display_name,
        description,
        homepage,
    })
}

fn parse_contributions(
    val: Option<&JsonValue>,
    ext_id: &str,
    first_party: bool,
    caps: &BTreeSet<Capability>,
    declared_handlers: &[String],
    _uses_experimental: bool,
    limits: &ExtensionLimits,
) -> Result<ManifestContributions, ExtDiag> {
    let Some(v) = val else {
        return Ok(ManifestContributions::default());
    };
    let o = v
        .as_object()
        .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "contributes must be an object"))?;
    ensure_known_keys(
        o,
        &[
            "blocks",
            "inlines",
            "marks",
            "commands",
            "keymaps",
            "inputRules",
            "uiItems",
            "nodeViews",
            "events",
            "decorations",
        ],
        ext_id,
        "contributes",
    )?;

    let blocks = parse_blocks(o.get("blocks"), ext_id, first_party, caps, limits)?;
    let inlines = parse_inlines(o.get("inlines"), ext_id, first_party, caps, limits)?;
    let marks = parse_marks(o.get("marks"), ext_id, first_party, caps, limits)?;
    let commands = parse_commands(
        o.get("commands"),
        ext_id,
        first_party,
        caps,
        declared_handlers,
        limits,
    )?;
    let keymaps = parse_keymaps(o.get("keymaps"), ext_id, first_party, caps, limits)?;
    let input_rules = parse_input_rules(o.get("inputRules"), ext_id, first_party, caps, limits)?;
    let ui_items = parse_ui_items(o.get("uiItems"), ext_id, first_party, caps, limits)?;
    let node_views = parse_node_views(o.get("nodeViews"), ext_id, first_party, caps, limits)?;
    let events = parse_events(
        o.get("events"),
        ext_id,
        first_party,
        caps,
        declared_handlers,
        limits,
    )?;
    let decorations = parse_decorations(
        o.get("decorations"),
        ext_id,
        first_party,
        caps,
        declared_handlers,
        limits,
    )?;

    Ok(ManifestContributions {
        blocks,
        inlines,
        marks,
        commands,
        keymaps,
        input_rules,
        ui_items,
        node_views,
        events,
        decorations,
    })
}

fn check_cap_and_limit<'a>(
    val: Option<&'a JsonValue>,
    ext_id: &str,
    cap: Capability,
    caps: &BTreeSet<Capability>,
    max: usize,
    limit_code: ravz_doc::Code,
) -> Result<&'a [JsonValue], ExtDiag> {
    let Some(v) = val else {
        return Ok(&[]);
    };
    let arr = v.as_array().ok_or_else(|| {
        ExtDiag::error(
            codes::EXT_001,
            ext_id,
            format!("contribution '{}' must be an array", cap.as_str()),
        )
    })?;
    if !arr.is_empty() && !caps.contains(&cap) {
        return Err(ExtDiag::error(
            codes::EXT_007,
            ext_id,
            format!(
                "manifest supplies '{}' contributions without declaring '{}' capability",
                cap.as_str(),
                cap.as_str()
            ),
        ));
    }
    if arr.len() > max {
        return Err(ExtDiag::error(
            limit_code,
            ext_id,
            format!("contribution count {} exceeds limit {max}", arr.len()),
        ));
    }
    Ok(arr)
}

fn parse_blocks(
    val: Option<&JsonValue>,
    ext_id: &str,
    first_party: bool,
    caps: &BTreeSet<Capability>,
    limits: &ExtensionLimits,
) -> Result<Vec<ExtBlockSpec>, ExtDiag> {
    let arr = check_cap_and_limit(
        val,
        ext_id,
        Capability::Schema,
        caps,
        limits.max_contributions_per_kind,
        codes::LIM_EXT_CONTRIBUTIONS,
    )?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let o = item
            .as_object()
            .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "block spec must be object"))?;
        ensure_known_keys(
            o,
            &[
                "kind",
                "kindVersion",
                "textCapability",
                "children",
                "properties",
                "allowedInBuiltins",
                "convertibleBuiltins",
            ],
            ext_id,
            "block",
        )?;
        let kind = req_string(o, "kind", ext_id, limits)?;
        crate::contributions::validate_namespaced_contribution_id(ext_id, &kind, first_party)?;
        let kind_version = opt_int(o, "kindVersion", ext_id)?.unwrap_or(1);
        if kind_version <= 0 || kind_version > 1_000_000 {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                "kindVersion must be 1..=1000000",
            ));
        }
        let text_capability = match opt_string(o, "textCapability", ext_id, limits)?
            .as_deref()
            .unwrap_or("rich")
        {
            "none" => TextCapability::None,
            "plain" => TextCapability::PlainText,
            "rich" => TextCapability::RichText,
            other => {
                return Err(ExtDiag::error(
                    codes::EXT_001,
                    ext_id,
                    format!("unknown textCapability '{other}'"),
                ))
            }
        };
        let child_constraint = match o.get("children") {
            None => ChildConstraint::Disallowed,
            Some(JsonValue::String(s)) if s == "disallowed" => ChildConstraint::Disallowed,
            Some(JsonValue::String(s)) if s == "any" => ChildConstraint::AnyRegistered,
            Some(JsonValue::Array(types)) => {
                let mut allowed = Vec::with_capacity(types.len());
                for t in types {
                    let ts = t.as_str().ok_or_else(|| {
                        ExtDiag::error(codes::EXT_001, ext_id, "child type must be string")
                    })?;
                    allowed.push(parse_block_type_id(ts, ext_id)?);
                }
                ChildConstraint::OnlyTypes(allowed)
            }
            _ => {
                return Err(ExtDiag::error(
                    codes::EXT_001,
                    ext_id,
                    "invalid children constraint",
                ))
            }
        };
        let properties = parse_prop_fields(o.get("properties"), ext_id, limits)?;
        let allowed_in_builtins = parse_string_vec(o.get("allowedInBuiltins"), ext_id, limits)?;
        let convertible_builtins = parse_string_vec(o.get("convertibleBuiltins"), ext_id, limits)?;
        out.push(ExtBlockSpec {
            kind,
            kind_version: kind_version as u32,
            text_capability,
            child_constraint,
            properties,
            allowed_in_builtins,
            convertible_builtins,
        });
    }
    Ok(out)
}

fn parse_inlines(
    val: Option<&JsonValue>,
    ext_id: &str,
    first_party: bool,
    caps: &BTreeSet<Capability>,
    limits: &ExtensionLimits,
) -> Result<Vec<ExtInlineAtomSpec>, ExtDiag> {
    let arr = check_cap_and_limit(
        val,
        ext_id,
        Capability::Schema,
        caps,
        limits.max_contributions_per_kind,
        codes::LIM_EXT_CONTRIBUTIONS,
    )?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let o = item
            .as_object()
            .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "inline spec must be object"))?;
        ensure_known_keys(
            o,
            &["kind", "kindVersion", "labelAttr", "attributes"],
            ext_id,
            "inline",
        )?;
        let kind = req_string(o, "kind", ext_id, limits)?;
        crate::contributions::validate_namespaced_contribution_id(ext_id, &kind, first_party)?;
        let kind_version = opt_int(o, "kindVersion", ext_id)?.unwrap_or(1);
        if kind_version <= 0 {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                "kindVersion must be >= 1",
            ));
        }
        let label_attr = req_string(o, "labelAttr", ext_id, limits)?;
        let attributes = parse_prop_fields(o.get("attributes"), ext_id, limits)?;
        out.push(ExtInlineAtomSpec {
            kind,
            kind_version: kind_version as u32,
            attributes,
            label_attr,
        });
    }
    Ok(out)
}

fn parse_marks(
    val: Option<&JsonValue>,
    ext_id: &str,
    first_party: bool,
    caps: &BTreeSet<Capability>,
    limits: &ExtensionLimits,
) -> Result<Vec<ExtMarkSpec>, ExtDiag> {
    let arr = check_cap_and_limit(
        val,
        ext_id,
        Capability::Schema,
        caps,
        limits.max_contributions_per_kind,
        codes::LIM_EXT_CONTRIBUTIONS,
    )?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let o = item
            .as_object()
            .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "mark spec must be object"))?;
        ensure_known_keys(
            o,
            &["kind", "excludes", "inclusive", "highlightFallbackColor"],
            ext_id,
            "mark",
        )?;
        let kind = req_string(o, "kind", ext_id, limits)?;
        crate::contributions::validate_namespaced_contribution_id(ext_id, &kind, first_party)?;
        let excludes = parse_string_vec(o.get("excludes"), ext_id, limits)?;
        let inclusive = opt_bool(o, "inclusive", ext_id)?.unwrap_or(true);
        let highlight_fallback_color = opt_string(o, "highlightFallbackColor", ext_id, limits)?;
        out.push(ExtMarkSpec {
            kind,
            excludes,
            inclusive,
            highlight_fallback_color,
        });
    }
    Ok(out)
}

fn parse_commands(
    val: Option<&JsonValue>,
    ext_id: &str,
    first_party: bool,
    caps: &BTreeSet<Capability>,
    declared_handlers: &[String],
    limits: &ExtensionLimits,
) -> Result<Vec<ExtCommandSpec>, ExtDiag> {
    let arr = check_cap_and_limit(
        val,
        ext_id,
        Capability::Commands,
        caps,
        limits.max_contributions_per_kind,
        codes::LIM_EXT_CONTRIBUTIONS,
    )?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let o = item
            .as_object()
            .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "command spec must be object"))?;
        ensure_known_keys(
            o,
            &[
                "id",
                "params",
                "when",
                "activeWhen",
                "template",
                "handler",
                "builtinAlias",
            ],
            ext_id,
            "command",
        )?;
        let id = req_string(o, "id", ext_id, limits)?;
        let params = parse_prop_fields(o.get("params"), ext_id, limits)?;
        let when = parse_when(o.get("when"), ext_id)?;
        let active_when = match o.get("activeWhen") {
            Some(v) => Some(parse_when(Some(v), ext_id)?),
            None => None,
        };
        let exec = match (o.get("template"), o.get("handler"), o.get("builtinAlias")) {
            (Some(t), None, None) => CommandExecKind::Template(parse_template(t, ext_id, limits)?),
            (None, Some(h), None) => CommandExecKind::Handler {
                handler_name: h
                    .as_str()
                    .ok_or_else(|| {
                        ExtDiag::error(codes::EXT_001, ext_id, "handler must be string")
                    })?
                    .to_owned(),
            },
            (None, None, Some(b)) => CommandExecKind::BuiltinAlias {
                builtin_name: b
                    .as_str()
                    .ok_or_else(|| {
                        ExtDiag::error(codes::EXT_001, ext_id, "builtinAlias must be string")
                    })?
                    .to_owned(),
            },
            _ => {
                return Err(ExtDiag::error(
                    codes::EXT_008,
                    ext_id,
                    format!("command '{id}' must specify exactly one of template or handler"),
                )
                .with_contribution(&id))
            }
        };
        let spec = ExtCommandSpec {
            id,
            params,
            when,
            active_when,
            exec,
        };
        spec.validate(ext_id, first_party, declared_handlers, limits)?;
        out.push(spec);
    }
    Ok(out)
}

fn parse_template(
    val: &JsonValue,
    ext_id: &str,
    limits: &ExtensionLimits,
) -> Result<CommandTemplate, ExtDiag> {
    let arr = val.as_array().ok_or_else(|| {
        ExtDiag::error(codes::EXT_001, ext_id, "template must be an array of steps")
    })?;
    if arr.len() > limits.max_template_steps {
        return Err(ExtDiag::error(
            codes::LIM_EXT_TEMPLATE_STEPS,
            ext_id,
            "template exceeds max_template_steps",
        ));
    }
    let mut steps = Vec::with_capacity(arr.len());
    for item in arr {
        let o = item.as_object().ok_or_else(|| {
            ExtDiag::error(codes::EXT_001, ext_id, "template step must be object")
        })?;
        let step_kind = req_string(o, "op", ext_id, limits)?;
        let step = match step_kind.as_str() {
            "insert_block" => {
                let pos = match opt_string(o, "position", ext_id, limits)?
                    .as_deref()
                    .unwrap_or("after")
                {
                    "before" => InsertRelativePos::Before,
                    "after" => InsertRelativePos::After,
                    "child" => InsertRelativePos::Child,
                    other => {
                        return Err(ExtDiag::error(
                            codes::EXT_001,
                            ext_id,
                            format!("unknown insert_block position '{other}'"),
                        ))
                    }
                };
                let block_type =
                    parse_block_type_id(&req_string(o, "blockType", ext_id, limits)?, ext_id)?;
                let properties = parse_value_expr_map(o.get("properties"), ext_id)?;
                let initial_text = o
                    .get("initialText")
                    .map(|v| parse_value_expr(v, ext_id))
                    .transpose()?;
                let select_inserted = opt_bool(o, "selectInserted", ext_id)?.unwrap_or(true);
                TemplateStep::InsertBlock {
                    position: pos,
                    block_type,
                    properties,
                    initial_text,
                    select_inserted,
                }
            }
            "toggle_mark" => {
                let m = parse_mark_kind(&req_string(o, "mark", ext_id, limits)?, ext_id)?;
                TemplateStep::ToggleMark { mark: m }
            }
            "apply_highlight" => {
                let c = o.get("color").ok_or_else(|| {
                    ExtDiag::error(codes::EXT_001, ext_id, "apply_highlight missing color")
                })?;
                TemplateStep::ApplyHighlight {
                    color: parse_value_expr(c, ext_id)?,
                }
            }
            "set_block_properties" => {
                let allowed_kinds = parse_string_vec(o.get("allowedKinds"), ext_id, limits)?
                    .into_iter()
                    .map(|s| parse_block_type_id(&s, ext_id))
                    .collect::<Result<Vec<_>, _>>()?;
                let patch = parse_value_expr_map(o.get("patch"), ext_id)?;
                TemplateStep::SetBlockProperties {
                    allowed_kinds,
                    patch,
                }
            }
            "unset_block_properties" => {
                let allowed_kinds = parse_string_vec(o.get("allowedKinds"), ext_id, limits)?
                    .into_iter()
                    .map(|s| parse_block_type_id(&s, ext_id))
                    .collect::<Result<Vec<_>, _>>()?;
                let keys = parse_string_vec(o.get("keys"), ext_id, limits)?;
                TemplateStep::UnsetBlockProperties {
                    allowed_kinds,
                    keys,
                }
            }
            "transform_blocks" => {
                let target_block_type = parse_block_type_id(
                    &req_string(o, "targetBlockType", ext_id, limits)?,
                    ext_id,
                )?;
                let properties = parse_value_expr_map(o.get("properties"), ext_id)?;
                TemplateStep::TransformSelectedBlocks {
                    target_block_type,
                    properties,
                }
            }
            "wrap_in_container" => {
                let container_type =
                    parse_block_type_id(&req_string(o, "containerType", ext_id, limits)?, ext_id)?;
                let properties = parse_value_expr_map(o.get("properties"), ext_id)?;
                TemplateStep::WrapSelectionInContainer {
                    container_type,
                    properties,
                }
            }
            "unwrap_container" => {
                let container_type =
                    parse_block_type_id(&req_string(o, "containerType", ext_id, limits)?, ext_id)?;
                TemplateStep::UnwrapContainer { container_type }
            }
            "insert_inline_atom" => {
                let kind = req_string(o, "kind", ext_id, limits)?;
                let attrs = parse_value_expr_map(o.get("attrs"), ext_id)?;
                TemplateStep::InsertInlineAtom { kind, attrs }
            }
            "insert_text" => {
                let tv = o.get("text").ok_or_else(|| {
                    ExtDiag::error(codes::EXT_001, ext_id, "insert_text missing text")
                })?;
                TemplateStep::InsertText {
                    text: parse_value_expr(tv, ext_id)?,
                }
            }
            other => {
                return Err(ExtDiag::error(
                    codes::EXT_001,
                    ext_id,
                    format!("unknown template op '{other}'"),
                ))
            }
        };
        steps.push(step);
    }
    Ok(CommandTemplate { steps })
}

fn parse_keymaps(
    val: Option<&JsonValue>,
    ext_id: &str,
    first_party: bool,
    caps: &BTreeSet<Capability>,
    limits: &ExtensionLimits,
) -> Result<Vec<ExtKeybindingSpec>, ExtDiag> {
    let arr = check_cap_and_limit(
        val,
        ext_id,
        Capability::Keymaps,
        caps,
        limits.max_contributions_per_kind,
        codes::LIM_EXT_CONTRIBUTIONS,
    )?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let o = item
            .as_object()
            .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "keymap entry must be object"))?;
        ensure_known_keys(o, &["id", "chord", "command", "when"], ext_id, "keymap")?;
        let id = req_string(o, "id", ext_id, limits)?;
        crate::contributions::validate_namespaced_contribution_id(ext_id, &id, first_party)?;
        let chord_str = req_string(o, "chord", ext_id, limits)?;
        let chord = ChordSequence::parse(&chord_str, ext_id)?;
        let command_id = req_string(o, "command", ext_id, limits)?;
        let when = parse_when(o.get("when"), ext_id)?;
        when.validate(ext_id, 0)?;
        out.push(ExtKeybindingSpec {
            id,
            chord,
            command_id,
            when,
        });
    }
    Ok(out)
}

fn parse_input_rules(
    val: Option<&JsonValue>,
    ext_id: &str,
    first_party: bool,
    caps: &BTreeSet<Capability>,
    limits: &ExtensionLimits,
) -> Result<Vec<ExtInputRuleSpec>, ExtDiag> {
    let arr = check_cap_and_limit(
        val,
        ext_id,
        Capability::InputRules,
        caps,
        limits
            .max_input_rules_total
            .min(limits.max_contributions_per_kind),
        codes::LIM_EXT_RULES,
    )?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let o = item.as_object().ok_or_else(|| {
            ExtDiag::error(codes::EXT_001, ext_id, "inputRule entry must be object")
        })?;
        ensure_known_keys(o, &["id", "pattern", "action"], ext_id, "inputRule")?;
        let id = req_string(o, "id", ext_id, limits)?;
        let pat_obj = o
            .get("pattern")
            .and_then(JsonValue::as_object)
            .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "pattern must be object"))?;
        let pat_kind = req_string(pat_obj, "kind", ext_id, limits)?;
        let pattern = match pat_kind.as_str() {
            "block_prefix" => InputPattern::BlockPrefix {
                prefix: req_string_raw_len(
                    pat_obj,
                    "prefix",
                    ext_id,
                    limits.max_pattern_bytes + 8,
                )?,
            },
            "inline_delimited" => {
                let open = req_string_raw_len(pat_obj, "open", ext_id, limits.max_pattern_bytes)?;
                let close = req_string_raw_len(pat_obj, "close", ext_id, limits.max_pattern_bytes)?;
                let char_class = match opt_string(pat_obj, "charClass", ext_id, limits)?
                    .as_deref()
                    .unwrap_or("non_whitespace")
                {
                    "non_whitespace" => CaptureCharClass::NonWhitespace,
                    "ascii_ident" => CaptureCharClass::AsciiIdent,
                    "any_line" => CaptureCharClass::AnyLineChar,
                    other => {
                        return Err(ExtDiag::error(
                            codes::EXT_001,
                            ext_id,
                            format!("unknown charClass '{other}'"),
                        ))
                    }
                };
                let min_len = opt_int(pat_obj, "minLen", ext_id)?.unwrap_or(1).max(0) as usize;
                let max_len = opt_int(pat_obj, "maxLen", ext_id)?.unwrap_or(32).max(0) as usize;
                InputPattern::InlineDelimited {
                    open,
                    close,
                    char_class,
                    min_len,
                    max_len,
                }
            }
            "linear" => {
                let expr =
                    req_string_raw_len(pat_obj, "expr", ext_id, limits.max_pattern_bytes + 64)?;
                InputPattern::Linear(LinearPattern::parse(&expr, ext_id, limits)?)
            }
            other => {
                return Err(ExtDiag::error(
                    codes::EXT_001,
                    ext_id,
                    format!("unknown pattern kind '{other}'"),
                ))
            }
        };

        let act_obj = o
            .get("action")
            .and_then(JsonValue::as_object)
            .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "action must be object"))?;
        let act_kind = req_string(act_obj, "kind", ext_id, limits)?;
        let action = match act_kind.as_str() {
            "convert_block" => InputRuleAction::ConvertBlock {
                block_type: parse_block_type_id(
                    &req_string(act_obj, "blockType", ext_id, limits)?,
                    ext_id,
                )?,
                properties: parse_prop_map_literal(act_obj.get("properties"), ext_id)?,
            },
            "replace_with_inline_atom" => InputRuleAction::ReplaceWithInlineAtom {
                kind: req_string(act_obj, "atomKind", ext_id, limits)?,
                capture_attr: req_string(act_obj, "captureAttr", ext_id, limits)?,
                static_attrs: parse_inline_attrs_literal(act_obj.get("staticAttrs"), ext_id)?,
            },
            "replace_with_highlight" => InputRuleAction::ReplaceWithHighlight {
                color: req_string(act_obj, "color", ext_id, limits)?,
            },
            other => {
                return Err(ExtDiag::error(
                    codes::EXT_001,
                    ext_id,
                    format!("unknown inputRule action '{other}'"),
                ))
            }
        };

        let spec = ExtInputRuleSpec {
            id,
            pattern,
            action,
        };
        spec.validate(ext_id, first_party, limits)?;
        out.push(spec);
    }
    Ok(out)
}

fn parse_ui_items(
    val: Option<&JsonValue>,
    ext_id: &str,
    first_party: bool,
    caps: &BTreeSet<Capability>,
    limits: &ExtensionLimits,
) -> Result<Vec<ExtUiItemSpec>, ExtDiag> {
    let arr = check_cap_and_limit(
        val,
        ext_id,
        Capability::UiItems,
        caps,
        limits.max_ui_items,
        codes::LIM_EXT_UI_ITEMS,
    )?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let o = item
            .as_object()
            .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "uiItem must be object"))?;
        ensure_known_keys(
            o,
            &[
                "id",
                "kind",
                "command",
                "label",
                "i18nKey",
                "accessibleName",
                "tooltip",
                "icon",
                "group",
                "order",
                "visibleWhen",
                "platforms",
            ],
            ext_id,
            "uiItem",
        )?;
        let id = req_string(o, "id", ext_id, limits)?;
        let kind_str = req_string(o, "kind", ext_id, limits)?;
        let kind = UiItemKind::parse(&kind_str).ok_or_else(|| {
            ExtDiag::error(
                codes::EXT_001,
                ext_id,
                format!("unknown uiItem kind '{kind_str}'"),
            )
        })?;
        let command_id = opt_string(o, "command", ext_id, limits)?;
        let label = opt_string(o, "label", ext_id, limits)?.unwrap_or_default();
        let i18n_key = opt_string(o, "i18nKey", ext_id, limits)?;
        let accessible_name = opt_string(o, "accessibleName", ext_id, limits)?.unwrap_or_default();
        let tooltip = opt_string(o, "tooltip", ext_id, limits)?;
        let icon = opt_string(o, "icon", ext_id, limits)?;
        let group = opt_string(o, "group", ext_id, limits)?.unwrap_or_else(|| "insert".to_owned());
        let order = opt_int(o, "order", ext_id)?.unwrap_or(0) as i32;
        let visible_when = parse_when(o.get("visibleWhen"), ext_id)?;
        let platforms = match o.get("platforms") {
            None => PlatformTarget::ALL.to_vec(),
            Some(pv) => {
                let pa = pv.as_array().ok_or_else(|| {
                    ExtDiag::error(codes::EXT_001, ext_id, "uiItem.platforms must be array")
                })?;
                let mut ps = Vec::with_capacity(pa.len());
                for p in pa {
                    let s = p.as_str().ok_or_else(|| {
                        ExtDiag::error(codes::EXT_001, ext_id, "platform must be string")
                    })?;
                    ps.push(PlatformTarget::parse(s).ok_or_else(|| {
                        ExtDiag::error(codes::EXT_001, ext_id, format!("unknown platform '{s}'"))
                    })?);
                }
                ps
            }
        };
        let spec = ExtUiItemSpec {
            id,
            kind,
            command_id,
            label,
            i18n_key,
            accessible_name,
            tooltip,
            icon,
            group,
            order,
            visible_when,
            platforms,
        };
        spec.validate(ext_id, first_party, limits)?;
        out.push(spec);
    }
    Ok(out)
}

fn parse_node_views(
    val: Option<&JsonValue>,
    ext_id: &str,
    first_party: bool,
    caps: &BTreeSet<Capability>,
    limits: &ExtensionLimits,
) -> Result<Vec<ExtNodeViewSpec>, ExtDiag> {
    let arr = check_cap_and_limit(
        val,
        ext_id,
        Capability::NodeViews,
        caps,
        limits.max_contributions_per_kind,
        codes::LIM_EXT_CONTRIBUTIONS,
    )?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let o = item
            .as_object()
            .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "nodeView must be object"))?;
        ensure_known_keys(
            o,
            &[
                "blockKind",
                "semanticsRole",
                "mode",
                "viewClass",
                "blockRole",
                "contentMapping",
                "childrenLayout",
                "attrMappings",
                "editableContent",
                "island",
            ],
            ext_id,
            "nodeView",
        )?;
        let block_kind = req_string(o, "blockKind", ext_id, limits)?;
        let semantics_role = match opt_string(o, "semanticsRole", ext_id, limits)? {
            None => None,
            Some(s) => Some(parse_a11y_role(&s, ext_id)?),
        };
        let mode = opt_string(o, "mode", ext_id, limits)?;
        let kind = if mode.as_deref() == Some("island") {
            let isl = o
                .get("island")
                .and_then(JsonValue::as_object)
                .ok_or_else(|| {
                    ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        "island nodeView missing island object",
                    )
                })?;
            let fallback_placeholder_text =
                opt_string(isl, "fallbackPlaceholder", ext_id, limits)?.unwrap_or_default();
            let focusable = opt_bool(isl, "focusable", ext_id)?.unwrap_or(true);
            let accessible_label_prop = opt_string(isl, "accessibleLabelProp", ext_id, limits)?;
            let emitted_commands = parse_string_vec(isl.get("emittedCommands"), ext_id, limits)?;
            ExtNodeViewKind::Island {
                size_policy: SizePolicy::Intrinsic,
                focusable,
                accessible_label_prop,
                fallback_placeholder_text,
                emitted_commands,
            }
        } else {
            let view_class = match opt_string(o, "viewClass", ext_id, limits)?
                .as_deref()
                .unwrap_or("text")
            {
                "text" => ViewClass::Text,
                "container" => ViewClass::Container,
                "leaf" => ViewClass::Leaf,
                other => {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        format!("invalid declarative viewClass '{other}'"),
                    ))
                }
            };
            let block_role = match opt_string(o, "blockRole", ext_id, limits)?
                .as_deref()
                .unwrap_or("generic")
            {
                "callout" => BlockRole::Callout,
                "quote" => BlockRole::Quote,
                "paragraph" => BlockRole::Paragraph,
                "code" => BlockRole::CodeBlock,
                "generic" => BlockRole::GenericBlock,
                other => {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        format!("unknown blockRole '{other}'"),
                    ))
                }
            };
            let content_mapping = match opt_string(o, "contentMapping", ext_id, limits)?
                .as_deref()
                .unwrap_or("richText")
            {
                "none" => ContentMapping::None,
                "plainText" => ContentMapping::PlainText,
                "richText" => ContentMapping::RichText,
                other => {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        format!("unknown contentMapping '{other}'"),
                    ))
                }
            };
            let children_layout = match opt_string(o, "childrenLayout", ext_id, limits)?
                .as_deref()
                .unwrap_or("none")
            {
                "none" => ChildrenLayoutHint::None,
                "stack" => ChildrenLayoutHint::Stack,
                "nestedIndented" => ChildrenLayoutHint::NestedIndented,
                other => {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        format!("unknown childrenLayout '{other}'"),
                    ))
                }
            };
            let mut attr_mappings = Vec::new();
            if let Some(am_val) = o.get("attrMappings") {
                let am_arr = am_val.as_array().ok_or_else(|| {
                    ExtDiag::error(codes::EXT_001, ext_id, "attrMappings must be array")
                })?;
                for am in am_arr {
                    let amo = am.as_object().ok_or_else(|| {
                        ExtDiag::error(codes::EXT_001, ext_id, "attrMapping must be object")
                    })?;
                    let prop_key = req_string(amo, "propertyKey", ext_id, limits)?;
                    let ak_str = req_string(amo, "attrKey", ext_id, limits)?;
                    let attr_key = AttrKey::from_wire_str(&ak_str).ok_or_else(|| {
                        ExtDiag::error(
                            codes::EXT_008,
                            ext_id,
                            format!("unknown closed AttrKey '{ak_str}'"),
                        )
                    })?;
                    attr_mappings.push(AttrMapping {
                        property_key: prop_key,
                        attr_key,
                        transform: AttrTransform::BoundedString { max_bytes: 256 },
                    });
                }
            }
            let editable_content = opt_bool(o, "editableContent", ext_id)?.unwrap_or(true);
            ExtNodeViewKind::Declarative {
                view_class,
                block_role,
                content_mapping,
                children_layout,
                attr_mappings,
                name_attr: None,
                description_attr: None,
                editable_content,
            }
        };
        let spec = ExtNodeViewSpec {
            block_kind,
            semantics_role,
            kind,
        };
        let _ = spec.validate(ext_id, first_party)?;
        out.push(spec);
    }
    Ok(out)
}

fn parse_events(
    val: Option<&JsonValue>,
    ext_id: &str,
    first_party: bool,
    caps: &BTreeSet<Capability>,
    declared_handlers: &[String],
    limits: &ExtensionLimits,
) -> Result<Vec<ExtEventSubscriptionSpec>, ExtDiag> {
    let arr = check_cap_and_limit(
        val,
        ext_id,
        Capability::Events,
        caps,
        limits.max_contributions_per_kind,
        codes::LIM_EXT_CONTRIBUTIONS,
    )?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let o = item
            .as_object()
            .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "event spec must be object"))?;
        ensure_known_keys(o, &["id", "topic", "handler"], ext_id, "event")?;
        let id = req_string(o, "id", ext_id, limits)?;
        let topic_str = req_string(o, "topic", ext_id, limits)?;
        let topic = ExtEventTopic::parse(&topic_str).ok_or_else(|| {
            ExtDiag::error(
                codes::EXT_001,
                ext_id,
                format!("unknown event topic '{topic_str}'"),
            )
        })?;
        let handler_name = req_string(o, "handler", ext_id, limits)?;
        let spec = ExtEventSubscriptionSpec {
            id,
            topic,
            handler_name,
        };
        spec.validate(ext_id, first_party, declared_handlers)?;
        out.push(spec);
    }
    Ok(out)
}

fn parse_decorations(
    val: Option<&JsonValue>,
    ext_id: &str,
    first_party: bool,
    caps: &BTreeSet<Capability>,
    declared_handlers: &[String],
    limits: &ExtensionLimits,
) -> Result<Vec<ExtDecorationProviderSpec>, ExtDiag> {
    let arr = check_cap_and_limit(
        val,
        ext_id,
        Capability::Decorations,
        caps,
        limits.max_contributions_per_kind,
        codes::LIM_EXT_CONTRIBUTIONS,
    )?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let o = item.as_object().ok_or_else(|| {
            ExtDiag::error(codes::EXT_001, ext_id, "decoration spec must be object")
        })?;
        ensure_known_keys(
            o,
            &["id", "handler", "maxDecorations"],
            ext_id,
            "decoration",
        )?;
        let id = req_string(o, "id", ext_id, limits)?;
        let handler_name = req_string(o, "handler", ext_id, limits)?;
        let max_decorations = opt_int(o, "maxDecorations", ext_id)?.unwrap_or(128).max(0) as usize;
        let spec = ExtDecorationProviderSpec {
            id,
            handler_name,
            max_decorations,
        };
        spec.validate(ext_id, first_party, declared_handlers)?;
        out.push(spec);
    }
    Ok(out)
}

fn parse_prop_fields(
    val: Option<&JsonValue>,
    ext_id: &str,
    limits: &ExtensionLimits,
) -> Result<Vec<PropertyFieldSpec>, ExtDiag> {
    let Some(v) = val else {
        return Ok(Vec::new());
    };
    let arr = v
        .as_array()
        .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "properties/params must be array"))?;
    if arr.len() > 32 {
        return Err(ExtDiag::error(
            codes::LIM_EXT_CONTRIBUTIONS,
            ext_id,
            "too many fields in property/param schema",
        ));
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let o = item
            .as_object()
            .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "field spec must be object"))?;
        let name = req_string(o, "name", ext_id, limits)?;
        let required = opt_bool(o, "required", ext_id)?.unwrap_or(false);
        let kind = req_string(o, "type", ext_id, limits)?;
        let constraint = match kind.as_str() {
            "bool" => PropertyConstraint::Boolean {
                default: opt_bool(o, "default", ext_id)?.unwrap_or(false),
            },
            "int" => PropertyConstraint::Integer {
                min: opt_int(o, "min", ext_id)?,
                max: opt_int(o, "max", ext_id)?,
                default: opt_int(o, "default", ext_id)?.unwrap_or(0),
            },
            "string" => PropertyConstraint::String {
                max_bytes: opt_int(o, "maxBytes", ext_id)?.unwrap_or(256).max(1) as usize,
                default: opt_string(o, "default", ext_id, limits)?.unwrap_or_default(),
            },
            "enum" => {
                let allowed = parse_string_vec(o.get("allowed"), ext_id, limits)?;
                let default = req_string(o, "default", ext_id, limits)?;
                PropertyConstraint::Enum { allowed, default }
            }
            "safe_url" => PropertyConstraint::SafeUrl {
                required,
                default: opt_string(o, "default", ext_id, limits)?,
            },
            other => {
                return Err(ExtDiag::error(
                    codes::EXT_001,
                    ext_id,
                    format!("unknown field type '{other}'"),
                ))
            }
        };
        out.push(PropertyFieldSpec {
            name,
            required,
            constraint,
        });
    }
    Ok(out)
}

fn parse_when(val: Option<&JsonValue>, ext_id: &str) -> Result<WhenCondition, ExtDiag> {
    let Some(v) = val else {
        return Ok(WhenCondition::Always);
    };
    match v {
        JsonValue::String(s) => match s.as_str() {
            "always" => Ok(WhenCondition::Always),
            "editable" => Ok(WhenCondition::IsEditable),
            "selection.collapsed" => {
                Ok(WhenCondition::SelectionKind(SelectionKindMatch::Collapsed))
            }
            "selection.range" => Ok(WhenCondition::SelectionKind(SelectionKindMatch::Range)),
            "selection.text" => Ok(WhenCondition::SelectionKind(SelectionKindMatch::Text)),
            "selection.block" => Ok(WhenCondition::SelectionKind(SelectionKindMatch::Block)),
            "selection.any" => Ok(WhenCondition::SelectionKind(
                SelectionKindMatch::AnyNonEmpty,
            )),
            other if other.starts_with("in_block:") => Ok(WhenCondition::InBlockKind(
                other["in_block:".len()..].to_owned(),
            )),
            other if other.starts_with("not_in_block:") => Ok(WhenCondition::NotInBlockKind(
                other["not_in_block:".len()..].to_owned(),
            )),
            other if other.starts_with("active_mark:") => Ok(WhenCondition::ActiveMark(
                parse_mark_kind(&other["active_mark:".len()..], ext_id)?,
            )),
            other => Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                format!("unknown when condition '{other}'"),
            )),
        },
        JsonValue::Object(o) => {
            if let Some(all_arr) = o.get("all").and_then(JsonValue::as_array) {
                let mut sub = Vec::with_capacity(all_arr.len());
                for item in all_arr {
                    sub.push(parse_when(Some(item), ext_id)?);
                }
                return Ok(WhenCondition::All(sub));
            }
            if let Some(any_arr) = o.get("any").and_then(JsonValue::as_array) {
                let mut sub = Vec::with_capacity(any_arr.len());
                for item in any_arr {
                    sub.push(parse_when(Some(item), ext_id)?);
                }
                return Ok(WhenCondition::Any(sub));
            }
            Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                "when object must contain 'all' or 'any'",
            ))
        }
        _ => Err(ExtDiag::error(
            codes::EXT_001,
            ext_id,
            "when must be string or object",
        )),
    }
}

fn parse_mark_kind(raw: &str, ext_id: &str) -> Result<MarkKind, ExtDiag> {
    match raw {
        "bold" => Ok(MarkKind::Bold),
        "italic" => Ok(MarkKind::Italic),
        "underline" => Ok(MarkKind::Underline),
        "strikethrough" => Ok(MarkKind::Strikethrough),
        "code" => Ok(MarkKind::InlineCode),
        "link" => Ok(MarkKind::Link),
        "textColor" => Ok(MarkKind::TextColor),
        "highlight" => Ok(MarkKind::Highlight),
        other => Err(ExtDiag::error(
            codes::EXT_008,
            ext_id,
            format!("unknown mark kind '{other}'"),
        )),
    }
}

fn parse_a11y_role(raw: &str, ext_id: &str) -> Result<A11yRole, ExtDiag> {
    for r in A11yRole::ALL {
        if r.as_str() == raw {
            return Ok(*r);
        }
    }
    Err(ExtDiag::error(
        codes::EXT_008,
        ext_id,
        format!("unknown accessibility semantics role '{raw}'"),
    ))
}

fn parse_value_expr_map(
    val: Option<&JsonValue>,
    ext_id: &str,
) -> Result<BTreeMap<String, ValueExpr>, ExtDiag> {
    let Some(v) = val else {
        return Ok(BTreeMap::new());
    };
    let o = v
        .as_object()
        .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "expected object map"))?;
    let mut out = BTreeMap::new();
    for (k, item) in o {
        out.insert(k.clone(), parse_value_expr(item, ext_id)?);
    }
    Ok(out)
}

fn parse_value_expr(val: &JsonValue, ext_id: &str) -> Result<ValueExpr, ExtDiag> {
    if let JsonValue::Object(o) = val {
        if o.len() == 1 {
            if let Some(JsonValue::String(p)) = o.get("$param") {
                return Ok(ValueExpr::Param(p.clone()));
            }
        }
    }
    Ok(ValueExpr::Literal(json_to_prop_val(val, ext_id)?))
}

fn parse_prop_map_literal(val: Option<&JsonValue>, ext_id: &str) -> Result<PropertyMap, ExtDiag> {
    let Some(v) = val else {
        return Ok(PropertyMap::new());
    };
    let o = v
        .as_object()
        .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "properties must be object"))?;
    let mut out = PropertyMap::new();
    for (k, item) in o {
        out.insert(k.clone(), json_to_prop_val(item, ext_id)?);
    }
    Ok(out)
}

fn parse_inline_attrs_literal(
    val: Option<&JsonValue>,
    ext_id: &str,
) -> Result<InlineAttrs, ExtDiag> {
    let Some(v) = val else {
        return Ok(InlineAttrs::new());
    };
    let o = v
        .as_object()
        .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "staticAttrs must be object"))?;
    let mut out = InlineAttrs::new();
    for (k, item) in o {
        let iv = match item {
            JsonValue::Bool(b) => InlineAttrValue::Bool(*b),
            JsonValue::Int(i) => InlineAttrValue::Int(*i),
            JsonValue::String(s) => InlineAttrValue::String(s.clone()),
            _ => {
                return Err(ExtDiag::error(
                    codes::EXT_001,
                    ext_id,
                    "invalid staticAttrs scalar value",
                ))
            }
        };
        out.insert(k.clone(), iv);
    }
    Ok(out)
}

fn json_to_prop_val(val: &JsonValue, ext_id: &str) -> Result<PropertyValue, ExtDiag> {
    match val {
        JsonValue::Null => Ok(PropertyValue::Null),
        JsonValue::Bool(b) => Ok(PropertyValue::Bool(*b)),
        JsonValue::Int(i) => Ok(PropertyValue::Int(*i)),
        JsonValue::String(s) => Ok(PropertyValue::String(s.clone())),
        JsonValue::Float(_) => Err(ExtDiag::error(
            codes::EXT_001,
            ext_id,
            "floating-point values are forbidden in extension manifests",
        )),
        JsonValue::Array(arr) => {
            let mut v = Vec::with_capacity(arr.len());
            for x in arr {
                v.push(json_to_prop_val(x, ext_id)?);
            }
            Ok(PropertyValue::List(v))
        }
        JsonValue::Object(o) => {
            let mut m = BTreeMap::new();
            for (k, x) in o {
                m.insert(k.clone(), json_to_prop_val(x, ext_id)?);
            }
            Ok(PropertyValue::Map(m))
        }
    }
}

fn ensure_known_keys(
    obj: &BTreeMap<String, JsonValue>,
    allowed: &[&str],
    ext_id: &str,
    ctx: &str,
) -> Result<(), ExtDiag> {
    for key in obj.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(ExtDiag::error(
                codes::EXT_001,
                ext_id,
                format!("unknown field '{key}' in {ctx}"),
            ));
        }
    }
    Ok(())
}

fn req_string(
    obj: &BTreeMap<String, JsonValue>,
    key: &str,
    ext_id: &str,
    limits: &ExtensionLimits,
) -> Result<String, ExtDiag> {
    opt_string(obj, key, ext_id, limits)?.ok_or_else(|| {
        ExtDiag::error(
            codes::EXT_001,
            ext_id,
            format!("missing required string '{key}'"),
        )
    })
}

fn req_string_raw_len(
    obj: &BTreeMap<String, JsonValue>,
    key: &str,
    ext_id: &str,
    max_bytes: usize,
) -> Result<String, ExtDiag> {
    let s = obj
        .get(key)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, format!("missing string '{key}'")))?;
    if s.len() > max_bytes || s.contains('\0') {
        return Err(ExtDiag::error(
            codes::LIM_EXT_PATTERN,
            ext_id,
            format!("field '{key}' exceeds pattern limit or contains NUL"),
        ));
    }
    Ok(s.to_owned())
}

fn opt_string(
    obj: &BTreeMap<String, JsonValue>,
    key: &str,
    ext_id: &str,
    limits: &ExtensionLimits,
) -> Result<Option<String>, ExtDiag> {
    let Some(v) = obj.get(key) else {
        return Ok(None);
    };
    let s = v.as_str().ok_or_else(|| {
        ExtDiag::error(
            codes::EXT_001,
            ext_id,
            format!("field '{key}' must be a string"),
        )
    })?;
    if s.len() > limits.max_string_bytes || s.contains('\0') {
        return Err(ExtDiag::error(
            codes::LIM_EXT_STRING,
            ext_id,
            format!(
                "string field '{key}' length {} exceeds limit {} or contains NUL",
                s.len(),
                limits.max_string_bytes
            ),
        ));
    }
    Ok(Some(s.to_owned()))
}

fn opt_bool(
    obj: &BTreeMap<String, JsonValue>,
    key: &str,
    ext_id: &str,
) -> Result<Option<bool>, ExtDiag> {
    let Some(v) = obj.get(key) else {
        return Ok(None);
    };
    match v {
        JsonValue::Bool(b) => Ok(Some(*b)),
        _ => Err(ExtDiag::error(
            codes::EXT_001,
            ext_id,
            format!("field '{key}' must be boolean"),
        )),
    }
}

fn opt_int(
    obj: &BTreeMap<String, JsonValue>,
    key: &str,
    ext_id: &str,
) -> Result<Option<i64>, ExtDiag> {
    let Some(v) = obj.get(key) else {
        return Ok(None);
    };
    match v {
        JsonValue::Int(i) => Ok(Some(*i)),
        _ => Err(ExtDiag::error(
            codes::EXT_001,
            ext_id,
            format!("field '{key}' must be an integer"),
        )),
    }
}

fn parse_string_vec(
    val: Option<&JsonValue>,
    ext_id: &str,
    limits: &ExtensionLimits,
) -> Result<Vec<String>, ExtDiag> {
    let Some(v) = val else {
        return Ok(Vec::new());
    };
    let arr = v
        .as_array()
        .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "expected string array"))?;
    if arr.len() > 64 {
        return Err(ExtDiag::error(
            codes::LIM_EXT_CONTRIBUTIONS,
            ext_id,
            "string array exceeds 64 items",
        ));
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let s = item
            .as_str()
            .ok_or_else(|| ExtDiag::error(codes::EXT_001, ext_id, "array item must be string"))?;
        if s.len() > limits.max_string_bytes || s.contains('\0') {
            return Err(ExtDiag::error(
                codes::LIM_EXT_STRING,
                ext_id,
                "array string exceeds limit or contains NUL",
            ));
        }
        out.push(s.to_owned());
    }
    Ok(out)
}

/// Iterative linear-time lexical check rejecting duplicate JSON object keys, prototype-pollution
/// keys (`__proto__`, `constructor`, `prototype`), and floating-point number tokens (`§7.1`, `§19.2`).
fn reject_duplicate_or_forbidden_json_keys_and_floats(raw: &str) -> Result<(), ExtDiag> {
    #[derive(Debug)]
    enum Frame {
        Obj {
            keys: BTreeSet<String>,
            expect_key: bool,
        },
        Arr,
    }

    let bytes = raw.as_bytes();
    let mut i = 0usize;
    let mut stack: Vec<Frame> = Vec::new();

    while i < bytes.len() {
        let b = bytes[i];
        match b {
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            b'{' => {
                stack.push(Frame::Obj {
                    keys: BTreeSet::new(),
                    expect_key: true,
                });
                i += 1;
            }
            b'}' => {
                let _ = stack.pop();
                i += 1;
            }
            b'[' => {
                stack.push(Frame::Arr);
                i += 1;
            }
            b']' => {
                let _ = stack.pop();
                i += 1;
            }
            b',' => {
                if let Some(Frame::Obj { expect_key, .. }) = stack.last_mut() {
                    *expect_key = true;
                }
                i += 1;
            }
            b':' => {
                if let Some(Frame::Obj { expect_key, .. }) = stack.last_mut() {
                    *expect_key = false;
                }
                i += 1;
            }
            b'"' => {
                let (decoded, next_i) = scan_json_string(raw, i)?;
                if let Some(Frame::Obj { keys, expect_key }) = stack.last_mut() {
                    if *expect_key {
                        if matches!(decoded.as_str(), "__proto__" | "constructor" | "prototype") {
                            return Err(ExtDiag::error(
                                codes::EXT_001,
                                "-",
                                format!(
                                    "forbidden prototype-pollution key '{decoded}' in manifest"
                                ),
                            ));
                        }
                        if !keys.insert(decoded.clone()) {
                            return Err(ExtDiag::error(
                                codes::EXT_001,
                                "-",
                                format!("duplicate JSON object key '{decoded}' in manifest"),
                            ));
                        }
                    }
                }
                i = next_i;
            }
            b'-' | b'0'..=b'9' => {
                let start = i;
                if bytes[i] == b'-' {
                    i += 1;
                }
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i < bytes.len() && (bytes[i] == b'.' || bytes[i] == b'e' || bytes[i] == b'E') {
                    return Err(ExtDiag::error(
                        codes::EXT_001,
                        "-",
                        format!(
                            "floating-point number near byte {start} is forbidden in extension manifests"
                        ),
                    ));
                }
            }
            _ => i += 1,
        }
    }
    Ok(())
}

fn scan_json_string(raw: &str, quote_idx: usize) -> Result<(String, usize), ExtDiag> {
    let bytes = raw.as_bytes();
    let mut i = quote_idx + 1;
    let mut out = String::new();
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            return Ok((out, i + 1));
        }
        if b == b'\\' {
            i += 1;
            if i >= bytes.len() {
                break;
            }
            match bytes[i] {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'/' => out.push('/'),
                b'b' => out.push('\u{0008}'),
                b'f' => out.push('\u{000C}'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'u' => {
                    if i + 4 >= bytes.len() {
                        return Err(ExtDiag::error(codes::EXT_001, "-", "truncated \\u escape"));
                    }
                    let hex = &raw[i + 1..i + 5];
                    let code = u16::from_str_radix(hex, 16).map_err(|_| {
                        ExtDiag::error(codes::EXT_001, "-", "invalid \\u hex escape")
                    })?;
                    if let Some(ch) = char::from_u32(u32::from(code)) {
                        out.push(ch);
                    }
                    i += 4;
                }
                _ => out.push(bytes[i] as char),
            }
            i += 1;
        } else {
            let ch = raw[i..].chars().next().unwrap_or('\u{FFFD}');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    Err(ExtDiag::error(
        codes::EXT_001,
        "-",
        "unterminated JSON string",
    ))
}

fn parse_block_type_id(raw: &str, ext_id: &str) -> Result<BlockTypeId, ExtDiag> {
    BlockTypeId::new(raw).map_err(|e| {
        ExtDiag::error(
            codes::EXT_008,
            ext_id,
            format!("invalid block type id: {e}"),
        )
    })
}

fn canonical_json_value(v: &JsonValue) -> String {
    let mut out = String::new();
    write_canonical(v, &mut out);
    out
}

fn write_canonical(v: &JsonValue, out: &mut String) {
    match v {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Int(i) => out.push_str(&i.to_string()),
        JsonValue::Float(f) => out.push_str(&f.to_string()),
        JsonValue::String(s) => {
            out.push('"');
            for ch in s.chars() {
                match ch {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    c if (c as u32) < 0x20 => {
                        out.push_str(&format!("\\u{:04x}", c as u32));
                    }
                    c => out.push(c),
                }
            }
            out.push('"');
        }
        JsonValue::Array(arr) => {
            out.push('[');
            for (idx, item) in arr.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_canonical(item, out);
            }
            out.push(']');
        }
        JsonValue::Object(map) => {
            out.push('{');
            for (idx, (k, val)) in map.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_canonical(&JsonValue::String(k.clone()), out);
                out.push(':');
                write_canonical(val, out);
            }
            out.push('}');
        }
    }
}
