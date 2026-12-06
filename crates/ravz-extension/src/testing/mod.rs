//! Independent reference oracles (`§8.1`, `§8.4`, `§10`) and the cross-binding Standard Test
//! Handler Pack (`§15.3`) gated behind `#[cfg(any(test, feature = "testing"))]`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, Mutex};

use ravz_doc::kernel::Bias;
use ravz_doc::{codes, BlockTypeId, Code, Document, ParentId, PropertyMap, PropertyValue};
use ravz_editor::plugins::{Decoration, DecorationId, DecorationTarget};

use crate::conflicts::ConflictPolicy;
use crate::handlers::{
    CommitEventView, HandlerCallReturn, HandlerContext, HandlerFault, HandlerOutcome, HandlerPort,
    ProposedOp,
};
use crate::lifecycle::{LifecycleEvent, LifecycleState};
use crate::manifest::ExtensionManifest;
use crate::resolve::ResolvableExtension;

/// Explicit flat `(LifecycleState, LifecycleEvent) -> Result<LifecycleState, Code>`
/// transition oracle (`§8.1`) written independently of `lifecycle::step_lifecycle`.
#[derive(Debug, Default)]
pub struct NaiveLifecycleOracle;

impl NaiveLifecycleOracle {
    pub fn expected_transition(
        state: LifecycleState,
        event: LifecycleEvent,
    ) -> Result<LifecycleState, Code> {
        use LifecycleEvent as E;
        use LifecycleState as S;

        let table: &[(S, E, S)] = &[
            // Dispose from any state -> Disposed (including idempotent Disposed -> Disposed)
            (S::Registered, E::Dispose, S::Disposed),
            (S::Resolved, E::Dispose, S::Disposed),
            (S::Activating, E::Dispose, S::Disposed),
            (S::Active, E::Dispose, S::Disposed),
            (S::Deactivating, E::Dispose, S::Disposed),
            (S::Inactive, E::Dispose, S::Disposed),
            (S::Faulted, E::Dispose, S::Disposed),
            (S::Disposed, E::Dispose, S::Disposed),
            // ResolveOk
            (S::Registered, E::ResolveOk, S::Resolved),
            (S::Inactive, E::ResolveOk, S::Resolved),
            (S::Resolved, E::ResolveOk, S::Resolved),
            // Activation
            (S::Resolved, E::BeginActivate, S::Activating),
            (S::Inactive, E::BeginActivate, S::Activating),
            (S::Activating, E::FinishActivateOk, S::Active),
            (S::Activating, E::ActivateRollback, S::Resolved),
            // Deactivation
            (S::Active, E::BeginDeactivate, S::Deactivating),
            (S::Faulted, E::BeginDeactivate, S::Deactivating),
            (S::Deactivating, E::FinishDeactivateOk, S::Inactive),
            // Fault quarantine + re-enable
            (S::Active, E::QuarantineFault, S::Faulted),
            (S::Activating, E::QuarantineFault, S::Faulted),
            (S::Deactivating, E::QuarantineFault, S::Faulted),
            (S::Faulted, E::ReenableFromQuarantine, S::Active),
        ];

        for &(s, e, next) in table {
            if s == state && e == event {
                return Ok(next);
            }
        }
        if state == S::Disposed {
            Err(codes::EXT_022)
        } else {
            Err(codes::EXT_015)
        }
    }
}

/// Brute-force reference topological + `(priority DESC, id ASC)` resolver (`§8.4`).
#[derive(Debug, Default)]
pub struct NaiveResolutionOracle;

impl NaiveResolutionOracle {
    /// Computes the canonical topological order via repeated scan over remaining nodes, selecting
    /// at each step the ready node with maximum `priority` and minimum ASCII `id`.
    pub fn expected_order(manifests: &[ResolvableExtension]) -> Result<Vec<String>, Code> {
        let mut by_id = BTreeMap::new();
        for m in manifests {
            by_id.insert(m.id.clone(), m);
        }

        // Validate dependencies first
        for m in by_id.values() {
            for dep in &m.dependencies {
                if dep.id == m.id {
                    return Err(codes::EXT_006);
                }
                match by_id.get(&dep.id) {
                    None => {
                        if !dep.optional {
                            return Err(codes::EXT_005);
                        }
                    }
                    Some(target) => {
                        if !dep.range.matches(target.version) && !dep.optional {
                            return Err(codes::EXT_005);
                        }
                    }
                }
            }
        }

        let mut placed = BTreeSet::new();
        let mut result = Vec::with_capacity(by_id.len());
        while placed.len() < by_id.len() {
            let mut candidates: Vec<&ResolvableExtension> = by_id
                .values()
                .copied()
                .filter(|m| !placed.contains(&m.id))
                .filter(|m| {
                    m.dependencies.iter().all(|dep| {
                        match by_id.get(&dep.id) {
                            Some(target) if dep.range.matches(target.version) => {
                                placed.contains(&dep.id)
                            }
                            _ => true, // optional unsatisfied/missing already checked above
                        }
                    })
                })
                .collect();

            if candidates.is_empty() {
                return Err(codes::EXT_006);
            }
            candidates.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id)));
            let winner = candidates[0];
            placed.insert(winner.id.clone());
            result.push(winner.id.clone());
        }
        Ok(result)
    }
}

