# Ravz SDK — Agent & Contributor Engineering Rules

These rules are mandatory for all agents, contributors, and automated coding workflows working on the Ravz SDK.

The primary engineering priorities are architectural integrity, correctness, modularity, deterministic behavior, maintainability, and production-grade implementation.

---

## 1. Core Architectural Laws

### 1.1 Zero External Dependencies (`std` Only)

- Every crate in `crates/*` must depend exclusively on the Rust standard library (`std`) and inward sibling `crates/*` workspace crates.
- Adding any external crate (`crates.io`, `git`, or system library) to `Cargo.toml` or `Cargo.lock` is strictly prohibited.
- Dependency violations are blocked by `./tools/arch-check/verify-zero-deps.sh`.
- Never introduce dependencies to avoid implementing functionality that belongs to the SDK itself.

### 1.2 Strict Inward Dependency Direction

The dependency architecture must follow this direction:

```text
crates/ravz-conformance (dev-only)
              |
              v
       crates/ravz-editor
              |
              v
         crates/ravz-doc
              |
              v
           Rust std
```

- `crates/ravz-doc` depends exclusively on Rust `std`.
- `crates/ravz-editor` depends exclusively on `crates/ravz-doc` and Rust `std`.
- `crates/ravz-conformance` is never a runtime dependency of `crates/ravz-doc` or `crates/ravz-editor`.

Canonical module responsibilities:

**ravz-doc**
- `richtext`
- `model`
- `schema`
- `ordering`
- `ops`
- `kernel`
- `invariants`
- `serialize`
- `migrate`

**ravz-editor**
- `state`
- `selection`
- `commands`
- `dispatch`
- `input`
- `clipboard`
- `history`
- `plugins`

Do not introduce dependencies that violate these boundaries.

### 1.3 Pure Deterministic Core Isolation

- `#![forbid(unsafe_code)]` is mandatory in `crates/ravz-doc` and `crates/ravz-editor`.
- Neither crate may import:
  - `std::time::SystemTime`
  - `std::time::Instant`
  - `std::fs`
  - `std::net`
  - `std::env`
  - `std::process`
  - Any UI or OS framework.
- `Instant` is permitted exclusively inside `tests/perf/` harnesses and test code.
- Non-test library code in `crates/ravz-doc` and `crates/ravz-editor` must never use `.unwrap()`, `.expect()`, or `panic!()` on untrusted inputs.
- Core operations must be deterministic: identical inputs and initial states must produce identical outputs and state transitions.
- Avoid hidden global state, nondeterministic iteration dependencies, and implicit environmental assumptions.

### 1.4 SDK Scope Boundary

Ravz SDK owns:

- Document model and data structures.
- Rich-text representation.
- Document operations and transformations.
- Document invariants and validation.
- Serialization and deserialization.
- Schema evolution and migrations.
- Editor state and selection.
- Commands, input handling, and dispatch.
- Clipboard abstractions.
- Undo/redo and history.
- Extensible editor plugins.

The following are strictly host-application responsibilities:

- Persistence and storage.
- Database integration.
- Authentication and authorization.
- Cloud synchronization.
- Offline synchronization.
- Workspaces and multi-user collaboration.
- Application-specific networking and backend infrastructure.

Do not expand SDK responsibilities into host-application infrastructure.

---

## 2. Canonical Invariants

All implementations must preserve the following canonical invariants.

### 2.1 Single Containment Authority

- Use normalized `HashMap<BlockId, Block>` as the authoritative block storage.
- Each child owns:
  - `parent_id: ParentId`
  - `position: PositionKey`
- `children_by_parent` is strictly derived data.
- It must be deterministically rebuildable through `rebuild_indexes()`.
- Never introduce a second authoritative source of parent-child relationships.

### 2.2 Stable Non-Reused Identity

- `BlockId(0)` and `DocumentId(0)` are reserved sentinels (`ID-ZERO-RESERVED`).
- Deleted block IDs must be recorded and never reused within a document lifecycle (`ID-DUPLICATE-BLOCK`).
- Identity must remain stable across supported document operations and serialization cycles.
- Never derive identity from mutable document positions or ordering.

### 2.3 Fractional Ordering

- Use Base-62 ASCII (`0-9A-Za-z`) `PositionKey`.
- Maximum `PositionKey` length is 64 bytes.
- Resolve ordering ties using `(PositionKey, BlockId)`.
- Sibling rebalancing must be localized to the affected parent.
- Avoid unnecessary global rebalancing.

### 2.4 Unicode Coordinate Safety

- Canonical internal text coordinates are UTF-8 byte offsets.
- Enforce valid UTF-8 character boundaries (`TXT-INVALID-UTF8-BOUNDARY`).
- Provide explicit UTF-8 ↔ UTF-16 code-unit mapping (`TXT-INVALID-UTF16-OFFSET`).
- Support pure-`std` extended grapheme cluster boundaries (`TXT-GRAPHEME-BOUNDARY`).
- Never confuse byte offsets, Unicode scalar indices, UTF-16 code units, and grapheme cluster indices.
- All conversions must have explicitly defined boundary and error behavior.

