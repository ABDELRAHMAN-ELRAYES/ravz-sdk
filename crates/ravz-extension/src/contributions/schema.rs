//! Schema contributions (`BlockSpec`, `InlineAtomSpec`, `MarkSpec`) and persistence interplay
//! (`Phase 5 §8.5, §9.1, §9.8`, `ADR-X02`, `ADR-X07`).

use std::collections::{BTreeMap, BTreeSet};

use ravz_doc::{
    builtin, codes, sha256_hex, BlockDefinition, BlockRegistry, BlockTypeId, ChildConstraint,
    Document, PropertyMap, PropertyValue, TextCapability, UnknownBlockPolicy,
};
use ravz_editor::plugins::{
    DeclarativeInlineValidator, DeclarativePropertyValidator, PropertyFieldSpec,
};

use crate::diagnostics::{DiagnosticSink, ExtDiag};

/// Metadata attribute key storing per-kind integer schema versions inside [`DocumentMetadata`] (`§9.8`).
pub const DOC_META_KIND_VERSIONS_KEY: &str = "ext.kindVersions";

/// Metadata attribute key storing degradable extension IDs used by custom document content (`§9.8`).
pub const DOC_META_USED_EXTENSIONS_KEY: &str = "ext.usedExtensions";

/// Declarative custom block schema contribution (`§9.1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtBlockSpec {
    pub kind: String,
    pub kind_version: u32,
    pub text_capability: TextCapability,
    pub child_constraint: ChildConstraint,
    pub properties: Vec<PropertyFieldSpec>,
    /// Built-in container kinds (e.g. `"core.callout"`, `"core.quote"`) that additively permit
    /// this custom block as a child (`§9.1`, `ADR-X02`).
    pub allowed_in_builtins: Vec<String>,
    /// Built-in text block kinds (e.g. `"core.paragraph"`) that allow bidirectional conversion
    /// with this custom block.
    pub convertible_builtins: Vec<String>,
}

/// Declarative custom inline atom contribution (`§9.1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtInlineAtomSpec {
    pub kind: String,
    pub kind_version: u32,
    pub attributes: Vec<PropertyFieldSpec>,
    /// Required attribute key providing the accessible label (`EXT-008` if empty).
    pub label_attr: String,
}

/// Declarative custom mark contribution (`§9.1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtMarkSpec {
    pub kind: String,
    pub excludes: Vec<String>,
    pub inclusive: bool,
    pub highlight_fallback_color: Option<String>,
}

/// Assembled, order-independent schema result produced before editor creation (`§8.5`, `§9.1`).
#[derive(Debug)]
pub struct AssembledSchema {
    pub block_registry: BlockRegistry,
    /// Deterministic SHA-256 fingerprint of the assembled schema (`§9.1`).
    pub schema_fingerprint: String,
    /// Canonical mark order across extensions (`(resolved_rank, mark_kind)` -> `0..N`).
    pub canonical_mark_order: Vec<String>,
    /// Map of contributed custom kind (`block` or `inline`) -> `(owner_ext_id, kind_version)`.
    pub kind_versions: BTreeMap<String, (String, u32)>,
}

