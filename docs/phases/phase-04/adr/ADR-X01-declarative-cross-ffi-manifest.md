# ADR-X01: Declarative Cross-FFI Extension Manifests over Foreign Code Callbacks

- **Status:** Accepted (Phase 04)
- **Context:** Rust core executes transactions, undo/redo, and schema validation synchronously with zero external crates and zero foreign GC pointers inside core structs. Invoking arbitrary JS/Kotlin/Swift closures during Rust validation/normalization would introduce re-entrancy, ABI lifetime hazards, and non-determinism across platforms.
- **Decision:** Cross-FFI extensions declare schemas (block capabilities, child rules, typed property/attribute constraints using bounded `FiniteF64`/integer/bool/string/enum/`safe_url` validators) and standard actions (`InsertBlockAfter`, `InsertInlineNode`) via a bounded JSON manifest passed once at editor initialization (`ravz_editor_create_with_extensions`, `extensionAbiVersion = 1`).
- **Consequences:** Custom blocks and inline nodes gain full Rust-enforced ACID rollback, undo/redo inverse generation, and bounded memory safety across FFI without callback re-entrancy. Complex domain transforms beyond declarative specs remain Rust-native `Extension` implementations.
- **When to Revisit:** Only if Part 6+ requires sandboxed WASM extension scripting.
