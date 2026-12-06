//! Extension host registry, idempotent registration, atomic staged activation, built-in
//! dogfooding (`ravz.builtins`), and runtime query/execution engine (`Phase 5 §8, §9, §10, §11`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use ravz_doc::kernel::{Operation, Selection, TransactionPlan};
use ravz_doc::richtext::MarkKind;
use ravz_doc::{codes, BlockId, BlockRegistry, Document, IdGenerator, PropertyMap};
use ravz_editor::plugins::{Decoration, Extension, KeyPlatform, KeyStroke};
use ravz_editor::{Command, EditorState};
use ravz_render::ViewRegistry;

use crate::conflicts::{handle_conflict, ConflictKind, ConflictPolicy};
use crate::contributions::{
    assemble_schema, assemble_view_registry, AssembledSchema, CommandExecKind, ExtBlockSpec,
    ExtCommandSpec, ExtDecorationProviderSpec, ExtEventSubscriptionSpec, ExtEventTopic,
    ExtInlineAtomSpec, ExtInputRuleSpec, ExtKeybindingSpec, ExtMarkSpec, ExtNodeViewSpec,
    ExtUiItemSpec, ExtensionSchemaSlice, PlatformTarget, ResolvedUiItem,
};
use crate::diagnostics::{DiagnosticSink, ExtDiag};
use crate::handlers::{
    compile_proposal_to_plan, CommitEventView, HandlerCallReturn, HandlerContext, HandlerFault,
    HandlerOutcome, HandlerPort,
};
use crate::isolation::{ExtensionFaultTracker, IsolationConfig};
use crate::lifecycle::{step_lifecycle, LifecycleEvent, LifecycleState};
use crate::limits::ExtensionLimits;
use crate::manifest::ExtensionManifest;
use crate::resolve::resolve_extension_order;

/// Opaque, deterministic registration handle returned by [`ExtensionHost::register`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ExtensionHandle {
    pub id: String,
    pub content_hash: String,
}

/// Summary of one registered extension exposed by status queries (`§15.1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtensionStatus {
    pub id: String,
    pub version: String,
    pub state: LifecycleState,
    pub priority: i32,
    pub uses_experimental: bool,
    pub quarantined: bool,
    pub total_faults: u64,
    pub content_hash: String,
}

/// Outcome of executing a contributed command through [`ExtensionHost`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ExtCommandRunOutcome {
    /// Compiled into a kernel [`TransactionPlan`] (from T1 template or T2 validated proposal).
    Plan {
        extension_id: String,
        plan: TransactionPlan,
    },
    /// Redirects to a built-in [`Command`] (used by `ravz.builtins` dogfooding).
    BuiltinCommand(Command),
    /// Command preconditions did not match (`not_applicable`).
    NotApplicable,
    /// Command explicitly rejected with a namespaced extension code (`<ext_id>.*`).
    Rejected {
        extension_id: String,
        reason_code: String,
        message: String,
    },
}

/// Split pre-lock / unlocked-callback representation of a command execution (`ADR-X06`, `BND-007`).
#[derive(Clone, Debug)]
pub enum PreparedCommandCall {
    Immediate(ExtCommandRunOutcome),
    NeedsHostHandler {
        extension_id: String,
        command_id: String,
        handler_name: String,
        port: Arc<dyn HandlerPort>,
        ctx: HandlerContext,
    },
}

#[derive(Clone, Debug)]
struct RegisteredEntry {
    manifest: ExtensionManifest,
    state: LifecycleState,
    handler_port: Option<Arc<dyn HandlerPort>>,
    faults: ExtensionFaultTracker,
}

/// Atomic staged contribution tables swapped in all-or-nothing on `activate` (`§8.2`).
#[derive(Clone, Default, Debug)]
struct LiveTables {
    /// Active extension IDs in deterministic resolved order.
    active_order: Vec<String>,
    /// `command_id -> (owner_ext_id, ExtCommandSpec)`
    commands: BTreeMap<String, (String, ExtCommandSpec)>,
    /// Ordered keybindings `(owner_ext_id, ExtKeybindingSpec)`
    keymaps: Vec<(String, ExtKeybindingSpec)>,
    /// Ordered input rules `(owner_ext_id, ExtInputRuleSpec)`
    input_rules: Vec<(String, ExtInputRuleSpec)>,
    /// Ordered UI items `(owner_ext_id, ExtUiItemSpec)`
    ui_items: Vec<(String, ExtUiItemSpec)>,
    /// Ordered event subscriptions `(owner_ext_id, ExtEventSubscriptionSpec)`
    events: Vec<(String, ExtEventSubscriptionSpec)>,
    /// Ordered decoration providers `(owner_ext_id, ExtDecorationProviderSpec)`
    decorations: Vec<(String, ExtDecorationProviderSpec)>,
    /// Claimed block/inline/mark/UI names `name -> owner_ext_id`
    claimed_names: BTreeMap<String, String>,
    /// Claimed shortcut keys `canonical_chord -> owner_ext_id`
    claimed_chords: BTreeMap<String, String>,
    /// Claimed input-rule triggers `conflict_key -> owner_ext_id`
    claimed_triggers: BTreeMap<String, String>,
}

/// Host Configuration for [`ExtensionHost`].
#[derive(Clone, Debug)]
pub struct ExtensionHostConfig {
    pub platform: PlatformTarget,
    pub conflict_policy: ConflictPolicy,
    pub limits: ExtensionLimits,
    pub isolation: IsolationConfig,
}

impl Default for ExtensionHostConfig {
    fn default() -> Self {
        Self {
            platform: PlatformTarget::Web,
            conflict_policy: ConflictPolicy::Strict,
            limits: ExtensionLimits::default(),
            isolation: IsolationConfig::default(),
        }
    }
}

/// Authoritative Rust extension host (`Phase 5 §7–§11`).
#[derive(Clone, Debug)]
pub struct ExtensionHost {
    config: ExtensionHostConfig,
    entries: BTreeMap<String, RegisteredEntry>,
    resolved_order: Vec<String>,
    live: LiveTables,
    schema_sealed: bool,
    diagnostics: DiagnosticSink,
}

impl Default for ExtensionHost {
    fn default() -> Self {
        Self::new(ExtensionHostConfig::default())
    }
}

impl ExtensionHost {
    #[must_use]
    pub fn new(config: ExtensionHostConfig) -> Self {
        let max_diags = config.limits.max_diagnostics;
        Self {
            config,
            entries: BTreeMap::new(),
            resolved_order: Vec::new(),
            live: LiveTables::default(),
            schema_sealed: false,
            diagnostics: DiagnosticSink::new(max_diags),
        }
    }