/// Validates that `item_id` belongs to `ext_id`'s namespace (`<ext_id>.<leaf>`) and does not claim
/// reserved `core.*`, `inline.*`, `ravz.*`, or `ravz-*` prefixes unless `first_party` is true (`EXT-009`).
pub fn validate_namespaced_contribution_id(
    ext_id: &str,
    item_id: &str,
    first_party: bool,
) -> Result<(), ExtDiag> {
    if item_id.is_empty() || item_id.len() > 128 || !item_id.is_ascii() {
        return Err(ExtDiag::error(
            codes::EXT_008,
            ext_id,
            format!("contribution id '{item_id}' must be 1..=128 ASCII bytes"),
        )
        .with_contribution(item_id));
    }
    if !first_party
        && (item_id.starts_with("core.")
            || item_id.starts_with("inline.")
            || item_id.starts_with("ravz.")
            || item_id.starts_with("ravz-"))
    {
        return Err(ExtDiag::error(
            codes::EXT_009,
            ext_id,
            format!("contribution id '{item_id}' claims a reserved first-party namespace"),
        )
        .with_contribution(item_id));
    }
    let expected_prefix = format!("{ext_id}.");
    if !first_party && !item_id.starts_with(&expected_prefix) {
        return Err(ExtDiag::error(
            codes::EXT_009,
            ext_id,
            format!("contribution id '{item_id}' must start with '{expected_prefix}'"),
        )
        .with_contribution(item_id));
    }
    let leaf = if first_party {
        item_id
    } else {
        &item_id[expected_prefix.len()..]
    };
    if leaf.is_empty()
        || !leaf.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.' || b == b'-'
        })
    {
        return Err(ExtDiag::error(
            codes::EXT_008,
            ext_id,
            format!("contribution id '{item_id}' contains invalid characters"),
        )
        .with_contribution(item_id));
    }
    Ok(())
}

/// Allowed built-in container block types that extensions may opt into as children (`§9.1`).
const PERMITTED_BUILTIN_CONTAINERS: &[&str] = &[
    builtin::TOGGLE,
    builtin::CALLOUT,
    builtin::QUOTE,
    builtin::BULLET_LIST_ITEM,
    builtin::NUMBERED_LIST_ITEM,
    builtin::TODO_ITEM,
];

/// Allowed built-in text block types that extensions may declare bidirectional conversion with.
const PERMITTED_BUILTIN_CONVERTIBLE: &[&str] = &[
    builtin::PARAGRAPH,
    builtin::HEADING,
    builtin::QUOTE,
    builtin::CALLOUT,
];

/// Input slice per resolved extension for [`assemble_schema`].
#[derive(Debug)]
pub struct ExtensionSchemaSlice<'a> {
    pub ext_id: &'a str,
    pub first_party: bool,
    pub blocks: &'a [ExtBlockSpec],
    pub inlines: &'a [ExtInlineAtomSpec],
    pub marks: &'a [ExtMarkSpec],
}

