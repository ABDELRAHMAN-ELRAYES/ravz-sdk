import { buildStructuralAnnouncement } from '../adapter/AccessibilityProps';
import { ClipboardController } from '../adapter/ClipboardController';
import { GeometryRegistry } from '../adapter/GeometryRegistry';
import { EditorInputAdapter } from '../adapter/InputController';
import type { CreateNativeBridgeOptions } from '../bridge/NativeBridge';
import { NativeBridgeClient } from '../bridge/NativeBridge';
import {
  BlockRendererRegistry,
  InlineRendererRegistry,
} from '../render/BlockRendererRegistry';
import { EditorStore } from '../store/EditorStore';
import type {
  BlockIdString,
  BlockSnapshot,
  ChangeSetSnapshot,
  CommandInput,
  DeltaPayload,
  DocumentChangeEvent,
  DocumentSliceWire,
  DocumentSnapshot,
  EditorModeName,
  EditorTransactionEvent,
  FullStateSnapshot,
  InputIntentInput,
  PropertyValueJson,
  SelectionInput,
  SelectionSnapshot,
  ToolbarSnapshot,
  TransactionKindName,
  TransactionOriginName,
  ValidationResult,
} from '../types/wire';
import { RavzSdkError } from '../types/wire';
import type { EditorExtensionsInput } from './extensions';
import { buildExtensionManifest } from './extensions';
import { attachInternalEditorAccess } from './internalAccess';
import type { KeyBinding } from './keymap';
import { KeymapResolver } from './keymap';

/**
 * Configuration options for {@link createEditor} (`§8.1`, `§8.2`).
 */
export interface CreateEditorOptions
  extends Omit<CreateNativeBridgeOptions, 'manifestJson' | 'unknownBlockPolicy'> {
  /** Optional canonical v1 serialized JSON document (or parsed object) to load immediately on creation. */
  readonly initialDocumentJson?: string | undefined;
  /** Alias for `initialDocumentJson` accepting either a JSON string or serialized envelope object. */
  readonly initialDocument?: string | Record<string, unknown> | undefined;
  /** Initial read-only flag (`true` sets `mode: 'readOnly'`). */
  readonly readOnly?: boolean | undefined;
  /** Declarative custom blocks, inline nodes, commands, and custom renderers sealed pre-init. */
  readonly extensions?: EditorExtensionsInput | undefined;
  /** Optional custom block renderer registry cloned and sealed at editor construction. */
  readonly blockRenderers?: BlockRendererRegistry | undefined;
  /** Optional custom inline renderer registry cloned and sealed at editor construction. */
  readonly inlineRenderers?: InlineRendererRegistry | undefined;
  /** Optional user keymap overrides taking highest precedence (`userOverride > customExtension > builtinDefault`). */
  readonly keymap?: readonly KeyBinding[] | undefined;
  /** When `true`, unknown non-`core.*` blocks in loaded JSON are rejected (`Reject`); default `false` preserves inert blocks. */
  readonly strictSchema?: boolean | undefined;
  /** Invoked on every committed transaction or state update (including selection/mode updates). */
  readonly onTransaction?: ((event: EditorTransactionEvent) => void) | undefined;
  /** Invoked ONLY when canonical document content, structure, or metadata actually changes (`docChanged === true`). */
  readonly onDocumentChange?: ((event: DocumentChangeEvent) => void) | undefined;
  /** Accessibility announcement callback triggered on structural mutations. */
  readonly announceAccessibility?: ((announcement: string) => void) | undefined;
}

function normalizeDocInput(input: string | Record<string, unknown>): string {
  return typeof input === 'string' ? input : JSON.stringify(input);
}

function computeDocChanged(cs: ChangeSetSnapshot, delta?: DeltaPayload): boolean {
  if (typeof delta?.docChanged === 'boolean') return delta.docChanged;
  if (typeof cs.docChanged === 'boolean') return cs.docChanged;
  return (
    cs.insertedBlocks.length > 0 ||
    cs.updatedBlocks.length > 0 ||
    cs.deletedBlocks.length > 0 ||
    cs.movedBlocks.length > 0 ||
    cs.affectedParents.length > 0 ||
    cs.metadataChanged === true
  );
}

/**
 * High-level headless editor controller encapsulating Rust core ownership, undo/redo,
 * serialization, validation, and transaction/document-change subscriptions (`API-001`, `§8`).
 */
export class RavzEditor {
  private readonly bridge: NativeBridgeClient;
  private readonly store: EditorStore;
  private readonly adapter: EditorInputAdapter;
  private readonly geometry: GeometryRegistry;
  private announcer?: ((announcement: string) => void) | undefined;
  private readonly txListeners = new Set<(event: EditorTransactionEvent) => void>();
  private readonly docChangeListeners = new Set<(event: DocumentChangeEvent) => void>();
  private inMutationDispatch = false;
  private pendingDestroyAfterDispatch = false;

