//! Declarative, validated, frozen [`ViewRegistry`] mapping schema block kinds to render nodes
//! without hard-coding kind names outside registration (`§10.1`, `REN-016`, `ADR R06`).

use std::collections::BTreeMap;

use ravz_doc::{
    builtin, sha256_hex, BlockDefinition, BlockRegistry, BlockTypeId, ChildConstraint, PropertyMap,
    PropertyValue, TextCapability,
};

use crate::config::{LinkClassification, LinkPolicy, RenderMeter};
use crate::error::RenderError;
use crate::ports::a11y::A11yRole;
use crate::style::BlockRole;
use crate::views::island::{
    push_escaped_json_str, IslandFallback, IslandInteraction, IslandSpec, SizePolicy,
};

/// High-level render structural class for a block node (`§6.1`, `§10.2`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ViewClass {
    Text,
    Container,
    Leaf,
    Island,
    Placeholder,
}

impl ViewClass {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Container => "container",
            Self::Leaf => "leaf",
            Self::Island => "island",
            Self::Placeholder => "placeholder",
        }
    }
}

/// Declarative content projection rule on a [`ViewSpec`] (`§10.2`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ContentMapping {
    None,
    RichText,
    PlainText,
}

impl ContentMapping {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::RichText => "richText",
            Self::PlainText => "plainText",
        }
    }
}

/// Semantic layout hint for rendering child blocks (`§7.4`, `§10.2`). Never carries pixel values.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub enum ChildrenLayoutHint {
    #[default]
    None,
    Stack,
    NestedIndented,
    TableGrid,
}

impl ChildrenLayoutHint {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Stack => "stack",
            Self::NestedIndented => "nestedIndented",
            Self::TableGrid => "tableGrid",
        }
    }
}

/// List family declared by list-item block views (`§7.2`, `ADR R10`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ListFamily {
    Bullet,
    Numbered,
    Todo,
}

impl ListFamily {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bullet => "bullet",
            Self::Numbered => "numbered",
            Self::Todo => "todo",
        }
    }
}

/// Table derivation behavior declared on a [`ViewSpec`] (`§7.3`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TableSemanticsKind {
    /// Rectangular matrix stored in block properties (`columns`, `has_header_row`, `rows`), like `core.table`.
    PropertyMatrix,
    /// Container table whose children are row blocks (`ChildrenLayoutHint::TableGrid`).
    ContainerTable,
    /// Row block inside a `ContainerTable`.
    ContainerRow,
    /// Cell block inside a `ContainerRow`.
    ContainerCell,
}

/// Closed attribute key vocabulary (`REN-012`). Document content can never invent an `AttrKey`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AttrKey {
    HeadingLevel,
    ListStart,
    Checked,
    CalloutTone,
    CalloutIcon,
    Collapsed,
    AssetId,
    Uri,
    AltText,
    Caption,
    Width,
    Height,
    AspectRatio,
    FileName,
    ByteSize,
    MimeType,
    CodeLanguage,
    Title,
    Description,
    SiteName,
    TableColumns,
    TableHasHeaderRow,
    UnsupportedKind,
    Variant,
    Label,
    Count,
    Flag,
    BlockTextColor,
    BlockBackgroundColor,
}

impl AttrKey {
    pub const ALL: &[Self] = &[
        Self::HeadingLevel,
        Self::ListStart,
        Self::Checked,
        Self::CalloutTone,
        Self::CalloutIcon,
        Self::Collapsed,
        Self::AssetId,
        Self::Uri,
        Self::AltText,
        Self::Caption,
        Self::Width,
        Self::Height,
        Self::AspectRatio,
        Self::FileName,
        Self::ByteSize,
        Self::MimeType,
        Self::CodeLanguage,
        Self::Title,
        Self::Description,
        Self::SiteName,
        Self::TableColumns,
        Self::TableHasHeaderRow,
        Self::UnsupportedKind,
        Self::Variant,
        Self::Label,
        Self::Count,
        Self::Flag,
        Self::BlockTextColor,
        Self::BlockBackgroundColor,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HeadingLevel => "headingLevel",
            Self::ListStart => "listStart",
            Self::Checked => "checked",
            Self::CalloutTone => "calloutTone",
            Self::CalloutIcon => "calloutIcon",
            Self::Collapsed => "collapsed",
            Self::AssetId => "assetId",
            Self::Uri => "uri",
            Self::AltText => "altText",
            Self::Caption => "caption",
            Self::Width => "width",
            Self::Height => "height",
            Self::AspectRatio => "aspectRatio",
            Self::FileName => "fileName",
            Self::ByteSize => "byteSize",
            Self::MimeType => "mimeType",
            Self::CodeLanguage => "codeLanguage",
            Self::Title => "title",
            Self::Description => "description",
            Self::SiteName => "siteName",
            Self::TableColumns => "tableColumns",
            Self::TableHasHeaderRow => "tableHasHeaderRow",
            Self::UnsupportedKind => "unsupportedKind",
            Self::Variant => "variant",
            Self::Label => "label",
            Self::Count => "count",
            Self::Flag => "flag",
            Self::BlockTextColor => "blockTextColor",
            Self::BlockBackgroundColor => "blockBackgroundColor",
        }
    }

    #[must_use]
    pub fn from_wire_str(raw: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|k| k.as_str() == raw)
    }
}