/// Assembles built-in and extension schema contributions into a validated [`BlockRegistry`]
/// and computes a deterministic SHA-256 `schema_fingerprint` (`§8.5`, `§9.1`).
pub fn assemble_schema(
    ordered_slices: &[ExtensionSchemaSlice<'_>],
    preserve_unknown: bool,
) -> Result<AssembledSchema, ExtDiag> {
    let mut reg = BlockRegistry::with_builtins();
    if preserve_unknown {
        reg.set_unknown_block_policy(UnknownBlockPolicy::PreserveInert);
    }

    let mut kind_versions: BTreeMap<String, (String, u32)> = BTreeMap::new();
    let mut canonical_mark_order: Vec<String> = Vec::new();
    let mut mark_excludes: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut container_additions: BTreeMap<String, BTreeSet<BlockTypeId>> = BTreeMap::new();
    let mut convertible_additions: BTreeMap<String, BTreeSet<BlockTypeId>> = BTreeMap::new();

    for slice in ordered_slices {
        for blk in slice.blocks {
            validate_namespaced_contribution_id(slice.ext_id, &blk.kind, slice.first_party)?;
            if blk.kind_version == 0 {
                return Err(ExtDiag::error(
                    codes::EXT_008,
                    slice.ext_id,
                    "block kind_version must be >= 1",
                )
                .with_contribution(&blk.kind));
            }
            for prop in &blk.properties {
                prop.validate_definition(&blk.kind).map_err(|e| {
                    ExtDiag::error(codes::EXT_008, slice.ext_id, e.to_string())
                        .with_contribution(&blk.kind)
                })?;
            }
            for parent_builtin in &blk.allowed_in_builtins {
                if !PERMITTED_BUILTIN_CONTAINERS.contains(&parent_builtin.as_str()) {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        slice.ext_id,
                        format!(
                            "cannot add custom block '{}' as child of non-container built-in '{parent_builtin}'",
                            blk.kind
                        ),
                    )
                    .with_contribution(&blk.kind));
                }
                let blk_tid = BlockTypeId::new(&blk.kind).map_err(|e| {
                    ExtDiag::error(codes::EXT_008, slice.ext_id, e.to_string())
                        .with_contribution(&blk.kind)
                })?;
                container_additions
                    .entry(parent_builtin.clone())
                    .or_default()
                    .insert(blk_tid);
            }

            let blk_tid = BlockTypeId::new(&blk.kind).map_err(|e| {
                ExtDiag::error(codes::EXT_008, slice.ext_id, e.to_string())
                    .with_contribution(&blk.kind)
            })?;
            let mut conv_targets: Vec<BlockTypeId> = Vec::new();
            for conv_b in &blk.convertible_builtins {
                if !PERMITTED_BUILTIN_CONVERTIBLE.contains(&conv_b.as_str()) {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        slice.ext_id,
                        format!(
                            "built-in '{conv_b}' does not permit custom conversion with '{}'",
                            blk.kind
                        ),
                    )
                    .with_contribution(&blk.kind));
                }
                let tid = BlockTypeId::new(conv_b).map_err(|e| {
                    ExtDiag::error(codes::EXT_008, slice.ext_id, e.to_string())
                        .with_contribution(&blk.kind)
                })?;
                if !conv_targets.contains(&tid) {
                    conv_targets.push(tid);
                }
                convertible_additions
                    .entry(conv_b.clone())
                    .or_default()
                    .insert(blk_tid.clone());
            }

            let def = BlockDefinition {
                type_id: blk_tid,
                text_capability: blk.text_capability,
                child_constraint: blk.child_constraint.clone(),
                convertible_to: conv_targets,
                validator: Box::new(DeclarativePropertyValidator {
                    owner_type: blk.kind.clone(),
                    fields: blk.properties.clone(),
                }),
            };
            reg.register_custom(def).map_err(|e| {
                ExtDiag::error(codes::EXT_008, slice.ext_id, e.to_string())
                    .with_contribution(&blk.kind)
            })?;
            kind_versions.insert(
                blk.kind.clone(),
                (slice.ext_id.to_owned(), blk.kind_version),
            );
        }

        for inl in slice.inlines {
            validate_namespaced_contribution_id(slice.ext_id, &inl.kind, slice.first_party)?;
            if inl.kind_version == 0 || inl.label_attr.trim().is_empty() {
                return Err(ExtDiag::error(
                    codes::EXT_008,
                    slice.ext_id,
                    "inline atom requires kind_version >= 1 and non-empty accessible label_attr",
                )
                .with_contribution(&inl.kind));
            }
            for attr in &inl.attributes {
                attr.validate_definition(&inl.kind).map_err(|e| {
                    ExtDiag::error(codes::EXT_008, slice.ext_id, e.to_string())
                        .with_contribution(&inl.kind)
                })?;
            }
            if reg.has_inline_validator(&inl.kind) {
                return Err(ExtDiag::error(
                    codes::EXT_009,
                    slice.ext_id,
                    format!("duplicate inline atom kind '{}'", inl.kind),
                )
                .with_contribution(&inl.kind));
            }
            reg.register_inline_validator(Box::new(DeclarativeInlineValidator {
                kind_name: inl.kind.clone(),
                attributes: inl.attributes.clone(),
            }));
            kind_versions.insert(
                inl.kind.clone(),
                (slice.ext_id.to_owned(), inl.kind_version),
            );
        }

        // Sort marks within one extension by key so canonical order is `(resolved_ext_rank, mark_key)`.
        let mut sorted_marks: Vec<&ExtMarkSpec> = slice.marks.iter().collect();
        sorted_marks.sort_by(|a, b| a.kind.cmp(&b.kind));
        for mk in sorted_marks {
            validate_namespaced_contribution_id(slice.ext_id, &mk.kind, slice.first_party)?;
            if mark_excludes.contains_key(&mk.kind) {
                return Err(ExtDiag::error(
                    codes::EXT_009,
                    slice.ext_id,
                    format!("duplicate mark kind '{}'", mk.kind),
                )
                .with_contribution(&mk.kind));
            }
            if let Some(color) = &mk.highlight_fallback_color {
                ravz_doc::richtext::validate_safe_color_token(color).map_err(|e| {
                    ExtDiag::error(codes::EXT_008, slice.ext_id, e.to_string())
                        .with_contribution(&mk.kind)
                })?;
            }
            let ex_set: BTreeSet<String> = mk.excludes.iter().cloned().collect();
            // Check asymmetric conflicting mutual exclusion against already-registered marks (`§10.1`).
            for ex in &ex_set {
                if ex == "_" && canonical_mark_order.iter().any(|m| m != &mk.kind) {
                    // Valid wildcard exclude ("excludes all marks") — allowed unless another wildcard already claimed exclusivity
                    if mark_excludes.values().any(|s| s.contains("_")) {
                        return Err(ExtDiag::error(
                            codes::EXT_009,
                            slice.ext_id,
                            format!("conflicting global mark exclusion on '{}'", mk.kind),
                        )
                        .with_contribution(&mk.kind));
                    }
                }
            }
            mark_excludes.insert(mk.kind.clone(), ex_set);
            canonical_mark_order.push(mk.kind.clone());
        }
    }

    // Apply deterministic built-in container & convertible opt-ins in BTree order.
    for (builtin_id, additions) in &container_additions {
        let Ok(tid) = BlockTypeId::new(builtin_id) else {
            continue;
        };
        if let Some(existing) = reg.get(&tid) {
            let new_constraint = match &existing.child_constraint {
                ChildConstraint::AnyRegistered => ChildConstraint::AnyRegistered,
                ChildConstraint::OnlyTypes(list) => {
                    let mut next = list.clone();
                    for add in additions {
                        if !next.contains(add) {
                            next.push(add.clone());
                        }
                    }
                    ChildConstraint::OnlyTypes(next)
                }
                ChildConstraint::Disallowed => ChildConstraint::Disallowed,
            };
            let new_conv = existing.convertible_to.clone();
            // Rebuild built-in definition with widened `OnlyTypes` while keeping built-in validator
            if !matches!(new_constraint, ChildConstraint::AnyRegistered) {
                let updated = rebuild_builtin_with_rules(builtin_id, new_constraint, new_conv);
                if let Some(def) = updated {
                    reg.register(def);
                }
            }
        }
    }

    for (builtin_id, additions) in &convertible_additions {
        let Ok(tid) = BlockTypeId::new(builtin_id) else {
            continue;
        };
        if let Some(existing) = reg.get(&tid) {
            let new_constraint = existing.child_constraint.clone();
            let mut new_conv = existing.convertible_to.clone();
            for add in additions {
                if !new_conv.contains(add) {
                    new_conv.push(add.clone());
                }
            }
            if let Some(def) = rebuild_builtin_with_rules(builtin_id, new_constraint, new_conv) {
                reg.register(def);
            }
        }
    }

    reg.validate_schema().map_err(|e| {
        ExtDiag::error(
            codes::EXT_008,
            "-",
            format!("assembled schema validation failed: {e}"),
        )
    })?;

    let schema_fingerprint =
        compute_schema_fingerprint(&reg, &kind_versions, &canonical_mark_order);
    Ok(AssembledSchema {
        block_registry: reg,
        schema_fingerprint,
        canonical_mark_order,
        kind_versions,
    })
}

