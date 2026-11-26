use std::fmt;

use crate::history::HistoryError;
use crate::plugins::ExtensionError;
use ravz_doc::kernel::TransactionError;
use ravz_doc::richtext::RichTextError;
use ravz_doc::DocumentError;

/// Stable error taxonomy for `ravz-editor` (`CMD-*`, `SEL-*`, `MAP-*`, `CMP-*`, and pass-throughs).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EditorError {
    /// `CMD-CANNOT-EXECUTE`: Command preconditions are not satisfied in the current state.
    CannotExecute {
        command: &'static str,
        reason: &'static str,
    },
    /// `CMD-READ-ONLY`: Mutating command or intent rejected while `EditorMode::ReadOnly`.
    ReadOnly,
    /// `CMD-UNKNOWN-COMMAND`: Custom command name is not registered in `CommandRegistry` or `ExtensionRegistry`.
    UnknownCommand {
        name: String,
    },

    /// `SEL-INVALID-BLOCK`: Selection addresses a non-existent block or empty block list.
    InvalidSelectionBlock {
        raw_id: u128,
    },
    /// `SEL-CAPABILITY-INVALID`: Text selection addresses a block with `TextCapability::None`.
    SelectionCapabilityInvalid {
        type_id: String,
    },
    /// `SEL-INVALID-OFFSET`: Selection offset is out of bounds or not a UTF-8 `char` boundary.
    InvalidSelectionOffset {
        offset: usize,
        len: usize,
    },

    /// `MAP-INVALID-BOUNDARY`: Position mapping hit an invalid UTF-8 boundary.
    MapInvalidBoundary {
        offset: usize,
        len: usize,
    },
    /// `MAP-DELETED-TARGET`: Operation target was deleted during mapping.
    MapDeletedTarget {
        raw_id: u128,
    },

    /// `CMP-NOT-ACTIVE`: `UpdateComposition` / `CommitComposition` / `CancelComposition` called with no active session.
    CompositionNotActive,
    /// `CMP-ACTIVE-CONFLICT`: Mutating command conflicted with an active IME composition session.
    CompositionActiveConflict {
        block_id: u128,
    },
    /// `CMP-INVALID-OFFSET`: Composition start or selection offset is out of bounds / invalid UTF-16.
    CompositionInvalidOffset {
        offset: usize,
    },
    /// `CMP-QUEUE-OVERFLOW`: Queued remote transactions during active composition exceeded limit.
    CompositionQueueOverflow {
        limit: usize,
    },

    /// `SEL-NON-CONTIGUOUS-BLOCKS`: Block selection IDs do not share one parent or are non-contiguous siblings.
    NonContiguousBlockSelection,

    /// `CMD-LAYOUT-UNAVAILABLE`: Line or visual navigation requested without an attached `LayoutQuery` port.
    LayoutUnavailable {
        command: &'static str,
    },

    /// `MAP-INCONSISTENT-STEPMAP`: Supplied `PositionStep` references blocks or ranges not touched by `ChangeSet`.
    InconsistentStepMap {
        detail: &'static str,
    },

    /// `CLP-MALFORMED-SLICE`: Clipboard slice JSON failed syntax, version, or schema validation.
    ClipboardMalformedSlice {
        reason: String,
    },
    /// `CLP-LIMIT-EXCEEDED`: Clipboard payload exceeded byte, depth, or block ceiling.
    ClipboardLimitExceeded {
        limit_name: &'static str,
        limit: usize,
    },

    /// `PLG-DUPLICATE-KEYBINDING`: Keymap contains duplicate chord bindings.
    DuplicateKeybinding {
        chord: String,
    },

    /// `EDT-LIMIT-EXCEEDED`: Editor resource bound (anchors, deferred queue, pending log) exceeded.
    LimitExceeded {
        limit_name: &'static str,
        limit: usize,
    },
    /// `EDT-RESYNC-REQUIRED`: Requested `changes_since` revision is older than the retained change log.
    ResyncRequired {
        requested_revision: u64,
        oldest_retained_revision: u64,
        current_revision: u64,
    },
    /// `EDT-REMOTE-REJECTED`: A remote transaction in `apply_remote` failed atomic execution.
    RemoteRejected {
        index: usize,
        code: &'static str,
        detail: String,
    },

    /// Pass-through errors preserving underlying domain codes (`TX-*`, `HIS-*`, `EXT-*`, `ID-*`, `STR-*`, `ORD-*`, `SCH-*`, `TXT-*`).
    Transaction(TransactionError),
    History(HistoryError),
    Extension(ExtensionError),
    Document(DocumentError),
    RichText(RichTextError),
}

