use std::fmt;

/// Stable error taxonomy for `ravz-editor` (`HIS-*`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HistoryError {
    /// `HIS-NOTHING-TO-UNDO`: Undo stack is empty.
    NothingToUndo,
    /// `HIS-NOTHING-TO-REDO`: Redo stack is empty.
    NothingToRedo,
}

impl HistoryError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NothingToUndo => "HIS-NOTHING-TO-UNDO",
            Self::NothingToRedo => "HIS-NOTHING-TO-REDO",
        }
    }
}

impl fmt::Display for HistoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NothingToUndo => write!(f, "[{}] undo stack is empty", self.code()),
            Self::NothingToRedo => write!(f, "[{}] redo stack is empty", self.code()),
        }
    }
}

impl std::error::Error for HistoryError {}