    /// Constructs an [`ExtensionHost`] pre-populated and activated with the first-party
    /// `ravz.builtins` dogfooding manifest (`§8.6`, `H-X4`).
    pub fn with_dogfooded_builtins(config: ExtensionHostConfig) -> Result<Self, ExtDiag> {
        let mut host = Self::new(config);
        let manifest = ExtensionManifest::parse_json_first_party(
            DOGFOOD_BUILTINS_MANIFEST_JSON,
            &host.config.limits,
        )?;
        let _ = host.register_manifest(manifest, None)?;
        host.resolve()?;
        host.activate_all()?;
        Ok(host)
    }

    #[must_use]
    pub const fn config(&self) -> &ExtensionHostConfig {
        &self.config
    }

    #[must_use]
    pub const fn is_schema_sealed(&self) -> bool {
        self.schema_sealed
    }

    /// Seals schema contributions once an `EditorEngine` has been created (`§8.5`, `EXT-017`).
    pub fn seal_schema(&mut self) {
        self.schema_sealed = true;
    }

    #[must_use]
    pub fn diagnostics(&self) -> &[ExtDiag] {
        self.diagnostics.items()
    }

    pub fn drain_diagnostics(&mut self) -> Vec<ExtDiag> {
        self.diagnostics.take()
    }

    #[must_use]
    pub fn resolved_order(&self) -> &[String] {
        &self.resolved_order
    }

    /// Parses and registers a third-party JSON manifest idempotently (`§8.3`).
    pub fn register_json(
        &mut self,
        raw_manifest: &str,
        handler_port: Option<Arc<dyn HandlerPort>>,
    ) -> Result<ExtensionHandle, ExtDiag> {
        let manifest = match ExtensionManifest::parse_json(raw_manifest, &self.config.limits) {
            Ok(m) => m,
            Err(diag) => {
                self.diagnostics.push(diag.clone());
                return Err(diag);
            }
        };
        self.register_manifest(manifest, handler_port)
    }

    /// Registers a validated [`ExtensionManifest`] idempotently (`§8.3`):
    /// - Same `id` + identical `content_hash` + identical `handler_identity` -> no-op returning handle.
    /// - Same `id` + different `content_hash` or different `handler_identity` -> `EXT-003`.
    /// - Post-editor-creation (`schema_sealed == true`) registration of schema-bearing manifest -> `EXT-017`.
    pub fn register_manifest(
        &mut self,
        manifest: ExtensionManifest,
        handler_port: Option<Arc<dyn HandlerPort>>,
    ) -> Result<ExtensionHandle, ExtDiag> {
        if let Some(existing) = self.entries.get(&manifest.id) {
            if existing.state == LifecycleState::Disposed {
                let err = ExtDiag::error(
                    codes::EXT_022,
                    &manifest.id,
                    "extension handle was disposed; create a fresh host or new id",
                );
                self.diagnostics.push(err.clone());
                return Err(err);
            }
            let existing_hid = existing.handler_port.as_ref().map(|p| p.handler_identity());
            let new_hid = handler_port.as_ref().map(|p| p.handler_identity());
            if existing.manifest.content_hash == manifest.content_hash && existing_hid == new_hid {
                return Ok(ExtensionHandle {
                    id: manifest.id,
                    content_hash: manifest.content_hash,
                });
            }
            let err = ExtDiag::error(
                codes::EXT_003,
                &manifest.id,
                format!(
                    "extension '{}' already registered with different content or handler identity",
                    manifest.id
                ),
            );
            self.diagnostics.push(err.clone());
            return Err(err);
        }

        if self.schema_sealed && manifest.touches_schema() {
            let err = ExtDiag::error(
                codes::EXT_017,
                &manifest.id,
                "cannot register schema/node-view extension after editor creation",
            );
            self.diagnostics.push(err.clone());
            return Err(err);
        }

        let live_non_disposed = self
            .entries
            .values()
            .filter(|e| e.state != LifecycleState::Disposed && !e.manifest.first_party)
            .count();
        if !manifest.first_party && live_non_disposed >= self.config.limits.max_extensions {
            let err = ExtDiag::error(
                codes::LIM_EXT_EXTENSIONS,
                &manifest.id,
                format!(
                    "registered extensions exceed limit {}",
                    self.config.limits.max_extensions
                ),
            );
            self.diagnostics.push(err.clone());
            return Err(err);
        }

        if !manifest.ravz_api.matches_current_extension_api() {
            let err = ExtDiag::error(
                codes::EXT_004,
                &manifest.id,
                format!(
                    "extension requires ravzApi '{}' which is incompatible with current Extension API v1.0",
                    manifest.ravz_api.raw()
                ),
            );
            self.diagnostics.push(err.clone());
            return Err(err);
        }

        if !manifest.handlers.is_empty() && handler_port.is_none() {
            let err = ExtDiag::error(
                codes::EXT_008,
                &manifest.id,
                "manifest declares host handlers but no HandlerPort was supplied at registration",
            );
            self.diagnostics.push(err.clone());
            return Err(err);
        }

        if manifest.uses_experimental {
            self.diagnostics.push(ExtDiag::warning(
                codes::EXT_004,
                &manifest.id,
                "extension opts into experimental extension surfaces",
            ));
        }

        let handle = ExtensionHandle {
            id: manifest.id.clone(),
            content_hash: manifest.content_hash.clone(),
        };
        let faults = ExtensionFaultTracker::new(manifest.id.clone(), self.config.isolation);
        self.entries.insert(
            manifest.id.clone(),
            RegisteredEntry {
                manifest,
                state: LifecycleState::Registered,
                handler_port,
                faults,
            },
        );
        self.resolved_order.clear();
        Ok(handle)
    }

    /// Validates API compatibility (`EXT-004`), checks experimental-surface warnings, and resolves
    /// deterministic dependency order across all non-disposed extensions (`§8.4`).
    pub fn resolve(&mut self) -> Result<Vec<String>, ExtDiag> {
        let mut resolvables = Vec::new();
        for entry in self.entries.values() {
            if entry.state == LifecycleState::Disposed {
                continue;
            }
            if !entry.manifest.ravz_api.matches_current_extension_api() {
                let err = ExtDiag::error(
                    codes::EXT_004,
                    &entry.manifest.id,
                    format!(
                        "extension requires ravzApi '{}' which is incompatible with current Extension API v1.0",
                        entry.manifest.ravz_api.raw()
                    ),
                );
                self.diagnostics.push(err.clone());
                return Err(err);
            }
            if entry.manifest.uses_experimental {
                self.diagnostics.push(ExtDiag::warning(
                    codes::EXT_004,
                    &entry.manifest.id,
                    "extension opts into experimental extension surfaces",
                ));
            }
            resolvables.push(entry.manifest.to_resolvable());
        }

        let order =
            match resolve_extension_order(&resolvables, &self.config.limits, &mut self.diagnostics)
            {
                Ok(o) => o,
                Err(diag) => {
                    self.diagnostics.push(diag.clone());
                    return Err(diag);
                }
            };

        for id in &order {
            if let Some(entry) = self.entries.get_mut(id) {
                if matches!(
                    entry.state,
                    LifecycleState::Registered
                        | LifecycleState::Inactive
                        | LifecycleState::Resolved
                ) {
                    entry.state = step_lifecycle(id, entry.state, LifecycleEvent::ResolveOk)?;
                }
            }
        }
        self.resolved_order = order.clone();
        Ok(order)
    }