/// Closed typed attribute values (`§6.3`, zero floating-point numbers).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AttrValue {
    Bool(bool),
    Int(i64),
    Ratio {
        num: u32,
        den: u32,
    },
    Enum(String),
    BoundedText(String),
    AssetRef(String),
    ClassifiedUrl {
        href: String,
        safety: LinkClassification,
    },
}

/// Deterministic sorted attribute map on a [`crate::tree::BlockNode`].
pub type Attrs = BTreeMap<AttrKey, AttrValue>;

/// Closed, pure, total transform vocabulary mapping document properties into [`Attrs`] (`§10.2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AttrTransform {
    CopyBool {
        default: Option<bool>,
    },
    CopyInt {
        default: Option<i64>,
    },
    ClampInt {
        min: i64,
        max: i64,
        default: Option<i64>,
    },
    EnumMap {
        allowed: Vec<String>,
        fallback: String,
    },
    BoundedString {
        max_bytes: usize,
    },
    MediaAssetRef {
        max_bytes: usize,
    },
    ClassifiedUrl,
    PositiveAspectRatio,
}

impl AttrTransform {
    pub fn validate(&self) -> Result<(), RenderError> {
        match self {
            Self::ClampInt { min, max, .. } if min > max => Err(RenderError::InvalidViewRegistry {
                detail: format!("ClampInt min ({min}) exceeds max ({max})"),
            }),
            Self::EnumMap { allowed, fallback } => {
                if allowed.is_empty() || !allowed.iter().any(|a| a == fallback) {
                    Err(RenderError::InvalidViewRegistry {
                        detail: "EnumMap requires non-empty allowed list containing fallback"
                            .to_owned(),
                    })
                } else {
                    Ok(())
                }
            }
            Self::BoundedString { max_bytes } | Self::MediaAssetRef { max_bytes }
                if *max_bytes == 0 =>
            {
                Err(RenderError::InvalidViewRegistry {
                    detail: "BoundedString / MediaAssetRef max_bytes must be > 0".to_owned(),
                })
            }
            _ => Ok(()),
        }
    }