  constructor(options: CreateEditorOptions = {}) {
    const manifestJson = options.extensions
      ? buildExtensionManifest(options.extensions)
      : undefined;
    const unknownBlockPolicy = options.strictSchema ? 'reject' : 'preserve';
    const resolvedMode: EditorModeName | undefined =
      options.readOnly === true ? 'readOnly' : options.mode;

    this.bridge = new NativeBridgeClient({
      ...options,
      mode: resolvedMode,
      manifestJson,
      unknownBlockPolicy,
    });
    this.announcer = options.announceAccessibility;
    if (options.onTransaction) {
      this.txListeners.add(options.onTransaction);
    }
    if (options.onDocumentChange) {
      this.docChangeListeners.add(options.onDocumentChange);
    }

    const rawInitialDoc =
      options.initialDocumentJson ??
      (options.initialDocument !== undefined
        ? normalizeDocInput(options.initialDocument)
        : undefined);

    const initialSnapshot = rawInitialDoc
      ? this.bridge.loadSerialized(rawInitialDoc)
      : this.bridge.getStateSnapshot();

    const blockRenderers = options.blockRenderers
      ? options.blockRenderers.clone()
      : new BlockRendererRegistry();
    const inlineRenderers = options.inlineRenderers
      ? options.inlineRenderers.clone()
      : new InlineRendererRegistry();

    const extensionBindings: KeyBinding[] = [];
    if (options.extensions) {
      for (const blk of options.extensions.blocks ?? []) {
        if (blk.renderer) {
          blockRenderers.registerCustom(blk.typeId, blk.renderer);
        }
      }
      for (const inl of options.extensions.inlines ?? []) {
        if (inl.renderer) {
          inlineRenderers.register(inl.kind, inl.renderer);
        }
      }
      for (const cmd of options.extensions.commands ?? []) {
        if (cmd.shortcut) {
          extensionBindings.push({
            ...cmd.shortcut,
            command: { type: 'Custom', name: cmd.id, args: {} },
          });
        }
      }
    }
    blockRenderers.seal();
    inlineRenderers.seal();

    const keymapResolver = new KeymapResolver({
      userOverrides: options.keymap,
      extensionBindings,
    });

    this.store = new EditorStore(initialSnapshot);
    this.geometry = new GeometryRegistry();
    this.adapter = new EditorInputAdapter(this.bridge, this.store, keymapResolver);
    const clipboard = new ClipboardController(this.bridge, this.store);

    // Forward every delta applied through EditorStore (whether from RavzEditor, EditorInputAdapter, or ClipboardController)
    // to transaction & document-change listeners and prune deleted block geometry (`RC-16`).
    this.store.subscribeDelta((delta) => {
      for (const deletedId of delta.changeSet.deletedBlocks) {
        this.geometry.deleteBlock(deletedId);
      }
      this.emitTransactionEvents(delta);
    });

    attachInternalEditorAccess(this, {
      store: this.store,
      adapter: this.adapter,
      clipboard,
      geometry: this.geometry,
      blockRenderers,
      inlineRenderers,
      extensionKeymap: keymapResolver,
    });
  }

  private guardNotReentrant(opName: string): void {
    if (this.inMutationDispatch) {
      throw new RavzSdkError(
        'API-REENTRANT-DISPATCH',
        `Synchronous reentrant '${opName}' inside a transaction listener is forbidden; schedule follow-up mutations asynchronously`,
      );
    }
  }

  private runGuarded<T>(opName: string, fn: () => T): T {
    this.guardNotReentrant(opName);
    this.inMutationDispatch = true;
    try {
      return fn();
    } finally {
      this.inMutationDispatch = false;
      if (this.pendingDestroyAfterDispatch) {
        this.pendingDestroyAfterDispatch = false;
        this.destroy();
      }
    }
  }

  private emitTransactionEvents(delta: DeltaPayload): void {
    const prevDispatch = this.inMutationDispatch;
    this.inMutationDispatch = true;
    try {
      const cs = delta.changeSet;
      const kind: TransactionKindName = delta.kind ?? cs.kind ?? 'stateOnly';
      const origin: TransactionOriginName = delta.origin ?? cs.origin ?? 'command';
      const docChanged = computeDocChanged(cs, delta);

      if (this.txListeners.size > 0) {
        const txEvent: EditorTransactionEvent = {
          revision: delta.revision,
          kind,
          origin,
          docChanged,
          changeSet: cs,
          delta,
        };
        for (const listener of Array.from(this.txListeners)) {
          listener(txEvent);
        }
      }

      if (docChanged && this.docChangeListeners.size > 0) {
        const docEvent: DocumentChangeEvent = {
          revision: delta.revision,
          kind,
          origin,
          changeSet: cs,
          exportSerialized: () => this.exportSerialized(),
        };
        for (const listener of Array.from(this.docChangeListeners)) {
          listener(docEvent);
        }
      }
    } finally {
      this.inMutationDispatch = prevDispatch;
      if (!prevDispatch && this.pendingDestroyAfterDispatch) {
        this.pendingDestroyAfterDispatch = false;
        this.destroy();
      }
    }
  }