    /// Atomically activates all resolved extensions in deterministic `resolved_order` (`§8.2`).
    /// If any extension fails activation (e.g. under `ConflictPolicy::Strict`), all staged changes
    /// for that activation pass are rolled back cleanly.
    pub fn activate_all(&mut self) -> Result<(), ExtDiag> {
        let has_unplaced = self
            .entries
            .values()
            .any(|e| e.state == LifecycleState::Registered);
        if (self.resolved_order.is_empty() || has_unplaced) && !self.entries.is_empty() {
            self.resolve()?;
        }
        let ids = self.resolved_order.clone();
        for id in ids {
            let needs_activate = self.entries.get(&id).is_some_and(|e| {
                matches!(e.state, LifecycleState::Resolved | LifecycleState::Inactive)
            });
            if needs_activate {
                self.activate(&id)?;
            }
        }
        Ok(())
    }

    /// Atomically activates a single resolved extension onto a staged copy of `LiveTables` (`§8.2`).
    pub fn activate(&mut self, ext_id: &str) -> Result<(), ExtDiag> {
        let platform = self.config.platform;
        let policy = self.config.conflict_policy;

        let (manifest, current_state) = {
            let entry = self.entries.get(ext_id).ok_or_else(|| {
                ExtDiag::error(codes::EXT_015, ext_id, "extension is not registered")
            })?;
            (entry.manifest.clone(), entry.state)
        };

        if self.schema_sealed
            && manifest.touches_schema()
            && current_state != LifecycleState::Active
        {
            let err = ExtDiag::error(
                codes::EXT_017,
                ext_id,
                "cannot activate schema-modifying extension after editor creation",
            );
            self.diagnostics.push(err.clone());
            return Err(err);
        }

        let activating_state =
            match step_lifecycle(ext_id, current_state, LifecycleEvent::BeginActivate) {
                Ok(s) => s,
                Err(e) => {
                    self.diagnostics.push(e.clone());
                    return Err(e);
                }
            };
        if let Some(e) = self.entries.get_mut(ext_id) {
            e.state = activating_state;
        }

        // Whole-extension platform check (`§9.9`)
        if !manifest.platforms.contains(&platform) {
            self.diagnostics.push(ExtDiag::warning(
                codes::EXT_021,
                ext_id,
                format!(
                    "extension '{}' does not support platform '{}'; skipped",
                    ext_id,
                    platform.as_str()
                ),
            ));
            if let Some(e) = self.entries.get_mut(ext_id) {
                e.state = step_lifecycle(ext_id, e.state, LifecycleEvent::ActivateRollback)?;
            }
            return Ok(());
        }

        // Stage contributions onto a clone of `self.live`; discard stage on any error (`§8.2`)!
        let mut staged = self.live.clone();
        let mut staged_diags = DiagnosticSink::new(self.config.limits.max_diagnostics);

        let stage_res = stage_extension_contributions(
            &manifest,
            platform,
            policy,
            &self.config.limits,
            &mut staged,
            &mut staged_diags,
        );

        match stage_res {
            Ok(()) => {
                if !staged.active_order.iter().any(|x| x == ext_id) {
                    staged.active_order.push(ext_id.to_owned());
                    let order_ref = &self.resolved_order;
                    staged.active_order.sort_by_key(|a| {
                        order_ref.iter().position(|r| r == a).unwrap_or(usize::MAX)
                    });
                }
                self.live = staged;
                self.diagnostics.extend(staged_diags.take());
                if let Some(e) = self.entries.get_mut(ext_id) {
                    e.state = step_lifecycle(ext_id, e.state, LifecycleEvent::FinishActivateOk)?;
                }
                Ok(())
            }
            Err(err) => {
                self.diagnostics.extend(staged_diags.take());
                if let Some(e) = self.entries.get_mut(ext_id) {
                    let _ = step_lifecycle(ext_id, e.state, LifecycleEvent::ActivateRollback)
                        .map(|s| e.state = s);
                }
                Err(err)
            }
        }
    }

    /// Deactivates an active/faulted extension, removing its live non-schema contributions (`§8.1`).
    pub fn deactivate(&mut self, ext_id: &str) -> Result<(), ExtDiag> {
        let (touches_schema, cur_state) = {
            let entry = self.entries.get(ext_id).ok_or_else(|| {
                ExtDiag::error(codes::EXT_015, ext_id, "extension is not registered")
            })?;
            (entry.manifest.touches_schema(), entry.state)
        };
        if self.schema_sealed && touches_schema {
            let err = ExtDiag::error(
                codes::EXT_017,
                ext_id,
                "cannot deactivate schema-bearing extension after editor creation without recreating editor",
            );
            self.diagnostics.push(err.clone());
            return Err(err);
        }
        // Refuse deactivation if any currently active extension requires `ext_id` (`§8.1`, `EXT-015`).
        for other in self.entries.values() {
            if other.manifest.id != ext_id
                && matches!(
                    other.state,
                    LifecycleState::Active | LifecycleState::Faulted
                )
                && other
                    .manifest
                    .dependencies
                    .iter()
                    .any(|d| !d.optional && d.id == ext_id)
            {
                let err = ExtDiag::error(
                    codes::EXT_015,
                    ext_id,
                    format!(
                        "cannot deactivate '{ext_id}' while active dependent '{}' requires it",
                        other.manifest.id
                    ),
                )
                .with_related(&other.manifest.id);
                self.diagnostics.push(err.clone());
                return Err(err);
            }
        }
        let next = match step_lifecycle(ext_id, cur_state, LifecycleEvent::BeginDeactivate) {
            Ok(s) => s,
            Err(e) => {
                self.diagnostics.push(e.clone());
                return Err(e);
            }
        };
        if let Some(e) = self.entries.get_mut(ext_id) {
            e.state = next;
        }
        self.rebuild_live_without(ext_id);
        if let Some(e) = self.entries.get_mut(ext_id) {
            e.state = step_lifecycle(ext_id, e.state, LifecycleEvent::FinishDeactivateOk)?;
        }
        Ok(())
    }

    /// Idempotently disposes an extension and releases its `HandlerPort` reference (`§8.1`, `EXT-022`).
    pub fn dispose(&mut self, ext_id: &str) -> Result<(), ExtDiag> {
        let Some(entry) = self.entries.get_mut(ext_id) else {
            let err = ExtDiag::error(codes::EXT_022, ext_id, "unknown extension id");
            self.diagnostics.push(err.clone());
            return Err(err);
        };
        if entry.state == LifecycleState::Disposed {
            return Ok(());
        }
        entry.state = step_lifecycle(ext_id, entry.state, LifecycleEvent::Dispose)?;
        entry.handler_port = None;
        self.rebuild_live_without(ext_id);
        Ok(())
    }

