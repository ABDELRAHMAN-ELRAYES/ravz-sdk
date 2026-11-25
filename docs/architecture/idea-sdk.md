# Cross-Platform Block-Based Document Editor SDK
## Product & Technical Architecture Description

**Project Type:** Cross-platform, embeddable document editor SDK  
**Core Language:** Rust  
**Initial Platform:** React Native  
**Future Platforms:** Android, iOS, Flutter, and other supported environments  
**Distribution:** Independent platform packages  
**Architecture:** Shared Rust core with platform-specific integrations and rendering engines

---

# 1. Product Overview

The project is a standalone, cross-platform, block-based document editor SDK designed to provide developers with a sophisticated, Notion-like document editing experience across mobile platforms.

The SDK provides a reusable document editing foundation that developers can integrate into their own applications without having to build document management, rich-text editing, block manipulation, selection management, or rendering infrastructure themselves.

The primary goal is to provide a professional, smooth, extensible, and customizable document editor that feels native to each platform while maintaining consistent document structures and editing behavior across all supported platforms.

Unlike a conventional rich-text editor that primarily manages formatted text, this SDK provides a structured document editing system based on independent, composable content blocks.

A document can contain paragraphs, headings, lists, checklists, quotes, callouts, code blocks, images, files, and other supported content types. Blocks can be reordered, transformed, nested where permitted, and customized through an extensible block system.

The editor should offer an intuitive experience inspired by Notion, while maintaining its own architecture, API, rendering implementation, and visual identity.

The SDK is an independent software product, not a feature module belonging to a particular application.

Tally will be its first consumer, but the SDK must remain completely independent of Tally's application architecture, business logic, and backend.

## 1.1 Core Vision

Build one shared document and editing engine that can power multiple platform-specific editor implementations.

The same document must have the same underlying structure and editing semantics regardless of whether it is displayed through:

- Native Android.
- Native iOS.
- React Native.
- Flutter.
- Other future integrations.

Each platform should provide an appropriate native interaction and rendering experience without independently implementing the underlying document rules and editing semantics.

## 1.2 Product Principles

The project must follow these principles:

1. **Platform independence:** The core document and editing logic must not depend on a particular UI framework or operating system.
2. **Native experience:** Each platform should use its appropriate rendering and interaction technologies.
3. **Single source of truth:** Rust owns the canonical document and editing state.
4. **Modularity:** Document modeling, editing, platform integration, and rendering must have clear boundaries.
5. **Extensibility:** Developers must be able to extend the editor with custom blocks, commands, renderers, and functionality.
6. **Performance:** The editor must support large documents and frequent editing without unnecessary computation or rendering.
7. **Reliability:** Document invariants, transaction correctness, and text editing behavior must be rigorously enforced.
8. **Developer experience:** Integration should be straightforward, strongly typed, documented, and predictable.
9. **Independent distribution:** Every platform integration must be independently consumable.
10. **Long-term compatibility:** Document schemas and public APIs must be versioned and evolve without unnecessarily breaking existing integrations.

---

# 2. Scope and Responsibility Boundaries

The SDK is responsible exclusively for document modeling, editing functionality, and the rendering and interaction experience.

It is not a complete note-taking application or document management system.

## 2.1 Included Responsibilities

### Document Model
- Canonical document representation.
- Block definitions and registry.
- Rich-text data structures.
- Block relationships.
- Structural indexes.
- Schema validation.
- Document invariants.
- Document transformations.
- Document serialization and deserialization.

### Editor Engine
- Editor state.
- Editing commands.
- Operations and transactions.
- Selection and cursor management.
- Inline formatting.
- Block transformations.
- Undo and redo.
- Plugin and extension lifecycle.
- State subscriptions.
- Change notifications.
- Input intent processing.

### Rendering and Platform Integration
- Editor surface.
- Block rendering.
- Rich-text rendering.
- Native text input integration.
- Selection UI.
- Contextual toolbars.
- Block menus.
- Slash commands.
- Keyboard interactions.
- Gestures.
- Themes.
- Accessibility.
- Rendering optimization.