  /** Registers or clears the screen-reader announcement callback. */
  setAccessibilityAnnouncer(fn: ((announcement: string) => void) | undefined): void {
    this.announcer = fn;
  }

  /** Returns the current immutable editor state snapshot (including selection & toolbar). */
  getSnapshot(): FullStateSnapshot {
    return this.store.getFullSnapshot();
  }

  /** Returns the canonical document snapshot (excluding transient UI/selection state). */
  getDocument(): DocumentSnapshot {
    return this.store.getDocumentSnapshot();
  }

  /** Returns the current document revision counter (increments exclusively on document mutations). */
  getRevision(): number {
    return this.store.getRevision();
  }

  /** Returns document-level metadata attributes (e.g. `title`). */
  getDocumentMetadata(): Readonly<Record<string, PropertyValueJson>> {
    return this.store.getDocumentMetadata();
  }

  /** Returns registered convertible target block types for `blockType`. */
  getConvertibleTargets(blockType: string): readonly string[] {
    return this.store.getConvertibleTargets(blockType);
  }

  /** Returns the immutable snapshot for a single block if present. */
  getBlock(blockId: BlockIdString): BlockSnapshot | undefined {
    return this.store.getBlock(blockId);
  }

  /** Returns ordered root-level block IDs. */
  getRootIds(): readonly BlockIdString[] {
    return this.store.getRootIds();
  }

  /** Returns the active block-addressed selection snapshot. */
  getSelection(): SelectionSnapshot {
    return this.store.getSelection();
  }

  /** Returns the active formatting/undo/mode toolbar state snapshot. */
  getToolbarState(): ToolbarSnapshot {
    return this.store.getToolbarState();
  }

  canUndo(): boolean {
    return this.store.getToolbarState().canUndo;
  }

  canRedo(): boolean {
    return this.store.getToolbarState().canRedo;
  }

  /** Executes a two-phase validated editor command synchronously through Rust core. */
  dispatchCommand(command: CommandInput): ChangeSetSnapshot {
    return this.runGuarded('dispatchCommand', () => {
      const delta = this.bridge.dispatchCommand(command);
      this.store.applyDelta(delta);
      this.announceStructuralChange(command.type, delta);
      return delta.changeSet;
    });
  }

  /** Dispatches a platform text/IME input intent through Rust core. */
  dispatchIntent(intent: InputIntentInput): ChangeSetSnapshot {
    return this.runGuarded('dispatchIntent', () => {
      const delta = this.bridge.dispatchIntent(intent);
      this.store.applyDelta(delta);
      return delta.changeSet;
    });
  }

  /** Evaluates command preconditions without mutating document state or history. */
  canExecute(command: CommandInput): boolean {
    return this.bridge.canExecute(command);
  }

  /** Updates the canonical editor selection (UTF-16 or UTF-8) without incrementing document revision. */
  setSelection(selection: SelectionInput): ChangeSetSnapshot {
    return this.runGuarded('setSelection', () => {
      try {
        return this.adapter.setSelection(selection);
      } catch (err) {
        // SEL-CAPABILITY-INVALID is expected when a cross-block selection or
        // navigation lands on a block with TextCapability::None (e.g. unregistered
        // custom blocks preserved via the 'preserve' policy). Silently return a
        // no-op changeset rather than surfacing a console error.
        if (err instanceof RavzSdkError && err.code === 'SEL-CAPABILITY-INVALID') {
          return {
            revision: this.store.getRevision(),
            kind: 'stateOnly' as const,
            origin: 'api' as const,
            docChanged: false,
            insertedBlocks: [],
            updatedBlocks: [],
            deletedBlocks: [],
            movedBlocks: [],
            affectedParents: [],
            metadataChanged: false,
            selectionChanged: false,
            activeMarksChanged: false,
            historyChanged: false,
            compositionChanged: false,
          };
        }
        throw err;
      }
    });
  }

  /** Switches mutability mode (`'editable'` or `'readOnly'`). */
  setMode(mode: EditorModeName): ChangeSetSnapshot {
    return this.runGuarded('setMode', () => {
      const delta = this.bridge.setMode(mode);
      this.store.applyDelta(delta);
      return delta.changeSet;
    });
  }

  /** Convenience helper toggling read-only mode on the unified editor instance. */
  setReadOnly(readOnly: boolean): ChangeSetSnapshot {
    return this.setMode(readOnly ? 'readOnly' : 'editable');
  }