    pub fn apply(
        &self,
        raw: Option<&PropertyValue>,
        link_policy: &LinkPolicy,
        meter: &RenderMeter<'_>,
    ) -> Result<Option<AttrValue>, RenderError> {
        match self {
            Self::CopyBool { default } => match raw {
                Some(PropertyValue::Bool(b)) => Ok(Some(AttrValue::Bool(*b))),
                _ => Ok(default.map(AttrValue::Bool)),
            },
            Self::CopyInt { default } => match raw {
                Some(PropertyValue::Int(n)) => Ok(Some(AttrValue::Int(*n))),
                _ => Ok(default.map(AttrValue::Int)),
            },
            Self::ClampInt { min, max, default } => match raw {
                Some(PropertyValue::Int(n)) => Ok(Some(AttrValue::Int((*n).clamp(*min, *max)))),
                _ => Ok(default.map(|d| AttrValue::Int(d.clamp(*min, *max)))),
            },
            Self::EnumMap { allowed, fallback } => match raw {
                Some(PropertyValue::String(s)) if allowed.iter().any(|a| a == s) => {
                    meter.check_attr_bytes(s.len())?;
                    Ok(Some(AttrValue::Enum(s.clone())))
                }
                _ => {
                    meter.check_attr_bytes(fallback.len())?;
                    Ok(Some(AttrValue::Enum(fallback.clone())))
                }
            },
            Self::BoundedString { max_bytes } => match raw {
                Some(PropertyValue::String(s)) => {
                    let truncated = truncate_utf8_prefix(s, *max_bytes);
                    meter.check_attr_bytes(truncated.len())?;
                    Ok(Some(AttrValue::BoundedText(truncated.to_owned())))
                }
                _ => Ok(None),
            },
            Self::MediaAssetRef { max_bytes } => match raw {
                Some(PropertyValue::String(s)) if !s.is_empty() => {
                    let truncated = truncate_utf8_prefix(s, *max_bytes);
                    meter.check_attr_bytes(truncated.len())?;
                    Ok(Some(AttrValue::AssetRef(truncated.to_owned())))
                }
                _ => Ok(None),
            },
            Self::ClassifiedUrl => match raw {
                Some(PropertyValue::String(s)) => {
                    meter.check_attr_bytes(s.len())?;
                    let safety = link_policy.classify(s);
                    Ok(Some(AttrValue::ClassifiedUrl {
                        href: s.clone(),
                        safety,
                    }))
                }
                _ => Ok(None),
            },
            Self::PositiveAspectRatio => match raw {
                Some(PropertyValue::Int(n)) if *n > 0 => {
                    let num = u32::try_from(*n).unwrap_or(u32::MAX);
                    Ok(Some(AttrValue::Ratio { num, den: 1 }))
                }
                Some(PropertyValue::Float(f)) if f.as_f64() > 0.0 => {
                    let scaled = (f.as_f64() * 10_000.0).round();
                    let raw_num = if scaled >= 1.0 && scaled <= f64::from(u32::MAX) {
                        scaled as u32
                    } else {
                        10_000
                    };
                    let den = 10_000u32;
                    let g = gcd_u32(raw_num, den).max(1);
                    Ok(Some(AttrValue::Ratio {
                        num: raw_num / g,
                        den: den / g,
                    }))
                }
                _ => Ok(None),
            },
        }
    }
}

fn truncate_utf8_prefix(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

const fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Declarative mapping from one document property key into a closed [`AttrKey`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AttrMapping {
    pub property_key: String,
    pub attr_key: AttrKey,
    pub transform: AttrTransform,
}

/// Declarative selector mapping block properties to a [`BlockRole`] (e.g. heading level `1..=3`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RoleSelector {
    Fixed(BlockRole),
    ByIntProperty {
        property_key: String,
        cases: Vec<(i64, BlockRole)>,
        default: BlockRole,
    },
}

impl RoleSelector {
    #[must_use]
    pub fn resolve(&self, props: &PropertyMap) -> BlockRole {
        match self {
            Self::Fixed(role) => *role,
            Self::ByIntProperty {
                property_key,
                cases,
                default,
            } => match props.get(property_key) {
                Some(PropertyValue::Int(v)) => cases
                    .iter()
                    .find(|(n, _)| *n == *v)
                    .map_or(*default, |(_, r)| *r),
                _ => *default,
            },
        }
    }
}

/// Complete declarative view specification for one registered block kind (`§10.2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ViewSpec {
    pub kind: BlockTypeId,
    pub view_class: ViewClass,
    pub role_selector: RoleSelector,
    pub semantics_role: A11yRole,
    pub content_mapping: ContentMapping,
    pub children_layout: ChildrenLayoutHint,
    pub attr_mappings: Vec<AttrMapping>,
    pub list_family: Option<ListFamily>,
    pub table_semantics: Option<TableSemanticsKind>,
    pub name_attr: Option<AttrKey>,
    pub description_attr: Option<AttrKey>,
    pub editable_content: bool,
    pub island: Option<IslandSpec>,
}

