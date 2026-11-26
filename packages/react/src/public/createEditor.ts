import { ClipboardController } from '../adapter/ClipboardController';
import { GeometryRegistry } from '../adapter/GeometryRegistry';
import type { CreateNativeBridgeOptions } from '../bridge/NativeBridge';
import { NativeBridgeClient } from '../bridge/NativeBridge';
import {
  BlockRendererRegistry,
  InlineRendererRegistry,
} from '../render/BlockRendererRegistry';
import { EditorStore } from '../store/EditorStore';
import { InteractionStore } from '../store/InteractionStore';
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

export interface CreateEditorOptions
  extends Omit<CreateNativeBridgeOptions, 'manifestJson' | 'unknownBlockPolicy'> {
  readonly initialDocumentJson?: string | undefined;
  readonly initialDocument?: string | Record<string, unknown> | undefined;
  readonly readOnly?: boolean | undefined;
  readonly extensions?: EditorExtensionsInput | undefined;
  readonly blockRenderers?: BlockRendererRegistry | undefined;
  readonly inlineRenderers?: InlineRendererRegistry | undefined;
  readonly keymap?: readonly KeyBinding[] | undefined;
  readonly strictSchema?: boolean | undefined;
  readonly onTransaction?: ((event: EditorTransactionEvent) => void) | undefined;
  readonly onDocumentChange?: ((event: DocumentChangeEvent) => void) | undefined;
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

export class RavzEditor {
  private readonly bridge: NativeBridgeClient;
  private readonly store: EditorStore;
  private readonly interactions: InteractionStore;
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
    if (options.onTransaction) this.txListeners.add(options.onTransaction);
    if (options.onDocumentChange) this.docChangeListeners.add(options.onDocumentChange);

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
        if (blk.renderer) blockRenderers.registerCustom(blk.typeId, blk.renderer);
      }
      for (const inl of options.extensions.inlines ?? []) {
        if (inl.renderer) inlineRenderers.register(inl.kind, inl.renderer);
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
    this.interactions = new InteractionStore();
    this.geometry = new GeometryRegistry();
    const clipboard = new ClipboardController(this.bridge, this.store);

    this.store.subscribeDelta((delta) => {
      for (const deletedId of delta.changeSet.deletedBlocks) {
        this.geometry.deleteBlock(deletedId);
      }
      this.emitTransactionEvents(delta);
    });

    attachInternalEditorAccess(this, {
      store: this.store,
      interactions: this.interactions,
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

  setAccessibilityAnnouncer(fn: ((announcement: string) => void) | undefined): void {
    this.announcer = fn;
  }

  getSnapshot(): FullStateSnapshot {
    return this.store.getFullSnapshot();
  }

  getDocument(): DocumentSnapshot {
    return this.store.getDocumentSnapshot();
  }

  getRevision(): number {
    return this.store.getRevision();
  }

  getDocumentMetadata(): Readonly<Record<string, PropertyValueJson>> {
    return this.store.getDocumentMetadata();
  }

  getConvertibleTargets(blockType: string): readonly string[] {
    return this.store.getConvertibleTargets(blockType);
  }

  getBlock(blockId: BlockIdString): BlockSnapshot | undefined {
    return this.store.getBlock(blockId);
  }

  getRootIds(): readonly BlockIdString[] {
    return this.store.getRootIds();
  }

  getSelection(): SelectionSnapshot {
    return this.store.getSelection();
  }

  getToolbarState(): ToolbarSnapshot {
    return this.store.getToolbarState();
  }

  canUndo(): boolean {
    return this.store.getToolbarState().canUndo;
  }

  canRedo(): boolean {
    return this.store.getToolbarState().canRedo;
  }

  dispatchCommand(command: CommandInput): ChangeSetSnapshot {
    return this.runGuarded('dispatchCommand', () => {
      const delta = this.bridge.dispatchCommand(command);
      this.store.applyDelta(delta);
      this.announceStructuralChange(command.type, delta);
      return delta.changeSet;
    });
  }

  dispatchIntent(intent: InputIntentInput): ChangeSetSnapshot {
    return this.runGuarded('dispatchIntent', () => {
      const delta = this.bridge.dispatchIntent(intent);
      this.store.applyDelta(delta);
      return delta.changeSet;
    });
  }

  canExecute(command: CommandInput): boolean {
    return this.bridge.canExecute(command);
  }

  setSelection(selection: SelectionInput): ChangeSetSnapshot {
    return this.runGuarded('setSelection', () => {
      try {
        const delta = this.bridge.setSelection(selection);
        this.store.applyDelta(delta);
        return delta.changeSet;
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

  setMode(mode: EditorModeName): ChangeSetSnapshot {
    return this.runGuarded('setMode', () => {
      const delta = this.bridge.setMode(mode);
      this.store.applyDelta(delta);
      return delta.changeSet;
    });
  }

  setReadOnly(readOnly: boolean): ChangeSetSnapshot {
    return this.setMode(readOnly ? 'readOnly' : 'editable');
  }

  undo(): ChangeSetSnapshot {
    return this.runGuarded('undo', () => {
      const delta = this.bridge.undo();
      this.store.applyDelta(delta);
      return delta.changeSet;
    });
  }

  redo(): ChangeSetSnapshot {
    return this.runGuarded('redo', () => {
      const delta = this.bridge.redo();
      this.store.applyDelta(delta);
      return delta.changeSet;
    });
  }

  loadSerialized(docJson: string): void {
    this.runGuarded('loadSerialized', () => {
      const snapshot = this.bridge.loadSerialized(docJson);
      this.interactions.closeAllMenus();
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

  replaceDocument(document: string | Record<string, unknown>): void {
    this.loadSerialized(normalizeDocInput(document));
  }

  validateDocument(document: string | Record<string, unknown>): ValidationResult {
    return this.bridge.validateSerialized(normalizeDocInput(document));
  }

  exportSerialized(): string {
    return this.bridge.exportSerialized();
  }

  exportDocument(): Record<string, unknown> {
    return JSON.parse(this.bridge.exportSerialized()) as Record<string, unknown>;
  }

  extractSlice(): DocumentSliceWire {
    return this.bridge.extractSlice();
  }

  subscribeChange(listener: (delta: DeltaPayload) => void): () => void {
    return this.store.subscribeDelta(listener);
  }

  subscribe(listener: (event: EditorTransactionEvent) => void): () => void {
    this.txListeners.add(listener);
    return () => {
      this.txListeners.delete(listener);
    };
  }

  subscribeDocumentChange(listener: (event: DocumentChangeEvent) => void): () => void {
    this.docChangeListeners.add(listener);
    return () => {
      this.docChangeListeners.delete(listener);
    };
  }

  isDestroyed(): boolean {
    return this.bridge.isDestroyed();
  }

  destroy(): void {
    if (this.inMutationDispatch) {
      this.pendingDestroyAfterDispatch = true;
      return;
    }
    this.interactions.closeAllMenus();
    this.txListeners.clear();
    this.docChangeListeners.clear();
    this.store.clearAllListeners();
    this.bridge.destroy();
  }

  private announceStructuralChange(commandType: string, delta: DeltaPayload): void {
    const announce = this.announcer;
    if (typeof announce !== 'function') return;
    if (delta.changeSet.movedBlocks.length > 0) {
      announce('Moved block');
    } else if (
      delta.changeSet.deletedBlocks.length > 0 &&
      (commandType === 'DeleteSelectionOrBlock' || commandType === 'DeleteBlocks')
    ) {
      announce('Deleted block');
    }
  }
}

export function createEditor(options: CreateEditorOptions = {}): RavzEditor {
  return new RavzEditor(options);
}