## 2.2 Explicitly Excluded Responsibilities

The following responsibilities belong to consuming applications:

- Authentication and authorization.
- User management.
- Notes and folders.
- Database management.
- Document persistence.
- Autosave implementation.
- Cloud synchronization.
- Offline synchronization.
- Backend APIs.
- Application navigation.
- Sharing and application-level permissions.
- Application-specific business logic.
- User subscriptions and billing.

The SDK may expose document snapshots, serialized representations, change notifications, and lifecycle events, but it must not own the consumer application's persistence strategy.

Serialization is an editor capability; storage is an application responsibility.

---

# 3. High-Level Architecture

The architecture consists of four primary layers.

## 3.1 Shared Core

The Rust-based shared core is the foundation of the entire SDK.

It owns the canonical document model and editing semantics.

It must be independent of platform-specific UI frameworks, operating systems, and application business logic.

Its primary modules are:

- Document Model.
- Rich-text Model.
- Editor Engine.
- Command System.
- Transaction System.
- Operation System.
- Selection Model.
- History Management.
- Extension Contracts.
- Serialization.

The core must be usable independently of React Native, Flutter, Android, or iOS.

It should also be possible to execute core functionality in automated tests without launching a mobile application.

## 3.2 Platform Integration Layer

The platform integration layer connects the shared Rust core to platform-specific functionality.

Its responsibilities include translating platform events into editor operations and translating core state into platform-consumable representations.

Examples include:

- Text input.
- IME composition.
- Keyboard lifecycle.
- Cursor positioning.
- Selection handles.
- Clipboard interactions.
- Accessibility.
- Platform lifecycle.
- Native gestures.

Each platform must have its own integration implementation.

The shared core must never depend directly on platform-specific APIs.

## 3.3 Rendering Layer

The rendering layer provides the actual visual editor.

Each platform implementation is responsible for rendering documents using technologies appropriate to its environment.

Examples:

- Android: Kotlin and native Android UI technologies.
- iOS: Swift, UIKit, and SwiftUI.
- React Native: TypeScript and React Native components.
- Flutter: Dart and Flutter widgets.

The rendering implementation must consume canonical editor state and dispatch editing intents through the platform integration layer.

It must not directly mutate the canonical document.

## 3.4 Public SDK Layer

The public SDK layer exposes stable APIs to external developers.

It should hide internal implementation details while providing sufficient customization and extensibility.

The public interface should expose:

- Editor initialization.
- Editor lifecycle.
- Document access.
- Editing commands.
- Events and subscriptions.
- Built-in blocks.
- Extensions.
- Themes.
- Rendering customization.
- Document serialization and loading.

Internal Rust implementation details must not become accidental public API commitments.

---

# 4. Document Model

The Document Model defines the canonical structure of every document.

It must remain independent of the rendering framework.

## 4.1 Document Structure

A document is a structured collection of blocks.

Each block has:

- A stable unique identifier.
- A registered block type.
- A parent relationship where applicable.
- Ordered child references where applicable.
- Optional rich-text content.
- Type-specific properties.
- Structural metadata where required.

The model should use a normalized representation rather than relying on deeply nested objects as the sole canonical storage structure.

A document should conceptually contain:

- Document metadata.
- Root block identifiers.
- A block registry.
- Structural indexes.
- Schema version information.

The representation must support efficient block lookup, insertion, deletion, movement, and traversal.

## 4.2 Block System

Blocks are the primary structural units of documents.

The initial built-in block categories include:

**Text blocks**
- Paragraph.
- Heading 1.
- Heading 2.
- Heading 3.

**List blocks**
- Bulleted list item.
- Numbered list item.
- To-do item.

**Structured blocks**
- Quote.
- Callout.
- Toggle.

**Separator blocks**
- Divider.

**Media blocks**
- Image.
- File attachment.

**Developer-oriented blocks**
- Code block.

The block registry must define which block types exist and how they behave.

A block definition should support:

- Type identification.
- Default properties.
- Property validation.
- Structural constraints.
- Rich-text capability.
- Child acceptance rules.
- Transformation rules.
- Platform rendering registration.