    /// Re-enables a quarantined (`Faulted`) extension (`§11.2`).
    pub fn reenable_quarantined(&mut self, ext_id: &str) -> Result<(), ExtDiag> {
        let entry = self
            .entries
            .get_mut(ext_id)
            .ok_or_else(|| ExtDiag::error(codes::EXT_015, ext_id, "unknown extension"))?;
        entry.state = step_lifecycle(ext_id, entry.state, LifecycleEvent::ReenableFromQuarantine)?;
        entry.faults.reenable();
        Ok(())
    }

    /// Assembles the immutable [`AssembledSchema`] + [`ViewRegistry`] for editor creation (`§8.5`).
    pub fn assemble_schema_and_views(
        &self,
        preserve_unknown: bool,
    ) -> Result<(AssembledSchema, ViewRegistry), ExtDiag> {
        let mut slices: Vec<ExtensionSchemaSlice<'_>> = Vec::new();
        let mut view_specs: Vec<(String, bool, ExtNodeViewSpec)> = Vec::new();
        let mut inline_specs: Vec<(String, ExtInlineAtomSpec)> = Vec::new();

        for ext_id in &self.live.active_order {
            if let Some(entry) = self.entries.get(ext_id) {
                let c = &entry.manifest.contributes;
                slices.push(ExtensionSchemaSlice {
                    ext_id: &entry.manifest.id,
                    first_party: entry.manifest.first_party,
                    blocks: &c.blocks as &[ExtBlockSpec],
                    inlines: &c.inlines as &[ExtInlineAtomSpec],
                    marks: &c.marks as &[ExtMarkSpec],
                });
                for nv in &c.node_views {
                    view_specs.push((
                        entry.manifest.id.clone(),
                        entry.manifest.first_party,
                        nv.clone(),
                    ));
                }
                for inl in &c.inlines {
                    inline_specs.push((entry.manifest.id.clone(), inl.clone()));
                }
            }
        }

        let assembled = assemble_schema(&slices, preserve_unknown)?;
        let views = assemble_view_registry(&assembled.block_registry, &view_specs, &inline_specs)?;
        Ok((assembled, views))
    }

    /// Returns a bridge implementing `ravz_editor::plugins::Extension` plus a [`StagedPlanSlot`]
    /// so active declarative templates, `T2` handler proposals, and extension input rules all
    /// commit through `EditorEngine::dispatch_command` with zero engine modifications!
    #[must_use]
    pub fn build_editor_extension_bridge(&self) -> (Box<dyn Extension>, StagedPlanSlot) {
        let schema = match self.assemble_schema_and_views(true) {
            Ok((assembled, _)) => Arc::new(assembled.block_registry),
            Err(_) => {
                let mut reg = BlockRegistry::with_builtins();
                reg.seal();
                Arc::new(reg)
            }
        };
        self.build_editor_extension_bridge_for_schema(schema)
    }

    /// Variant of [`Self::build_editor_extension_bridge`] sharing an already-assembled `BlockRegistry`.
    #[must_use]
    pub fn build_editor_extension_bridge_for_schema(
        &self,
        schema: Arc<BlockRegistry>,
    ) -> (Box<dyn Extension>, StagedPlanSlot) {
        let mut templates = BTreeMap::new();
        for (cmd_id, (_ext_id, spec)) in &self.live.commands {
            if matches!(spec.exec, CommandExecKind::Template(_)) {
                templates.insert(cmd_id.clone(), spec.clone());
            }
        }
        let slot = StagedPlanSlot::default();
        (
            Box::new(DeclarativeTemplateBridge {
                templates,
                schema,
                staged_slot: slot.clone(),
            }),
            slot,
        )
    }

    /// Evaluates whether `cmd_id` is enabled and active in `state` (`§9.2`).
    #[must_use]
    pub fn command_capability(&self, cmd_id: &str, state: &EditorState) -> (bool, bool) {
        let Some((ext_id, spec)) = self.live.commands.get(cmd_id) else {
            return (false, false);
        };
        if let Some(entry) = self.entries.get(ext_id) {
            if matches!(spec.exec, CommandExecKind::Handler { .. }) && entry.faults.is_quarantined()
            {
                return (false, false);
            }
        }
        if state.is_read_only() {
            return (false, false);
        }
        let enabled = match &spec.exec {
            CommandExecKind::BuiltinAlias { builtin_name } => {
                builtin_alias_to_command(builtin_name).is_some_and(|c| c.can_execute(state))
                    && spec.when.evaluate_state(state)
            }
            _ => spec.when.evaluate_state(state),
        };
        let active = spec
            .active_when
            .as_ref()
            .is_some_and(|aw| aw.evaluate_state(state));
        (enabled, active)
    }

    /// Appends an external compatibility diagnostic (e.g. `EXT-018`, `EXT-019`) into this host's sink.
    pub fn push_diagnostic(&mut self, diag: ExtDiag) {
        self.diagnostics.push(diag);
    }

    /// Returns `true` if any active event observer or decoration provider is currently registered.
    #[must_use]
    pub fn has_post_commit_hooks(&self) -> bool {
        !self.live.events.is_empty() || !self.live.decorations.is_empty()
    }

