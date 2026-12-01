//! Canonical boundary protocol types and deterministic wire codec (`§6`, `BND-012`..`BND-016`).

pub mod codec;
pub mod types;

pub use codec::{
    base64_decode, base64_encode, decode_batch_envelope, decode_batch_result_forward_compat,
    decode_core_hello_forward_compat, decode_create_config, decode_host_hello,
    encode_api_error_json, encode_batch_envelope_canonical, encode_batch_result_canonical,
    encode_core_hello_canonical, encode_create_config_canonical, encode_drain_events_canonical,
    encode_host_hello_canonical,
};
pub use types::{
    BatchEnvelope, BatchFailurePolicy, BatchResult, BoundaryEvent, BoundaryEventKind,
    BoundaryLimits, CoreHello, CreateConfig, FaultTargetWire, HostHello, HostInfoWire,
    HostPlatform, LoadModeWire, ProtocolRequest, RequestResult, SliceFlags, StateSlices,
    WireOffset, WirePosition, WireSelection, WireUnit, CONTRACT_BUILD_HASH, PROTOCOL_VERSION,
    SDK_VERSION,
};
