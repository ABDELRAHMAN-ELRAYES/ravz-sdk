import type {
  BlockIdString,
  BlockSnapshot,
  CompositionSnapshot,
  DeltaPayload,
  DocumentSnapshot,
  FullStateSnapshot,
  MarkSnapshot,
  ParentKey,
  PropertyValueJson,
  SelectionSnapshot,
  ToolbarSnapshot,
} from '../types/wire';
import { EMPTY_CHILD_IDS, applyParentChildrenDelta, freezeShallowBlock } from './deltaPatch';

export type StoreListener = () => void;
export type DeltaListener = (delta: DeltaPayload) => void;

// Equality helpers extracted to ./equality
import { marksEqual, selectionsEqual, toolbarsEqual, compositionsEqual } from './equality';


/**
 * Granular external store driving `React.useSyncExternalStore` (`ADR-R05`, `RND-001`).
 *
 * Guarantees reference identity (`prev === next`) for all unaffected `BlockSnapshot`s and
 * `parentChildren` arrays across localized delta commits, with zero `JSON.stringify` overhead (`RC-16`).
 */
export class EditorStore {
  private documentId: string;
  private revision: number;
  private documentMetadata: Readonly<Record<string, PropertyValueJson>>;
  private convertibleTargets: Readonly<Record<string, readonly string[]>>;
  private blocks = new Map<BlockIdString, BlockSnapshot>();
  private childrenByParent = new Map<ParentKey, readonly BlockIdString[]>();
  private selection: SelectionSnapshot;
  private toolbar: ToolbarSnapshot;
  private composition: CompositionSnapshot | null;

  private blockListeners = new Map<BlockIdString, Set<StoreListener>>();
  private parentListeners = new Map<ParentKey, Set<StoreListener>>();
  private selectionListeners = new Set<StoreListener>();
  private toolbarListeners = new Set<StoreListener>();
  private compositionListeners = new Set<StoreListener>();
  private metadataListeners = new Set<StoreListener>();
  private deltaListeners = new Set<DeltaListener>();

  constructor(initial: FullStateSnapshot) {
    this.documentId = initial.documentId;
    this.revision = initial.revision;
    this.documentMetadata = Object.freeze({ ...(initial.documentMetadata ?? {}) });
    this.convertibleTargets = Object.freeze({ ...(initial.convertibleTargets ?? {}) });
    this.selection = initial.selection;
    this.toolbar = initial.toolbar;
    this.composition = initial.composition;
    this.hydrateInternal(initial, false);
  }

  hydrateFromSnapshot(snapshot: FullStateSnapshot): void {
    this.hydrateInternal(snapshot, true);
  }

  private hydrateInternal(snapshot: FullStateSnapshot, emitNotifications: boolean): void {
    const prevBlockIds = new Set(this.blocks.keys());
    const prevParents = new Set(this.childrenByParent.keys());

    this.documentId = snapshot.documentId;
    this.revision = snapshot.revision;
    this.documentMetadata = Object.freeze({ ...(snapshot.documentMetadata ?? {}) });
    if (snapshot.convertibleTargets) {
      this.convertibleTargets = Object.freeze({ ...snapshot.convertibleTargets });
    }
    this.blocks.clear();
    for (const blk of snapshot.blocks) {
      this.blocks.set(blk.id, freezeShallowBlock(blk));
      prevBlockIds.add(blk.id);
    }

    this.childrenByParent.clear();
    this.childrenByParent.set('root', Object.freeze([...snapshot.rootIds]));
    prevParents.add('root');
    for (const [parentKey, ids] of Object.entries(snapshot.childrenByParent)) {
      this.childrenByParent.set(parentKey as ParentKey, Object.freeze([...ids]));
      prevParents.add(parentKey as ParentKey);
    }

    this.selection = snapshot.selection;
    this.toolbar = snapshot.toolbar;
    this.composition = snapshot.composition;

    if (emitNotifications) {
      for (const id of prevBlockIds) {
        this.notifyBlock(id);
      }
      for (const p of prevParents) {
        this.notifyParent(p);
      }
      this.notifySet(this.metadataListeners);
      this.notifySet(this.selectionListeners);
      this.notifySet(this.toolbarListeners);
      this.notifySet(this.compositionListeners);
    }
  }

  /**
   * Applies a compact FFI `DeltaPayload` (`FFI-003`), mutating ONLY touched block & parent
   * references and notifying ONLY affected topic/block subscribers (`RND-001`).
   */
  applyDelta(delta: DeltaPayload): void {
    this.revision = delta.revision;
    const cs = delta.changeSet;

    const dirtyBlockIds = new Set<BlockIdString>();

    for (const delId of cs.deletedBlocks) {
      if (this.blocks.delete(delId)) {
        dirtyBlockIds.add(delId);
      }
      this.childrenByParent.delete(delId);
    }

    for (const upserted of delta.upsertedBlocks) {
      this.blocks.set(upserted.id, freezeShallowBlock(upserted));
      dirtyBlockIds.add(upserted.id);
    }

    const dirtyParents = applyParentChildrenDelta(this.childrenByParent, delta);

    let metadataChanged = false;
    if (delta.documentMetadata !== undefined) {
      this.documentMetadata = Object.freeze({ ...delta.documentMetadata });
      metadataChanged = true;
    }

    const prevSelection = this.selection;
    this.selection = delta.selection;
    const prevToolbar = this.toolbar;
    this.toolbar = delta.toolbar;
    const prevComposition = this.composition;
    this.composition = delta.composition;

    for (const id of dirtyBlockIds) {
      this.notifyBlock(id);
    }
    for (const p of dirtyParents) {
      this.notifyParent(p);
    }
    if (metadataChanged || cs.metadataChanged) {
      this.notifySet(this.metadataListeners);
    }
    if (cs.selectionChanged || !selectionsEqual(prevSelection, this.selection)) {
      this.notifySet(this.selectionListeners);
    }
    if (cs.activeMarksChanged || cs.historyChanged || !toolbarsEqual(prevToolbar, this.toolbar)) {
      this.notifySet(this.toolbarListeners);
    }
    if (cs.compositionChanged || !compositionsEqual(prevComposition, this.composition)) {
      this.notifySet(this.compositionListeners);
    }

    // Snapshot listeners array so listener mutations during iteration are safe
    const listeners = Array.from(this.deltaListeners);
    for (const fn of listeners) {
      fn(delta);
    }
  }