    /// Prepares a contributed command under the editor lock, returning either an immediate outcome
    /// (`T1` template / `BuiltinAlias`) or [`PreparedCommandCall::NeedsHostHandler`] so the caller
    /// can drop the editor lock (`BND-007`) before invoking `port.invoke_command`.
    pub fn prepare_command_execution(
        &mut self,
        cmd_id: &str,
        state: &EditorState,
        args: &PropertyMap,
        id_gen: &mut dyn IdGenerator,
    ) -> Result<PreparedCommandCall, ExtDiag> {
        let Some((ext_id, spec)) = self.live.commands.get(cmd_id).cloned() else {
            return Err(ExtDiag::error(
                codes::EXT_008,
                "-",
                format!("unknown extension command '{cmd_id}'"),
            ));
        };

        let handler_port_opt = {
            let entry = self
                .entries
                .get(&ext_id)
                .ok_or_else(|| ExtDiag::error(codes::EXT_022, &ext_id, "extension missing"))?;
            if entry.state == LifecycleState::Disposed {
                return Err(ExtDiag::error(
                    codes::EXT_022,
                    &ext_id,
                    "extension is disposed",
                ));
            }
            if matches!(spec.exec, CommandExecKind::Handler { .. }) && entry.faults.is_quarantined()
            {
                return Err(ExtDiag::error(
                    codes::EXT_020,
                    &ext_id,
                    format!("extension '{ext_id}' is quarantined; handler commands disabled"),
                )
                .with_contribution(cmd_id));
            }
            entry.handler_port.clone()
        };

        if state.is_read_only() || !spec.when.evaluate_state(state) {
            return Ok(PreparedCommandCall::Immediate(
                ExtCommandRunOutcome::NotApplicable,
            ));
        }

        let validated_args = spec.validate_and_fill_args(args).map_err(|msg| {
            ExtDiag::error(codes::EXT_008, &ext_id, msg).with_contribution(cmd_id)
        })?;

        match &spec.exec {
            CommandExecKind::BuiltinAlias { builtin_name } => {
                let cmd = builtin_alias_to_command(builtin_name).ok_or_else(|| {
                    ExtDiag::error(codes::EXT_008, &ext_id, "invalid builtin alias")
                })?;
                Ok(PreparedCommandCall::Immediate(
                    ExtCommandRunOutcome::BuiltinCommand(cmd),
                ))
            }
            CommandExecKind::Template(tpl) => {
                let plan = tpl
                    .plan(
                        &state.doc,
                        &state.registry,
                        &state.selection,
                        &validated_args,
                        id_gen,
                    )
                    .map_err(|msg| {
                        ExtDiag::error(codes::EXT_008, &ext_id, msg).with_contribution(cmd_id)
                    })?;
                Ok(PreparedCommandCall::Immediate(ExtCommandRunOutcome::Plan {
                    extension_id: ext_id,
                    plan,
                }))
            }
            CommandExecKind::Handler { handler_name } => {
                let port = handler_port_opt.ok_or_else(|| {
                    ExtDiag::error(codes::EXT_012, &ext_id, "missing HandlerPort")
                })?;
                let ctx = HandlerContext::from_document(
                    &ext_id,
                    cmd_id,
                    state.revision,
                    &state.doc,
                    &state.selection,
                    validated_args,
                );
                Ok(PreparedCommandCall::NeedsHostHandler {
                    extension_id: ext_id,
                    command_id: cmd_id.to_owned(),
                    handler_name: handler_name.clone(),
                    port,
                    ctx,
                })
            }
        }
    }

    /// Finalizes a `T2` host handler return after re-acquiring the editor lock, recording fault or
    /// budget telemetry (`EXT-012`..`EXT-016`, `EXT-020`) and validating any proposed ops.
    pub fn finish_handler_command(
        &mut self,
        ext_id: &str,
        cmd_id: &str,
        panicked_or_return: Result<HandlerCallReturn, ()>,
        state: &EditorState,
        id_gen: &mut dyn IdGenerator,
    ) -> Result<ExtCommandRunOutcome, ExtDiag> {
        let call_ret = match panicked_or_return {
            Ok(r) => r,
            Err(()) => {
                self.record_handler_fault(ext_id, 1);
                let diag = ExtDiag::error(codes::EXT_012, ext_id, "extension handler panicked")
                    .with_contribution(cmd_id);
                self.diagnostics.push(diag.clone());
                return Err(diag);
            }
        };

        match call_ret.outcome {
            Err(HandlerFault::ReentrantDispatch) => {
                self.record_handler_fault(ext_id, 1);
                let diag = ExtDiag::error(
                    codes::EXT_016,
                    ext_id,
                    "re-entrant dispatch attempted inside extension handler",
                )
                .with_contribution(cmd_id);
                self.diagnostics.push(diag.clone());
                Err(diag)
            }
            Err(HandlerFault::ThrewOrPanicked { detail }) => {
                self.record_handler_fault(ext_id, 1);
                let diag = ExtDiag::error(
                    codes::EXT_012,
                    ext_id,
                    format!("extension handler failed: {detail}"),
                )
                .with_contribution(cmd_id);
                self.diagnostics.push(diag.clone());
                Err(diag)
            }
            Ok(HandlerOutcome::Malformed { detail }) => {
                self.record_handler_fault(ext_id, 1);
                let diag = ExtDiag::error(
                    codes::EXT_013,
                    ext_id,
                    format!("malformed handler outcome: {detail}"),
                )
                .with_contribution(cmd_id);
                self.diagnostics.push(diag.clone());
                Err(diag)
            }
            Ok(HandlerOutcome::NotApplicable) => {
                self.record_handler_success(ext_id, call_ret.elapsed_us, cmd_id);
                Ok(ExtCommandRunOutcome::NotApplicable)
            }
            Ok(HandlerOutcome::Rejected {
                reason_code,
                message,
            }) => {
                self.record_handler_success(ext_id, call_ret.elapsed_us, cmd_id);
                Ok(ExtCommandRunOutcome::Rejected {
                    extension_id: ext_id.to_owned(),
                    reason_code,
                    message,
                })
            }
            Ok(HandlerOutcome::Propose { ops }) => {
                match compile_proposal_to_plan(
                    ext_id,
                    &ops,
                    &state.doc,
                    &state.registry,
                    &state.selection,
                    id_gen,
                ) {
                    Ok(plan) => {
                        self.record_handler_success(ext_id, call_ret.elapsed_us, cmd_id);
                        Ok(ExtCommandRunOutcome::Plan {
                            extension_id: ext_id.to_owned(),
                            plan,
                        })
                    }
                    Err(reason) => {
                        self.record_handler_fault(ext_id, 1);
                        let diag = ExtDiag::error(codes::EXT_013, ext_id, reason)
                            .with_contribution(cmd_id);
                        self.diagnostics.push(diag.clone());
                        Err(diag)
                    }
                }
            }
        }
    }

