//! `RavzRuntime` & per-editor execution orchestrator (`§7`, `§8`, `§9`, `§10`, `BND-001`..`020`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use ravz_doc::kernel::{ChangeSet, Selection, SelectionDirection, TextPosition};
use ravz_doc::{
    builtin, codes, compute_document_fingerprint, decode_document_with_limits_and_cancel,
    decode_document_with_mode, encode_document_with_limits, BlockRegistry, CancellationHook,
    CodecLimits, Document, LoadMode, NewBlock, ParentId, PropertyMap, SeededIdGenerator,
    UnknownBlockPolicy,
};
use ravz_editor::{
    Capabilities, EditorConfig, EditorEngine, EditorMode, InputIntent, SnapDirection,
};
use ravz_extension::{
    inspect_document_extension_compat, stamp_document_extension_requirements, CommitEventView,
    DiagnosticSink, ExtCommandRunOutcome, ExtensionHost, ExtensionHostConfig, ExtensionLimits,
    ExtensionManifest, HandlerPort, PreparedCommandCall, StagedPlanSlot,
};
use ravz_render::{
    encode_reset_update_canonical, encode_selection_view_json, encode_update_canonical,
    CaretAffinity, RenderConfig, RenderInput, RenderSession, ThemeMode, ViewRegistry,
};

use crate::batch::BatchReplayCache;
use crate::errors::{is_not_applicable_editor_error, ApiError};
use crate::events::EventStreamManager;
use crate::ext_bridge::{
    encode_query_extensions_canonical, encode_ui_items_canonical, ext_diag_to_api_error,
    extract_assembled_meta, WireExtensionHandlerPort,
};
use crate::fault::{LifecycleState, RecoveryCache, RequestKindTag};
use crate::handles::{EditorSlot, HandleId, HandleRegistry};
use crate::panic_guard::{catch_panic, catch_panic_result};
use crate::protocol::codec::{encode_prop_map_into, json_escape};
use crate::protocol::{
    decode_batch_envelope, decode_create_config, decode_host_hello, encode_batch_result_canonical,
    encode_core_hello_canonical, encode_drain_events_canonical, BatchEnvelope, BatchFailurePolicy,
    BatchResult, BoundaryEvent, BoundaryEventKind, BoundaryLimits, CoreHello, CreateConfig,
    FaultTargetWire, HostHello, LoadModeWire, ProtocolRequest, RequestResult, SliceFlags,
    StateSlices, WireOffset, WirePosition, WireSelection, WireUnit, CONTRACT_BUILD_HASH,
    PROTOCOL_VERSION, SDK_VERSION,
};
use crate::runtime::{
    build_id_generator, validate_host_caret_answer, CancellationRegistry, HostCaretMoveQuery,
    HostServices, MonotonicHostClock,
};

#[derive(Debug)]
struct ManagedEditor {
    engine: EditorEngine<SeededIdGenerator, MonotonicHostClock>,
    clock: MonotonicHostClock,
    views: Arc<ViewRegistry>,
    render_session: RenderSession,
    theme_mode: ThemeMode,
    wire_unit: WireUnit,
    limits: BoundaryLimits,
    lifecycle: LifecycleState,
    recovery: RecoveryCache,
    events: EventStreamManager,
    replay_cache: BatchReplayCache,
    cancellations: CancellationRegistry,
    services: HostServices,
    enable_input_rules: bool,
    ext_host: Option<ExtensionHost>,
    ext_staged_slot: Option<StagedPlanSlot>,
    ext_assembled_meta: Option<(String, Vec<String>)>,
    ext_kind_versions: BTreeMap<String, (String, u32)>,
    ext_id_gen: SeededIdGenerator,
}

/// Output returned on successful [`RavzRuntime::create`] containing the new [`HandleId`] and its
/// initial epoch `1` snapshot event (`§8.1`, `§8.2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CreatedEditor {
    pub handle: HandleId,
    pub initial_event: BoundaryEvent,
    pub initial_slices: StateSlices,
}

/// Process-scoped runtime facade consumed by `ravz-wasm`, `ravz-uniffi`, `ravz-conformance`, and
/// Rust-native tests (`§7.1`).
#[derive(Debug)]
pub struct RavzRuntime {
    limits: BoundaryLimits,
    handles: HandleRegistry<ManagedEditor>,
    cancel_tables: std::sync::Mutex<std::collections::BTreeMap<HandleId, CancellationRegistry>>,
    call_crossings: AtomicU64,
    #[cfg(any(test, feature = "testing"))]
    testing_fault_entry: AtomicU64,
}

impl Default for RavzRuntime {
    fn default() -> Self {
        Self::new(BoundaryLimits::default())
    }
}

impl RavzRuntime {
    #[must_use]
    pub fn new(limits: BoundaryLimits) -> Self {
        let max_ed = limits.max_editors_per_process;
        Self {
            limits,
            handles: HandleRegistry::new(max_ed),
            cancel_tables: std::sync::Mutex::new(std::collections::BTreeMap::new()),
            call_crossings: AtomicU64::new(0),
            #[cfg(any(test, feature = "testing"))]
            testing_fault_entry: AtomicU64::new(0),
        }
    }

    #[must_use]
    pub const fn limits(&self) -> &BoundaryLimits {
        &self.limits
    }

    #[must_use]
    pub fn active_editor_count(&self) -> usize {
        self.handles.active_count()
    }

    #[must_use]
    pub fn crossing_count(&self) -> u64 {
        self.call_crossings.load(Ordering::Relaxed)
    }

    pub fn reset_crossing_count(&self) {
        self.call_crossings.store(0, Ordering::Relaxed);
    }

    /// Testing-only entry-point panic arm (`1 = negotiate`, `2 = create`, `3 = call`).
    #[cfg(any(test, feature = "testing"))]
    pub fn arm_entry_panic(&self, code: u64) {
        self.testing_fault_entry.store(code, Ordering::Release);
    }

    fn check_armed_entry_panic(&self, target: u64) {
        #[cfg(any(test, feature = "testing"))]
        {
            if self
                .testing_fault_entry
                .compare_exchange(target, 0, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                #[allow(clippy::panic)]
                {
                    panic!("injected entry-point panic target={target}");
                }
            }
        }
        #[cfg(not(any(test, feature = "testing")))]
        let _ = target;
    }

    /// Capabilities advertised by this core build (`§6.6`).
    #[must_use]
    pub fn supported_capabilities() -> Vec<String> {
        #[allow(unused_mut)]
        let mut caps = vec![
            "batch.v1".to_owned(),
            "events.returned.v1".to_owned(),
            "events.drain.v1".to_owned(),
            "events.coalesce.v1".to_owned(),
            "slices.flags.v1".to_owned(),
            "units.utf8.utf16.scalar.v1".to_owned(),
            "cancel.cooperative.v1".to_owned(),
            "services.geometry.v1".to_owned(),
            "services.notify.v1".to_owned(),
            "services.entropy.v1".to_owned(),
            "ext_host.v1".to_owned(),
            "ext_handlers.v1".to_owned(),
        ];
        #[cfg(any(test, feature = "testing"))]
        {
            caps.push("testing.fault_inject".to_owned());
        }
        caps
    }

    /// Negotiates protocol version, build hash, capabilities, and limits (`BND-015`).
    pub fn negotiate(&self, hello: &HostHello) -> Result<CoreHello, ApiError> {
        let res = catch_panic_result(|| {
            self.check_armed_entry_panic(1);
            if hello.contract_build_hash != CONTRACT_BUILD_HASH {
                return Err(ApiError::new(
                    codes::BUILD_IDENTITY_MISMATCH,
                    format!(
                        "host contractBuildHash '{}' != core '{}'",
                        hello.contract_build_hash, CONTRACT_BUILD_HASH
                    ),
                )
                .with_ctx("expected", CONTRACT_BUILD_HASH)
                .with_ctx("actual", &hello.contract_build_hash));
            }
            let selected = select_compatible_protocol(&hello.supported_protocols)?;
            let declared = Self::supported_capabilities();
            for req_cap in &hello.requested_capabilities {
                if !declared.iter().any(|c| c == req_cap) {
                    return Err(ApiError::new(
                        codes::UNSUPPORTED_CAPABILITY,
                        format!("capability '{req_cap}' is not supported by this runtime build"),
                    )
                    .with_ctx("capability", req_cap));
                }
            }
            Ok(CoreHello {
                selected_protocol: selected,
                contract_build_hash: CONTRACT_BUILD_HASH.to_owned(),
                sdk_version: SDK_VERSION.to_owned(),
                capabilities: declared,
                limits: self.limits,
            })
        });
        match res {
            Ok(inner) => inner,
            Err(panic_err) => Err(panic_err),
        }
    }

    pub fn negotiate_json(&self, raw_hello: &str) -> Result<String, ApiError> {
        self.call_crossings.fetch_add(1, Ordering::Relaxed);
        let hello = decode_host_hello(raw_hello, &self.limits)?;
        let core_hello = self.negotiate(&hello)?;
        Ok(encode_core_hello_canonical(&core_hello))
    }

