use std::fmt;

use ravz_doc::kernel::{Operation, Selection, TransactionPlan};
use ravz_doc::{BlockId, BlockRegistry, Document, DocumentError, IdGenerator, PropertyMap};

/// Maximum normalization passes permitted per transaction before aborting (`EXT-001`).
pub const MAX_NORMALIZE_PASSES: usize = 4;

/// Platform-independent extension contract (`sdk.md` §9, `EXT-001`).
pub trait Extension: Send + Sync + fmt::Debug {
    /// Unique stable extension identifier (e.g. `"tally.metric"`).
    fn id(&self) -> &str;

    /// Registers custom block schemas into [`BlockRegistry`].
    fn register_blocks(&self, _registry: &mut BlockRegistry) -> Result<(), DocumentError> {
        Ok(())
    }

    /// Declares custom command names owned by this extension.
    fn custom_command_names(&self) -> Vec<String> {
        Vec::new()
    }

    /// Checks whether a custom command owned by this extension can execute in the given state.
    fn can_execute_custom_command(
        &self,
        _name: &str,
        _doc: &Document,
        _selection: &Selection,
    ) -> bool {
        true
    }

    /// Plans a custom command into a [`TransactionPlan`]. Returns `None` if `name` is not handled
    /// by this extension.
    fn plan_custom_command(
        &self,
        _name: &str,
        _doc: &Document,
        _selection: &Selection,
        _args: &PropertyMap,
        _id_gen: &mut dyn IdGenerator,
    ) -> Option<Result<TransactionPlan, String>> {
        None
    }

    /// Optional bounded transaction normalizer invoked after primary operations apply and before commit.
    fn normalize_transaction(
        &self,
        _doc: &Document,
        _touched_blocks: &[BlockId],
    ) -> Vec<Operation> {
        Vec::new()
    }
}
