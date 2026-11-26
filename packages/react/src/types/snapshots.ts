import type {
  BlockIdString,
  EditorModeName,
  MarkSnapshot,
  ParentKey,
  PropertyValueJson,
  TransactionKindName,
  TransactionOriginName,
} from './primitives';

export interface InlineRunSnapshot {
  kind: 'text' | 'hard_break' | 'inline_node';
  text: string;
  nodeType?: string;
  attrs?: Record<string, boolean | number | string>;
  marks: MarkSnapshot[];
  startUtf8: number;
  endUtf8: number;
  startUtf16: number;
  endUtf16: number;
}

export interface BlockSnapshot {
  id: BlockIdString;
  blockType: string;
  parentId: ParentKey;
  position: string;
  plainText: string;
  utf8Len: number;
  utf16Len: number;
  properties: Record<string, PropertyValueJson>;
  runs: InlineRunSnapshot[];
}

export interface TextPointSnapshot {
  blockId: BlockIdString;
  offsetUtf8: number;
  offsetUtf16: number;
}

export type SelectionSnapshot =
  | { kind: 'none' }
  | { kind: 'collapsed'; blockId: BlockIdString; offsetUtf8: number; offsetUtf16: number }
  | {
      kind: 'textRange';
      anchor: TextPointSnapshot;
      focus: TextPointSnapshot;
      direction: 'forward' | 'backward';
    }
  | { kind: 'block'; blockIds: BlockIdString[] };

export interface ToolbarSnapshot {
  activeMarks: MarkSnapshot[];
  partialMarks?: MarkSnapshot[];
  canUndo: boolean;
  canRedo: boolean;
  undoLen: number;
  redoLen: number;
  mode: EditorModeName;
}

export interface CompositionSnapshot {
  blockId: BlockIdString;
  rangeStartUtf8: number;
  rangeStartUtf16: number;
  composingText: string;
  selectionUtf16: number;
  active: true;
}

export interface ChangeSetSnapshot {
  revision: number;
  kind?: TransactionKindName;
  origin?: TransactionOriginName;
  docChanged?: boolean;
  insertedBlocks: BlockIdString[];
  updatedBlocks: BlockIdString[];
  deletedBlocks: BlockIdString[];
  movedBlocks: BlockIdString[];
  affectedParents: ParentKey[];
  metadataChanged?: boolean;
  selectionChanged: boolean;
  activeMarksChanged: boolean;
  historyChanged: boolean;
  compositionChanged: boolean;
}

export interface ParentChildrenPatch {
  remove: BlockIdString[];
  insert: Array<{
    id: BlockIdString;
    index: number;
  }>;
  expectedLen: number;
}

export interface DeltaPayload {
  revision: number;
  kind?: TransactionKindName;
  origin?: TransactionOriginName;
  docChanged?: boolean;
  changeSet: ChangeSetSnapshot;
  upsertedBlocks: BlockSnapshot[];
  parentChildren: Record<ParentKey, BlockIdString[]>;
  parentPatches?: Record<ParentKey, ParentChildrenPatch>;
  documentMetadata?: Record<string, PropertyValueJson>;
  selection: SelectionSnapshot;
  toolbar: ToolbarSnapshot;
  composition: CompositionSnapshot | null;
}

export interface FullStateSnapshot {
  documentId: string;
  revision: number;
  documentMetadata?: Record<string, PropertyValueJson>;
  convertibleTargets?: Record<string, string[]>;
  rootIds: BlockIdString[];
  blocks: BlockSnapshot[];
  childrenByParent: Record<ParentKey, BlockIdString[]>;
  selection: SelectionSnapshot;
  toolbar: ToolbarSnapshot;
  composition: CompositionSnapshot | null;
}

export interface DocumentSnapshot {
  readonly documentId: string;
  readonly revision: number;
  readonly metadata: Readonly<Record<string, PropertyValueJson>>;
  readonly rootIds: readonly BlockIdString[];
  readonly blocks: readonly BlockSnapshot[];
  readonly childrenByParent: Readonly<Record<ParentKey, readonly BlockIdString[]>>;
}

export type ValidationResult =
  | {
      readonly valid: true;
      readonly documentId: string;
      readonly blockCount: number;
    }
  | {
      readonly valid: false;
      readonly code: string;
      readonly message: string;
    };

export interface EditorTransactionEvent {
  readonly revision: number;
  readonly kind: TransactionKindName;
  readonly origin: TransactionOriginName;
  readonly docChanged: boolean;
  readonly changeSet: ChangeSetSnapshot;
  readonly delta: DeltaPayload;
}

export interface DocumentChangeEvent {
  readonly revision: number;
  readonly kind: TransactionKindName;
  readonly origin: TransactionOriginName;
  readonly changeSet: ChangeSetSnapshot;
  readonly exportSerialized: () => string;
}