fn rebuild_builtin_with_rules(
    builtin_id: &str,
    child_constraint: ChildConstraint,
    convertible_to: Vec<BlockTypeId>,
) -> Option<BlockDefinition> {
    // Obtain fresh built-in validator via a temporary `BlockRegistry::with_builtins()`
    let fresh = BlockRegistry::with_builtins();
    let tid = BlockTypeId::new(builtin_id).ok()?;
    let base = fresh.get(&tid)?;
    let defaults = base.validator.default_properties();
    // Proxy validator delegating to a fresh built-in `BlockRegistry` for that built-in kind!
    #[derive(Debug)]
    struct BuiltinValidatorProxy {
        kind: BlockTypeId,
        defaults: PropertyMap,
        inner: BlockRegistry,
    }
    impl ravz_doc::PropertyValidator for BuiltinValidatorProxy {
        fn default_properties(&self) -> PropertyMap {
            self.defaults.clone()
        }
        fn validate(&self, props: &PropertyMap) -> Result<(), ravz_doc::DocumentError> {
            if let Some(d) = self.inner.get(&self.kind) {
                d.validator.validate(props)
            } else {
                Ok(())
            }
        }
    }
    Some(BlockDefinition {
        type_id: tid.clone(),
        text_capability: base.text_capability,
        child_constraint,
        convertible_to,
        validator: Box::new(BuiltinValidatorProxy {
            kind: tid,
            defaults,
            inner: fresh,
        }),
    })
}