    /// Creates a new editor handle and emits its initial epoch `1` snapshot (`§7.2`, `§8.1`).
    pub fn create(
        &self,
        cfg: CreateConfig,
        services: HostServices,
    ) -> Result<CreatedEditor, ApiError> {
        let res = catch_panic_result(|| {
            self.check_armed_entry_panic(2);
            validate_protocol_field(&cfg.protocol)?;
            let effective_limits = match cfg.limits_override {
                Some(lim) => {
                    lim.validate()?;
                    lim
                }
                None => self.limits,
            };

            let mut id_gen = build_id_generator(cfg.seed, services.entropy.as_ref())?;
            let ext_id_gen = SeededIdGenerator::new(cfg.seed.unwrap_or(1).max(1) ^ 0x55AA_55AA, 1);
            let clock = MonotonicHostClock::new(cfg.initial_clock_ms.unwrap_or(0));

            let has_ext_config = !cfg.extensions.is_empty()
                || cfg.include_builtin_dogfood
                || cfg.preserve_unknown_blocks;

            let (
                mut engine,
                views,
                ext_host,
                ext_staged_slot,
                ext_assembled_meta,
                ext_kind_versions,
            ) = if !has_ext_config {
                // Zero-extension fast path (`Phase 5 §18.1` — zero allocations or branches added):
                let registry = BlockRegistry::with_builtins();
                let views = Arc::new(ViewRegistry::with_builtins(&registry)?);
                let doc = if let Some(raw_bytes) = &cfg.document_bytes {
                    let text = std::str::from_utf8(raw_bytes).map_err(|_| {
                        ApiError::invalid_arg("documentBytesBase64 is invalid UTF-8")
                    })?;
                    decode_initial_doc(text, cfg.load_mode, &registry, &effective_limits, None)?.0
                } else if let Some(doc_json) = &cfg.document_json {
                    decode_initial_doc(doc_json, cfg.load_mode, &registry, &effective_limits, None)?
                        .0
                } else {
                    let mut d = Document::with_generator(&mut id_gen);
                    d.insert_block(
                        ParentId::Root,
                        None,
                        NewBlock::paragraph(""),
                        &registry,
                        &mut id_gen,
                    )?;
                    d
                };
                let ed_cfg = EditorConfig {
                    enable_input_rules: cfg.enable_input_rules,
                    ..EditorConfig::default()
                };
                let engine = EditorEngine::new(doc, registry, id_gen, clock.clone(), ed_cfg)?;
                (engine, views, None, None, None, BTreeMap::new())
            } else {
                // Extension-enabled creation (`Phase 5 §8, §9, §15`):
                let host_cfg = ExtensionHostConfig {
                    platform: cfg.extension_platform,
                    conflict_policy: cfg.conflict_policy,
                    ..ExtensionHostConfig::default()
                };
                let mut host = if cfg.include_builtin_dogfood {
                    ExtensionHost::with_dogfooded_builtins(host_cfg)
                        .map_err(|d| ext_diag_to_api_error(&d))?
                } else {
                    ExtensionHost::new(host_cfg)
                };

                for raw_m in &cfg.extensions {
                    let parsed = ExtensionManifest::parse_json(raw_m, &ExtensionLimits::default())
                        .map_err(|d| ext_diag_to_api_error(&d))?;
                    let port = resolve_handler_port_for_manifest(
                        &parsed,
                        &services,
                        effective_limits.max_callback_result_bytes,
                    );
                    host.register_manifest(parsed, port)
                        .map_err(|d| ext_diag_to_api_error(&d))?;
                }
                if !cfg.extensions.is_empty() || cfg.include_builtin_dogfood {
                    host.resolve().map_err(|d| ext_diag_to_api_error(&d))?;
                    host.activate_all().map_err(|d| ext_diag_to_api_error(&d))?;
                }
                host.seal_schema();

                let (assembled, views_reg) = host
                    .assemble_schema_and_views(true)
                    .map_err(|d| ext_diag_to_api_error(&d))?;
                let meta_pair = extract_assembled_meta(&assembled);
                let kind_vers = assembled.kind_versions.clone();
                let mut registry = assembled.block_registry;
                if !cfg.preserve_unknown_blocks
                    && cfg.extensions.is_empty()
                    && !cfg.include_builtin_dogfood
                {
                    registry.set_unknown_block_policy(UnknownBlockPolicy::Reject);
                }
                let views = Arc::new(views_reg);

                let doc = if let Some(raw_bytes) = &cfg.document_bytes {
                    let text = std::str::from_utf8(raw_bytes).map_err(|_| {
                        ApiError::invalid_arg("documentBytesBase64 is invalid UTF-8")
                    })?;
                    decode_initial_doc(text, cfg.load_mode, &registry, &effective_limits, None)?.0
                } else if let Some(doc_json) = &cfg.document_json {
                    decode_initial_doc(doc_json, cfg.load_mode, &registry, &effective_limits, None)?
                        .0
                } else {
                    let mut d = Document::with_generator(&mut id_gen);
                    d.insert_block(
                        ParentId::Root,
                        None,
                        NewBlock::paragraph(""),
                        &registry,
                        &mut id_gen,
                    )?;
                    d
                };

                // Record document <-> extension compatibility warnings (`EXT-018`, `EXT-019`)
                let active_ids: BTreeSet<String> = host
                    .statuses()
                    .into_iter()
                    .filter(|s| s.state == ravz_extension::LifecycleState::Active)
                    .map(|s| s.id)
                    .collect();
                let mut compat_sink = DiagnosticSink::new(64);
                let _ = inspect_document_extension_compat(
                    &doc,
                    &active_ids,
                    &kind_vers,
                    &mut compat_sink,
                );
                for d in compat_sink.into_vec() {
                    host.push_diagnostic(d);
                }

                let (schema_for_bridge, _) = host
                    .assemble_schema_and_views(true)
                    .map_err(|d| ext_diag_to_api_error(&d))?;
                let (bridge, staged_slot) = host.build_editor_extension_bridge_for_schema(
                    Arc::new(schema_for_bridge.block_registry),
                );
                let ed_cfg = EditorConfig {
                    enable_input_rules: cfg.enable_input_rules,
                    ..EditorConfig::default()
                };
                let engine = EditorEngine::new_with_extensions(
                    doc,
                    registry,
                    vec![bridge],
                    id_gen,
                    clock.clone(),
                    ed_cfg,
                )?;
                (
                    engine,
                    views,
                    Some(host),
                    Some(staged_slot),
                    Some(meta_pair),
                    kind_vers,
                )
            };

            if cfg.editor_mode == EditorMode::ReadOnly {
                engine.set_mode(EditorMode::ReadOnly);
            }

            let render_cfg = RenderConfig {
                offset_unit: cfg.offset_unit.to_render_unit(),
                ..RenderConfig::default()
            };
            let mut render_session = RenderSession::new(render_cfg, Arc::clone(&views));
            let reset_upd = {
                let r_input = RenderInput {
                    doc: engine.document(),
                    schema: &engine.state().registry,
                    views: &views,
                    selection: &engine.state().selection,
                    editor_mode: engine.mode(),
                    composition: engine.state().composition.as_ref(),
                    decorations: &engine.state().decorations,
                    theme_mode: cfg.theme_mode,
                    toggle_states: None,
                    unknown_marks: None,
                    cancel: None,
                };
                render_session.reset(&r_input)?
            };

            let committed_json = encode_document_with_limits(
                engine.document(),
                &CodecLimits {
                    max_payload_bytes: effective_limits.max_request_bytes,
                    ..CodecLimits::default()
                },
            )?;
            let recovery = RecoveryCache::new(committed_json, engine.state().revision);
            let mut events = EventStreamManager::new(&effective_limits);
            let snap_json = encode_reset_update_canonical(&reset_upd);
            let initial_event =
                events.begin_next_epoch_with_snapshot(engine.state().revision, snap_json);
            let initial_slices =
                capture_slices(&mut engine, &render_session, SliceFlags::all_true());

            let cancellations = CancellationRegistry::new();
            let managed = ManagedEditor {
                engine,
                clock,
                views,
                render_session,
                theme_mode: cfg.theme_mode,
                wire_unit: cfg.offset_unit,
                limits: effective_limits,
                lifecycle: LifecycleState::Ready,
                recovery,
                events,
                replay_cache: BatchReplayCache::default(),
                cancellations: cancellations.clone(),
                services,
                enable_input_rules: cfg.enable_input_rules,
                ext_host,
                ext_staged_slot,
                ext_assembled_meta,
                ext_kind_versions,
                ext_id_gen,
            };
            let slot = self
                .handles
                .insert(managed, effective_limits.max_editors_per_process)?;
            if let Ok(mut guard) = self.cancel_tables.lock() {
                guard.insert(slot.id, cancellations);
            }
            Ok(CreatedEditor {
                handle: slot.id,
                initial_event,
                initial_slices,
            })
        });
        match res {
            Ok(inner) => inner,
            Err(panic_err) => Err(panic_err),
        }
    }

    pub fn create_json(&self, raw_cfg: &str, services: HostServices) -> Result<String, ApiError> {
        self.call_crossings.fetch_add(1, Ordering::Relaxed);
        let cfg = decode_create_config(raw_cfg, &self.limits)?;
        let created = self.create(cfg, services)?;
        let mut out = String::from("{\"handle\":");
        json_escape(&created.handle.as_u64().to_string(), &mut out);
        out.push_str(",\"initialEvent\":{\"epoch\":");
        json_escape(&created.initial_event.epoch.to_string(), &mut out);
        out.push_str(",\"kind\":\"snapshot\",\"payload\":");
        out.push_str(&created.initial_event.payload_json);
        out.push_str(",\"revision\":");
        json_escape(&created.initial_event.revision.to_string(), &mut out);
        out.push_str(",\"seq\":");
        json_escape(&created.initial_event.seq.to_string(), &mut out);
        out.push_str("}}");
        Ok(out)
    }

    /// Idempotently disposes `handle`, releasing all owned engine and render state (`BND-006`, `BND-020`).
    pub fn dispose(&self, handle: HandleId) -> Result<(), ApiError> {
        self.call_crossings.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut guard) = self.cancel_tables.lock() {
            guard.remove(&handle);
        }
        match catch_panic_result(|| self.handles.dispose(handle)) {
            Ok(res) => res,
            Err(panic_err) => Err(panic_err),
        }
    }

    /// Signals cooperative cancellation on `token_id` from any thread without waiting on the
    /// per-editor execution lock (`§12.4`).
    pub fn cancel(&self, handle: HandleId, token_id: &str) -> Result<bool, ApiError> {
        let slot = self.handles.get(handle)?;
        if slot.is_disposed() {
            return Err(ApiError::disposed(handle.as_u64()));
        }
        if let Ok(guard) = self.cancel_tables.lock() {
            if let Some(reg) = guard.get(&handle) {
                return Ok(reg.cancel(token_id));
            }
        }
        Ok(false)
    }

    /// Drains any buffered events not already returned inline (`§8.3`).
    pub fn drain(&self, handle: HandleId) -> Result<Vec<BoundaryEvent>, ApiError> {
        self.call_crossings.fetch_add(1, Ordering::Relaxed);
        let slot = self.handles.get(handle)?;
        match catch_panic_result(|| {
            slot.with_locked(|ed| {
                if matches!(ed.lifecycle, LifecycleState::Disposed) {
                    return Err(ApiError::disposed(handle.as_u64()));
                }
                Ok(ed.events.drain_pending())
            })
        }) {
            Ok(r) => r,
            Err(panic_err) => Err(panic_err),
        }
    }

    pub fn drain_json(&self, handle: HandleId) -> Result<String, ApiError> {
        let evs = self.drain(handle)?;
        Ok(encode_drain_events_canonical(&evs))
    }

    /// Enqueues synthetic background/unconsumed events into `handle`'s bounded pending buffer
    /// (used to verify slow-consumer coalescing and `RESYNC_REQUIRED` overflow in `§8.4`).
    pub fn push_unconsumed_events_for_backpressure(
        &self,
        handle: HandleId,
        events: Vec<BoundaryEvent>,
    ) -> Result<(), ApiError> {
        let slot = self.handles.get(handle)?;
        slot.with_locked(|ed| {
            let rev = ed.engine.state().revision;
            ed.events.enqueue_pending(events, rev);
            Ok(())
        })
    }

    /// Executes a [`BatchEnvelope`] against `handle` (`BND-001`..`BND-020`), never panicking.
    pub fn call(&self, handle: HandleId, batch: BatchEnvelope) -> BatchResult {
        self.call_crossings.fetch_add(1, Ordering::Relaxed);
        let entry_res = catch_panic(|| {
            self.check_armed_entry_panic(3);
            self.execute_batch_inner(handle, batch.clone())
        });
        match entry_res {
            Ok(Ok(batch_res)) => batch_res,
            Ok(Err(envelope_err)) | Err(envelope_err) => BatchResult {
                protocol: PROTOCOL_VERSION.to_owned(),
                batch_id: batch.batch_id,
                replayed: false,
                envelope_error: Some(envelope_err),
                results: Vec::new(),
                events: Vec::new(),
                slices: StateSlices::default(),
                slice_flags: SliceFlags::default(),
            },
        }
    }

    pub fn call_json(&self, handle: HandleId, raw_batch: &str) -> String {
        self.call_crossings.fetch_add(1, Ordering::Relaxed);
        let decoded = catch_panic(|| {
            self.check_armed_entry_panic(3);
            let per_ed_limits = self
                .handles
                .get(handle)
                .and_then(|s| s.with_locked(|ed| Ok(ed.limits)))
                .unwrap_or(self.limits);
            decode_batch_envelope(raw_batch, &per_ed_limits)
        });
        match decoded {
            Ok(Ok(batch)) => {
                let res = match catch_panic(|| self.execute_batch_inner(handle, batch.clone())) {
                    Ok(Ok(r)) => r,
                    Ok(Err(e)) | Err(e) => BatchResult {
                        protocol: PROTOCOL_VERSION.to_owned(),
                        batch_id: batch.batch_id,
                        replayed: false,
                        envelope_error: Some(e),
                        results: Vec::new(),
                        events: Vec::new(),
                        slices: StateSlices::default(),
                        slice_flags: SliceFlags::default(),
                    },
                };
                encode_batch_result_canonical(&res)
            }
            Ok(Err(err)) | Err(err) => {
                let fallback = BatchResult {
                    protocol: PROTOCOL_VERSION.to_owned(),
                    batch_id: "invalid-envelope".to_owned(),
                    replayed: false,
                    envelope_error: Some(err),
                    results: Vec::new(),
                    events: Vec::new(),
                    slices: StateSlices::default(),
                    slice_flags: SliceFlags::default(),
                };
                encode_batch_result_canonical(&fallback)
            }
        }
    }

    fn execute_batch_inner(
        &self,
        handle: HandleId,
        batch: BatchEnvelope,
    ) -> Result<BatchResult, ApiError> {
        validate_protocol_field(&batch.protocol)?;
        let slot = self.handles.get(handle)?;

        // Check replay cache & hostInfo under short lock.
        if let Some(replayed) = slot.with_locked(|ed| {
            if batch.requests.len() > ed.limits.max_requests_per_batch {
                return Err(ApiError::limit_exceeded(
                    "maxRequestsPerBatch",
                    ed.limits.max_requests_per_batch,
                    batch.requests.len(),
                ));
            }
            if let Some(cached) = ed.replay_cache.lookup(&batch.batch_id) {
                return Ok(Some(cached));
            }
            if let Some(hi) = &batch.host_info {
                if let Some(ts) = hi.timestamp_ms {
                    ed.clock.advance_to(ts)?;
                }
            }
            Ok(None)
        })? {
            return Ok(replayed);
        }

        let mut results = Vec::with_capacity(batch.requests.len());
        let mut emitted_events = Vec::new();
        let mut agg_flags = SliceFlags::default();
        let mut halted = false;

        for req in &batch.requests {
            if halted {
                results.push(RequestResult::Skipped);
                continue;
            }
            let step_outcome = execute_single_request_on_slot(&slot, handle, req);
            match step_outcome {
                Ok((req_res, mut req_events, flags)) => {
                    let failed = req_res.is_failure();
                    results.push(req_res);
                    emitted_events.append(&mut req_events);
                    agg_flags.merge_assign(flags);
                    if failed && batch.on_error == BatchFailurePolicy::Stop {
                        halted = true;
                    }
                }
                Err(env_err) => return Err(env_err),
            }
        }

        // Capture changed slices + notify hook target while releasing lock BEFORE calling notify (`BND-007`)!
        let (batch_result, notify_info) = slot.with_locked(|ed| {
            let slices = if agg_flags.any() && matches!(ed.lifecycle, LifecycleState::Ready) {
                capture_slices(&mut ed.engine, &ed.render_session, agg_flags)
            } else {
                StateSlices::default()
            };
            let res = BatchResult {
                protocol: PROTOCOL_VERSION.to_owned(),
                batch_id: batch.batch_id.clone(),
                replayed: false,
                envelope_error: None,
                results,
                events: emitted_events,
                slices,
                slice_flags: agg_flags,
            };
            ed.replay_cache.record(batch.batch_id, res.clone());
            let notify = if !res.events.is_empty() {
                ed.services
                    .notify
                    .as_ref()
                    .map(|n| (Arc::clone(n), ed.engine.state().revision))
            } else {
                None
            };
            Ok((res, notify))
        })?;

        // Invoke optional notify callback AFTER lock is completely released (`BND-007`).
        if let Some((notify_svc, rev)) = notify_info {
            let _ = slot.invoke_unlocked_callback(|| {
                notify_svc.on_batch_committed(handle.as_u64(), rev);
                Ok(())
            });
        }

        Ok(batch_result)
    }
}

