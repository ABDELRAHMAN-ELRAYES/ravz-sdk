//! `ravz-base` foundational primitives shared across `ravz-doc` and downstream engines:
//! generated error/invariant [`Code`] taxonomy, structured [`Diagnostic`]s, [`Limits`] + [`Meter`]
//! + cooperative [`CancellationHook`], explicit Unicode offset newtypes, and version vocabulary.

pub mod codes_generated;
pub mod limits;
pub mod unicode_units;
pub mod version;

pub use codes_generated::{codes, Code, Diagnostic, DiagnosticSeverity, ErrorClass, ALL_CODES};
pub use limits::{AtomicCancellationToken, CancellationHook, Limits, Meter};
pub use unicode_units::{
    scalar_to_utf16, scalar_to_utf8, utf16_to_scalar, utf16_to_utf8, utf8_to_scalar, utf8_to_utf16,
    ScalarOffset, Utf16Offset, Utf8Offset, UNICODE_DATA_VERSION,
};
pub use version::{ContractVersion, DocumentSchemaVersion};