impl EditorError {
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::CannotExecute { .. } => "CMD-CANNOT-EXECUTE",
            Self::ReadOnly => "CMD-READ-ONLY",
            Self::UnknownCommand { .. } => "CMD-UNKNOWN-COMMAND",
            Self::InvalidSelectionBlock { .. } => "SEL-INVALID-BLOCK",
            Self::SelectionCapabilityInvalid { .. } => "SEL-CAPABILITY-INVALID",
            Self::InvalidSelectionOffset { .. } => "SEL-INVALID-OFFSET",
            Self::MapInvalidBoundary { .. } => "MAP-INVALID-BOUNDARY",
            Self::MapDeletedTarget { .. } => "MAP-DELETED-TARGET",
            Self::CompositionNotActive => "CMP-NOT-ACTIVE",
            Self::CompositionActiveConflict { .. } => "CMP-ACTIVE-CONFLICT",
            Self::CompositionInvalidOffset { .. } => "CMP-INVALID-OFFSET",
            Self::CompositionQueueOverflow { .. } => "CMP-QUEUE-OVERFLOW",
            Self::NonContiguousBlockSelection => "SEL-NON-CONTIGUOUS-BLOCKS",
            Self::LayoutUnavailable { .. } => "CMD-LAYOUT-UNAVAILABLE",
            Self::InconsistentStepMap { .. } => "MAP-INCONSISTENT-STEPMAP",
            Self::ClipboardMalformedSlice { .. } => "CLP-MALFORMED-SLICE",
            Self::ClipboardLimitExceeded { .. } => "CLP-LIMIT-EXCEEDED",
            Self::DuplicateKeybinding { .. } => "PLG-DUPLICATE-KEYBINDING",
            Self::LimitExceeded { .. } => "EDT-LIMIT-EXCEEDED",
            Self::ResyncRequired { .. } => "EDT-RESYNC-REQUIRED",
            Self::RemoteRejected { .. } => "EDT-REMOTE-REJECTED",
            Self::Transaction(e) => e.code(),
            Self::History(e) => e.code(),
            Self::Extension(e) => e.code(),
            Self::Document(e) => e.code(),
            Self::RichText(e) => e.code(),
        }
    }
}

impl From<TransactionError> for EditorError {
    fn from(value: TransactionError) -> Self {
        Self::Transaction(value)
    }
}

impl From<HistoryError> for EditorError {
    fn from(value: HistoryError) -> Self {
        Self::History(value)
    }
}

impl From<ExtensionError> for EditorError {
    fn from(value: ExtensionError) -> Self {
        Self::Extension(value)
    }
}

impl From<DocumentError> for EditorError {
    fn from(value: DocumentError) -> Self {
        Self::Document(value)
    }
}

impl From<RichTextError> for EditorError {
    fn from(value: RichTextError) -> Self {
        Self::RichText(value)
    }
}

