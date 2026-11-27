#![forbid(unsafe_code)]
//! `ravz-conformance` — Dev-only deterministic ID generator, pure-`std` XorShift/SplitMix PRNG
//! property-test runner with shrinking, naive nested-tree reference oracle, and JSON conformance
//! vector harness.

pub mod clock;
pub mod conformance;
pub mod ids;
pub mod oracles;
pub mod prng;
pub mod targets;

pub use clock::MockClock;
pub use conformance::{run_all_conformance_suites, ConformanceReport};
pub use ids::DeterministicIdGenerator;
pub use oracles::{
    apply_and_verify_step, FullCloneTxOracle, MarkerPositionOracle, ModelOp, NaiveNode,
    NaiveTreeOracle,
};
pub use prng::{shrink_sequence, Prng};