Not every block must support children or rich-text content.

The model must explicitly define these capabilities instead of assuming every block behaves like a paragraph.

## 4.3 Structural Relationships

Blocks may have parent-child relationships.

The model must support:

- Root-level blocks.
- Nested blocks.
- Ordered children.
- Parent lookup.
- Block movement.
- Structural validation.
- Cycle prevention.
- Valid parent-child type constraints.

Structural indexes should support efficient lookup without repeatedly traversing the entire document.

The document must guarantee that block relationships remain consistent after every committed transaction.

## 4.4 Rich-text Representation

Rich text must be modeled separately from block structure.

A paragraph and a heading are block types. Bold and italic are inline formatting marks.

The rich-text model should support:

- Text nodes.
- Inline marks.
- Links.
- Inline code.
- Inline custom nodes where supported.
- Text insertion and deletion.
- Text splitting and merging.
- Selection mapping.
- Formatting transformations.

Initial marks:

- Bold.
- Italic.
- Underline.
- Strikethrough.
- Inline code.
- Link.

The model must correctly represent multiple formatting marks applied to the same text range.

It must also support Unicode, emoji, bidirectional text, and mixed-language content.

Text position semantics must be explicitly defined, including conversion between canonical positions and platform-specific text offsets.

## 4.5 Document Invariants

The Document Model must enforce structural correctness.

Examples:

- Block IDs must be unique.
- Referenced blocks must exist.
- Parent-child relationships must be consistent.
- A block cannot be its own ancestor.
- Circular structures are invalid.
- Child references must not be duplicated.
- Blocks must satisfy their registered schemas.
- Root blocks must have valid root-level relationships.
- Rich-text nodes must be structurally valid.

Invalid transformations must not leave the document in a partially corrupted state.

## 4.6 Document Transformations

The Document Model must provide reliable structural transformations.

Examples:

- Insert block.
- Remove block.
- Move block.
- Split block.
- Merge blocks.
- Change block type.
- Update properties.
- Insert nested content.
- Normalize document structure.

Transformations should be deterministic and validated before becoming committed document changes.

---

# 5. Editor Engine

The Editor Engine is responsible for all document editing behavior.

It operates on the Document Model and provides the editing capabilities consumed by platform implementations.

## 5.1 Editor State

The editor maintains the current editing state.

It includes:

- Current document.
- Current selection.
- Active editing context.
- History state.
- Registered extensions.
- Editor configuration.
- Relevant transient editing state.

The implementation must distinguish canonical document state from transient UI state.

For example, whether a toolbar is currently visible should not be stored as document content.

## 5.2 Command System

Commands represent high-level user intentions.

Examples:

- Insert paragraph.
- Insert heading.
- Delete block.
- Move block.
- Toggle bold.
- Toggle italic.
- Apply link.
- Toggle checklist completion.
- Split paragraph.
- Merge blocks.
- Undo.
- Redo.

Commands should not directly mutate the document.

They should produce validated operations or transactions.

## 5.3 Operation System

Operations describe individual document changes.

Examples:

- Insert block.
- Delete block.
- Update block properties.
- Move block.
- Insert text.
- Delete text.
- Apply mark.
- Remove mark.

Operations must have well-defined application semantics.

Where practical, operations should support inverse operations for history management.

## 5.4 Transaction System

Transactions group related operations into atomic editing units.

A transaction should:

1. Receive operations.
2. Validate preconditions.
3. Apply changes against the appropriate document state.
4. Validate resulting invariants.
5. Commit atomically or fail without partially changing canonical state.
6. Produce a change description.
7. Notify relevant subscribers.

Transactions provide the foundation for reliable undo/redo, selection mapping, and future collaboration capabilities.

## 5.5 Selection Management

The engine must maintain a platform-neutral selection representation.

It should support:

- Text selections.
- Collapsed cursor selections.
- Block selections.
- Selection direction.
- Anchor and focus positions.
- Selection mapping after document transformations.
- Selection restoration where possible.

Platform implementations are responsible for mapping native selection behavior to the shared selection model.