    /// Executes a contributed command (`T1` template, `ravz.builtins` alias, or `T2` handler)
    /// with full fault containment, budget tracking, and circuit-breaker quarantine (`§6.3`, `§11`).
    pub fn plan_or_invoke_command(
        &mut self,
        cmd_id: &str,
        state: &EditorState,
        args: &PropertyMap,
        id_gen: &mut dyn IdGenerator,
    ) -> Result<ExtCommandRunOutcome, ExtDiag> {
        match self.prepare_command_execution(cmd_id, state, args, id_gen)? {
            PreparedCommandCall::Immediate(out) => Ok(out),
            PreparedCommandCall::NeedsHostHandler {
                extension_id,
                command_id,
                handler_name,
                port,
                ctx,
            } => {
                let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    port.invoke_command(&handler_name, &ctx)
                }))
                .map_err(|_| ());
                self.finish_handler_command(&extension_id, &command_id, panicked, state, id_gen)
            }
        }
    }

    /// Resolves a keystroke sequence against active keymaps (`§9.3` — returns `None` during IME
    /// composition!).
    #[must_use]
    pub fn resolve_keymap(
        &self,
        strokes: &[KeyStroke],
        key_platform: KeyPlatform,
        state: &EditorState,
    ) -> Option<String> {
        if state.has_active_composition() {
            return None;
        }
        for (_ext_id, kb) in &self.live.keymaps {
            if kb.matches_strokes(strokes, key_platform) && kb.when.evaluate_state(state) {
                let (enabled, _) = self.command_capability(&kb.command_id, state);
                if enabled {
                    return Some(kb.command_id.clone());
                }
            }
        }
        None
    }

    /// Evaluates active extension input rules in deterministic resolved order (`§9.4`).
    #[must_use]
    pub fn match_input_rules(&self, state: &EditorState) -> Option<(String, TransactionPlan)> {
        let max_win = self.config.limits.max_pattern_window;
        for (ext_id, rule) in &self.live.input_rules {
            // Skip Builtins already handled by `EditorEngine::input_rules` unless custom
            if ext_id == "ravz.builtins" {
                continue;
            }
            if let Some(plan) = rule.try_match_state(state, max_win) {
                return Some((rule.id.clone(), plan));
            }
        }
        None
    }

    /// Queries ordered, visible UI items with live `enabled`/`active` state and derived shortcut
    /// hints (`§9.5`). Items referencing missing or quarantined commands are omitted and emit a
    /// diagnostic rather than rendering inert controls.
    pub fn query_ui_items(&mut self, state: &EditorState) -> Vec<ResolvedUiItem> {
        let platform = self.config.platform;
        let mut out = Vec::new();

        for (ext_id, item) in &self.live.ui_items {
            if !item.platforms.contains(&platform) {
                continue;
            }
            if !item.visible_when.evaluate_state(state) {
                continue;
            }
            let (enabled, active, shortcut_hint) = if let Some(cmd_id) = &item.command_id {
                let Some((cmd_owner, cmd_spec)) = self.live.commands.get(cmd_id) else {
                    self.diagnostics.push(
                        ExtDiag::warning(
                            codes::EXT_008,
                            ext_id,
                            format!(
                                "hiding UI item '{}' because command '{cmd_id}' is not registered",
                                item.id
                            ),
                        )
                        .with_contribution(&item.id),
                    );
                    continue;
                };
                if let Some(owner_entry) = self.entries.get(cmd_owner) {
                    if matches!(cmd_spec.exec, CommandExecKind::Handler { .. })
                        && owner_entry.faults.is_quarantined()
                    {
                        self.diagnostics.push(
                            ExtDiag::warning(
                                codes::EXT_020,
                                ext_id,
                                format!(
                                    "hiding UI item '{}' because handler owner '{cmd_owner}' is quarantined",
                                    item.id
                                ),
                            )
                            .with_contribution(&item.id),
                        );
                        continue;
                    }
                }
                let (en, ac) = self.command_capability(cmd_id, state);
                let hint = self
                    .live
                    .keymaps
                    .iter()
                    .find(|(_, kb)| &kb.command_id == cmd_id)
                    .map(|(_, kb)| kb.chord.canonical_display());
                (en, ac, hint)
            } else {
                (true, false, None)
            };

            out.push(ResolvedUiItem {
                id: item.id.clone(),
                extension_id: ext_id.clone(),
                kind: item.kind,
                command_id: item.command_id.clone(),
                label: item.label.clone(),
                i18n_key: item.i18n_key.clone(),
                accessible_name: item.accessible_name.clone(),
                tooltip: item.tooltip.clone(),
                icon: item.icon.clone(),
                group: item.group.clone(),
                order: item.order,
                enabled,
                active,
                shortcut_hint,
            });
        }

        out.sort_by(|a, b| {
            a.group
                .cmp(&b.group)
                .then_with(|| a.order.cmp(&b.order))
                .then_with(|| a.id.cmp(&b.id))
        });
        out
    }

    /// Invokes read-only post-commit event observers in deterministic resolved order with full
    /// fault isolation (`§9.7`, `§11.2`). One failing observer never blocks subsequent observers!
    pub fn notify_commit_observers(&mut self, event: &CommitEventView) {
        let subs = self.live.events.clone();
        for (ext_id, sub) in subs {
            if sub.topic != ExtEventTopic::Commit
                && !(sub.topic == ExtEventTopic::SelectionChange && event.selection_changed)
            {
                continue;
            }
            let Some(port) = self.entries.get(&ext_id).and_then(|e| {
                if e.faults.is_quarantined() {
                    None
                } else {
                    e.handler_port.clone()
                }
            }) else {
                continue;
            };

            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                port.on_event(&sub.handler_name, event)
            }));

            match res {
                Ok(Ok(elapsed_us)) => {
                    self.record_handler_success(&ext_id, elapsed_us, &sub.id);
                }
                Ok(Err(HandlerFault::ThrewOrPanicked { detail })) => {
                    self.record_handler_fault(&ext_id, 1);
                    self.diagnostics.push(
                        ExtDiag::error(
                            codes::EXT_012,
                            &ext_id,
                            format!("event observer failed: {detail}"),
                        )
                        .with_contribution(&sub.id),
                    );
                }
                Ok(Err(HandlerFault::ReentrantDispatch)) => {
                    self.record_handler_fault(&ext_id, 1);
                    self.diagnostics.push(
                        ExtDiag::error(
                            codes::EXT_016,
                            &ext_id,
                            "event observer attempted re-entrant dispatch",
                        )
                        .with_contribution(&sub.id),
                    );
                }
                Err(_) => {
                    self.record_handler_fault(&ext_id, 1);
                    self.diagnostics.push(
                        ExtDiag::error(codes::EXT_012, &ext_id, "event observer panicked")
                            .with_contribution(&sub.id),
                    );
                }
            }
        }
    }

    /// Collects transient decorations from active experimental decoration providers (`§9.7`).
    pub fn collect_decorations(&mut self, doc: &Document) -> Vec<Decoration> {
        let providers = self.live.decorations.clone();
        let mut all = Vec::new();
        for (ext_id, prov) in providers {
            let Some(port) = self.entries.get(&ext_id).and_then(|e| {
                if e.faults.is_quarantined() {
                    None
                } else {
                    e.handler_port.clone()
                }
            }) else {
                continue;
            };
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                port.provide_decorations(&prov.handler_name, doc)
            }));
            match res {
                Ok(Ok((mut decs, elapsed_us))) => {
                    if decs.len() > prov.max_decorations {
                        decs.truncate(prov.max_decorations);
                    }
                    self.record_handler_success(&ext_id, elapsed_us, &prov.id);
                    all.append(&mut decs);
                }
                Ok(Err(_)) | Err(_) => {
                    self.record_handler_fault(&ext_id, 1);
                    self.diagnostics.push(
                        ExtDiag::error(
                            codes::EXT_012,
                            &ext_id,
                            "decoration provider failed or panicked",
                        )
                        .with_contribution(&prov.id),
                    );
                }
            }
        }
        all
    }

    #[must_use]
    pub fn statuses(&self) -> Vec<ExtensionStatus> {
        self.entries
            .values()
            .map(|e| ExtensionStatus {
                id: e.manifest.id.clone(),
                version: e.manifest.version.to_string(),
                state: e.state,
                priority: e.manifest.priority,
                uses_experimental: e.manifest.uses_experimental,
                quarantined: e.faults.is_quarantined(),
                total_faults: e.faults.total_faults(),
                content_hash: e.manifest.content_hash.clone(),
            })
            .collect()
    }

    #[must_use]
    pub fn active_extension_ids(&self) -> BTreeSet<String> {
        self.live.active_order.iter().cloned().collect()
    }

    fn record_handler_fault(&mut self, ext_id: &str, weight: u32) {
        if let Some(entry) = self.entries.get_mut(ext_id) {
            let newly_quarantined = entry.faults.record_fault(weight, &mut self.diagnostics);
            if newly_quarantined {
                if let Ok(s) = step_lifecycle(ext_id, entry.state, LifecycleEvent::QuarantineFault)
                {
                    entry.state = s;
                }
            }
        }
    }

    fn record_handler_success(&mut self, ext_id: &str, elapsed_us: u64, contrib_id: &str) {
        if let Some(entry) = self.entries.get_mut(ext_id) {
            let newly_quarantined =
                entry
                    .faults
                    .record_success(elapsed_us, contrib_id, &mut self.diagnostics);
            if newly_quarantined {
                if let Ok(s) = step_lifecycle(ext_id, entry.state, LifecycleEvent::QuarantineFault)
                {
                    entry.state = s;
                }
            }
        }
    }

    fn rebuild_live_without(&mut self, removed_ext_id: &str) {
        let remaining: Vec<String> = self
            .live
            .active_order
            .iter()
            .filter(|id| id.as_str() != removed_ext_id)
            .cloned()
            .collect();
        let mut fresh = LiveTables::default();
        let mut tmp_sink = DiagnosticSink::new(self.config.limits.max_diagnostics);
        for id in &remaining {
            if let Some(entry) = self.entries.get(id) {
                if stage_extension_contributions(
                    &entry.manifest,
                    self.config.platform,
                    self.config.conflict_policy,
                    &self.config.limits,
                    &mut fresh,
                    &mut tmp_sink,
                )
                .is_ok()
                {
                    fresh.active_order.push(id.clone());
                }
            }
        }
        self.live = fresh;
    }
}