impl ViewSpec {
    pub fn validate(&self, def: &BlockDefinition) -> Result<(), RenderError> {
        if matches!(self.view_class, ViewClass::Placeholder) {
            return Err(RenderError::InvalidViewRegistry {
                detail: format!(
                    "ViewSpec for {:?} cannot explicitly register as ViewClass::Placeholder",
                    self.kind.as_str()
                ),
            });
        }
        // Validate content mapping against schema TextCapability
        match (self.content_mapping, def.text_capability) {
            (ContentMapping::None, _) => {}
            (ContentMapping::RichText, TextCapability::RichText) => {}
            (ContentMapping::PlainText, TextCapability::PlainText | TextCapability::RichText) => {}
            (cm, cap) => {
                return Err(RenderError::InvalidViewRegistry {
                    detail: format!(
                        "ViewSpec {:?} content_mapping {:?} conflicts with schema TextCapability {:?}",
                        self.kind.as_str(),
                        cm,
                        cap
                    ),
                });
            }
        }
        // Validate children layout against schema ChildConstraint
        match (&self.children_layout, &def.child_constraint) {
            (ChildrenLayoutHint::None, _) => {}
            (_, ChildConstraint::Disallowed)
                if !matches!(
                    self.table_semantics,
                    Some(TableSemanticsKind::PropertyMatrix)
                ) =>
            {
                return Err(RenderError::InvalidViewRegistry {
                    detail: format!(
                        "ViewSpec {:?} declares children_layout {:?} but schema disallows children",
                        self.kind.as_str(),
                        self.children_layout
                    ),
                });
            }
            _ => {}
        }
        // Validate attribute mappings (no duplicate target AttrKey, valid transforms)
        let mut seen_attrs = BTreeMap::new();
        for mapping in &self.attr_mappings {
            if mapping.property_key.trim().is_empty() {
                return Err(RenderError::InvalidViewRegistry {
                    detail: format!(
                        "ViewSpec {:?} has empty property_key in attr_mappings",
                        self.kind.as_str()
                    ),
                });
            }
            mapping.transform.validate()?;
            if seen_attrs.insert(mapping.attr_key, ()).is_some() {
                return Err(RenderError::InvalidViewRegistry {
                    detail: format!(
                        "ViewSpec {:?} maps multiple properties to AttrKey {:?}",
                        self.kind.as_str(),
                        mapping.attr_key
                    ),
                });
            }
        }
        // Validate island requirement
        match (self.view_class, &self.island) {
            (ViewClass::Island, Some(island)) => island.validate()?,
            (ViewClass::Island, None) => {
                return Err(RenderError::InvalidViewRegistry {
                    detail: format!(
                        "ViewSpec {:?} with ViewClass::Island requires IslandSpec with fallback",
                        self.kind.as_str()
                    ),
                });
            }
            (_, Some(_)) => {
                return Err(RenderError::InvalidViewRegistry {
                    detail: format!(
                        "ViewSpec {:?} provides IslandSpec on non-Island class {:?}",
                        self.kind.as_str(),
                        self.view_class
                    ),
                });
            }
            _ => {}
        }
        Ok(())
    }
}

/// Builder for constructing and validating an immutable [`ViewRegistry`] (`§10.1`).
#[derive(Default, Debug)]
pub struct ViewRegistryBuilder {
    specs: BTreeMap<BlockTypeId, ViewSpec>,
    known_inline_atoms: BTreeMap<String, String>,
}

impl ViewRegistryBuilder {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Pre-populates all 14 built-in block views and `inline.mention` through the exact same
    /// declarative [`Self::register`] path used by custom extensions (`§10.1`).
    pub fn with_builtins() -> Result<Self, RenderError> {
        let mut b = Self::new();
        register_builtin_views(&mut b)?;
        b.register_inline_atom(builtin::INLINE_MENTION, "label")?;
        Ok(b)
    }

    /// Registers a [`ViewSpec`]. Identical repeat registration is idempotent (`§10.1`); conflicting
    /// duplicate registration for the same `BlockTypeId` fails with `REN-016`.
    pub fn register(&mut self, spec: ViewSpec) -> Result<(), RenderError> {
        if let Some(existing) = self.specs.get(&spec.kind) {
            if existing == &spec {
                return Ok(());
            }
            return Err(RenderError::InvalidViewRegistry {
                detail: format!(
                    "conflicting duplicate ViewSpec for {:?}",
                    spec.kind.as_str()
                ),
            });
        }
        self.specs.insert(spec.kind.clone(), spec);
        Ok(())
    }

    /// Registers a known inline atom kind and the attribute key supplying its accessible label.
    pub fn register_inline_atom(
        &mut self,
        kind: impl Into<String>,
        label_attr_key: impl Into<String>,
    ) -> Result<(), RenderError> {
        let k = kind.into();
        let l = label_attr_key.into();
        if k.trim().is_empty() || l.trim().is_empty() {
            return Err(RenderError::InvalidViewRegistry {
                detail: "inline atom kind and label_attr_key must be non-empty".to_owned(),
            });
        }
        if let Some(existing) = self.known_inline_atoms.get(&k) {
            if existing == &l {
                return Ok(());
            }
            return Err(RenderError::InvalidViewRegistry {
                detail: format!("conflicting duplicate inline atom registration for {k:?}"),
            });
        }
        self.known_inline_atoms.insert(k, l);
        Ok(())
    }