The core must not assume that native cursor offsets are interchangeable across platforms.

## 5.6 History Management

The editor must support undo and redo.

History should be transaction-based rather than relying exclusively on complete document snapshots for every keystroke.

The implementation should consider:

- Inverse operations.
- Grouping consecutive typing operations.
- Transaction boundaries.
- History limits.
- Selection restoration.
- Undoing structural transformations.
- Undoing formatting operations.

History is in-memory editing functionality and does not imply persistence.

## 5.7 State Subscriptions

The editor must provide an efficient subscription mechanism.

Consumers and rendering implementations should be able to subscribe to relevant changes without requiring complete document updates for every operation.

The engine should expose:

- Document changes.
- Selection changes.
- Editor state changes.
- Transaction events.
- Command results.

The subscription architecture should support granular updates and avoid unnecessary rendering work.

---

# 6. Platform Integration Architecture

Each platform has different input, lifecycle, and accessibility mechanisms.

The SDK must preserve platform-native behavior rather than attempting to force every platform into an identical implementation.

## 6.1 Platform Adapter Responsibilities

Every adapter is responsible for:

- Translating native input into editor intents.
- Managing text composition.
- Mapping native selections.
- Integrating keyboard behavior.
- Handling focus and blur.
- Handling clipboard interactions.
- Managing relevant platform gestures.
- Integrating accessibility mechanisms.
- Communicating platform lifecycle changes.

## 6.2 Text Input and IME

Mobile text editing is particularly sensitive to input behavior.

The architecture must account for:

- Predictive text.
- Autocorrection.
- Composition events.
- Multi-stage text input.
- Emoji.
- Unicode.
- Arabic and other right-to-left scripts.
- Mixed-direction content.
- Hardware keyboards.
- Platform-specific input behavior.

Composition must be modeled explicitly enough that intermediate input states do not corrupt the canonical document.

## 6.3 Platform Independence

Platform adapters must not own separate document models.

They should operate on the shared core and preserve its document invariants.

The platform integration layer may maintain transient platform-specific state where required, but canonical document changes must go through the shared editing engine.

---

# 7. Rendering Engine

The Rendering Engine is responsible for displaying and interacting with the document.

Each platform should implement its own rendering layer.

## 7.1 Editor Surface

The editor surface provides the main document editing area.

It should support:

- Vertical scrolling.
- Dynamic document layout.
- Focus management.
- Block interaction.
- Selection interaction.
- Keyboard-aware layout.
- Smooth rendering during frequent updates.

## 7.2 Block Rendering

Each registered block type must have a corresponding rendering implementation.

The rendering system should support:

- Built-in block renderers.
- Custom block renderers.
- Block-specific styling.
- Dynamic properties.
- Nested rendering.
- Read-only rendering where supported.

Custom renderers must interact with the editor through supported APIs instead of directly modifying internal document structures.

## 7.3 Rich-text Rendering

The rendering engine must display text with the correct marks and inline structures.

It should support:

- Bold.
- Italic.
- Underline.
- Strikethrough.
- Inline code.
- Links.
- Mixed formatting.
- Text selection.
- Cursor positioning.

The rendering implementation must preserve the relationship between visible text and canonical rich-text positions.

## 7.4 Editing Interface

The initial editor experience should include:

- Contextual formatting toolbar.
- Block insertion menu.
- Slash command menu.
- Block actions menu.
- List indentation controls.
- Drag-and-drop block reordering where supported.
- Selection handles.
- Keyboard-aware controls.

These features should be customizable and should not impose a single rigid visual design on all consumers.

## 7.5 Themes and Styling

The SDK should expose a theme system.

A theme should define:

- Colors.
- Typography.
- Font sizes.
- Font weights.
- Spacing.
- Block margins.
- Border styles.
- Corner radii.
- Selection appearance.
- Toolbar appearance.
- Interactive states.

Built-in themes should include light and dark variants.

The rendering layer should allow developers to customize theme tokens and provide custom renderers.

Visual consistency should be maintained at the design-system level, while each platform remains free to implement native UI conventions.