impl fmt::Display for EditorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CannotExecute { command, reason } => {
                write!(
                    f,
                    "[{}] cannot execute {}: {}",
                    self.code(),
                    command,
                    reason
                )
            }
            Self::ReadOnly => {
                write!(f, "[{}] editor is in ReadOnly mode", self.code())
            }
            Self::UnknownCommand { name } => {
                write!(f, "[{}] unknown command {:?}", self.code(), name)
            }
            Self::InvalidSelectionBlock { raw_id } => write!(
                f,
                "[{}] selection references invalid or missing block {:032x}",
                self.code(),
                raw_id
            ),
            Self::SelectionCapabilityInvalid { type_id } => write!(
                f,
                "[{}] text selection is unsupported on block type {:?}",
                self.code(),
                type_id
            ),
            Self::InvalidSelectionOffset { offset, len } => write!(
                f,
                "[{}] selection offset {} invalid for length {}",
                self.code(),
                offset,
                len
            ),
            Self::MapInvalidBoundary { offset, len } => write!(
                f,
                "[{}] mapped offset {} invalid for length {}",
                self.code(),
                offset,
                len
            ),
            Self::MapDeletedTarget { raw_id } => write!(
                f,
                "[{}] mapped target block {:032x} was deleted",
                self.code(),
                raw_id
            ),
            Self::CompositionNotActive => {
                write!(f, "[{}] no active IME composition session", self.code())
            }
            Self::CompositionActiveConflict { block_id } => write!(
                f,
                "[{}] command conflicts with active IME composition on block {:032x}",
                self.code(),
                block_id
            ),
            Self::CompositionInvalidOffset { offset } => {
                write!(f, "[{}] invalid composition offset {}", self.code(), offset)
            }
            Self::CompositionQueueOverflow { limit } => {
                write!(
                    f,
                    "[{}] queued remote transactions exceeded limit {}",
                    self.code(),
                    limit
                )
            }
            Self::NonContiguousBlockSelection => {
                write!(
                    f,
                    "[{}] block selection must be contiguous siblings under one parent",
                    self.code()
                )
            }
            Self::LayoutUnavailable { command } => {
                write!(
                    f,
                    "[{}] {} requires an attached LayoutQuery port",
                    self.code(),
                    command
                )
            }
            Self::InconsistentStepMap { detail } => {
                write!(f, "[{}] inconsistent step map: {}", self.code(), detail)
            }
            Self::ClipboardMalformedSlice { reason } => {
                write!(f, "[{}] malformed clipboard slice: {}", self.code(), reason)
            }
            Self::ClipboardLimitExceeded { limit_name, limit } => {
                write!(
                    f,
                    "[{}] clipboard limit {} exceeded ({})",
                    self.code(),
                    limit_name,
                    limit
                )
            }
            Self::DuplicateKeybinding { chord } => {
                write!(f, "[{}] duplicate keybinding {:?}", self.code(), chord)
            }
            Self::LimitExceeded { limit_name, limit } => {
                write!(
                    f,
                    "[{}] editor limit {} exceeded ({})",
                    self.code(),
                    limit_name,
                    limit
                )
            }
            Self::ResyncRequired {
                requested_revision,
                oldest_retained_revision,
                current_revision,
            } => {
                write!(
                    f,
                    "[{}] revision {} older than retained log ({}..={})",
                    self.code(),
                    requested_revision,
                    oldest_retained_revision,
                    current_revision
                )
            }
            Self::RemoteRejected {
                index,
                code,
                detail,
            } => {
                write!(
                    f,
                    "[{}] remote transaction #{} failed ({}): {}",
                    self.code(),
                    index,
                    code,
                    detail
                )
            }
            Self::Transaction(e) => fmt::Display::fmt(e, f),
            Self::History(e) => fmt::Display::fmt(e, f),
            Self::Extension(e) => fmt::Display::fmt(e, f),
            Self::Document(e) => fmt::Display::fmt(e, f),
            Self::RichText(e) => fmt::Display::fmt(e, f),
        }
    }
}

impl std::error::Error for EditorError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Transaction(e) => Some(e),
            Self::History(e) => Some(e),
            Self::Extension(e) => Some(e),
            Self::Document(e) => Some(e),
            Self::RichText(e) => Some(e),
            _ => None,
        }
    }
}
