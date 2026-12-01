//! Testing-only fault injection helpers, crossing assertions, and direct-engine oracle driver
//! (`§10.6`, `§21.2`, compiled ONLY under `test` or `feature = "testing"`).

use std::sync::Arc;

use ravz_doc::{encode_document, BlockRegistry, Document, NewBlock, ParentId, SeededIdGenerator};
use ravz_editor::{Command, EditorConfig, EditorEngine, InputIntent};
use ravz_render::{
    encode_render_tree_canonical, OffsetUnit, RenderConfig, RenderInput, RenderSession, ThemeMode,
    ViewRegistry,
};

use crate::errors::ApiError;
use crate::runtime::MonotonicHostClock;

/// Deterministic SplitMix64 PRNG for property and fuzz tests (`§21`).
#[derive(Clone, Debug)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Direct-engine reference oracle (`§18.3`, `§21.2` Property 1 — Facade Transparency).
/// Drives `ravz-doc`, `ravz-editor`, and `ravz-render` directly without `ravz-api` so tests can
/// prove byte-for-byte identity between the facade and direct engine execution.
#[derive(Debug)]
pub struct DirectEngineOracle {
    pub engine: EditorEngine<SeededIdGenerator, MonotonicHostClock>,
    pub clock: MonotonicHostClock,
    pub views: Arc<ViewRegistry>,
    pub render_session: RenderSession,
    pub theme_mode: ThemeMode,
}

impl DirectEngineOracle {
    pub fn with_seed(seed: u64, unit: OffsetUnit) -> Result<Self, ApiError> {
        let mut id_gen = SeededIdGenerator::new(seed.max(1), 1);
        let clock = MonotonicHostClock::new(0);
        let registry = BlockRegistry::with_builtins();
        let views = Arc::new(ViewRegistry::with_builtins(&registry)?);
        let mut doc = Document::with_generator(&mut id_gen);
        doc.insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph(""),
            &registry,
            &mut id_gen,
        )?;
        let engine = EditorEngine::new(
            doc,
            registry,
            id_gen,
            clock.clone(),
            EditorConfig::default(),
        )?;
        let render_cfg = RenderConfig {
            offset_unit: unit,
            ..RenderConfig::default()
        };
        let mut render_session = RenderSession::new(render_cfg, Arc::clone(&views));
        {
            let r_input = RenderInput {
                doc: engine.document(),
                schema: &engine.state().registry,
                views: &views,
                selection: &engine.state().selection,
                editor_mode: engine.mode(),
                composition: engine.state().composition.as_ref(),
                decorations: &engine.state().decorations,
                theme_mode: ThemeMode::Light,
                toggle_states: None,
                unknown_marks: None,
                cancel: None,
            };
            let _ = render_session.reset(&r_input)?;
        }
        Ok(Self {
            engine,
            clock,
            views,
            render_session,
            theme_mode: ThemeMode::Light,
        })
    }

    pub fn apply_command(&mut self, cmd: Command) -> Result<(), ApiError> {
        let cs = self.engine.dispatch_command(cmd)?;
        self.sync_render(&cs)?;
        Ok(())
    }

    pub fn apply_intent(&mut self, intent: InputIntent) -> Result<(), ApiError> {
        let cs = self.engine.dispatch_intent(intent)?;
        self.sync_render(&cs)?;
        Ok(())
    }

    fn sync_render(&mut self, cs: &ravz_doc::kernel::ChangeSet) -> Result<(), ApiError> {
        let r_input = RenderInput {
            doc: self.engine.document(),
            schema: &self.engine.state().registry,
            views: &self.views,
            selection: &self.engine.state().selection,
            editor_mode: self.engine.mode(),
            composition: self.engine.state().composition.as_ref(),
            decorations: &self.engine.state().decorations,
            theme_mode: self.theme_mode,
            toggle_states: None,
            unknown_marks: None,
            cancel: None,
        };
        let _ = self.render_session.update(&r_input, &[cs])?;
        Ok(())
    }

    pub fn canonical_document_json(&self) -> Result<String, ApiError> {
        encode_document(self.engine.document()).map_err(ApiError::from)
    }

    pub fn canonical_render_tree_json(&self) -> Result<String, ApiError> {
        let tree = self
            .render_session
            .current_tree()
            .ok_or_else(|| ApiError::invalid_arg("oracle render_session not initialized"))?;
        Ok(encode_render_tree_canonical(tree))
    }
}