---

# 8. Cross-Platform Shared Core

Rust is the preferred implementation language for the shared core.

Its purpose is to provide one implementation of document semantics and editing behavior that can be consumed by multiple programming languages.

## 8.1 Rust Core Responsibilities

The Rust core should own:

- Document state.
- Block registry metadata.
- Rich-text structures.
- Document validation.
- Structural transformations.
- Commands.
- Operations.
- Transactions.
- Selection semantics.
- History.
- Core extension contracts.
- Serialization and deserialization.

The Rust core must not contain platform-specific rendering code.

It should avoid direct dependencies on React Native, Flutter, UIKit, SwiftUI, or Android UI frameworks.

## 8.2 Language Bindings

The core should expose a stable integration boundary.

Potential integrations include:

- Kotlin bindings for Android.
- Swift bindings for iOS.
- React Native integration through a suitable native bridge.
- Dart integration through Dart FFI.

UniFFI and native FFI mechanisms should be evaluated for the relevant boundaries.

The integration strategy must consider:

- Data conversion costs.
- Memory ownership.
- Error propagation.
- Async operations.
- Thread safety.
- Event delivery.
- API compatibility.
- Native library packaging.

The SDK should avoid repeatedly copying or serializing the complete document across the language boundary during frequent editing.

Instead, it should exchange focused commands, transactions, events, and incremental change descriptions.

## 8.3 Rust Core API

The core should expose stable concepts for:

- Creating an editor instance.
- Loading an initial document.
- Reading document state.
- Dispatching transactions.
- Executing commands.
- Reading and updating selection.
- Undo and redo.
- Subscribing to changes.
- Serializing and deserializing documents.
- Registering supported extensions.

The exact binding API may differ between languages, but the underlying semantics must remain consistent.

---

# 9. Extension and Customization System

Extensibility is a fundamental product requirement.

The SDK must allow developers to extend the editor without modifying its source code.

## 9.1 Extension Capabilities

The extension architecture should eventually support:

- Custom block types.
- Custom inline nodes.
- Custom commands.
- Custom keyboard shortcuts.
- Custom block renderers.
- Custom toolbar items.
- Custom menus.
- Custom themes.
- Custom editor plugins.
- Custom validation rules where permitted.

## 9.2 Extension Responsibilities

The core should define the platform-independent semantics and metadata of extensions.

Platform implementations should provide the actual rendering and native interaction implementations.

For example, a developer could register a custom task block once at the document-schema level and supply different renderers for React Native, Android, iOS, and Flutter.

A custom block must not require modifications to the shared core unless it requires new fundamental document or transaction capabilities.

The extension API must be designed with compatibility, validation, and lifecycle management in mind.

---

# 10. Public SDK API

The SDK should provide a developer-friendly public interface.

Developers should not need to understand the Rust implementation to use the editor.

Conceptually, the API should provide:

**Initialization**
- Create editor instance.
- Configure editor options.
- Provide initial document.
- Register extensions.
- Configure themes.

**Rendering**
- Render editor surface.
- Render read-only document.
- Customize block rendering.
- Customize toolbar and menus.

**Editing**
- Execute commands.
- Dispatch transactions.
- Access selection.
- Undo and redo.

**Events**
- Document changes.
- Selection changes.
- Editor lifecycle.
- Transaction notifications.
- Error notifications.

**Document access**
- Read document state.
- Export serialized document.
- Import a serialized document.
- Validate document structure.

**Customization**
- Register custom blocks.
- Register extensions.
- Customize themes.
- Customize commands.
- Customize platform rendering.

The API must be strongly typed in every supported language.

The SDK should expose a small, stable public surface and keep internal implementation details private.

---

# 11. Performance and Reliability Requirements

Performance is a core product requirement, not a final optimization phase.

The editor should provide responsive typing, stable selection, smooth scrolling, and efficient updates even with large documents.

## 11.1 Core Performance

The Rust core should optimize:

- Block lookup.
- Structural traversal.
- Transaction application.
- Rich-text transformations.
- Selection mapping.
- History operations.
- Change-set generation.