    /// Validates all registered [`ViewSpec`]s against `schema` and freezes into [`ViewRegistry`].
    pub fn build(self, schema: &BlockRegistry) -> Result<ViewRegistry, RenderError> {
        for (kind, spec) in &self.specs {
            let Some(def) = schema.get(kind) else {
                return Err(RenderError::InvalidViewRegistry {
                    detail: format!(
                        "ViewSpec registered for kind {:?} not present in BlockRegistry",
                        kind.as_str()
                    ),
                });
            };
            spec.validate(def)?;
        }
        let fingerprint = compute_registry_fingerprint(&self.specs, &self.known_inline_atoms);
        Ok(ViewRegistry {
            specs: self.specs,
            known_inline_atoms: self.known_inline_atoms,
            fingerprint,
        })
    }
}

/// Frozen, `Send + Sync` declarative view registry with a deterministic SHA-256 content ID (`§10.1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ViewRegistry {
    specs: BTreeMap<BlockTypeId, ViewSpec>,
    known_inline_atoms: BTreeMap<String, String>,
    fingerprint: String,
}

const _: fn() = || {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<ViewRegistry>();
};

impl ViewRegistry {
    /// Builds the frozen built-in [`ViewRegistry`] validated against `schema`.
    pub fn with_builtins(schema: &BlockRegistry) -> Result<Self, RenderError> {
        ViewRegistryBuilder::with_builtins()?.build(schema)
    }

    #[must_use]
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    #[must_use]
    pub fn get(&self, kind: &BlockTypeId) -> Option<&ViewSpec> {
        self.specs.get(kind)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.specs.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&BlockTypeId, &ViewSpec)> {
        self.specs.iter()
    }

    #[must_use]
    pub fn inline_atom_label_key(&self, kind: &str) -> Option<&str> {
        self.known_inline_atoms.get(kind).map(String::as_str)
    }

    /// Helper constructing a validated custom island [`ViewSpec`] for extensions (`Phase 5` seam).
    pub fn island_spec_for_custom(
        kind: BlockTypeId,
        placeholder_text: impl Into<String>,
        accessible_label_prop: Option<String>,
        size_policy: SizePolicy,
    ) -> ViewSpec {
        ViewSpec {
            kind,
            view_class: ViewClass::Island,
            role_selector: RoleSelector::Fixed(BlockRole::Island),
            semantics_role: A11yRole::Island,
            content_mapping: ContentMapping::None,
            children_layout: ChildrenLayoutHint::None,
            attr_mappings: Vec::new(),
            list_family: None,
            table_semantics: None,
            name_attr: None,
            description_attr: None,
            editable_content: false,
            island: Some(IslandSpec {
                size_policy,
                interaction: IslandInteraction {
                    focusable: true,
                    selectable_as_node: true,
                    has_rich_text_slots: false,
                },
                accessible_label_prop,
                fallback: IslandFallback {
                    placeholder_text: placeholder_text.into(),
                    role: BlockRole::UnsupportedPlaceholder,
                },
            }),
        }
    }
}

fn compute_registry_fingerprint(
    specs: &BTreeMap<BlockTypeId, ViewSpec>,
    atoms: &BTreeMap<String, String>,
) -> String {
    let mut canonical = String::from("{\"specs\":[");
    for (i, (k, spec)) in specs.iter().enumerate() {
        if i > 0 {
            canonical.push(',');
        }
        canonical.push_str("{\"kind\":");
        push_escaped_json_str(&mut canonical, k.as_str());
        canonical.push_str(",\"class\":");
        push_escaped_json_str(&mut canonical, spec.view_class.as_str());
        canonical.push_str(",\"a11y\":");
        push_escaped_json_str(&mut canonical, spec.semantics_role.as_str());
        canonical.push_str(",\"content\":");
        push_escaped_json_str(&mut canonical, spec.content_mapping.as_str());
        canonical.push_str(",\"children\":");
        push_escaped_json_str(&mut canonical, spec.children_layout.as_str());
        canonical.push_str(",\"attrs\":");
        canonical.push_str(&spec.attr_mappings.len().to_string());
        canonical.push('}');
    }
    canonical.push_str("],\"atoms\":[");
    for (i, (k, v)) in atoms.iter().enumerate() {
        if i > 0 {
            canonical.push(',');
        }
        push_escaped_json_str(&mut canonical, k);
        canonical.push(':');
        push_escaped_json_str(&mut canonical, v);
    }
    canonical.push_str("]}");
    sha256_hex(canonical.as_bytes())
}