/// Thread-safe cooperative cancellation token handle returned by [`RavzRuntime::register_cancel_token`]
/// so native background callers can cancel an in-flight `load_document` / `export_document` from
/// another thread without acquiring the editor lock (`§12.4`).
impl RavzRuntime {
    pub fn register_cancel_token(
        &self,
        handle: HandleId,
        token_id: &str,
    ) -> Result<Arc<ravz_doc::AtomicCancellationToken>, ApiError> {
        let _ = self.handles.get(handle)?;
        if let Ok(guard) = self.cancel_tables.lock() {
            if let Some(reg) = guard.get(&handle) {
                return Ok(reg.register(token_id));
            }
        }
        Err(ApiError::disposed(handle.as_u64()))
    }
}

fn select_compatible_protocol(supported: &[String]) -> Result<String, ApiError> {
    for p in supported {
        if p == PROTOCOL_VERSION {
            return Ok(PROTOCOL_VERSION.to_owned());
        }
    }
    Err(ApiError::new(
        codes::UNSUPPORTED_VERSION,
        format!(
            "none of host supportedProtocols {supported:?} is compatible with core '{PROTOCOL_VERSION}'"
        ),
    )
    .with_ctx("coreProtocol", PROTOCOL_VERSION))
}

fn validate_protocol_field(proto: &str) -> Result<(), ApiError> {
    if proto != PROTOCOL_VERSION {
        return Err(ApiError::new(
            codes::UNSUPPORTED_VERSION,
            format!("unsupported protocol '{proto}', expected '{PROTOCOL_VERSION}'"),
        )
        .with_ctx("expected", PROTOCOL_VERSION)
        .with_ctx("actual", proto));
    }
    Ok(())
}

fn execute_single_request_on_slot(
    slot: &Arc<EditorSlot<ManagedEditor>>,
    handle: HandleId,
    req: &ProtocolRequest,
) -> Result<(RequestResult, Vec<BoundaryEvent>, SliceFlags), ApiError> {
    // Special handling for `MoveCaretLayout` and `FaultInject::TriggerHostCallbackCheck`:
    // Query state under lock -> DROP LOCK (`BND-007`) -> call host service -> re-acquire lock,
    // validate answer (`BND-019`), and apply selection!
    if let ProtocolRequest::MoveCaretLayout { direction } = req {
        return execute_move_caret_layout_unlocked(slot, handle, direction);
    }
    if let ProtocolRequest::ExecuteExtensionCommand { command_id, args } = req {
        return execute_ext_command_unlocked(slot, handle, command_id, args);
    }
    if let ProtocolRequest::FaultInject {
        target: FaultTargetWire::TriggerHostCallbackCheck,
    } = req
    {
        return execute_host_callback_probe_unlocked(slot, handle);
    }

    let panic_checked =
        catch_panic(|| slot.with_locked(|ed| execute_locked_request(ed, handle, req)));

    match panic_checked {
        Ok(Ok(triple)) => Ok(triple),
        Ok(Err(slot_err)) => {
            // Reentrant or Disposed slot-level error
            if slot_err.code == codes::DISPOSED || slot_err.code == codes::REENTRANT_CALL {
                Err(slot_err)
            } else {
                Ok((
                    RequestResult::Error { error: slot_err },
                    Vec::new(),
                    SliceFlags::default(),
                ))
            }
        }
        Err(panic_api_err) => {
            // Contained panic (`BND-010`, `BND-011`): transition ONLY this editor to `Faulted`!
            let _ = slot.with_locked(|ed| {
                if !ed.recovery.has_materialized()
                    && ed.engine.state().revision == ed.recovery.last_committed_revision()
                {
                    let _ = materialize_recovery_cache_now(ed);
                }
                ed.lifecycle = LifecycleState::Faulted {
                    code: codes::INTERNAL_PANIC,
                    reason: panic_api_err.message.clone(),
                };
                Ok(())
            });
            Ok((
                RequestResult::Error {
                    error: panic_api_err,
                },
                Vec::new(),
                SliceFlags::default(),
            ))
        }
    }
}

fn execute_move_caret_layout_unlocked(
    slot: &Arc<EditorSlot<ManagedEditor>>,
    handle: HandleId,
    direction: &str,
) -> Result<(RequestResult, Vec<BoundaryEvent>, SliceFlags), ApiError> {
    let prep = slot.with_locked(|ed| {
        ed.lifecycle
            .check_request_allowed(handle.as_u64(), RequestKindTag::Command)?;
        let Some(geom) = ed.services.geometry.as_ref().map(Arc::clone) else {
            return Err(ApiError::new(
                codes::CMD_LAYOUT_UNAVAILABLE,
                "no HostGeometryService attached to editor",
            ));
        };
        let Selection::Collapsed(pos) = ed.engine.state().selection else {
            return Ok(None);
        };
        let epoch = ed.render_session.current_epoch().map_or(1, |e| e.as_u64());
        Ok(Some((
            geom,
            HostCaretMoveQuery {
                epoch,
                block_id: pos.block_id,
                current_utf8_offset: pos.offset,
                direction: direction.to_owned(),
            },
        )))
    });

    let (geom_svc, query) = match prep {
        Ok(Some(pair)) => pair,
        Ok(None) => {
            return Ok((
                RequestResult::NotApplicable {
                    reason: "requires collapsed text selection".to_owned(),
                },
                Vec::new(),
                SliceFlags::default(),
            ))
        }
        Err(err) => {
            if err.code == codes::DISPOSED || err.code == codes::REENTRANT_CALL {
                return Err(err);
            }
            return Ok((
                RequestResult::Rejected { error: err },
                Vec::new(),
                SliceFlags::default(),
            ));
        }
    };

    // Invoke host callback with ZERO internal locks held (`BND-007`)!
    let cb_outcome = slot.invoke_unlocked_callback(|| {
        match catch_panic(|| geom_svc.resolve_caret_move(&query)) {
            Ok(Ok(ans)) => Ok(ans),
            Ok(Err(host_msg)) => Err(ApiError::host_callback_failed(
                "geometry.resolve_caret_move",
                host_msg,
            )),
            Err(panic_err) => Err(ApiError::host_callback_failed(
                "geometry.resolve_caret_move",
                panic_err.message,
            )),
        }
    });

    let maybe_ans = match cb_outcome {
        Ok(a) => a,
        Err(err) => {
            if err.code == codes::DISPOSED || err.code == codes::REENTRANT_CALL {
                return Err(err);
            }
            return Ok((
                RequestResult::Error { error: err },
                Vec::new(),
                SliceFlags::default(),
            ));
        }
    };

    let Some(ans) = maybe_ans else {
        return Ok((
            RequestResult::NotApplicable {
                reason: "at layout boundary".to_owned(),
            },
            Vec::new(),
            SliceFlags::default(),
        ));
    };

    // Re-acquire lock, validate answer (`BND-019`), and apply selection!
    slot.with_locked(|ed| {
        let cur_epoch = ed.render_session.current_epoch().map_or(1, |e| e.as_u64());
        if let Err(val_err) = validate_host_caret_answer(&ans, cur_epoch, ed.engine.document()) {
            return Ok((
                RequestResult::Error { error: val_err },
                Vec::new(),
                SliceFlags::default(),
            ));
        }
        let target_sel = Selection::Collapsed(TextPosition::new(
            ans.target_block_id,
            ans.target_utf8_offset,
        ));
        match ed.engine.set_selection(target_sel) {
            Ok(cs) => finalize_mutation_events(ed, &cs, "{\"applied\":true}".to_owned()),
            Err(e) => Ok((
                RequestResult::Rejected {
                    error: ApiError::from(e),
                },
                Vec::new(),
                SliceFlags::default(),
            )),
        }
    })
}