Avoid unnecessary full-document processing for localized editing operations.

## 11.2 Rendering Performance

Platform implementations should optimize:

- Granular state subscriptions.
- Incremental rendering.
- Block memoization where appropriate.
- Layout calculations.
- Text rendering.
- Scroll performance.
- Selection updates.
- Resource management.

Virtualization should be considered carefully because text selection, focus, keyboard interactions, and cursor positioning can depend on blocks remaining mounted.

## 11.3 Reliability

The SDK must provide:

- Atomic transactions.
- Strong document invariants.
- Predictable error handling.
- Safe document deserialization.
- Schema compatibility.
- Correct undo/redo.
- Stable block identity.
- Correct selection mapping.
- No lost committed document changes.
- No accidental cross-platform behavioral differences.

## 11.4 Initial Performance Targets

The following are proposed benchmark targets, not existing performance claims:

- Typing-to-visible-render latency: p95 under 50 ms.
- Local transaction processing: p95 under 10 ms.
- Unaffected block rerenders: zero for ordinary localized updates.
- No lost committed operations.
- Smooth scrolling targeting 60 FPS, with support for higher refresh rates where practical.

Targets must be validated on representative lower-end Android devices and supported iOS devices.

---

# 12. Cross-Platform Compatibility and Testing

The shared core must be validated independently of platform rendering.

## 12.1 Core Tests

Test:

- Document construction.
- Block insertion and deletion.
- Block movement.
- Nested structures.
- Rich-text transformations.
- Mark application.
- Transactions.
- Atomicity.
- Undo and redo.
- Selection mapping.
- Serialization.
- Deserialization.
- Invalid document handling.

## 12.2 Conformance Tests

Create a shared collection of test fixtures and expected results.

All platform bindings should demonstrate equivalent behavior for the same logical operations.

This prevents platform integrations from introducing different document semantics.

## 12.3 Platform Tests

Each platform must independently test:

- Native input.
- Keyboard lifecycle.
- Selection.
- Clipboard.
- Gestures.
- Accessibility.
- Rendering.
- Focus management.
- Large-document behavior.
- Platform lifecycle.

## 12.4 Stress Tests

Include:

- Thousands of blocks.
- Deep nesting.
- Long text blocks.
- Frequent transactions.
- Rapid typing.
- Repeated undo/redo.
- Large pasted content.
- Complex formatting.
- Arabic and mixed-direction text.
- Emoji and other multi-code-unit Unicode content.

---

# 13. Repository and Distribution Architecture

The SDK must live in its own independent Git repository.

It must not be located inside the Tally repository or depend on Tally source code.

The repository should use a modular structure that supports future platform expansion.

A conceptual structure:

```text
editor-sdk/
│
├── core/
│   ├── document-model/
│   ├── rich-text/
│   ├── editor-engine/
│   ├── transactions/
│   ├── history/
│   └── extensions/
│
├── bindings/
│   ├── kotlin/
│   ├── swift/
│   ├── dart/
│   └── ffi/
│
├── platforms/
│   ├── react-native/
│   ├── android/
│   ├── ios/
│   └── flutter/
│
├── specifications/
│   ├── document-format/
│   ├── editor-contracts/
│   └── platform-contracts/
│
├── tests/
│   ├── core/
│   ├── conformance/
│   └── integration/
│
├── examples/
│
├── docs/
│
├── scripts/
│
└── README.md
```

This is a target organization. Only the Rust core and initial React Native integration need to be implemented initially.

## 13.1 Distribution

Each platform should eventually have its own distribution mechanism.

- React Native: npm.
- Android: Maven Central.
- iOS: Swift Package Manager.
- Flutter: pub.dev.

Platform packages should depend on compatible versions of the shared core.

Versioning must distinguish core compatibility from platform integration compatibility where necessary.

---

# 14. Initial Development Strategy

The project should be implemented incrementally.

Future platform support must influence architectural decisions from the beginning, but it must not become a reason to implement every platform simultaneously.

## Phase 1: Architecture and Specification