  /** Reverts the top grouped history entry. */
  undo(): ChangeSetSnapshot {
    return this.runGuarded('undo', () => {
      const delta = this.bridge.undo();
      this.store.applyDelta(delta);
      return delta.changeSet;
    });
  }

  /** Re-applies the top undone history entry. */
  redo(): ChangeSetSnapshot {
    return this.runGuarded('redo', () => {
      const delta = this.bridge.redo();
      this.store.applyDelta(delta);
      return delta.changeSet;
    });
  }

  /** Replaces the active document with a validated canonical v1 JSON payload. */
  loadSerialized(docJson: string): void {
    this.runGuarded('loadSerialized', () => {
      const snapshot = this.bridge.loadSerialized(docJson);
      this.store.hydrateFromSnapshot(snapshot);
      const replaceCs: ChangeSetSnapshot = {
        revision: snapshot.revision,
        kind: 'documentReplace',
        origin: 'api',
        docChanged: true,
        insertedBlocks: [...snapshot.rootIds],
        updatedBlocks: [],
        deletedBlocks: [],
        movedBlocks: [],
        affectedParents: ['root'],
        metadataChanged: true,
        selectionChanged: true,
        activeMarksChanged: true,
        historyChanged: true,
        compositionChanged: false,
      };
      this.emitTransactionEvents({
        revision: snapshot.revision,
        kind: 'documentReplace',
        origin: 'api',
        docChanged: true,
        changeSet: replaceCs,
        upsertedBlocks: snapshot.blocks,
        parentChildren: snapshot.childrenByParent,
        documentMetadata: snapshot.documentMetadata ?? {},
        selection: snapshot.selection,
        toolbar: snapshot.toolbar,
        composition: snapshot.composition,
      });
    });
  }

  /** Alias for `loadSerialized` accepting a JSON string or serialized document object (`§8.2`). */
  replaceDocument(document: string | Record<string, unknown>): void {
    this.loadSerialized(normalizeDocInput(document));
  }

  /** Validates a serialized document against the editor's sealed schema without mutating state (`§8.2`). */
  validateDocument(document: string | Record<string, unknown>): ValidationResult {
    return this.bridge.validateSerialized(normalizeDocInput(document));
  }

  /** Exports the canonical serialized JSON document string. */
  exportSerialized(): string {
    return this.bridge.exportSerialized();
  }

  /** Exports the canonical serialized JSON document parsed as a plain object (`§8.2`). */
  exportDocument(): Record<string, unknown> {
    return JSON.parse(this.bridge.exportSerialized()) as Record<string, unknown>;
  }

  /** Extracts the active selection as a serializable document slice. */
  extractSlice(): DocumentSliceWire {
    return this.bridge.extractSlice();
  }

  /** Subscribes to incremental post-transaction delta payloads. */
  subscribeChange(listener: (delta: DeltaPayload) => void): () => void {
    return this.store.subscribeDelta(listener);
  }

  /** Subscribes to structured `EditorTransactionEvent`s (`§4.5`, `§8.2`). */
  subscribe(listener: (event: EditorTransactionEvent) => void): () => void {
    this.txListeners.add(listener);
    return () => {
      this.txListeners.delete(listener);
    };
  }

  /** Subscribes exclusively to document-mutating transactions (`docChanged === true`, `§8.2`). */
  subscribeDocumentChange(listener: (event: DocumentChangeEvent) => void): () => void {
    this.docChangeListeners.add(listener);
    return () => {
      this.docChangeListeners.delete(listener);
    };
  }

  isDestroyed(): boolean {
    return this.bridge.isDestroyed();
  }

  /** Deterministically destroys the underlying Rust handle, subscriptions, and native allocations. */
  destroy(): void {
    if (this.inMutationDispatch) {
      this.pendingDestroyAfterDispatch = true;
      return;
    }
    this.txListeners.clear();
    this.docChangeListeners.clear();
    this.store.clearAllListeners();
    this.bridge.destroy();
  }

  private announceStructuralChange(commandType: string, delta: DeltaPayload): void {
    const announce = this.announcer;
    if (typeof announce !== 'function') return;
    if (delta.changeSet.movedBlocks.length > 0) {
      announce(buildStructuralAnnouncement('moved', 'block'));
    } else if (
      delta.changeSet.deletedBlocks.length > 0 &&
      (commandType === 'DeleteSelectionOrBlock' || commandType === 'DeleteBlocks')
    ) {
      announce(buildStructuralAnnouncement('deleted', 'block'));
    }
  }
}

/** Creates a sealed, deterministic {@link RavzEditor} instance. */
export function createEditor(options: CreateEditorOptions = {}): RavzEditor {
  return new RavzEditor(options);
}