fn compute_schema_fingerprint(
    reg: &BlockRegistry,
    kind_versions: &BTreeMap<String, (String, u32)>,
    marks: &[String],
) -> String {
    let mut canonical = String::from("{\"blocks\":[");
    for (idx, (tid, def)) in reg.definitions().enumerate() {
        if idx > 0 {
            canonical.push(',');
        }
        canonical.push_str(tid.as_str());
        canonical.push(':');
        canonical.push_str(match def.text_capability {
            TextCapability::None => "none",
            TextCapability::PlainText => "plain",
            TextCapability::RichText => "rich",
        });
        if let Some((_, ver)) = kind_versions.get(tid.as_str()) {
            canonical.push_str(&format!("@v{ver}"));
        }
        if let ChildConstraint::OnlyTypes(children) = &def.child_constraint {
            let mut sorted: Vec<&str> = children.iter().map(BlockTypeId::as_str).collect();
            sorted.sort_unstable();
            canonical.push('[');
            canonical.push_str(&sorted.join(","));
            canonical.push(']');
        }
    }
    canonical.push_str("],\"inlines\":[");
    let mut first_inl = true;
    for (k, (_, ver)) in kind_versions {
        if reg.has_inline_validator(k) {
            if !first_inl {
                canonical.push(',');
            }
            first_inl = false;
            canonical.push_str(&format!("{k}@v{ver}"));
        }
    }
    canonical.push_str("],\"marks\":[");
    canonical.push_str(&marks.join(","));
    canonical.push_str("]}");
    sha256_hex(canonical.as_bytes())
}

/// Stamps `requiredExtensions` and `metadata.attributes["ext.kindVersions"]` onto `doc` before
/// serialization whenever extension block or inline kinds appear in `doc` (`§9.8`, `ADR-X07`).
pub fn stamp_document_extension_requirements(
    doc: &mut Document,
    kind_versions: &BTreeMap<String, (String, u32)>,
) {
    let mut used_exts: BTreeSet<String> =
        match doc.metadata.attributes.get(DOC_META_USED_EXTENSIONS_KEY) {
            Some(PropertyValue::List(items)) => items
                .iter()
                .filter_map(|v| match v {
                    PropertyValue::String(s) => Some(s.clone()),
                    _ => None,
                })
                .collect(),
            _ => BTreeSet::new(),
        };
    let mut used_versions: BTreeMap<String, PropertyValue> =
        match doc.metadata.attributes.get(DOC_META_KIND_VERSIONS_KEY) {
            Some(PropertyValue::Map(existing)) => existing.clone(),
            _ => BTreeMap::new(),
        };

    for blk in doc.blocks().values() {
        let kind = blk.block_type.as_str();
        if let Some((ext_id, ver)) = kind_versions.get(kind) {
            used_exts.insert(ext_id.clone());
            used_versions.insert(kind.to_owned(), PropertyValue::Int(i64::from(*ver)));
        }
        for seg in blk.content.segments() {
            if let ravz_doc::richtext::InlineSegment::InlineNode { kind: ik, .. } = seg {
                if let Some((ext_id, ver)) = kind_versions.get(ik) {
                    used_exts.insert(ext_id.clone());
                    used_versions.insert(ik.clone(), PropertyValue::Int(i64::from(*ver)));
                }
            }
        }
    }

    if !used_exts.is_empty() {
        doc.metadata.attributes.insert(
            DOC_META_USED_EXTENSIONS_KEY.to_owned(),
            PropertyValue::List(used_exts.into_iter().map(PropertyValue::String).collect()),
        );
    }
    if !used_versions.is_empty() {
        doc.metadata.attributes.insert(
            DOC_META_KIND_VERSIONS_KEY.to_owned(),
            PropertyValue::Map(used_versions),
        );
    }
}