fn execute_host_callback_probe_unlocked(
    slot: &Arc<EditorSlot<ManagedEditor>>,
    handle: HandleId,
) -> Result<(RequestResult, Vec<BoundaryEvent>, SliceFlags), ApiError> {
    #[cfg(not(any(test, feature = "testing")))]
    {
        let _ = (slot, handle);
        Ok((
            RequestResult::Rejected {
                error: ApiError::new(
                    codes::UNSUPPORTED_CAPABILITY,
                    "fault_inject is disabled in release builds",
                ),
            },
            Vec::new(),
            SliceFlags::default(),
        ))
    }
    #[cfg(any(test, feature = "testing"))]
    {
        execute_move_caret_layout_unlocked(slot, handle, "probe")
    }
}

fn execute_locked_request(
    ed: &mut ManagedEditor,
    handle: HandleId,
    req: &ProtocolRequest,
) -> Result<(RequestResult, Vec<BoundaryEvent>, SliceFlags), ApiError> {
    if let Err(state_err) = ed
        .lifecycle
        .check_request_allowed(handle.as_u64(), req.kind_tag())
    {
        return Ok((
            RequestResult::Error { error: state_err },
            Vec::new(),
            SliceFlags::default(),
        ));
    }

    // If `events` previously overflowed, mutating/incremental calls require `query_snapshot` (`§8.4`).
    if ed.events.requires_resync()
        && !matches!(
            req,
            ProtocolRequest::QuerySnapshot
                | ProtocolRequest::LoadDocument { .. }
                | ProtocolRequest::ReplaceDocument { .. }
                | ProtocolRequest::ExportDocument { .. }
                | ProtocolRequest::QueryState { .. }
                | ProtocolRequest::QueryExtensions
        )
    {
        return Ok((
            RequestResult::Error {
                error: ApiError::new(
                    codes::RESYNC_REQUIRED,
                    "event stream requires query_snapshot resync before further incremental mutations",
                ),
            },
            Vec::new(),
            SliceFlags::default(),
        ));
    }

    match req {
        ProtocolRequest::LoadDocument {
            document_json,
            mode,
            cancel_token,
        }
        | ProtocolRequest::ReplaceDocument {
            document_json,
            mode,
            cancel_token,
        } => {
            let tok_opt = cancel_token
                .as_deref()
                .map(|id| ed.cancellations.register(id));
            let decoded = decode_initial_doc(
                document_json,
                *mode,
                &ed.engine.state().registry,
                &ed.limits,
                tok_opt.as_ref(),
            );
            if let Some(id) = cancel_token.as_deref() {
                ed.cancellations.remove(id);
            }
            let (doc, diag_count, quarantined_count) = match decoded {
                Ok(t) => t,
                Err(err) => {
                    return Ok((
                        RequestResult::Rejected { error: err },
                        Vec::new(),
                        SliceFlags::default(),
                    ))
                }
            };
            if let Some(host) = ed.ext_host.as_mut() {
                let active_ids: BTreeSet<String> = host
                    .statuses()
                    .into_iter()
                    .filter(|s| s.state == ravz_extension::LifecycleState::Active)
                    .map(|s| s.id)
                    .collect();
                let mut compat_sink = DiagnosticSink::new(64);
                let _ = inspect_document_extension_compat(
                    &doc,
                    &active_ids,
                    &ed.ext_kind_versions,
                    &mut compat_sink,
                );
                for d in compat_sink.into_vec() {
                    host.push_diagnostic(d);
                }
            }
            let cs = match ed.engine.replace_document(doc) {
                Ok(cs) => cs,
                Err(e) => {
                    return Ok((
                        RequestResult::Rejected {
                            error: ApiError::from(e),
                        },
                        Vec::new(),
                        SliceFlags::default(),
                    ))
                }
            };
            let reset_upd = reset_render_session_from_engine(ed)?;
            ed.recovery.mark_committed(ed.engine.state().revision);
            let snap_json = encode_reset_update_canonical(&reset_upd);
            let ev = ed
                .events
                .begin_next_epoch_with_snapshot(cs.revision, snap_json);
            let data = format!(
                "{{\"diagnosticsCount\":{diag_count},\"epoch\":\"{}\",\"quarantinedBlocks\":{quarantined_count},\"revision\":\"{}\"}}",
                ev.epoch,
                cs.revision
            );
            Ok((
                RequestResult::Ok { data_json: data },
                vec![ev],
                SliceFlags::all_true(),
            ))
        }
        ProtocolRequest::ExportDocument {
            include_fingerprint,
            cancel_token,
        } => {
            if let Some(id) = cancel_token.as_deref() {
                let tok = ed.cancellations.register(id);
                if tok.is_cancelled() {
                    ed.cancellations.remove(id);
                    return Ok((
                        RequestResult::Rejected {
                            error: ApiError::new(codes::CANCELLED, "export_document cancelled"),
                        },
                        Vec::new(),
                        SliceFlags::default(),
                    ));
                }
                ed.cancellations.remove(id);
            }
            // In `Faulted` state, safely return `RecoveryCache::last_committed_json` (`H-A6`, `§10.5`)!
            let (doc_json, rev) = if matches!(ed.lifecycle, LifecycleState::Faulted { .. }) {
                if !ed.recovery.has_materialized() {
                    materialize_recovery_cache_now(ed)?;
                }
                (
                    ed.recovery
                        .last_committed_json()
                        .unwrap_or_default()
                        .to_owned(),
                    ed.recovery.last_committed_revision(),
                )
            } else {
                let encoded = if ed.ext_kind_versions.is_empty() {
                    encode_document_with_limits(
                        ed.engine.document(),
                        &CodecLimits {
                            max_payload_bytes: ed.limits.max_request_bytes,
                            ..CodecLimits::default()
                        },
                    )
                    .map_err(ApiError::from)?
                } else {
                    let mut stamped = ed.engine.document().clone();
                    stamp_document_extension_requirements(&mut stamped, &ed.ext_kind_versions);
                    encode_document_with_limits(
                        &stamped,
                        &CodecLimits {
                            max_payload_bytes: ed.limits.max_request_bytes,
                            ..CodecLimits::default()
                        },
                    )
                    .map_err(ApiError::from)?
                };
                (encoded, ed.engine.state().revision)
            };
            let mut data = String::from("{\"documentJson\":");
            json_escape(&doc_json, &mut data);
            if *include_fingerprint {
                let fp =
                    compute_document_fingerprint(ed.engine.document()).map_err(ApiError::from)?;
                data.push_str(",\"fingerprint\":");
                json_escape(fp.as_str(), &mut data);
            }
            data.push_str(",\"revision\":");
            json_escape(&rev.to_string(), &mut data);
            data.push('}');
            Ok((
                RequestResult::Ok { data_json: data },
                Vec::new(),
                SliceFlags::default(),
            ))
        }
        ProtocolRequest::Command { command } => match ed.engine.dispatch_command(command.clone()) {
            Ok(cs) => finalize_mutation_events(ed, &cs, "{\"applied\":true}".to_owned()),
            Err(err) if is_not_applicable_editor_error(&err) => Ok((
                RequestResult::NotApplicable {
                    reason: err.to_string(),
                },
                Vec::new(),
                SliceFlags::default(),
            )),
            Err(err) => Ok((
                RequestResult::Rejected {
                    error: ApiError::from(err),
                },
                Vec::new(),
                SliceFlags::default(),
            )),
        },
        ProtocolRequest::Intent {
            intent,
            unit_override,
        } => {
            let resolved_intent = match convert_intent_units(
                intent.clone(),
                unit_override.as_ref(),
                ed.engine.document(),
            ) {
                Ok(i) => i,
                Err(conv_err) => {
                    return Ok((
                        RequestResult::Rejected { error: conv_err },
                        Vec::new(),
                        SliceFlags::default(),
                    ))
                }
            };
            let is_insert_text = matches!(&resolved_intent, InputIntent::InsertText { .. });
            match ed.engine.dispatch_intent(resolved_intent) {
                Ok(mut cs) => {
                    if is_insert_text && ed.enable_input_rules {
                        if let (Some(host), Some(slot)) = (&ed.ext_host, &ed.ext_staged_slot) {
                            if let Some((_rule_id, rule_plan)) =
                                host.match_input_rules(ed.engine.state())
                            {
                                if let Ok(rule_cs) = ed
                                    .engine
                                    .dispatch_command(slot.stage_into_command(rule_plan))
                                {
                                    cs = rule_cs;
                                }
                            }
                        }
                    }
                    run_post_commit_ext_hooks_in_proc(ed, None, cs.selection_changed);
                    finalize_mutation_events(ed, &cs, "{\"applied\":true}".to_owned())
                }
                Err(err) if is_not_applicable_editor_error(&err) => Ok((
                    RequestResult::NotApplicable {
                        reason: err.to_string(),
                    },
                    Vec::new(),
                    SliceFlags::default(),
                )),
                Err(err) => Ok((
                    RequestResult::Rejected {
                        error: ApiError::from(err),
                    },
                    Vec::new(),
                    SliceFlags::default(),
                )),
            }
        }
        ProtocolRequest::SetSelection {
            selection,
            normalize_grapheme,
        } => {
            let sel = match convert_wire_selection(selection, ed.engine.document()) {
                Ok(s) => s,
                Err(err) => {
                    return Ok((
                        RequestResult::Rejected { error: err },
                        Vec::new(),
                        SliceFlags::default(),
                    ))
                }
            };
            let res = if *normalize_grapheme {
                ed.engine
                    .set_selection_normalized(sel, SnapDirection::Backward)
            } else {
                ed.engine.set_selection(sel)
            };
            match res {
                Ok(cs) => finalize_mutation_events(ed, &cs, "{\"applied\":true}".to_owned()),
                Err(err) => Ok((
                    RequestResult::Rejected {
                        error: ApiError::from(err),
                    },
                    Vec::new(),
                    SliceFlags::default(),
                )),
            }
        }
        ProtocolRequest::Group { requests } => {
            if requests.is_empty() {
                return Ok((
                    RequestResult::Ok {
                        data_json: "{\"appliedCount\":0}".to_owned(),
                    },
                    Vec::new(),
                    SliceFlags::default(),
                ));
            }
            // Capture full pre-group checkpoint (`§7.8` Gap G-01) so ANY failure inside `group`
            // rolls back 100% of document, selection, history, anchors, ID generator, and events!
            let cp = ed.engine.capture_checkpoint();
            let render_before = ed.render_session.current_epoch();
            let events_before = ed.events.clone();
            let recovery_before = ed.recovery.clone();

            let mut group_events = Vec::new();
            let mut group_flags = SliceFlags::default();
            for sub in requests {
                if matches!(sub, ProtocolRequest::Group { .. }) {
                    ed.engine.restore_checkpoint(cp);
                    ed.events = events_before;
                    ed.recovery = recovery_before;
                    let _ = reset_render_if_needed(ed, render_before);
                    return Ok((
                        RequestResult::Rejected {
                            error: ApiError::invalid_arg(
                                "nested group inside group is not permitted",
                            ),
                        },
                        Vec::new(),
                        SliceFlags::default(),
                    ));
                }
                let (sub_res, mut sub_evs, sub_flags) = execute_locked_request(ed, handle, sub)?;
                match sub_res {
                    RequestResult::Ok { .. } => {
                        group_events.append(&mut sub_evs);
                        group_flags.merge_assign(sub_flags);
                    }
                    RequestResult::NotApplicable { reason } => {
                        ed.engine.restore_checkpoint(cp);
                        ed.events = events_before;
                        ed.recovery = recovery_before;
                        let _ = reset_render_if_needed(ed, render_before);
                        return Ok((
                            RequestResult::Rejected {
                                error: ApiError::invalid_arg(format!(
                                    "group step not applicable: {reason}"
                                )),
                            },
                            Vec::new(),
                            SliceFlags::default(),
                        ));
                    }
                    RequestResult::Rejected { error } | RequestResult::Error { error } => {
                        ed.engine.restore_checkpoint(cp);
                        ed.events = events_before;
                        ed.recovery = recovery_before;
                        let _ = reset_render_if_needed(ed, render_before);
                        return Ok((
                            RequestResult::Rejected { error },
                            Vec::new(),
                            SliceFlags::default(),
                        ));
                    }
                    RequestResult::Skipped => {}
                }
            }
            let data = format!("{{\"appliedCount\":{}}}", requests.len());
            Ok((
                RequestResult::Ok { data_json: data },
                group_events,
                group_flags,
            ))
        }
        ProtocolRequest::QueryCapabilities { commands } => {
            let caps = ed.engine.capabilities();
            let data = encode_capabilities_json(&caps, ed.engine.state(), commands);
            Ok((
                RequestResult::Ok { data_json: data },
                Vec::new(),
                SliceFlags::default(),
            ))
        }
        ProtocolRequest::QueryState { slices } => {
            let data = encode_queried_state(ed, slices);
            Ok((
                RequestResult::Ok { data_json: data },
                Vec::new(),
                SliceFlags::default(),
            ))
        }
        ProtocolRequest::QuerySnapshot => {
            let reset_upd = reset_render_session_from_engine(ed)?;
            let snap_json = encode_reset_update_canonical(&reset_upd);
            let rev = ed.engine.state().revision;
            let ev = ed
                .events
                .begin_next_epoch_with_snapshot(rev, snap_json.clone());
            Ok((
                RequestResult::Ok {
                    data_json: snap_json,
                },
                vec![ev],
                SliceFlags::all_true(),
            ))
        }
        ProtocolRequest::SetMode { mode } => {
            let prev_mode = ed.engine.mode();
            let prev_comp = ed.engine.state().has_active_composition();
            ed.engine.set_mode(*mode);
            let mode_changed = prev_mode != *mode;
            if !mode_changed {
                return Ok((
                    RequestResult::Ok {
                        data_json: "{\"modeChanged\":false}".to_owned(),
                    },
                    Vec::new(),
                    SliceFlags::default(),
                ));
            }
            let cs = ChangeSet {
                revision: ed.engine.state().revision,
                composition_changed: prev_comp && *mode == EditorMode::ReadOnly,
                ..ChangeSet::default()
            };
            let (_, mut evs, mut flags) =
                finalize_mutation_events(ed, &cs, "{\"modeChanged\":true}".to_owned())?;
            flags.mode = true;
            flags.capabilities = true;
            let slice_ev = ed.events.emit_in_current_epoch(
                ed.engine.state().revision,
                BoundaryEventKind::SliceUpdate,
                format!(
                    "{{\"mode\":{}}}",
                    if *mode == EditorMode::Editable {
                        "\"editable\""
                    } else {
                        "\"readOnly\""
                    }
                ),
            );
            evs.push(slice_ev);
            Ok((
                RequestResult::Ok {
                    data_json: "{\"modeChanged\":true}".to_owned(),
                },
                evs,
                flags,
            ))
        }
        ProtocolRequest::SetHostInfo { timestamp_ms } => {
            if let Err(err) = ed.clock.advance_to(*timestamp_ms) {
                return Ok((
                    RequestResult::Rejected { error: err },
                    Vec::new(),
                    SliceFlags::default(),
                ));
            }
            Ok((
                RequestResult::Ok {
                    data_json: format!("{{\"timestampMs\":\"{timestamp_ms}\"}}"),
                },
                Vec::new(),
                SliceFlags::default(),
            ))
        }
        ProtocolRequest::Cancel { token_id } => {
            let cancelled = ed.cancellations.cancel(token_id);
            Ok((
                RequestResult::Ok {
                    data_json: format!("{{\"cancelled\":{cancelled}}}"),
                },
                Vec::new(),
                SliceFlags::default(),
            ))
        }
        ProtocolRequest::FaultInject { target } => execute_fault_inject(ed, *target),
        ProtocolRequest::MoveCaretLayout { .. } => Err(ApiError::invalid_arg(
            "MoveCaretLayout inside group is unsupported",
        )),
        ProtocolRequest::RegisterExtension {
            manifest_json,
            activate,
        } => execute_register_extension_locked(ed, manifest_json, *activate),
        ProtocolRequest::ActivateExtension { extension_id } => {
            ensure_ext_host_initialized(ed)?;
            let host = ed
                .ext_host
                .as_mut()
                .ok_or_else(|| ApiError::invalid_arg("extension host missing"))?;
            if host.resolved_order().is_empty() {
                if let Err(d) = host.resolve() {
                    return Ok((
                        RequestResult::Rejected {
                            error: ext_diag_to_api_error(&d),
                        },
                        Vec::new(),
                        SliceFlags::default(),
                    ));
                }
            }
            match host.activate(extension_id) {
                Ok(()) => Ok((
                    RequestResult::Ok {
                        data_json: format!(
                            "{{\"extensionId\":\"{extension_id}\",\"state\":\"active\"}}"
                        ),
                    },
                    Vec::new(),
                    SliceFlags {
                        capabilities: true,
                        ..SliceFlags::default()
                    },
                )),
                Err(d) => Ok((
                    RequestResult::Rejected {
                        error: ext_diag_to_api_error(&d),
                    },
                    Vec::new(),
                    SliceFlags::default(),
                )),
            }
        }
        ProtocolRequest::DeactivateExtension { extension_id } => {
            let Some(host) = ed.ext_host.as_mut() else {
                return Ok((
                    RequestResult::Rejected {
                        error: ApiError::new(codes::EXT_015, "extension is not registered"),
                    },
                    Vec::new(),
                    SliceFlags::default(),
                ));
            };
            match host.deactivate(extension_id) {
                Ok(()) => Ok((
                    RequestResult::Ok {
                        data_json: format!(
                            "{{\"extensionId\":\"{extension_id}\",\"state\":\"inactive\"}}"
                        ),
                    },
                    Vec::new(),
                    SliceFlags {
                        capabilities: true,
                        ..SliceFlags::default()
                    },
                )),
                Err(d) => Ok((
                    RequestResult::Rejected {
                        error: ext_diag_to_api_error(&d),
                    },
                    Vec::new(),
                    SliceFlags::default(),
                )),
            }
        }
        ProtocolRequest::DisposeExtension { extension_id } => {
            let Some(host) = ed.ext_host.as_mut() else {
                return Ok((
                    RequestResult::Rejected {
                        error: ApiError::new(codes::EXT_022, "extension is not registered"),
                    },
                    Vec::new(),
                    SliceFlags::default(),
                ));
            };
            match host.dispose(extension_id) {
                Ok(()) => Ok((
                    RequestResult::Ok {
                        data_json: format!(
                            "{{\"extensionId\":\"{extension_id}\",\"state\":\"disposed\"}}"
                        ),
                    },
                    Vec::new(),
                    SliceFlags {
                        capabilities: true,
                        ..SliceFlags::default()
                    },
                )),
                Err(d) => Ok((
                    RequestResult::Rejected {
                        error: ext_diag_to_api_error(&d),
                    },
                    Vec::new(),
                    SliceFlags::default(),
                )),
            }
        }
        ProtocolRequest::ReenableExtension { extension_id } => {
            let Some(host) = ed.ext_host.as_mut() else {
                return Ok((
                    RequestResult::Rejected {
                        error: ApiError::new(codes::EXT_015, "extension is not registered"),
                    },
                    Vec::new(),
                    SliceFlags::default(),
                ));
            };
            match host.reenable_quarantined(extension_id) {
                Ok(()) => Ok((
                    RequestResult::Ok {
                        data_json: format!(
                            "{{\"extensionId\":\"{extension_id}\",\"state\":\"active\"}}"
                        ),
                    },
                    Vec::new(),
                    SliceFlags {
                        capabilities: true,
                        ..SliceFlags::default()
                    },
                )),
                Err(d) => Ok((
                    RequestResult::Rejected {
                        error: ext_diag_to_api_error(&d),
                    },
                    Vec::new(),
                    SliceFlags::default(),
                )),
            }
        }
        ProtocolRequest::ExecuteExtensionCommand { command_id, args } => {
            execute_ext_command_locked_in_group(ed, command_id, args)
        }
        ProtocolRequest::QueryExtensions => {
            let data = encode_query_extensions_canonical(
                ed.ext_host.as_ref(),
                ed.ext_assembled_meta.as_ref(),
            );
            Ok((
                RequestResult::Ok { data_json: data },
                Vec::new(),
                SliceFlags::default(),
            ))
        }
        ProtocolRequest::QueryUiItems => {
            let items = match ed.ext_host.as_mut() {
                Some(host) => host.query_ui_items(ed.engine.state()),
                None => Vec::new(),
            };
            Ok((
                RequestResult::Ok {
                    data_json: encode_ui_items_canonical(&items),
                },
                Vec::new(),
                SliceFlags::default(),
            ))
        }
        ProtocolRequest::ResolveKeymap { strokes, platform } => {
            let matched = ed
                .ext_host
                .as_ref()
                .and_then(|h| h.resolve_keymap(strokes, *platform, ed.engine.state()));
            let mut data = String::from("{\"commandId\":");
            match matched {
                Some(cmd_id) => json_escape(&cmd_id, &mut data),
                None => data.push_str("null"),
            }
            data.push('}');
            Ok((
                RequestResult::Ok { data_json: data },
                Vec::new(),
                SliceFlags::default(),
            ))
        }
    }
}