fn stage_extension_contributions(
    manifest: &ExtensionManifest,
    platform: PlatformTarget,
    policy: ConflictPolicy,
    limits: &ExtensionLimits,
    staged: &mut LiveTables,
    sink: &mut DiagnosticSink,
) -> Result<(), ExtDiag> {
    let ext_id = &manifest.id;
    let c = &manifest.contributes;

    // 1. Claim schema names (`EXT-009`)
    for blk in &c.blocks {
        if let Some(winner) = staged.claimed_names.get(&blk.kind).cloned() {
            if !handle_conflict(policy, ConflictKind::Name, &winner, ext_id, &blk.kind, sink)? {
                continue;
            }
        }
        staged
            .claimed_names
            .insert(blk.kind.clone(), ext_id.clone());
    }
    for inl in &c.inlines {
        if let Some(winner) = staged.claimed_names.get(&inl.kind).cloned() {
            if !handle_conflict(policy, ConflictKind::Name, &winner, ext_id, &inl.kind, sink)? {
                continue;
            }
        }
        staged
            .claimed_names
            .insert(inl.kind.clone(), ext_id.clone());
    }
    for mk in &c.marks {
        if let Some(winner) = staged.claimed_names.get(&mk.kind).cloned() {
            if !handle_conflict(policy, ConflictKind::Name, &winner, ext_id, &mk.kind, sink)? {
                continue;
            }
        }
        staged.claimed_names.insert(mk.kind.clone(), ext_id.clone());
    }

    // 2. Stage commands (`EXT-009`)
    for cmd in &c.commands {
        if let Some(winner) = staged.claimed_names.get(&cmd.id).cloned() {
            if !handle_conflict(policy, ConflictKind::Name, &winner, ext_id, &cmd.id, sink)? {
                continue;
            }
        }
        staged.claimed_names.insert(cmd.id.clone(), ext_id.clone());
        staged
            .commands
            .insert(cmd.id.clone(), (ext_id.clone(), cmd.clone()));
    }

    // 3. Stage keymaps (`EXT-010`)
    for kb in &c.keymaps {
        let chord_key = format!("{}|{:?}", kb.chord.canonical_display(), kb.when);
        if let Some(winner) = staged.claimed_chords.get(&chord_key).cloned() {
            if !handle_conflict(
                policy,
                ConflictKind::Shortcut,
                &winner,
                ext_id,
                &kb.chord.canonical_display(),
                sink,
            )? {
                continue;
            }
        }
        staged.claimed_chords.insert(chord_key, ext_id.clone());
        staged.keymaps.push((ext_id.clone(), kb.clone()));
    }

    // 4. Stage input rules (`EXT-011` + `LIM-EXT-RULES`)
    for rule in &c.input_rules {
        if staged.input_rules.len() >= limits.max_input_rules_total {
            let err = ExtDiag::error(
                codes::LIM_EXT_RULES,
                ext_id,
                "total active input rules exceed max_input_rules_total",
            );
            sink.push(err.clone());
            return Err(err);
        }
        let trig_key = rule.pattern.conflict_key();
        if let Some(winner) = staged.claimed_triggers.get(&trig_key).cloned() {
            if !handle_conflict(
                policy,
                ConflictKind::InputRule,
                &winner,
                ext_id,
                &trig_key,
                sink,
            )? {
                continue;
            }
        }
        staged.claimed_triggers.insert(trig_key, ext_id.clone());
        staged.input_rules.push((ext_id.clone(), rule.clone()));
    }

    // 5. Stage UI items (`EXT-009`, `EXT-021` platform skip, `LIM-EXT-UI-ITEMS`)
    for ui in &c.ui_items {
        if !ui.platforms.contains(&platform) {
            sink.push(
                ExtDiag::warning(
                    codes::EXT_021,
                    ext_id,
                    format!(
                        "UI item '{}' is not applicable on platform '{}'",
                        ui.id,
                        platform.as_str()
                    ),
                )
                .with_contribution(&ui.id),
            );
            continue;
        }
        if staged.ui_items.len() >= limits.max_ui_items {
            let err = ExtDiag::error(
                codes::LIM_EXT_UI_ITEMS,
                ext_id,
                "total UI items exceed max_ui_items",
            );
            sink.push(err.clone());
            return Err(err);
        }
        if let Some(winner) = staged.claimed_names.get(&ui.id).cloned() {
            if !handle_conflict(policy, ConflictKind::Name, &winner, ext_id, &ui.id, sink)? {
                continue;
            }
        }
        staged.claimed_names.insert(ui.id.clone(), ext_id.clone());
        staged.ui_items.push((ext_id.clone(), ui.clone()));
    }

    // 6. Stage events & decorations
    for ev in &c.events {
        staged.events.push((ext_id.clone(), ev.clone()));
    }
    for dec in &c.decorations {
        staged.decorations.push((ext_id.clone(), dec.clone()));
    }

    Ok(())
}