/// Inspects a loaded [`Document`] against currently active extension `kind_versions` (`§9.8`):
/// - Emits `EXT-019` warning when a document uses unregistered custom block/inline kinds (preserved opaquely).
/// - Emits `EXT-018` warning (and lists kinds to treat as opaque) when `doc` carries a `kind_version`
///   newer than (or differing from) the installed extension's `kind_version`.
pub fn inspect_document_extension_compat(
    doc: &Document,
    active_ext_ids: &BTreeSet<String>,
    kind_versions: &BTreeMap<String, (String, u32)>,
    sink: &mut DiagnosticSink,
) -> BTreeSet<String> {
    let mut mismatched_opaque_kinds = BTreeSet::new();

    for req_ext in doc.required_extensions() {
        if !active_ext_ids.contains(req_ext) {
            sink.push(ExtDiag::warning(
                codes::EXT_019,
                req_ext,
                format!("document requires missing extension '{req_ext}'; custom kinds preserved opaquely"),
            ));
        }
    }
    if let Some(PropertyValue::List(used_list)) =
        doc.metadata.attributes.get(DOC_META_USED_EXTENSIONS_KEY)
    {
        for item in used_list {
            if let PropertyValue::String(ext_id) = item {
                if !active_ext_ids.contains(ext_id) {
                    sink.push(ExtDiag::warning(
                        codes::EXT_019,
                        ext_id,
                        format!(
                            "document uses uninstalled extension '{ext_id}'; custom kinds preserved opaquely"
                        ),
                    ));
                }
            }
        }
    }

    let doc_versions = match doc.metadata.attributes.get(DOC_META_KIND_VERSIONS_KEY) {
        Some(PropertyValue::Map(m)) => Some(m),
        _ => None,
    };

    let mut seen_missing_kinds = BTreeSet::new();
    for blk in doc.blocks().values() {
        let kind = blk.block_type.as_str();
        if !kind.starts_with("core.") {
            match kind_versions.get(kind) {
                None => {
                    if seen_missing_kinds.insert(kind.to_owned()) {
                        sink.push(
                            ExtDiag::warning(
                                codes::EXT_019,
                                "-",
                                format!(
                                    "uninstalled custom block kind '{kind}' preserved opaquely"
                                ),
                            )
                            .with_contribution(kind),
                        );
                    }
                }
                Some((ext_id, installed_ver)) => {
                    if let Some(PropertyValue::Int(doc_ver)) =
                        doc_versions.and_then(|m| m.get(kind))
                    {
                        if *doc_ver != i64::from(*installed_ver)
                            && mismatched_opaque_kinds.insert(kind.to_owned())
                        {
                            sink.push(
                                ExtDiag::warning(
                                    codes::EXT_018,
                                    ext_id,
                                    format!(
                                        "document kind '{kind}' version {doc_ver} != installed version {installed_ver}; preserved opaquely"
                                    ),
                                )
                                .with_contribution(kind),
                            );
                        }
                    }
                }
            }
        }
    }

    mismatched_opaque_kinds
}