fn resolve_handler_port_for_manifest(
    manifest: &ExtensionManifest,
    services: &HostServices,
    max_cb_bytes: usize,
) -> Option<Arc<dyn HandlerPort>> {
    if let Some(reg) = &services.rust_extension_ports {
        if let Some(p) = reg.get_port(&manifest.id) {
            return Some(p);
        }
    }
    if let Some(ext_svc) = &services.extensions {
        if let Some(identity) = ext_svc.handler_identity(&manifest.id) {
            return Some(Arc::new(WireExtensionHandlerPort::new(
                manifest.id.clone(),
                identity,
                Arc::clone(ext_svc),
                max_cb_bytes,
            )));
        }
    }
    #[cfg(any(test, feature = "testing"))]
    {
        if services.use_standard_test_handler_pack && !manifest.handlers.is_empty() {
            return Some(Arc::new(
                ravz_extension::testing::StandardTestHandlerPack::default(),
            ));
        }
    }
    None
}

fn ensure_ext_host_initialized(ed: &mut ManagedEditor) -> Result<(), ApiError> {
    if ed.ext_host.is_some() {
        return Ok(());
    }
    let mut host = ExtensionHost::new(ExtensionHostConfig::default());
    host.seal_schema();
    let (bridge, slot) = host.build_editor_extension_bridge();
    let doc = ed.engine.document().clone();
    let sel = ed.engine.state().selection.clone();
    let mode = ed.engine.mode();
    let ed_cfg = EditorConfig {
        enable_input_rules: ed.enable_input_rules,
        ..EditorConfig::default()
    };
    let mut upgraded = EditorEngine::new_with_extensions(
        doc,
        BlockRegistry::with_builtins(),
        vec![bridge],
        SeededIdGenerator::new(99, 1),
        ed.clock.clone(),
        ed_cfg,
    )?;
    let _ = upgraded.set_selection(sel);
    if mode == EditorMode::ReadOnly {
        upgraded.set_mode(EditorMode::ReadOnly);
    }
    ed.engine = upgraded;
    ed.ext_staged_slot = Some(slot);
    ed.ext_host = Some(host);
    Ok(())
}