/// Brute-force conflict detector across an ordered slice of manifests (`§10`).
#[derive(Debug, Default)]
pub struct NaiveConflictOracle;

impl NaiveConflictOracle {
    /// Returns `(error_or_warning_codes, surviving_command_owners)` for `manifests` in resolved order.
    pub fn evaluate_commands_and_chords(
        manifests: &[ExtensionManifest],
        policy: ConflictPolicy,
    ) -> Result<(Vec<Code>, BTreeMap<String, String>), Code> {
        let mut codes_emitted = Vec::new();
        let mut cmd_owners = BTreeMap::new();
        let mut chord_owners = BTreeMap::new();

        for m in manifests {
            for cmd in &m.contributes.commands {
                if let std::collections::btree_map::Entry::Vacant(e) =
                    cmd_owners.entry(cmd.id.clone())
                {
                    e.insert(m.id.clone());
                } else {
                    match policy {
                        ConflictPolicy::Strict => return Err(codes::EXT_009),
                        ConflictPolicy::Lenient => codes_emitted.push(codes::EXT_009),
                    }
                }
            }
            for km in &m.contributes.keymaps {
                let key = format!("{}|{:?}", km.chord.canonical_display(), km.when);
                if let std::collections::btree_map::Entry::Vacant(e) = chord_owners.entry(key) {
                    e.insert(m.id.clone());
                } else {
                    match policy {
                        ConflictPolicy::Strict => return Err(codes::EXT_010),
                        ConflictPolicy::Lenient => codes_emitted.push(codes::EXT_010),
                    }
                }
            }
        }
        Ok((codes_emitted, cmd_owners))
    }
}

/// Cross-binding Standard Test Handler Pack (`Phase 5 §15.3`, experimental/testing).
///
/// Every binding (Rust, TypeScript/WASM, Swift/Kotlin/C-ABI) exposes these exact deterministic
/// handler names so conformance vectors exercise `T2` success, validation rejection, panics/throws,
/// budget warnings, re-entrancy refusal, quarantine, commit observation, and sample decorations
/// identically without arbitrary eval!
pub struct StandardTestHandlerPack {
    identity: String,
    observed_commits: Mutex<Vec<CommitEventView>>,
    reentrant_probe: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
}

impl fmt::Debug for StandardTestHandlerPack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StandardTestHandlerPack")
            .field("identity", &self.identity)
            .finish()
    }
}

impl Default for StandardTestHandlerPack {
    fn default() -> Self {
        Self::new("standard-test-handler-pack-v1")
    }
}

impl StandardTestHandlerPack {
    #[must_use]
    pub fn new(identity: impl Into<String>) -> Self {
        Self {
            identity: identity.into(),
            observed_commits: Mutex::new(Vec::new()),
            reentrant_probe: None,
        }
    }

    #[must_use]
    pub fn with_reentrant_probe(mut self, probe: Arc<dyn Fn() -> bool + Send + Sync>) -> Self {
        self.reentrant_probe = Some(probe);
        self
    }

