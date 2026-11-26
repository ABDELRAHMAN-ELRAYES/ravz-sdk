// Backward-compatible barrel – all existing imports from wire.ts continue to resolve.
export type {
  BlockIdString,
  ParentKey,
  EditorModeName,
  MarkKindName,
  DeleteUnitName,
  ChildConversionPolicyName,
  TransactionKindName,
  TransactionOriginName,
  PropertyValueJson,
  MarkSnapshot,
} from './primitives';

export type {
  InlineRunSnapshot,
  BlockSnapshot,
  TextPointSnapshot,
  SelectionSnapshot,
  ToolbarSnapshot,
  CompositionSnapshot,
  ChangeSetSnapshot,
  ParentChildrenPatch,
  DeltaPayload,
  FullStateSnapshot,
  DocumentSnapshot,
  ValidationResult,
  EditorTransactionEvent,
  DocumentChangeEvent,
} from './snapshots';

export type {
  WireSegmentInput,
  SliceNodeWire,
  DocumentSliceWire,
} from './slice';

export type { CommandInput } from './commands';
export type { InputIntentInput, SelectionInput } from './intents';
export { RavzSdkError } from './errors';