  getDocumentId(): string {
    return this.documentId;
  }

  getRevision(): number {
    return this.revision;
  }

  getDocumentMetadata(): Readonly<Record<string, PropertyValueJson>> {
    return this.documentMetadata;
  }

  getConvertibleTargets(blockType: string): readonly string[] {
    return this.convertibleTargets[blockType] ?? EMPTY_CHILD_IDS;
  }

  getBlock(blockId: BlockIdString): BlockSnapshot | undefined {
    return this.blocks.get(blockId);
  }

  getChildIds(parentKey: ParentKey): readonly BlockIdString[] {
    return this.childrenByParent.get(parentKey) ?? EMPTY_CHILD_IDS;
  }

  getRootIds(): readonly BlockIdString[] {
    return this.getChildIds('root');
  }

  getSelection(): SelectionSnapshot {
    return this.selection;
  }

  getToolbarState(): ToolbarSnapshot {
    return this.toolbar;
  }

  getComposition(): CompositionSnapshot | null {
    return this.composition;
  }

  getAllBlockCount(): number {
    return this.blocks.size;
  }

  getDocumentSnapshot(): DocumentSnapshot {
    const childrenByParent: Record<ParentKey, readonly BlockIdString[]> = {};
    for (const [k, ids] of this.childrenByParent.entries()) {
      childrenByParent[k] = [...ids];
    }
    return {
      documentId: this.documentId,
      revision: this.revision,
      metadata: this.documentMetadata,
      rootIds: [...this.getRootIds()],
      blocks: Array.from(this.blocks.values()),
      childrenByParent,
    };
  }

  getFullSnapshot(): FullStateSnapshot {
    const childrenByParent: Record<ParentKey, BlockIdString[]> = {};
    for (const [k, ids] of this.childrenByParent.entries()) {
      childrenByParent[k] = [...ids];
    }
    return {
      documentId: this.documentId,
      revision: this.revision,
      documentMetadata: { ...this.documentMetadata },
      rootIds: [...this.getRootIds()],
      blocks: Array.from(this.blocks.values()),
      childrenByParent,
      selection: this.selection,
      toolbar: this.toolbar,
      composition: this.composition,
    };
  }

  subscribeBlock(blockId: BlockIdString, listener: StoreListener): () => void {
    let bucket = this.blockListeners.get(blockId);
    if (!bucket) {
      bucket = new Set();
      this.blockListeners.set(blockId, bucket);
    }
    bucket.add(listener);
    return () => {
      const set = this.blockListeners.get(blockId);
      if (set) {
        set.delete(listener);
        if (set.size === 0) {
          this.blockListeners.delete(blockId);
        }
      }
    };
  }

  subscribeParent(parentKey: ParentKey, listener: StoreListener): () => void {
    let bucket = this.parentListeners.get(parentKey);
    if (!bucket) {
      bucket = new Set();
      this.parentListeners.set(parentKey, bucket);
    }
    bucket.add(listener);
    return () => {
      const set = this.parentListeners.get(parentKey);
      if (set) {
        set.delete(listener);
        if (set.size === 0) {
          this.parentListeners.delete(parentKey);
        }
      }
    };
  }

  subscribeSelection(listener: StoreListener): () => void {
    this.selectionListeners.add(listener);
    return () => {
      this.selectionListeners.delete(listener);
    };
  }

  subscribeToolbar(listener: StoreListener): () => void {
    this.toolbarListeners.add(listener);
    return () => {
      this.toolbarListeners.delete(listener);
    };
  }

  subscribeComposition(listener: StoreListener): () => void {
    this.compositionListeners.add(listener);
    return () => {
      this.compositionListeners.delete(listener);
    };
  }

  subscribeMetadata(listener: StoreListener): () => void {
    this.metadataListeners.add(listener);
    return () => {
      this.metadataListeners.delete(listener);
    };
  }

  subscribeDelta(listener: DeltaListener): () => void {
    this.deltaListeners.add(listener);
    return () => {
      this.deltaListeners.delete(listener);
    };
  }

  clearAllListeners(): void {
    this.blockListeners.clear();
    this.parentListeners.clear();
    this.selectionListeners.clear();
    this.toolbarListeners.clear();
    this.compositionListeners.clear();
    this.metadataListeners.clear();
    this.deltaListeners.clear();
  }

  private notifyBlock(blockId: BlockIdString): void {
    const bucket = this.blockListeners.get(blockId);
    if (bucket) {
      for (const fn of Array.from(bucket)) {
        fn();
      }
    }
  }

  private notifyParent(parentKey: ParentKey): void {
    const bucket = this.parentListeners.get(parentKey);
    if (bucket) {
      for (const fn of Array.from(bucket)) {
        fn();
      }
    }
  }

  private notifySet(listeners: Set<StoreListener>): void {
    for (const fn of Array.from(listeners)) {
      fn();
    }
  }
}