### 2.5 Hostile Input Safety

- Implement a bounded JSON codec using `CodecLimits`.
- Use iterative stack-based parsing.
- Never use recursion proportional to untrusted JSON depth.
- Enforce strict URL scheme allowlisting (`TXT-UNSAFE-URL`).
- Validate input lengths, nesting limits, collection sizes, and resource consumption.
- Treat all external input as untrusted, including serialized documents and clipboard content.

---

## 3. Code Organization & Engineering Standards

### 3.1 Never Use Phase-Based Naming

Never include phase names, phase numbers, or implementation-stage identifiers in any code artifact.

This prohibition applies to:

- Files and directories.
- Variables and constants.
- Functions and methods.
- Structs, enums, classes, and types.
- Traits and interfaces.
- CI/CD workflows and jobs.
- Test files, suites, and test cases.
- Components and hooks.
- Modules and packages.
- Documentation identifiers.
- Configuration identifiers.
- Git branches and commits.

**Forbidden examples:**

```text
phase4.rs
phase_4_tests.rs
Phase4Service
usePhase4State
PHASE_4_CONFIG
phase4-ci.yml
```

**Required approach:**

- Use names that describe actual responsibilities, domain concepts, or technical behavior.
- Names must remain meaningful independently of implementation timelines.
- Implementation phases may exist in planning documents and task tracking, but must never leak into source code, architecture, or project naming.

### 3.2 Strict Single-Responsibility & Modular File Organization

Never compress unrelated functionality into a single file.

Every file must have a clear, cohesive, and well-defined responsibility.

Do not sacrifice modularity, readability, maintainability, or testability to minimize the number of files.

**Mandatory separation:**

**Tests**
- Organize tests into dedicated files and suites according to the functionality, module, or behavior being tested.
- Separate unit tests, integration tests, conformance tests, and performance tests where appropriate.
- Never accumulate an entire test suite in one oversized file.
- Avoid combining unrelated test scenarios into a single test function.
- Each test should verify a clear behavior or invariant.

**Libraries and modules**
- Separate independent library functionality into appropriately scoped modules.
- Avoid implementing an entire library in one source file.
- Keep module boundaries aligned with architectural responsibilities.

**Types**
- Organize domain models, interfaces, enums, shared contracts, and supporting types into cohesive modules.
- Avoid giant files containing unrelated type definitions.
- Keep ownership of types clear and avoid unnecessary duplication.

**Hooks**
- Keep independent hooks in separate modules when they represent distinct responsibilities.
- Do not combine numerous unrelated hooks into a single file.
- Separate shared hook logic from feature-specific behavior.

**Components**
- Keep components modular and focused.
- Extract independently meaningful components into their own files.
- Avoid enormous components containing multiple unrelated UI responsibilities.
- Separate rendering, state management, and business logic where appropriate.

**Functions and business logic**
- Group related functions according to their responsibilities.
- Extract independent business logic into dedicated modules.
- Avoid giant utility functions and miscellaneous files containing unrelated functionality.

**Utilities**
- Organize utilities by domain or technical purpose.
- Avoid dumping unrelated functions into generic `utils` or `helpers` files.

**CI/CD**
- Keep workflows and pipeline responsibilities logically separated.
- Use descriptive names based on the actual workflow purpose.
- Never use implementation phase identifiers.

### 3.3 File Design Principles

1. Every file must have one primary responsibility.
2. Related functionality should remain together when separation would create unnecessary complexity.
3. Independent functionality should be separated when it has its own behavior, lifecycle, or testing requirements.
4. Avoid oversized files containing unrelated components, hooks, classes, functions, or services.
5. Avoid giant index files that re-export or aggregate excessive functionality.
6. Avoid deeply nested directory structures without a meaningful architectural reason.
7. Do not create unnecessary files for trivial code that genuinely belongs together.
8. Prefer explicit module boundaries over arbitrary file splitting.
9. Keep public APIs small, intentional, and stable.
10. Keep implementation details private unless they genuinely need to be exposed.

### 3.4 Before Implementing

Before introducing or modifying functionality:

1. Inspect the existing project structure.
2. Understand the responsibilities of the affected modules.
3. Identify the correct architectural boundary.
4. Check whether an existing abstraction can be reused.
5. Separate new functionality into appropriate modules.
6. Preserve inward dependency direction.
7. Avoid circular dependencies.
8. Avoid introducing unnecessary abstractions or duplicated logic.

Do not restructure unrelated parts of the codebase without a clear technical justification.

### 3.5 Enforcement

These requirements are mandatory architectural constraints, not optional style preferences.

Before considering an implementation complete:

- Review all new and modified names for phase-based identifiers.
- Review file sizes and responsibilities.
- Identify unrelated functionality grouped into the same file.
- Verify that tests are appropriately separated.
- Verify module boundaries and dependency directions.
- Ensure the resulting architecture remains maintainable and extensible.

Architectural clarity and long-term maintainability take precedence over minimizing file count or reducing lines of code.

---

## 4. Required Verification Gate

