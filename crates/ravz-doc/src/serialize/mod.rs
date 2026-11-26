//! Bounded iterative JSON codec and deterministic document serializer/deserializer (`SER-001`).

mod decoder;
mod encoder;
mod fingerprint;
mod json_parser;

pub use decoder::{
    decode_document, decode_document_with_limits_and_cancel, decode_document_with_options,
};
pub use encoder::{encode_document, encode_document_with_limits};
pub use fingerprint::{
    compute_document_fingerprint, sha256_bytes, sha256_hex, verify_document_fingerprint,
    Fingerprint,
};
pub use json_parser::{parse_json_bounded, JsonValue};

/// Resource limits enforced before and during JSON serialization/deserialization (`SER-001`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CodecLimits {
    pub max_payload_bytes: usize,
    pub max_blocks: usize,
    pub max_json_depth: usize,
    pub max_block_text_bytes: usize,
}

impl Default for CodecLimits {
    fn default() -> Self {
        Self {
            max_payload_bytes: 32 * 1024 * 1024, // 32 MiB
            max_blocks: 100_000,
            max_json_depth: 64,
            max_block_text_bytes: 1024 * 1024, // 1 MiB
        }
    }
}