    /// Snapshot of all post-commit events observed by `"observe_commits"`.
    #[must_use]
    pub fn observed_commits(&self) -> Vec<CommitEventView> {
        self.observed_commits
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl HandlerPort for StandardTestHandlerPack {
    fn handler_identity(&self) -> &str {
        &self.identity
    }

    #[allow(clippy::panic)]
    fn invoke_command(&self, handler_name: &str, ctx: &HandlerContext) -> HandlerCallReturn {
        match handler_name {
            "echo_insert" => {
                let suffix = match ctx.args.get("text") {
                    Some(PropertyValue::String(s)) => s.as_str(),
                    _ => "ok",
                };
                HandlerCallReturn {
                    outcome: Ok(HandlerOutcome::Propose {
                        ops: vec![ProposedOp::InsertTextAtCursor {
                            text: format!("echo:{suffix}"),
                        }],
                    }),
                    elapsed_us: 25,
                }
            }
            "insert_custom_block" => {
                let kind = match ctx.args.get("blockType") {
                    Some(PropertyValue::String(s)) => s.clone(),
                    _ => "test.pack.callout".to_owned(),
                };
                let text = match ctx.args.get("text") {
                    Some(PropertyValue::String(s)) => s.clone(),
                    _ => "Pack block".to_owned(),
                };
                let block_type = BlockTypeId::new(kind)
                    .unwrap_or_else(|_| BlockTypeId::from_static("test.pack.callout"));
                HandlerCallReturn {
                    outcome: Ok(HandlerOutcome::Propose {
                        ops: vec![ProposedOp::InsertBlockAfterCursor {
                            block_type,
                            text,
                            properties: PropertyMap::new(),
                        }],
                    }),
                    elapsed_us: 35,
                }
            }
            "throw_error" => HandlerCallReturn {
                outcome: Err(HandlerFault::ThrewOrPanicked {
                    detail: "simulated handler error".to_owned(),
                }),
                elapsed_us: 10,
            },
            "panic_now" => {
                std::panic::panic_any("simulated handler panic");
            }
            "invalid_empty_proposal" => HandlerCallReturn {
                outcome: Ok(HandlerOutcome::Propose { ops: Vec::new() }),
                elapsed_us: 15,
            },
            "invalid_unknown_block" => HandlerCallReturn {
                outcome: Ok(HandlerOutcome::Propose {
                    ops: vec![ProposedOp::InsertBlockAfterCursor {
                        block_type: BlockTypeId::from_static("nonexistent.missing_block"),
                        text: String::new(),
                        properties: PropertyMap::new(),
                    }],
                }),
                elapsed_us: 15,
            },
            "slow_over_budget" => HandlerCallReturn {
                outcome: Ok(HandlerOutcome::Propose {
                    ops: vec![ProposedOp::InsertTextAtCursor {
                        text: "slow".to_owned(),
                    }],
                }),
                // Exceeds 10ms (10_000 us) single-call budget deterministically without sleeping!
                elapsed_us: 50_000,
            },
            "reentrant_dispatch" => {
                if let Some(probe) = &self.reentrant_probe {
                    let _blocked = probe();
                }
                HandlerCallReturn {
                    outcome: Err(HandlerFault::ReentrantDispatch),
                    elapsed_us: 12,
                }
            }
            "not_applicable" => HandlerCallReturn {
                outcome: Ok(HandlerOutcome::NotApplicable),
                elapsed_us: 5,
            },
            "reject_with_reason" => HandlerCallReturn {
                outcome: Ok(HandlerOutcome::Rejected {
                    reason_code: format!("{}.rejected", ctx.extension_id),
                    message: "handler rejected execution".to_owned(),
                }),
                elapsed_us: 8,
            },
            other => HandlerCallReturn {
                outcome: Err(HandlerFault::ThrewOrPanicked {
                    detail: format!("unknown test handler '{other}'"),
                }),
                elapsed_us: 5,
            },
        }
    }

    fn on_event(&self, handler_name: &str, event: &CommitEventView) -> Result<u64, HandlerFault> {
        match handler_name {
            "observe_commits" => {
                self.observed_commits
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push(event.clone());
                Ok(15)
            }
            "throw_on_event" => Err(HandlerFault::ThrewOrPanicked {
                detail: "simulated event observer error".to_owned(),
            }),
            _ => Ok(5),
        }
    }

    fn provide_decorations(
        &self,
        handler_name: &str,
        doc: &Document,
    ) -> Result<(Vec<Decoration>, u64), HandlerFault> {
        match handler_name {
            "provide_sample_decorations" => {
                let mut out = Vec::new();
                if let Some(&first_id) = doc.children_of(ParentId::Root).first() {
                    if let Some(blk) = doc.block(first_id) {
                        let end = blk.content.len_utf8().min(5);
                        if end > 0 {
                            out.push(Decoration {
                                id: DecorationId(900_001),
                                kind: "ext.sample_highlight".to_owned(),
                                target: DecorationTarget::InlineRange {
                                    block_id: first_id,
                                    start: 0,
                                    end,
                                    start_bias: Bias::After,
                                    end_bias: Bias::Before,
                                },
                                priority: 10,
                                attributes: PropertyMap::new(),
                            });
                        }
                    }
                }
                Ok((out, 20))
            }
            "throw_decorations" => Err(HandlerFault::ThrewOrPanicked {
                detail: "simulated decoration provider error".to_owned(),
            }),
            _ => Ok((Vec::new(), 5)),
        }
    }
}