Before concluding any change, run:

```bash
make check
make bench
```

All verification stages must pass with zero warnings.

Required checks:

- `zero-dep-audit`
- `lint`
- `architecture`
- `test`
- `conformance`
- `bench`

Additional requirements:

- Never ignore failing tests.
- Never suppress warnings simply to obtain a passing build.
- Never weaken existing tests or architectural checks to accommodate an incorrect implementation.
- Never remove or bypass verification rules without explicit architectural justification and authorization.
- Fix the underlying issue rather than hiding its symptoms.
- Verify that newly introduced behavior has appropriate test coverage.
- Ensure existing functionality and invariants remain intact.

Do not report successful verification unless the commands have actually been executed and passed.

---

## 5. Pull Request Descriptions

Every PR description must contain exactly these four primary sections:

### 5.1 Summary

- Explain the high-level change in one or two short sentences.
- Focus on the behavior or feature rather than listing every edited file.

### 5.2 Context

- Link the related issue, ticket, or bug report, if any.
- Clearly list all issues and problems solved by the PR.
- Explain the business or engineering goal behind the changes.

### 5.3 Key Changes

- Use a short bulleted list.
- Explain how each problem was addressed.
- Describe major technical updates and architectural decisions.
- Mention dependency changes only when applicable and permitted by the architectural laws. External dependencies remain prohibited.

### 5.4 How to Test

- Give reviewers clear, step-by-step instructions.
- Explain how to run and verify the changes locally or in a staging environment, where applicable.
- Include relevant verification commands and expected behavior.

**PR description restrictions:**

- Focus strictly on the problems and the changes that solve them.
- Do not list file paths.
- Do not list directory names.
- Do not include commit hashes or commit messages.
- Do not produce lengthy implementation diaries.
- Do not claim tests passed without actually running them.

---

## 6. Branch Naming Conventions

Use the following prefixes according to the purpose of the branch:

| Prefix | Purpose | Example |
|---|---|---|
| `feature/` | New functionality | `feature/rich-text-formatting` |
| `fix/` | Bug fixes (reference issue number when available) | `fix/issue-123-null-pointer` |
| `hotfix/` | Urgent production fixes | `hotfix/critical-auth-bypass` |
| `chore/` | Maintenance tasks | `chore/update-tooling` |
| `docs/` | Documentation only | `docs/update-readme` |
| `refactor/` | Code restructuring | `refactor/extract-editor-module` |
| `test/` | Adding or fixing tests | `test/add-editor-unit-tests` |

**Additional rules:**

- Use lowercase names.
- Separate words using hyphens.
- Keep descriptions concise and meaningful.
- Never use phase numbers or implementation-stage identifiers.
- Branch names must describe the actual work, not its position in a development roadmap.

---

## 7. Commit Types

Follow conventional commit prefixes:

| Type | Purpose |
|---|---|
| `feat` | New feature for the user |
| `fix` | Bug fix for the user |
| `docs` | Documentation only |
| `style` | Formatting changes without logic changes |
| `refactor` | Code restructuring without feature or bug-fix changes |
| `test` | Adding or fixing tests |
| `chore` | Build process and maintenance |
| `perf` | Performance improvements |
| `ci` | CI/CD configuration |
| `revert` | Reverting a previous commit |

**Commit message rules:**

- Use lowercase descriptions where practical.
- Keep the subject concise and descriptive.
- Describe the actual change.
- Do not reference implementation phases.
- Do not use vague messages such as `update`, `changes`, or `fix stuff`.
- Do not combine unrelated changes into a single commit when they can reasonably be separated.

Examples:

```text
feat: add rich text mark operations
fix: prevent invalid utf8 cursor offsets
refactor: isolate selection normalization
test: cover nested document operations
perf: reduce position key allocation
docs: clarify serialization guarantees
ci: enforce workspace architecture
```

---

## 8. Final Engineering Principles

Every contribution must follow these principles:

1. **Architectural integrity:** Never violate established dependency boundaries or canonical invariants.
2. **Correctness first:** Prefer correct and predictable behavior over shortcuts.
3. **Determinism:** Core operations must produce reproducible results.
4. **Modularity:** Keep files and modules focused on clearly defined responsibilities.
5. **No phase-based naming:** Code must describe what it does, never which development phase introduced it.
6. **Testability:** Every meaningful behavior must be independently verifiable.
7. **Security:** Treat external input as hostile and validate it at system boundaries.
8. **Performance:** Avoid unnecessary allocations, excessive cloning, quadratic algorithms, and avoidable computational overhead.
9. **Maintainability:** Prefer readable, explicit implementations over clever or compressed code.
10. **Scope discipline:** Implement SDK responsibilities without absorbing host-application responsibilities.
11. **No shortcuts:** Never bypass architectural rules, weaken verification, or introduce temporary hacks as permanent solutions.
12. **Production quality:** Every implementation must be designed for long-term use, extension, and maintenance.

**Final rule:** Do not optimize for writing less code or creating fewer files. Optimize for building a correct, deterministic, modular, maintainable, and production-grade SDK.