fn bt(s: &'static str) -> BlockTypeId {
    BlockTypeId::from_static(s)
}

fn map_prop(prop: &'static str, attr: AttrKey, transform: AttrTransform) -> AttrMapping {
    AttrMapping {
        property_key: prop.to_owned(),
        attr_key: attr,
        transform,
    }
}

#[allow(clippy::too_many_lines)]
fn register_builtin_views(b: &mut ViewRegistryBuilder) -> Result<(), RenderError> {
    // 1. core.paragraph
    b.register(ViewSpec {
        kind: bt(builtin::PARAGRAPH),
        view_class: ViewClass::Text,
        role_selector: RoleSelector::Fixed(BlockRole::Paragraph),
        semantics_role: A11yRole::Paragraph,
        content_mapping: ContentMapping::RichText,
        children_layout: ChildrenLayoutHint::None,
        attr_mappings: Vec::new(),
        list_family: None,
        table_semantics: None,
        name_attr: None,
        description_attr: None,
        editable_content: true,
        island: None,
    })?;

    // 2. core.heading
    b.register(ViewSpec {
        kind: bt(builtin::HEADING),
        view_class: ViewClass::Text,
        role_selector: RoleSelector::ByIntProperty {
            property_key: "level".to_owned(),
            cases: vec![
                (1, BlockRole::Heading1),
                (2, BlockRole::Heading2),
                (3, BlockRole::Heading3),
            ],
            default: BlockRole::Heading1,
        },
        semantics_role: A11yRole::Heading,
        content_mapping: ContentMapping::RichText,
        children_layout: ChildrenLayoutHint::None,
        attr_mappings: vec![map_prop(
            "level",
            AttrKey::HeadingLevel,
            AttrTransform::ClampInt {
                min: 1,
                max: 3,
                default: Some(1),
            },
        )],
        list_family: None,
        table_semantics: None,
        name_attr: None,
        description_attr: None,
        editable_content: true,
        island: None,
    })?;

    // 3. core.bullet_list_item
    b.register(ViewSpec {
        kind: bt(builtin::BULLET_LIST_ITEM),
        view_class: ViewClass::Container,
        role_selector: RoleSelector::Fixed(BlockRole::BulletListItem),
        semantics_role: A11yRole::ListItem,
        content_mapping: ContentMapping::RichText,
        children_layout: ChildrenLayoutHint::NestedIndented,
        attr_mappings: Vec::new(),
        list_family: Some(ListFamily::Bullet),
        table_semantics: None,
        name_attr: None,
        description_attr: None,
        editable_content: true,
        island: None,
    })?;

    // 4. core.numbered_list_item
    b.register(ViewSpec {
        kind: bt(builtin::NUMBERED_LIST_ITEM),
        view_class: ViewClass::Container,
        role_selector: RoleSelector::Fixed(BlockRole::NumberedListItem),
        semantics_role: A11yRole::ListItem,
        content_mapping: ContentMapping::RichText,
        children_layout: ChildrenLayoutHint::NestedIndented,
        attr_mappings: vec![map_prop(
            "start",
            AttrKey::ListStart,
            AttrTransform::ClampInt {
                min: 1,
                max: i64::from(u32::MAX),
                default: None,
            },
        )],
        list_family: Some(ListFamily::Numbered),
        table_semantics: None,
        name_attr: None,
        description_attr: None,
        editable_content: true,
        island: None,
    })?;

    // 5. core.todo_item
    b.register(ViewSpec {
        kind: bt(builtin::TODO_ITEM),
        view_class: ViewClass::Container,
        role_selector: RoleSelector::Fixed(BlockRole::TodoItem),
        semantics_role: A11yRole::CheckboxItem,
        content_mapping: ContentMapping::RichText,
        children_layout: ChildrenLayoutHint::NestedIndented,
        attr_mappings: vec![map_prop(
            "checked",
            AttrKey::Checked,
            AttrTransform::CopyBool {
                default: Some(false),
            },
        )],
        list_family: Some(ListFamily::Todo),
        table_semantics: None,
        name_attr: None,
        description_attr: None,
        editable_content: true,
        island: None,
    })?;

    // 6. core.quote
    b.register(ViewSpec {
        kind: bt(builtin::QUOTE),
        view_class: ViewClass::Container,
        role_selector: RoleSelector::Fixed(BlockRole::Quote),
        semantics_role: A11yRole::Blockquote,
        content_mapping: ContentMapping::RichText,
        children_layout: ChildrenLayoutHint::NestedIndented,
        attr_mappings: Vec::new(),
        list_family: None,
        table_semantics: None,
        name_attr: None,
        description_attr: None,
        editable_content: true,
        island: None,
    })?;

    // 7. core.callout
    b.register(ViewSpec {
        kind: bt(builtin::CALLOUT),
        view_class: ViewClass::Container,
        role_selector: RoleSelector::Fixed(BlockRole::Callout),
        semantics_role: A11yRole::Note,
        content_mapping: ContentMapping::RichText,
        children_layout: ChildrenLayoutHint::Stack,
        attr_mappings: vec![
            map_prop(
                "tone",
                AttrKey::CalloutTone,
                AttrTransform::EnumMap {
                    allowed: vec![
                        "info".to_owned(),
                        "warning".to_owned(),
                        "error".to_owned(),
                        "success".to_owned(),
                        "neutral".to_owned(),
                    ],
                    fallback: "info".to_owned(),
                },
            ),
            map_prop(
                "icon",
                AttrKey::CalloutIcon,
                AttrTransform::BoundedString { max_bytes: 64 },
            ),
        ],
        list_family: None,
        table_semantics: None,
        name_attr: Some(AttrKey::CalloutTone),
        description_attr: None,
        editable_content: true,
        island: None,
    })?;

    // 8. core.toggle
    b.register(ViewSpec {
        kind: bt(builtin::TOGGLE),
        view_class: ViewClass::Container,
        role_selector: RoleSelector::Fixed(BlockRole::Toggle),
        semantics_role: A11yRole::Disclosure,
        content_mapping: ContentMapping::RichText,
        children_layout: ChildrenLayoutHint::NestedIndented,
        attr_mappings: vec![map_prop(
            "collapsed_default",
            AttrKey::Collapsed,
            AttrTransform::CopyBool {
                default: Some(false),
            },
        )],
        list_family: None,
        table_semantics: None,
        name_attr: None,
        description_attr: None,
        editable_content: true,
        island: None,
    })?;

    // 9. core.divider
    b.register(ViewSpec {
        kind: bt(builtin::DIVIDER),
        view_class: ViewClass::Leaf,
        role_selector: RoleSelector::Fixed(BlockRole::Divider),
        semantics_role: A11yRole::Separator,
        content_mapping: ContentMapping::None,
        children_layout: ChildrenLayoutHint::None,
        attr_mappings: Vec::new(),
        list_family: None,
        table_semantics: None,
        name_attr: None,
        description_attr: None,
        editable_content: false,
        island: None,
    })?;

    // 10. core.image
    b.register(ViewSpec {
        kind: bt(builtin::IMAGE),
        view_class: ViewClass::Leaf,
        role_selector: RoleSelector::Fixed(BlockRole::Image),
        semantics_role: A11yRole::Image,
        content_mapping: ContentMapping::None,
        children_layout: ChildrenLayoutHint::None,
        attr_mappings: vec![
            map_prop(
                "asset_id",
                AttrKey::AssetId,
                AttrTransform::MediaAssetRef { max_bytes: 512 },
            ),
            map_prop("uri", AttrKey::Uri, AttrTransform::ClassifiedUrl),
            map_prop(
                "alt",
                AttrKey::AltText,
                AttrTransform::BoundedString { max_bytes: 1_024 },
            ),
            map_prop(
                "caption",
                AttrKey::Caption,
                AttrTransform::BoundedString { max_bytes: 2_048 },
            ),
            map_prop(
                "width",
                AttrKey::Width,
                AttrTransform::ClampInt {
                    min: 1,
                    max: 65_536,
                    default: None,
                },
            ),
            map_prop(
                "height",
                AttrKey::Height,
                AttrTransform::ClampInt {
                    min: 1,
                    max: 65_536,
                    default: None,
                },
            ),
            map_prop(
                "aspect_ratio",
                AttrKey::AspectRatio,
                AttrTransform::PositiveAspectRatio,
            ),
        ],
        list_family: None,
        table_semantics: None,
        name_attr: Some(AttrKey::AltText),
        description_attr: Some(AttrKey::Caption),
        editable_content: false,
        island: None,
    })?;

    // 11. core.file
    b.register(ViewSpec {
        kind: bt(builtin::FILE),
        view_class: ViewClass::Leaf,
        role_selector: RoleSelector::Fixed(BlockRole::File),
        semantics_role: A11yRole::Attachment,
        content_mapping: ContentMapping::None,
        children_layout: ChildrenLayoutHint::None,
        attr_mappings: vec![
            map_prop(
                "asset_id",
                AttrKey::AssetId,
                AttrTransform::MediaAssetRef { max_bytes: 512 },
            ),
            map_prop("uri", AttrKey::Uri, AttrTransform::ClassifiedUrl),
            map_prop(
                "file_name",
                AttrKey::FileName,
                AttrTransform::BoundedString { max_bytes: 512 },
            ),
            map_prop(
                "byte_size",
                AttrKey::ByteSize,
                AttrTransform::ClampInt {
                    min: 0,
                    max: i64::MAX,
                    default: Some(0),
                },
            ),
            map_prop(
                "mime",
                AttrKey::MimeType,
                AttrTransform::BoundedString { max_bytes: 256 },
            ),
            map_prop(
                "caption",
                AttrKey::Caption,
                AttrTransform::BoundedString { max_bytes: 2_048 },
            ),
        ],
        list_family: None,
        table_semantics: None,
        name_attr: Some(AttrKey::FileName),
        description_attr: Some(AttrKey::Caption),
        editable_content: false,
        island: None,
    })?;

    // 12. core.code
    b.register(ViewSpec {
        kind: bt(builtin::CODE),
        view_class: ViewClass::Text,
        role_selector: RoleSelector::Fixed(BlockRole::CodeBlock),
        semantics_role: A11yRole::CodeBlock,
        content_mapping: ContentMapping::PlainText,
        children_layout: ChildrenLayoutHint::None,
        attr_mappings: vec![
            map_prop(
                "language",
                AttrKey::CodeLanguage,
                AttrTransform::BoundedString { max_bytes: 128 },
            ),
            map_prop(
                "caption",
                AttrKey::Caption,
                AttrTransform::BoundedString { max_bytes: 2_048 },
            ),
        ],
        list_family: None,
        table_semantics: None,
        name_attr: Some(AttrKey::CodeLanguage),
        description_attr: Some(AttrKey::Caption),
        editable_content: true,
        island: None,
    })?;

    // 13. core.bookmark
    b.register(ViewSpec {
        kind: bt(builtin::BOOKMARK),
        view_class: ViewClass::Leaf,
        role_selector: RoleSelector::Fixed(BlockRole::Bookmark),
        semantics_role: A11yRole::Bookmark,
        content_mapping: ContentMapping::None,
        children_layout: ChildrenLayoutHint::None,
        attr_mappings: vec![
            map_prop("url", AttrKey::Uri, AttrTransform::ClassifiedUrl),
            map_prop(
                "title",
                AttrKey::Title,
                AttrTransform::BoundedString { max_bytes: 512 },
            ),
            map_prop(
                "description",
                AttrKey::Description,
                AttrTransform::BoundedString { max_bytes: 2_048 },
            ),
            map_prop(
                "site_name",
                AttrKey::SiteName,
                AttrTransform::BoundedString { max_bytes: 256 },
            ),
        ],
        list_family: None,
        table_semantics: None,
        name_attr: Some(AttrKey::Title),
        description_attr: Some(AttrKey::Description),
        editable_content: false,
        island: None,
    })?;

    // 14. core.table
    b.register(ViewSpec {
        kind: bt(builtin::TABLE),
        view_class: ViewClass::Container,
        role_selector: RoleSelector::Fixed(BlockRole::Table),
        semantics_role: A11yRole::Table,
        content_mapping: ContentMapping::None,
        children_layout: ChildrenLayoutHint::TableGrid,
        attr_mappings: vec![
            map_prop(
                "columns",
                AttrKey::TableColumns,
                AttrTransform::ClampInt {
                    min: 1,
                    max: 32,
                    default: Some(1),
                },
            ),
            map_prop(
                "has_header_row",
                AttrKey::TableHasHeaderRow,
                AttrTransform::CopyBool {
                    default: Some(true),
                },
            ),
        ],
        list_family: None,
        table_semantics: Some(TableSemanticsKind::PropertyMatrix),
        name_attr: None,
        description_attr: None,
        editable_content: true,
        island: None,
    })?;

    Ok(())
}
