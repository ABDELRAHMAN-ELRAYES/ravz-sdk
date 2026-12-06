//! Node view declarations bridging custom blocks into [`ravz_render::ViewRegistryBuilder`]
//! (`Phase 5 §9.6`, `ADR-R05`, `ADR-R06`, `ADR-X02`).

use ravz_doc::{codes, BlockRegistry, BlockTypeId};
use ravz_render::{
    A11yRole, AttrKey, AttrMapping, BlockRole, ChildrenLayoutHint, ContentMapping, IslandFallback,
    IslandInteraction, IslandSpec, RoleSelector, SizePolicy, ViewClass, ViewRegistry,
    ViewRegistryBuilder, ViewSpec,
};

use crate::contributions::schema::{validate_namespaced_contribution_id, ExtInlineAtomSpec};
use crate::diagnostics::ExtDiag;

/// Declarative or native-island view specification contributed by an extension (`§9.6`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ExtNodeViewKind {
    /// Declarative render-tree block view (`ViewClass::Text | Container | Leaf`).
    Declarative {
        view_class: ViewClass,
        block_role: BlockRole,
        content_mapping: ContentMapping,
        children_layout: ChildrenLayoutHint,
        attr_mappings: Vec<AttrMapping>,
        name_attr: Option<AttrKey>,
        description_attr: Option<AttrKey>,
        editable_content: bool,
    },
    /// Native island block view with mandatory fallback and declared emitted command IDs.
    Island {
        size_policy: SizePolicy,
        focusable: bool,
        accessible_label_prop: Option<String>,
        fallback_placeholder_text: String,
        emitted_commands: Vec<String>,
    },
}

/// Contributed node view declaration (`§9.6`).
///
/// Accessibility `semantics_role` is mandatory (`None` or `A11yRole::Unsupported` is rejected with
/// `EXT-008`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtNodeViewSpec {
    pub block_kind: String,
    pub semantics_role: Option<A11yRole>,
    pub kind: ExtNodeViewKind,
}

impl ExtNodeViewSpec {
    pub fn validate(&self, ext_id: &str, first_party: bool) -> Result<ViewSpec, ExtDiag> {
        validate_namespaced_contribution_id(ext_id, &self.block_kind, first_party)?;
        let Some(sem_role) = self.semantics_role else {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                format!(
                    "node view for '{}' must declare explicit accessibility semantics_role",
                    self.block_kind
                ),
            )
            .with_contribution(&self.block_kind));
        };
        if matches!(sem_role, A11yRole::Unsupported | A11yRole::Document) {
            return Err(ExtDiag::error(
                codes::EXT_008,
                ext_id,
                format!(
                    "node view for '{}' cannot use reserved semantics role {:?}",
                    self.block_kind, sem_role
                ),
            )
            .with_contribution(&self.block_kind));
        }

        match &self.kind {
            ExtNodeViewKind::Declarative {
                view_class,
                block_role,
                content_mapping,
                children_layout,
                attr_mappings,
                name_attr,
                description_attr,
                editable_content,
            } => {
                if matches!(view_class, ViewClass::Island | ViewClass::Placeholder) {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        "Declarative node view must use Text, Container, or Leaf view_class",
                    )
                    .with_contribution(&self.block_kind));
                }
                let kind = BlockTypeId::new(&self.block_kind).map_err(|e| {
                    ExtDiag::error(codes::EXT_008, ext_id, e.to_string())
                        .with_contribution(&self.block_kind)
                })?;
                Ok(ViewSpec {
                    kind,
                    view_class: *view_class,
                    role_selector: RoleSelector::Fixed(*block_role),
                    semantics_role: sem_role,
                    content_mapping: *content_mapping,
                    children_layout: *children_layout,
                    attr_mappings: attr_mappings.clone(),
                    list_family: None,
                    table_semantics: None,
                    name_attr: *name_attr,
                    description_attr: *description_attr,
                    editable_content: *editable_content,
                    island: None,
                })
            }
            ExtNodeViewKind::Island {
                size_policy,
                focusable,
                accessible_label_prop,
                fallback_placeholder_text,
                emitted_commands,
            } => {
                if fallback_placeholder_text.trim().is_empty() {
                    return Err(ExtDiag::error(
                        codes::EXT_008,
                        ext_id,
                        "Island node view requires non-empty fallback_placeholder_text",
                    )
                    .with_contribution(&self.block_kind));
                }
                for cmd in emitted_commands {
                    if cmd.trim().is_empty() {
                        return Err(ExtDiag::error(
                            codes::EXT_008,
                            ext_id,
                            "Island emitted_commands entry cannot be empty",
                        )
                        .with_contribution(&self.block_kind));
                    }
                }
                let kind = BlockTypeId::new(&self.block_kind).map_err(|e| {
                    ExtDiag::error(codes::EXT_008, ext_id, e.to_string())
                        .with_contribution(&self.block_kind)
                })?;
                Ok(ViewSpec {
                    kind,
                    view_class: ViewClass::Island,
                    role_selector: RoleSelector::Fixed(BlockRole::Island),
                    semantics_role: sem_role,
                    content_mapping: ContentMapping::None,
                    children_layout: ChildrenLayoutHint::None,
                    attr_mappings: Vec::new(),
                    list_family: None,
                    table_semantics: None,
                    name_attr: None,
                    description_attr: None,
                    editable_content: false,
                    island: Some(IslandSpec {
                        size_policy: *size_policy,
                        interaction: IslandInteraction {
                            focusable: *focusable,
                            selectable_as_node: true,
                            has_rich_text_slots: false,
                        },
                        accessible_label_prop: accessible_label_prop.clone(),
                        fallback: IslandFallback {
                            placeholder_text: fallback_placeholder_text.clone(),
                            role: BlockRole::UnsupportedPlaceholder,
                        },
                    }),
                })
            }
        }
    }
}

/// Builds a validated [`ViewRegistry`] combining built-in block views with all resolved extension
/// [`ExtNodeViewSpec`]s and [`ExtInlineAtomSpec`]s (`§9.6`).
pub fn assemble_view_registry(
    schema: &BlockRegistry,
    views: &[(String, bool, ExtNodeViewSpec)],
    inlines: &[(String, ExtInlineAtomSpec)],
) -> Result<ViewRegistry, ExtDiag> {
    let mut builder = ViewRegistryBuilder::with_builtins()
        .map_err(|e| ExtDiag::error(codes::EXT_008, "-", e.to_string()))?;

    for (ext_id, first_party, nv) in views {
        let spec = nv.validate(ext_id, *first_party)?;
        builder.register(spec).map_err(|e| {
            ExtDiag::error(codes::EXT_008, ext_id, e.to_string()).with_contribution(&nv.block_kind)
        })?;
    }

    for (ext_id, inl) in inlines {
        builder
            .register_inline_atom(&inl.kind, &inl.label_attr)
            .map_err(|e| {
                ExtDiag::error(codes::EXT_008, ext_id, e.to_string()).with_contribution(&inl.kind)
            })?;
    }

    builder
        .build(schema)
        .map_err(|e| ExtDiag::error(codes::EXT_008, "-", e.to_string()))
}