fn execute_register_extension_locked(
    ed: &mut ManagedEditor,
    manifest_json: &str,
    activate: bool,
) -> Result<(RequestResult, Vec<BoundaryEvent>, SliceFlags), ApiError> {
    ensure_ext_host_initialized(ed)?;
    let parsed = match ExtensionManifest::parse_json(manifest_json, &ExtensionLimits::default()) {
        Ok(m) => m,
        Err(d) => {
            if let Some(h) = ed.ext_host.as_mut() {
                h.push_diagnostic(d.clone());
            }
            return Ok((
                RequestResult::Rejected {
                    error: ext_diag_to_api_error(&d),
                },
                Vec::new(),
                SliceFlags::default(),
            ));
        }
    };
    let port = resolve_handler_port_for_manifest(
        &parsed,
        &ed.services,
        ed.limits.max_callback_result_bytes,
    );
    let host = ed
        .ext_host
        .as_mut()
        .ok_or_else(|| ApiError::invalid_arg("extension host missing"))?;
    let handle = match host.register_manifest(parsed, port) {
        Ok(h) => h,
        Err(d) => {
            return Ok((
                RequestResult::Rejected {
                    error: ext_diag_to_api_error(&d),
                },
                Vec::new(),
                SliceFlags::default(),
            ))
        }
    };
    if activate {
        if let Err(d) = host.resolve() {
            return Ok((
                RequestResult::Rejected {
                    error: ext_diag_to_api_error(&d),
                },
                Vec::new(),
                SliceFlags::default(),
            ));
        }
        let cur_state = host
            .statuses()
            .into_iter()
            .find(|s| s.id == handle.id)
            .map(|s| s.state);
        if matches!(
            cur_state,
            Some(
                ravz_extension::LifecycleState::Resolved | ravz_extension::LifecycleState::Inactive
            )
        ) {
            if let Err(d) = host.activate(&handle.id) {
                return Ok((
                    RequestResult::Rejected {
                        error: ext_diag_to_api_error(&d),
                    },
                    Vec::new(),
                    SliceFlags::default(),
                ));
            }
        }
    }
    let state_str = host
        .statuses()
        .into_iter()
        .find(|s| s.id == handle.id)
        .map_or("registered", |s| s.state.as_str());
    let mut data = String::from("{\"contentHash\":");
    json_escape(&handle.content_hash, &mut data);
    data.push_str(",\"extensionId\":");
    json_escape(&handle.id, &mut data);
    data.push_str(",\"state\":");
    json_escape(state_str, &mut data);
    data.push('}');
    Ok((
        RequestResult::Ok { data_json: data },
        Vec::new(),
        SliceFlags {
            capabilities: true,
            ..SliceFlags::default()
        },
    ))
}

fn execute_ext_command_unlocked(
    slot: &Arc<EditorSlot<ManagedEditor>>,
    handle: HandleId,
    command_id: &str,
    args: &PropertyMap,
) -> Result<(RequestResult, Vec<BoundaryEvent>, SliceFlags), ApiError> {
    enum ExtSlotStep {
        Done((RequestResult, Vec<BoundaryEvent>, SliceFlags)),
        Rejected(ApiError),
        Error(ApiError),
        InvokeUnlocked {
            extension_id: String,
            command_id: String,
            handler_name: String,
            port: Arc<dyn HandlerPort>,
            ctx: ravz_extension::HandlerContext,
        },
    }

    let step = slot.with_locked(|ed| {
        if let Err(state_err) = ed
            .lifecycle
            .check_request_allowed(handle.as_u64(), RequestKindTag::Command)
        {
            return Ok(ExtSlotStep::Error(state_err));
        }
        if ed.events.requires_resync() {
            return Ok(ExtSlotStep::Error(ApiError::new(
                codes::RESYNC_REQUIRED,
                "event stream requires query_snapshot resync before further incremental mutations",
            )));
        }
        let Some(host) = ed.ext_host.as_mut() else {
            return Ok(ExtSlotStep::Rejected(ApiError::new(
                codes::EXT_008,
                format!("unknown extension command '{command_id}'"),
            )));
        };
        match host.prepare_command_execution(
            command_id,
            ed.engine.state(),
            args,
            &mut ed.ext_id_gen,
        ) {
            Ok(PreparedCommandCall::Immediate(immediate)) => Ok(ExtSlotStep::Done(
                apply_ext_command_outcome_locked(ed, immediate)?,
            )),
            Ok(PreparedCommandCall::NeedsHostHandler {
                extension_id,
                command_id,
                handler_name,
                port,
                ctx,
            }) => Ok(ExtSlotStep::InvokeUnlocked {
                extension_id,
                command_id,
                handler_name,
                port,
                ctx,
            }),
            Err(d) => Ok(ExtSlotStep::Rejected(ext_diag_to_api_error(&d))),
        }
    })?;

    match step {
        ExtSlotStep::Done(triple) => Ok(triple),
        ExtSlotStep::Rejected(err) => Ok((
            RequestResult::Rejected { error: err },
            Vec::new(),
            SliceFlags::default(),
        )),
        ExtSlotStep::Error(err) => Ok((
            RequestResult::Error { error: err },
            Vec::new(),
            SliceFlags::default(),
        )),
        ExtSlotStep::InvokeUnlocked {
            extension_id,
            command_id,
            handler_name,
            port,
            ctx,
        } => {
            // Invoke host handler with ZERO locks held (`BND-007`). Re-entrant calls into `slot`
            // immediately receive `REENTRANT_CALL` (`BND-008`) -> translated to `EXT-016`!
            let call_res = slot.invoke_unlocked_callback(|| {
                let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    port.invoke_command(&handler_name, &ctx)
                }))
                .map_err(|_| ());
                Ok(caught)
            })?;

            slot.with_locked(|ed| {
                let host = ed
                    .ext_host
                    .as_mut()
                    .ok_or_else(|| ApiError::invalid_arg("extension host missing"))?;
                match host.finish_handler_command(
                    &extension_id,
                    &command_id,
                    call_res,
                    ed.engine.state(),
                    &mut ed.ext_id_gen,
                ) {
                    Ok(outcome) => apply_ext_command_outcome_locked(ed, outcome),
                    Err(d) => Ok((
                        RequestResult::Rejected {
                            error: ext_diag_to_api_error(&d),
                        },
                        Vec::new(),
                        SliceFlags::default(),
                    )),
                }
            })
        }
    }
}

fn execute_ext_command_locked_in_group(
    ed: &mut ManagedEditor,
    command_id: &str,
    args: &PropertyMap,
) -> Result<(RequestResult, Vec<BoundaryEvent>, SliceFlags), ApiError> {
    let Some(host) = ed.ext_host.as_mut() else {
        return Ok((
            RequestResult::Rejected {
                error: ApiError::new(
                    codes::EXT_008,
                    format!("unknown extension command '{command_id}'"),
                ),
            },
            Vec::new(),
            SliceFlags::default(),
        ));
    };
    match host.plan_or_invoke_command(command_id, ed.engine.state(), args, &mut ed.ext_id_gen) {
        Ok(outcome) => apply_ext_command_outcome_locked(ed, outcome),
        Err(d) => Ok((
            RequestResult::Rejected {
                error: ext_diag_to_api_error(&d),
            },
            Vec::new(),
            SliceFlags::default(),
        )),
    }
}

fn apply_ext_command_outcome_locked(
    ed: &mut ManagedEditor,
    outcome: ExtCommandRunOutcome,
) -> Result<(RequestResult, Vec<BoundaryEvent>, SliceFlags), ApiError> {
    match outcome {
        ExtCommandRunOutcome::NotApplicable => Ok((
            RequestResult::NotApplicable {
                reason: "extension command preconditions not met".to_owned(),
            },
            Vec::new(),
            SliceFlags::default(),
        )),
        ExtCommandRunOutcome::Rejected {
            extension_id,
            reason_code,
            message,
        } => Ok((
            RequestResult::Rejected {
                error: ApiError::new(codes::EXT_013, message)
                    .with_ctx("extension", extension_id)
                    .with_ctx("reasonCode", reason_code),
            },
            Vec::new(),
            SliceFlags::default(),
        )),
        ExtCommandRunOutcome::BuiltinCommand(cmd) => match ed.engine.dispatch_command(cmd) {
            Ok(cs) => {
                run_post_commit_ext_hooks_in_proc(
                    ed,
                    Some("ravz.builtins".to_owned()),
                    cs.selection_changed,
                );
                finalize_mutation_events(ed, &cs, "{\"applied\":true}".to_owned())
            }
            Err(err) if is_not_applicable_editor_error(&err) => Ok((
                RequestResult::NotApplicable {
                    reason: err.to_string(),
                },
                Vec::new(),
                SliceFlags::default(),
            )),
            Err(err) => Ok((
                RequestResult::Rejected {
                    error: ApiError::from(err),
                },
                Vec::new(),
                SliceFlags::default(),
            )),
        },
        ExtCommandRunOutcome::Plan { extension_id, plan } => {
            let slot = ed
                .ext_staged_slot
                .as_ref()
                .ok_or_else(|| ApiError::invalid_arg("extension staged slot missing"))?;
            let staged_cmd = slot.stage_into_command(plan);
            match ed.engine.dispatch_command(staged_cmd) {
                Ok(cs) => {
                    run_post_commit_ext_hooks_in_proc(ed, Some(extension_id), cs.selection_changed);
                    finalize_mutation_events(ed, &cs, "{\"applied\":true}".to_owned())
                }
                Err(err) => Ok((
                    RequestResult::Rejected {
                        error: ApiError::from(err),
                    },
                    Vec::new(),
                    SliceFlags::default(),
                )),
            }
        }
    }
}

fn run_post_commit_ext_hooks_in_proc(
    ed: &mut ManagedEditor,
    origin_extension: Option<String>,
    selection_changed: bool,
) {
    let Some(host) = ed.ext_host.as_mut() else {
        return;
    };
    if !host.has_post_commit_hooks() {
        return;
    }
    let ev_view = CommitEventView {
        revision: ed.engine.state().revision,
        origin_extension,
        touched_block_count: 1,
        selection_changed,
    };
    host.notify_commit_observers(&ev_view);
    let decs = host.collect_decorations(ed.engine.document());
    if !decs.is_empty() {
        let dec_set = ed.engine.decorations_mut();
        for d in decs {
            dec_set.insert(d);
        }
    }
}