const STAGED_PLAN_CUSTOM_CMD: &str = "__ravz.extension_host.apply_staged_plan";

/// Thread-safe one-shot slot used to route validated `ExtensionHost` [`TransactionPlan`]s
/// (from `T1` templates, `T2` handler proposals, or extension input rules) into
/// `EditorEngine::dispatch_command` with full history, anchor, decoration, and rollback semantics!
#[derive(Clone, Default, Debug)]
pub struct StagedPlanSlot {
    inner: Arc<Mutex<Option<TransactionPlan>>>,
}

impl StagedPlanSlot {
    /// Stages `plan` and returns the [`Command`] to pass to `EditorEngine::dispatch_command`.
    #[must_use]
    pub fn stage_into_command(&self, plan: TransactionPlan) -> Command {
        *self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(plan);
        Command::Custom {
            name: STAGED_PLAN_CUSTOM_CMD.to_owned(),
            args: PropertyMap::new(),
        }
    }
}

#[derive(Debug)]
struct DeclarativeTemplateBridge {
    templates: BTreeMap<String, ExtCommandSpec>,
    schema: Arc<BlockRegistry>,
    staged_slot: StagedPlanSlot,
}

impl Extension for DeclarativeTemplateBridge {
    fn id(&self) -> &str {
        "ravz.extension_host_bridge"
    }

    fn custom_command_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.templates.keys().cloned().collect();
        names.push(STAGED_PLAN_CUSTOM_CMD.to_owned());
        names
    }

    fn can_execute_custom_command(
        &self,
        name: &str,
        doc: &Document,
        selection: &Selection,
    ) -> bool {
        if name == STAGED_PLAN_CUSTOM_CMD {
            return self
                .staged_slot
                .inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_some();
        }
        let Some(spec) = self.templates.get(name) else {
            return false;
        };
        spec.when.evaluate(doc, selection, false)
    }

    fn plan_custom_command(
        &self,
        name: &str,
        doc: &Document,
        selection: &Selection,
        args: &PropertyMap,
        id_gen: &mut dyn IdGenerator,
    ) -> Option<Result<TransactionPlan, String>> {
        if name == STAGED_PLAN_CUSTOM_CMD {
            let taken = self
                .staged_slot
                .inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take();
            return Some(taken.ok_or_else(|| "no staged extension TransactionPlan".to_owned()));
        }
        let spec = self.templates.get(name)?;
        let filled = match spec.validate_and_fill_args(args) {
            Ok(a) => a,
            Err(e) => return Some(Err(e)),
        };
        if let CommandExecKind::Template(tpl) = &spec.exec {
            Some(tpl.plan(doc, &self.schema, selection, &filled, id_gen))
        } else {
            None
        }
    }

    fn normalize_transaction(
        &self,
        _doc: &Document,
        _touched_blocks: &[BlockId],
    ) -> Vec<Operation> {
        Vec::new()
    }
}

fn builtin_alias_to_command(name: &str) -> Option<Command> {
    match name {
        "ToggleBold" => Some(Command::ToggleMark {
            mark: MarkKind::Bold,
        }),
        "ToggleItalic" => Some(Command::ToggleMark {
            mark: MarkKind::Italic,
        }),
        "ToggleUnderline" => Some(Command::ToggleMark {
            mark: MarkKind::Underline,
        }),
        "ToggleCode" => Some(Command::ToggleMark {
            mark: MarkKind::InlineCode,
        }),
        "Undo" => Some(Command::Undo),
        "Redo" => Some(Command::Redo),
        _ => None,
    }
}

/// Representative slice of built-in commands, keymaps, input rules, and toolbar items registered
/// through the exact same `ExtensionHost` path (`Phase 5 §8.6`, `H-X4`).
pub const DOGFOOD_BUILTINS_MANIFEST_JSON: &str = r#"{
  "id": "ravz.builtins",
  "version": "1.0.0",
  "ravzApi": "^1.0",
  "priority": 1000,
  "capabilities": ["commands", "keymaps", "input_rules", "ui_items"],
  "metadata": {
    "displayName": "Ravz Built-in Formatting & Shortcuts"
  },
  "contributes": {
    "commands": [
      { "id": "ravz.builtins.toggle_bold", "when": "selection.range", "activeWhen": "active_mark:bold", "builtinAlias": "ToggleBold" },
      { "id": "ravz.builtins.toggle_italic", "when": "selection.range", "activeWhen": "active_mark:italic", "builtinAlias": "ToggleItalic" },
      { "id": "ravz.builtins.toggle_underline", "when": "selection.range", "activeWhen": "active_mark:underline", "builtinAlias": "ToggleUnderline" },
      { "id": "ravz.builtins.undo", "when": "editable", "builtinAlias": "Undo" },
      { "id": "ravz.builtins.redo", "when": "editable", "builtinAlias": "Redo" }
    ],
    "keymaps": [
      { "id": "ravz.builtins.km_bold", "chord": "Mod+B", "command": "ravz.builtins.toggle_bold", "when": "selection.range" },
      { "id": "ravz.builtins.km_italic", "chord": "Mod+I", "command": "ravz.builtins.toggle_italic", "when": "selection.range" },
      { "id": "ravz.builtins.km_underline", "chord": "Mod+U", "command": "ravz.builtins.toggle_underline", "when": "selection.range" },
      { "id": "ravz.builtins.km_undo", "chord": "Mod+Z", "command": "ravz.builtins.undo", "when": "editable" },
      { "id": "ravz.builtins.km_redo", "chord": "Mod+Shift+Z", "command": "ravz.builtins.redo", "when": "editable" }
    ],
    "inputRules": [
      {
        "id": "ravz.builtins.ir_quote",
        "pattern": { "kind": "block_prefix", "prefix": "> " },
        "action": { "kind": "convert_block", "blockType": "core.quote" }
      }
    ],
    "uiItems": [
      {
        "id": "ravz.builtins.ui_bold",
        "kind": "toggle",
        "command": "ravz.builtins.toggle_bold",
        "label": "Bold",
        "i18nKey": "toolbar.bold",
        "accessibleName": "Toggle bold formatting",
        "icon": "bold",
        "group": "formatting",
        "order": 10
      },
      {
        "id": "ravz.builtins.ui_italic",
        "kind": "toggle",
        "command": "ravz.builtins.toggle_italic",
        "label": "Italic",
        "i18nKey": "toolbar.italic",
        "accessibleName": "Toggle italic formatting",
        "icon": "italic",
        "group": "formatting",
        "order": 20
      }
    ]
  }
}"#;