- Finalize product scope.
- Define core architecture.
- Define document schema.
- Define block system.
- Define rich-text representation.
- Define transaction semantics.
- Define selection semantics.
- Define platform-neutral contracts.
- Evaluate Rust FFI strategy.

**Deliverable:** Approved architecture specification.

## Phase 2: Rust Core Foundation

- Set up Rust workspace.
- Implement document model.
- Implement block registry.
- Implement document invariants.
- Implement structural indexes.
- Implement rich-text structures.
- Implement document transformations.
- Implement serialization.

**Deliverable:** A fully testable document model independent of any UI framework.

## Phase 3: Editor Engine

- Editor state.
- Commands.
- Operations.
- Transactions.
- Selection.
- History.
- Change notifications.
- Plugin contracts.

**Deliverable:** A working editor engine that can modify documents without a visual interface.

## Phase 4: React Native Integration

React Native is the first actual consumer implementation.

- Integrate Rust core.
- Establish native bridge.
- Implement input adapter.
- Implement block renderer.
- Implement rich-text rendering.
- Implement toolbar and menus.
- Implement mobile interaction behavior.
- Validate Android and iOS.

**Deliverable:** A functional standalone React Native editor SDK.

## Phase 5: Customization and Extensions

- Custom block definitions.
- Custom renderers.
- Custom commands.
- Custom toolbar actions.
- Theme customization.
- Plugin registration.

**Deliverable:** Developers can extend the editor without modifying the SDK source.

## Phase 6: Performance and Reliability

- Benchmark Rust operations.
- Profile native integration.
- Optimize rendering.
- Validate text input.
- Run stress tests.
- Validate document correctness.
- Test large documents.

**Deliverable:** A stable, benchmarked editor implementation.

## Phase 7: SDK Packaging and Release

- Public API stabilization.
- npm packaging.
- Independent example application.
- Installation documentation.
- API documentation.
- CI/CD.
- Release automation.
- Versioning.

**Deliverable:** Public beta and eventual stable release.

## Phase 8: Future Platform Expansion

When the shared core and React Native integration are mature:

- Implement Kotlin bindings and native Android rendering.
- Implement Swift bindings and native iOS rendering.
- Implement Dart integration and Flutter rendering.
- Reuse shared document and editing semantics.
- Run cross-platform conformance tests.

**Deliverable:** Multiple platform implementations powered by the same shared editor core.

---

# 15. Explicit Non-Goals for the Initial Release

The first release must remain focused.

It should not attempt to provide:

- Real-time collaboration.
- Cloud synchronization.
- Offline synchronization.
- Database integration.
- Authentication.
- Document sharing infrastructure.
- Comments and permission systems.
- AI assistants.
- Document management.
- A complete note-taking application.
- Multiple rendering implementations simultaneously.

The initial goal is to build an excellent document editing SDK.

---

# 16. Definition of Success

The SDK will be considered successful when:

1. Its Rust core can operate independently of any mobile UI framework.
2. Its document model supports structured, extensible block-based documents.
3. Its editor engine provides reliable editing, transactions, selection, and history.
4. Its React Native implementation provides a smooth and professional mobile editing experience.
5. External developers can install the SDK without accessing its source repository.
6. Developers can customize and extend its functionality through public APIs.
7. Tally can consume the SDK without containing any of its internal editor implementation.
8. The same document can eventually be consumed across native and cross-platform implementations without changing its canonical structure or editing semantics.
9. Platform-specific rendering and interaction remain independent of the shared Rust core.
10. The architecture can expand to additional platforms without requiring separate document and editing engines.

---

# Final Product Definition

This project is a **Rust-powered, cross-platform, block-based document editor SDK** that provides a shared document model and editing engine with independent platform-specific rendering and integration layers.

It is designed to enable developers to embed a sophisticated Notion-like document editor into their applications through a simple, extensible, and strongly typed API.

Its core is independent of UI frameworks, its platform implementations are independently distributable, and its document semantics remain consistent across all supported environments.

The SDK is an independent product with its own repository, development lifecycle, documentation, releases, and public API. Tally is its first consumer, not its architectural dependency.