fn execute_fault_inject(
    ed: &mut ManagedEditor,
    target: FaultTargetWire,
) -> Result<(RequestResult, Vec<BoundaryEvent>, SliceFlags), ApiError> {
    #[cfg(not(any(test, feature = "testing")))]
    {
        let _ = (ed, target);
        Ok((
            RequestResult::Rejected {
                error: ApiError::new(
                    codes::UNSUPPORTED_CAPABILITY,
                    "fault_inject is excluded from release builds",
                ),
            },
            Vec::new(),
            SliceFlags::default(),
        ))
    }
    #[cfg(any(test, feature = "testing"))]
    {
        match target {
            FaultTargetWire::PanicInRequest => {
                #[allow(clippy::panic)]
                {
                    panic!("injected request-execution panic (BND-011)");
                }
            }
            FaultTargetWire::PanicMidRenderUpdate => {
                if !ed.recovery.has_materialized() {
                    materialize_recovery_cache_now(ed)?;
                }
                ed.render_session.arm_fault_injection_mid_update();
                let cs = ed
                    .engine
                    .dispatch_command(ravz_editor::Command::InsertText {
                        text: "!".to_owned(),
                    })
                    .map_err(ApiError::from)?;
                finalize_mutation_events(ed, &cs, "{\"armed\":true}".to_owned())
            }
            FaultTargetWire::ForceInternalError => {
                if !ed.recovery.has_materialized() {
                    let _ = materialize_recovery_cache_now(ed);
                }
                let err = ApiError::new(
                    codes::INTERNAL_RENDER_INVARIANT,
                    "injected unrecoverable internal error",
                );
                ed.lifecycle = LifecycleState::Faulted {
                    code: codes::INTERNAL_RENDER_INVARIANT,
                    reason: err.message.clone(),
                };
                Ok((
                    RequestResult::Error { error: err },
                    Vec::new(),
                    SliceFlags::default(),
                ))
            }
            FaultTargetWire::TriggerHostCallbackCheck => Ok((
                RequestResult::Ok {
                    data_json: "{}".to_owned(),
                },
                Vec::new(),
                SliceFlags::default(),
            )),
        }
    }
}

fn reset_render_if_needed(
    ed: &mut ManagedEditor,
    prev_epoch: Option<ravz_render::RenderEpoch>,
) -> Result<(), ApiError> {
    if ed.render_session.current_epoch() != prev_epoch {
        let _ = reset_render_session_from_engine(ed)?;
    }
    Ok(())
}

fn reset_render_session_from_engine(
    ed: &mut ManagedEditor,
) -> Result<ravz_render::ResetUpdate, ApiError> {
    let r_input = RenderInput {
        doc: ed.engine.document(),
        schema: &ed.engine.state().registry,
        views: &ed.views,
        selection: &ed.engine.state().selection,
        editor_mode: ed.engine.mode(),
        composition: ed.engine.state().composition.as_ref(),
        decorations: &ed.engine.state().decorations,
        theme_mode: ed.theme_mode,
        toggle_states: None,
        unknown_marks: None,
        cancel: None,
    };
    ed.render_session.reset(&r_input).map_err(ApiError::from)
}

fn materialize_recovery_cache_now(ed: &mut ManagedEditor) -> Result<(), ApiError> {
    let rev = ed.recovery.last_committed_revision();
    let encoded = if ed.ext_kind_versions.is_empty() {
        encode_document_with_limits(
            ed.engine.document(),
            &CodecLimits {
                max_payload_bytes: ed.limits.max_request_bytes,
                ..CodecLimits::default()
            },
        )
        .map_err(ApiError::from)?
    } else {
        let mut stamped = ed.engine.document().clone();
        stamp_document_extension_requirements(&mut stamped, &ed.ext_kind_versions);
        encode_document_with_limits(
            &stamped,
            &CodecLimits {
                max_payload_bytes: ed.limits.max_request_bytes,
                ..CodecLimits::default()
            },
        )
        .map_err(ApiError::from)?
    };
    ed.recovery.store_materialized(encoded, rev);
    Ok(())
}

fn finalize_mutation_events(
    ed: &mut ManagedEditor,
    cs: &ChangeSet,
    ok_data_json: String,
) -> Result<(RequestResult, Vec<BoundaryEvent>, SliceFlags), ApiError> {
    let upd = {
        let r_input = RenderInput {
            doc: ed.engine.document(),
            schema: &ed.engine.state().registry,
            views: &ed.views,
            selection: &ed.engine.state().selection,
            editor_mode: ed.engine.mode(),
            composition: ed.engine.state().composition.as_ref(),
            decorations: &ed.engine.state().decorations,
            theme_mode: ed.theme_mode,
            toggle_states: None,
            unknown_marks: None,
            cancel: None,
        };
        ed.render_session
            .update(&r_input, &[cs])
            .map_err(ApiError::from)?
    };

    let doc_mutated = !cs.inserted_blocks.is_empty()
        || !cs.updated_blocks.is_empty()
        || !cs.deleted_blocks.is_empty()
        || !cs.moved_blocks.is_empty()
        || cs.metadata_changed;
    if doc_mutated {
        ed.recovery.mark_committed(cs.revision);
    }

    let mut out_events = Vec::new();
    match &upd.body {
        ravz_render::UpdateBody::Reset { reason, tree, .. } => {
            let reset_view = ravz_render::ResetUpdate {
                to_epoch: upd.to_epoch,
                reason: *reason,
                tree: tree.clone(),
                decorations: ed
                    .render_session
                    .current_decorations()
                    .cloned()
                    .unwrap_or_default(),
                selection: upd
                    .selection
                    .clone()
                    .unwrap_or(ravz_render::SelectionView::None),
                signals: upd.signals.clone(),
            };
            let payload_json = encode_reset_update_canonical(&reset_view);
            out_events.push(
                ed.events
                    .begin_next_epoch_with_snapshot(cs.revision, payload_json),
            );
        }
        ravz_render::UpdateBody::Incremental { .. } => {
            let payload_json = encode_update_canonical(&upd);
            out_events.push(ed.events.emit_in_current_epoch(
                cs.revision,
                BoundaryEventKind::Patch,
                payload_json,
            ));
        }
    }

    let flags = SliceFlags {
        selection: cs.selection_changed || doc_mutated,
        mode: false,
        capabilities: cs.selection_changed
            || cs.active_marks_changed
            || cs.history_changed
            || cs.composition_changed
            || doc_mutated,
        metadata: cs.metadata_changed,
        composition: cs.composition_changed,
        history: cs.history_changed,
    };

    Ok((
        RequestResult::Ok {
            data_json: ok_data_json,
        },
        out_events,
        flags,
    ))
}

fn decode_initial_doc(
    doc_json: &str,
    mode: LoadModeWire,
    registry: &BlockRegistry,
    limits: &BoundaryLimits,
    cancel: Option<&Arc<ravz_doc::AtomicCancellationToken>>,
) -> Result<(Document, usize, usize), ApiError> {
    if doc_json.len() > limits.max_request_bytes {
        return Err(ApiError::limit_exceeded(
            "maxRequestBytes",
            limits.max_request_bytes,
            doc_json.len(),
        ));
    }
    if let Some(tok) = cancel {
        if tok.is_cancelled() {
            return Err(ApiError::new(codes::CANCELLED, "document load cancelled"));
        }
    }
    let doc_limits = ravz_doc::Limits {
        max_document_bytes: limits.max_request_bytes,
        max_json_depth: limits.max_payload_depth,
        ..ravz_doc::Limits::default()
    };
    match mode {
        LoadModeWire::Strict => {
            let migrations = ravz_doc::MigrationPipeline::new();
            let doc = decode_document_with_limits_and_cancel(
                doc_json,
                registry,
                &doc_limits,
                &migrations,
                cancel.map(|t| t.as_ref() as &dyn ravz_doc::CancellationHook),
            )
            .map_err(ApiError::from)?;
            Ok((doc, 0, 0))
        }
        LoadModeWire::Recover => {
            let report = decode_document_with_mode(doc_json, registry, LoadMode::Recovering)
                .map_err(ApiError::from)?;
            Ok((
                report.document,
                report.diagnostics.len(),
                report.quarantined.len(),
            ))
        }
    }
}

fn convert_wire_offset_to_utf8(
    doc: &Document,
    block_id: ravz_doc::BlockId,
    off: WireOffset,
) -> Result<usize, ApiError> {
    let block = doc
        .block(block_id)
        .ok_or_else(|| ApiError::new(codes::ID_NOT_FOUND, format!("missing block {block_id}")))?;
    match off.unit {
        WireUnit::Canonical | WireUnit::Utf8 => {
            let u8_pos = off.value as usize;
            block
                .content
                .ensure_valid_boundary(u8_pos)
                .map_err(ApiError::from)?;
            Ok(u8_pos)
        }
        WireUnit::Utf16 => block
            .content
            .utf16_to_utf8(off.value as usize)
            .map_err(ApiError::from),
        WireUnit::Scalar => {
            let plain = block.content.to_plain_text();
            let u8_off = ravz_doc::scalar_to_utf8(&plain, ravz_doc::ScalarOffset::new(off.value))
                .map_err(ApiError::from)?;
            Ok(u8_off.as_usize())
        }
    }
}

fn convert_wire_offset_to_utf16(
    doc: &Document,
    block_id: ravz_doc::BlockId,
    off: WireOffset,
) -> Result<usize, ApiError> {
    let u8_pos = convert_wire_offset_to_utf8(doc, block_id, off)?;
    let block = doc
        .block(block_id)
        .ok_or_else(|| ApiError::new(codes::ID_NOT_FOUND, format!("missing block {block_id}")))?;
    let plain = block.content.to_plain_text();
    let u8_typed = ravz_doc::Utf8Offset::from_usize(u8_pos).map_err(ApiError::from)?;
    let u16_off = ravz_doc::utf8_to_utf16(&plain, u8_typed).map_err(ApiError::from)?;
    Ok(u16_off.as_u32() as usize)
}

fn convert_wire_selection(sel: &WireSelection, doc: &Document) -> Result<Selection, ApiError> {
    match sel {
        WireSelection::None => Ok(Selection::None),
        WireSelection::Collapsed(p) => {
            let u8_off = convert_wire_offset_to_utf8(doc, p.block_id, p.offset)?;
            Ok(Selection::Collapsed(TextPosition::new(p.block_id, u8_off)))
        }
        WireSelection::Range { anchor, focus } => {
            let a_u8 = convert_wire_offset_to_utf8(doc, anchor.block_id, anchor.offset)?;
            let f_u8 = convert_wire_offset_to_utf8(doc, focus.block_id, focus.offset)?;
            Ok(Selection::TextRange {
                anchor: TextPosition::new(anchor.block_id, a_u8),
                focus: TextPosition::new(focus.block_id, f_u8),
                direction: SelectionDirection::Forward,
            })
        }
        WireSelection::Blocks(ids) => Ok(Selection::Block(ids.clone())),
    }
}

fn convert_intent_units(
    intent: InputIntent,
    unit_override: Option<&(WirePosition, Option<WireOffset>)>,
    doc: &Document,
) -> Result<InputIntent, ApiError> {
    let Some((start_pos, maybe_end)) = unit_override else {
        return Ok(intent);
    };
    match intent {
        InputIntent::ReplaceRange { block_id, text, .. } => {
            let end_off = maybe_end.unwrap_or(start_pos.offset);
            let start_utf16 = convert_wire_offset_to_utf16(doc, block_id, start_pos.offset)?;
            let end_utf16 = convert_wire_offset_to_utf16(doc, block_id, end_off)?;
            Ok(InputIntent::ReplaceRange {
                block_id,
                start_utf16,
                end_utf16,
                text,
            })
        }
        InputIntent::StartComposition { block_id, .. } => {
            let offset_utf16 = convert_wire_offset_to_utf16(doc, block_id, start_pos.offset)?;
            Ok(InputIntent::StartComposition {
                block_id,
                offset_utf16,
            })
        }
        other => Ok(other),
    }
}

fn capture_slices(
    engine: &mut EditorEngine<SeededIdGenerator, MonotonicHostClock>,
    render_session: &RenderSession,
    flags: SliceFlags,
) -> StateSlices {
    let mut slices = StateSlices::default();
    if flags.selection {
        if let Some(sel_view) = render_session.current_selection() {
            let mut s = String::new();
            encode_selection_view_json(&mut s, sel_view, render_session.config().offset_unit);
            slices.selection_json = Some(s);
        }
    }
    if flags.mode {
        slices.mode = Some(engine.mode());
    }
    if flags.capabilities {
        let caps = engine.capabilities();
        slices.capabilities_json = Some(encode_capabilities_json(&caps, engine.state(), &[]));
    }
    if flags.metadata {
        slices.metadata_props = Some(engine.document().metadata.attributes.clone());
    }
    if flags.composition {
        slices.composition_json = Some(match &engine.state().composition {
            None => "null".to_owned(),
            Some(c) => {
                let mut s = String::from("{\"active\":");
                s.push_str(if c.active { "true" } else { "false" });
                s.push_str(",\"blockId\":");
                json_escape(&c.block_id.as_u128().to_string(), &mut s);
                s.push_str(&format!(
                    ",\"selectionUtf16\":{},\"text\":",
                    c.selection_utf16
                ));
                json_escape(&c.composing_text, &mut s);
                s.push('}');
                s
            }
        });
    }
    if flags.history {
        slices.history_json = Some(format!(
            "{{\"canRedo\":{},\"canUndo\":{},\"redoDepth\":{},\"undoDepth\":{}}}",
            engine.state().history.can_redo(),
            engine.state().history.can_undo(),
            engine.state().history.redo_len(),
            engine.state().history.undo_len()
        ));
    }
    slices
}

fn encode_capabilities_json(
    caps: &Capabilities,
    state: &ravz_editor::EditorState,
    filter: &[String],
) -> String {
    let focus_block_id = match &state.selection {
        Selection::Collapsed(p) => Some(p.block_id),
        Selection::TextRange { focus, .. } => Some(focus.block_id),
        Selection::Block(ids) => ids.first().copied(),
        Selection::None => None,
    };
    let focus_block = focus_block_id.and_then(|id| state.doc.block(id));
    let text_cap = focus_block
        .and_then(|b| state.registry.get(&b.block_type))
        .map(|d| d.text_capability);
    let can_toggle_marks =
        !caps.is_read_only && matches!(text_cap, Some(ravz_doc::TextCapability::RichText));

    let mut out = String::from("{\"activeBlockId\":");
    match focus_block_id {
        Some(bid) => json_escape(&bid.as_u128().to_string(), &mut out),
        None => out.push_str("null"),
    }
    out.push_str(",\"activeBlockType\":");
    match &caps.active_block_type {
        Some(bt) => json_escape(bt.as_str(), &mut out),
        None => out.push_str("null"),
    }
    out.push_str(",\"activeLink\":");
    let active_link = caps.active_marks.iter().find_map(|m| match m {
        ravz_doc::richtext::Mark::Link { href, title } => Some((href.as_str(), title.as_deref())),
        _ => None,
    });
    match active_link {
        Some((href, title)) => {
            out.push_str("{\"href\":");
            json_escape(href, &mut out);
            out.push_str(",\"title\":");
            match title {
                Some(t) => json_escape(t, &mut out),
                None => out.push_str("null"),
            }
            out.push('}');
        }
        None => out.push_str("null"),
    }
    out.push_str(",\"activeMarks\":[");
    for (i, m) in caps.active_marks.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json_escape(m.kind().as_str(), &mut out);
    }
    out.push_str("],\"partialMarks\":[");
    for (i, m) in caps.partial_marks.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json_escape(m.kind().as_str(), &mut out);
    }
    out.push_str(&format!(
        "],\"canIndent\":{},\"canOutdent\":{},\"canRedo\":{},\"canSplit\":{},\"canToggleMarks\":{},\"canUndo\":{},\"headingLevel\":{},\"isComposing\":{}",
        caps.can_indent,
        caps.can_outdent,
        caps.can_redo,
        caps.can_split,
        can_toggle_marks,
        caps.can_undo,
        caps.heading_level.map_or_else(|| "null".to_owned(), |l| l.to_string()),
        caps.is_composing
    ));

    // Table context when focus block is core.table
    out.push_str(",\"tableContext\":");
    if let Some(blk) = focus_block.filter(|b| b.block_type.as_str() == ravz_doc::builtin::TABLE) {
        let cols = match blk.properties.get("columns") {
            Some(ravz_doc::PropertyValue::Int(c)) => *c,
            _ => 0,
        };
        let row_count = match blk.properties.get("rows") {
            Some(ravz_doc::PropertyValue::List(r)) => r.len(),
            _ => 0,
        };
        let has_header = matches!(
            blk.properties.get("has_header_row"),
            Some(ravz_doc::PropertyValue::Bool(true))
        );
        out.push_str("{\"blockId\":");
        json_escape(&blk.id.as_u128().to_string(), &mut out);
        out.push_str(&format!(
            ",\"columns\":{cols},\"hasHeaderRow\":{has_header},\"rows\":{row_count}}}"
        ));
    } else {
        out.push_str("null");
    }

    // Schema feature inventory (driven directly by BlockRegistry; alignment is false on built-in schema)
    let mut block_kinds: Vec<&str> = state
        .registry
        .definitions()
        .map(|(id, _)| id.as_str())
        .collect();
    block_kinds.sort_unstable();
    let has_alignment = state
        .registry
        .definitions()
        .any(|(_, def)| def.validator.default_properties().contains_key("alignment"));
    out.push_str(",\"schemaFeatures\":{\"blockKinds\":[");
    for (i, kind) in block_kinds.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json_escape(kind, &mut out);
    }
    out.push_str(&format!(
        "],\"hasAlignment\":{has_alignment},\"headingLevels\":[1,2,3],\"marks\":[\"bold\",\"italic\",\"underline\",\"strikethrough\",\"code\",\"link\",\"textColor\",\"highlight\"]}}"
    ));

    // Typed refusal reasons for unavailable commands
    out.push_str(",\"refusalReasons\":{");
    let mut refusal_entries: Vec<(&str, &str)> = Vec::new();
    if caps.is_read_only {
        for cmd_name in [
            "ToggleMark",
            "ApplyMark",
            "RemoveMark",
            "ApplyLink",
            "RemoveLink",
            "ChangeBlockType",
            "InsertBlockAfter",
            "IndentBlock",
            "OutdentBlock",
            "Undo",
            "Redo",
        ] {
            refusal_entries.push((cmd_name, "CMD-READ-ONLY"));
        }
    } else {
        if !caps.can_undo {
            refusal_entries.push(("Undo", "HIS-NOTHING-TO-UNDO"));
        }
        if !caps.can_redo {
            refusal_entries.push(("Redo", "HIS-NOTHING-TO-REDO"));
        }
        if !can_toggle_marks {
            let reason = if focus_block.is_none() {
                "SEL-INVALID-BLOCK"
            } else {
                "SCH-TEXT-CAPABILITY"
            };
            refusal_entries.push(("ToggleMark", reason));
            refusal_entries.push(("ApplyMark", reason));
            refusal_entries.push(("RemoveMark", reason));
            refusal_entries.push(("ApplyLink", reason));
            refusal_entries.push(("RemoveLink", reason));
        }
        if !caps.can_indent {
            refusal_entries.push(("IndentBlock", "CMD-CANNOT-EXECUTE"));
        }
        if !caps.can_outdent {
            refusal_entries.push(("OutdentBlock", "CMD-CANNOT-EXECUTE"));
        }
    }
    for (i, (k, v)) in refusal_entries.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json_escape(k, &mut out);
        out.push(':');
        json_escape(v, &mut out);
    }
    out.push('}');

    if !filter.is_empty() {
        out.push_str(",\"commands\":{");
        let mut sorted = filter.to_vec();
        sorted.sort();
        sorted.dedup();
        for (i, name) in sorted.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            json_escape(name, &mut out);
            out.push(':');
            let avail = match name.as_str() {
                "Undo" => caps.can_undo,
                "Redo" => caps.can_redo,
                "ToggleMark" | "ApplyMark" | "RemoveMark" | "ApplyLink" | "RemoveLink" => {
                    can_toggle_marks
                }
                "IndentBlock" => caps.can_indent,
                "OutdentBlock" => caps.can_outdent,
                "SplitBlockAtSelection" => caps.can_split,
                _ => !caps.is_read_only,
            };
            out.push_str(if avail { "true" } else { "false" });
        }
        out.push('}');
    }
    out.push_str(&format!(
        ",\"readOnly\":{},\"todoChecked\":{}}}",
        caps.is_read_only,
        caps.todo_checked.map_or_else(
            || "null".to_owned(),
            |c| if c { "true" } else { "false" }.to_owned()
        )
    ));
    out
}

fn encode_queried_state(ed: &mut ManagedEditor, requested: &[String]) -> String {
    let all = requested.is_empty();
    let wants = |k: &str| all || requested.iter().any(|r| r == k);
    let mut out = String::from("{\"lifecycle\":");
    json_escape(ed.lifecycle.as_str(), &mut out);
    out.push_str(",\"offsetUnit\":");
    json_escape(ed.wire_unit.as_str(), &mut out);
    out.push_str(",\"revision\":");
    json_escape(&ed.engine.state().revision.to_string(), &mut out);
    if wants("mode") {
        out.push_str(",\"mode\":");
        json_escape(
            match ed.engine.mode() {
                EditorMode::Editable => "editable",
                EditorMode::ReadOnly => "readOnly",
            },
            &mut out,
        );
    }
    if wants("selection") {
        if let Some(sel_view) = ed.render_session.current_selection() {
            out.push_str(",\"selection\":");
            encode_selection_view_json(&mut out, sel_view, ed.render_session.config().offset_unit);
        }
    }
    if wants("blockCount") || all {
        out.push_str(&format!(
            ",\"blockCount\":{}",
            ed.engine.document().block_count()
        ));
    }
    if wants("rootIds") || all {
        out.push_str(",\"rootIds\":[");
        for (i, id) in ed
            .engine
            .document()
            .children_of(ParentId::Root)
            .iter()
            .enumerate()
        {
            if i > 0 {
                out.push(',');
            }
            json_escape(&id.as_u128().to_string(), &mut out);
        }
        out.push(']');
    }
    if wants("metadata") {
        out.push_str(",\"metadata\":");
        encode_prop_map_into(&ed.engine.document().metadata.attributes, &mut out);
    }
    if requested.iter().any(|r| r == "selectionSlice") {
        out.push_str(",\"selectionSlice\":");
        match ed.engine.extract_selection_slice() {
            Ok(slice) => {
                let slice_json =
                    ravz_editor::encode_slice_json(&slice, &ed.engine.state().registry)
                        .unwrap_or_default();
                let plain_text = ravz_editor::slice_to_plain_text(&slice);
                out.push_str("{\"isEmpty\":false,\"plainText\":");
                json_escape(&plain_text, &mut out);
                out.push_str(",\"sliceJson\":");
                json_escape(&slice_json, &mut out);
                out.push('}');
            }
            Err(_) => {
                out.push_str("{\"isEmpty\":true,\"plainText\":\"\",\"sliceJson\":\"\"}");
            }
        }
    }
    let _ = CaretAffinity::Downstream;
    let _ = builtin::PARAGRAPH;
    out.push('}');
    out
}
