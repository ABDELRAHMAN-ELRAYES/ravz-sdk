export declare const PROTOCOL_VERSION: "1.0";
export declare const EXTENSION_API_VERSION: "1.0.0";
export declare const SDK_VERSION: "0.1.0";
export declare const CONTRACT_BUILD_HASH: "ravz-contracts-v1-p4-b100";
export type ErrorClass = 'syntax' | 'semantic' | 'unsupported' | 'limit' | 'security' | 'internal';
export type RegisteredErrorCode = 'ID-ZERO-RESERVED' | 'ID-DUPLICATE-BLOCK' | 'ID-NOT-FOUND' | 'ID-INVALID-FORMAT' | 'STR-MISSING-PARENT' | 'STR-CYCLE-DETECTED' | 'STR-MAX-DEPTH' | 'STR-INDEX-PARITY' | 'STR-INCOMPATIBLE-MERGE' | 'ORD-INVALID-KEY' | 'SCH-UNKNOWN-BLOCK-TYPE' | 'SCH-CHILDREN-DISALLOWED' | 'SCH-INVALID-CHILD-TYPE' | 'SCH-INVALID-PROPERTY' | 'SCH-TEXT-CAPABILITY' | 'SCH-CONVERSION-DISALLOWED' | 'SCH-OPAQUE-BLOCK-EDIT' | 'SCH-INVALID-SCHEMA' | 'TXT-INVALID-UTF8-BOUNDARY' | 'TXT-INVALID-UTF16-OFFSET' | 'TXT-RANGE-OUT-OF-BOUNDS' | 'TXT-GRAPHEME-BOUNDARY' | 'TXT-UNSAFE-URL' | 'TXT-INVALID-INLINE-NODE' | 'TXT-PLAIN-TEXT-VIOLATION' | 'TXT-INVALID-MARK' | 'TXT-NUL-BYTE' | 'SER-LIMIT-EXCEEDED' | 'SER-UNSUPPORTED-VERSION' | 'SER-MALFORMED-JSON' | 'SER-CANCELLED' | 'SER-UNSUPPORTED-EXTENSION' | 'MIG-PRECONDITION-FAILED' | 'TX-ATOMIC-ROLLBACK' | 'TX-LIMIT-EXCEEDED' | 'TX-EMPTY-PLAN' | 'TX-PRECONDITION-FAILED' | 'MAP-INVALID-BOUNDARY' | 'MAP-DELETED-TARGET' | 'CMD-CANNOT-EXECUTE' | 'CMD-READ-ONLY' | 'CMD-UNKNOWN-COMMAND' | 'SEL-INVALID-BLOCK' | 'SEL-CAPABILITY-INVALID' | 'SEL-INVALID-OFFSET' | 'CMP-NOT-ACTIVE' | 'CMP-ACTIVE-CONFLICT' | 'CMP-INVALID-OFFSET' | 'HIS-NOTHING-TO-UNDO' | 'HIS-NOTHING-TO-REDO' | 'EXT-DUPLICATE-ID' | 'EXT-NORMALIZE-LOOP' | 'EXT-REGISTRATION-FAILED' | 'SEL-NON-CONTIGUOUS-BLOCKS' | 'CMD-LAYOUT-UNAVAILABLE' | 'MAP-INCONSISTENT-STEPMAP' | 'CMP-QUEUE-OVERFLOW' | 'CLP-MALFORMED-SLICE' | 'CLP-LIMIT-EXCEEDED' | 'PLG-DUPLICATE-KEYBINDING' | 'EDT-LIMIT-EXCEEDED' | 'EDT-RESYNC-REQUIRED' | 'EDT-REMOTE-REJECTED' | 'EXT-REG-RESERVED-PREFIX' | 'EXT-REG-DUPLICATE' | 'EXT-REG-SEALED' | 'EXT-REG-INVALID-SCHEMA' | 'EXT-ABI-BOUNDED' | 'EXT-ABI-VERSION-MISMATCH' | 'RND-CUSTOM-RENDER-FAILED' | 'THM-INVALID-TOKEN' | 'API-REGISTRY-SEALED' | 'API-VERSION-MISMATCH' | 'FFI-ABI-MISMATCH' | 'INTERNAL_PANIC' | 'INVALID_ARGUMENT' | 'DISPOSED' | 'LIMIT_EXCEEDED' | 'UNSUPPORTED_VERSION' | 'REN-001' | 'REN-002' | 'REN-003' | 'REN-004' | 'REN-005' | 'REN-006' | 'REN-007' | 'REN-008' | 'REN-009' | 'REN-010' | 'REN-011' | 'REN-012' | 'REN-013' | 'REN-014' | 'REN-015' | 'REN-016' | 'REN-017' | 'REN-018' | 'REN-019' | 'REN-020' | 'REN-021' | 'REN-022' | 'REN-023' | 'REN-024' | 'REN-025' | 'REN-026' | 'REN-027' | 'REN-028' | 'RESYNC_REQUIRED' | 'PATCH_INVALID' | 'STALE_GEOMETRY' | 'GEOMETRY_UNAVAILABLE' | 'INTERNAL_RENDER_INVARIANT' | 'CANCELLED' | 'EDITOR_FAULTED' | 'REENTRANT_CALL' | 'HOST_CALLBACK_FAILED' | 'BUILD_IDENTITY_MISMATCH' | 'UNSUPPORTED_CAPABILITY' | 'CONCURRENT_ACCESS' | 'BND-001' | 'BND-002' | 'BND-003' | 'BND-004' | 'BND-005' | 'BND-006' | 'BND-007' | 'BND-008' | 'BND-009' | 'BND-010' | 'BND-011' | 'BND-012' | 'BND-013' | 'BND-014' | 'BND-015' | 'BND-016' | 'BND-017' | 'BND-018' | 'BND-019' | 'BND-020' | 'EXT-001' | 'EXT-002' | 'EXT-003' | 'EXT-004' | 'EXT-005' | 'EXT-006' | 'EXT-007' | 'EXT-008' | 'EXT-009' | 'EXT-010' | 'EXT-011' | 'EXT-012' | 'EXT-013' | 'EXT-014' | 'EXT-015' | 'EXT-016' | 'EXT-017' | 'EXT-018' | 'EXT-019' | 'EXT-020' | 'EXT-021' | 'EXT-022' | 'LIM-EXT-EXTENSIONS' | 'LIM-EXT-MANIFEST-BYTES' | 'LIM-EXT-CONTRIBUTIONS' | 'LIM-EXT-STRING' | 'LIM-EXT-TEMPLATE-STEPS' | 'LIM-EXT-PATTERN' | 'LIM-EXT-RULES' | 'LIM-EXT-DEPTH' | 'LIM-EXT-DEPENDENCIES' | 'LIM-EXT-DIAGNOSTICS' | 'LIM-EXT-UI-ITEMS' | 'LIM-EXT-HANDLERS';
export type ErrorCode = RegisteredErrorCode | 'unknown';
export type HostPlatform = 'rust' | 'wasm' | 'ios' | 'android' | 'react-native' | 'flutter' | 'c-abi';
export type WireUnit = 'utf8' | 'utf16' | 'scalar' | 'canonical';
export type LoadMode = 'strict' | 'recover';
export type ThemeMode = 'light' | 'dark' | 'high-contrast';
export type EditorMode = 'editable' | 'readOnly';
export type BatchFailurePolicy = 'continue' | 'stop';
export type ExtensionConflictPolicy = 'strict' | 'lenient';
export type ExtensionKeymapPlatform = 'apple' | 'standard';
export type ExtensionStateWire = 'registered' | 'resolved' | 'activating' | 'active' | 'deactivating' | 'inactive' | 'faulted' | 'disposed';
export type MarkKindWire = 'bold' | 'italic' | 'underline' | 'strikethrough' | 'code' | 'link' | 'textColor' | 'highlight';
export type DeleteUnitWire = 'grapheme' | 'word' | 'line';
export interface BoundaryLimits {
    readonly maxRequestBytes: number;
    readonly maxRequestsPerBatch: number;
    readonly maxPayloadDepth: number;
    readonly maxPendingEvents: number;
    readonly maxPendingEventBytes: number;
    readonly maxEditorsPerProcess: number;
    readonly maxIdentifierBytes: number;
    readonly maxCallbackResultBytes: number;
}
export interface HostHello {
    readonly supportedProtocols: readonly string[];
    readonly contractBuildHash: string;
    readonly hostPlatform: HostPlatform;
    readonly requestedCapabilities?: readonly string[];
}
export interface CoreHello {
    readonly selectedProtocol: string;
    readonly contractBuildHash: string;
    readonly sdkVersion: string;
    readonly capabilities: readonly string[];
    readonly limits: BoundaryLimits;
}
export interface CreateConfig {
    readonly protocol?: string;
    readonly documentJson?: string;
    readonly documentBytesBase64?: string;
    readonly loadMode?: LoadMode;
    readonly offsetUnit?: WireUnit;
    readonly themeMode?: ThemeMode;
    readonly editorMode?: EditorMode;
    readonly seed?: string;
    readonly initialClockMs?: string;
    readonly enableInputRules?: boolean;
    readonly limits?: Partial<BoundaryLimits>;
    readonly extensions?: readonly (Record<string, unknown> | string)[];
    readonly conflictPolicy?: ExtensionConflictPolicy;
    readonly extensionPlatform?: ExtensionKeymapPlatform;
    readonly includeBuiltinDogfood?: boolean;
    readonly preserveUnknownBlocks?: boolean;
}
export interface WireOffset {
    readonly unit: WireUnit;
    readonly value: number;
}
export interface WirePosition {
    readonly blockId: string;
    readonly offset: WireOffset;
}
export type WireSelection = {
    readonly kind: 'none';
} | {
    readonly kind: 'collapsed';
    readonly position: WirePosition;
} | {
    readonly kind: 'range';
    readonly anchor: WirePosition;
    readonly focus: WirePosition;
} | {
    readonly kind: 'blocks';
    readonly blockIds: readonly string[];
};
/**
 * Extension-ready declaration-merging seam for Phase 5 custom commands (§13.5, ADR-B01).
 */
export interface CustomCommandPayloadMap {
}
export type BuiltinCommandPayload = {
    readonly name: 'InsertText';
    readonly text: string;
} | {
    readonly name: 'DeleteBackward';
} | {
    readonly name: 'DeleteForward';
} | {
    readonly name: 'ToggleMark';
    readonly mark: MarkKindWire;
} | {
    readonly name: 'RemoveMark';
    readonly mark: MarkKindWire;
} | {
    readonly name: 'ApplyLink';
    readonly href: string;
    readonly title?: string;
} | {
    readonly name: 'RemoveLink';
} | {
    readonly name: 'InsertBlockBefore';
    readonly targetBlockId?: string | null;
    readonly blockType: string;
    readonly properties?: Record<string, unknown>;
} | {
    readonly name: 'InsertBlockAfter';
    readonly blockType: string;
    readonly properties?: Record<string, unknown>;
} | {
    readonly name: 'InsertBlockAfterTarget';
    readonly targetBlockId: string;
    readonly blockType: string;
    readonly properties?: Record<string, unknown>;
} | {
    readonly name: 'InsertChildBlock';
    readonly parentBlockId: string;
    readonly blockType: string;
    readonly properties?: Record<string, unknown>;
} | {
    readonly name: 'DeleteSelectionOrBlock';
} | {
    readonly name: 'DeleteBlocks';
    readonly blockIds: readonly string[];
} | {
    readonly name: 'DuplicateBlocks';
    readonly blockIds: readonly string[];
} | {
    readonly name: 'SplitBlockAtSelection';
} | {
    readonly name: 'MergeWithPreviousBlock';
} | {
    readonly name: 'MoveBlock';
    readonly blockId: string;
    readonly newParent?: string | null;
    readonly afterSibling?: string | null;
} | {
    readonly name: 'MoveBlockUp';
    readonly blockId: string;
} | {
    readonly name: 'MoveBlockDown';
    readonly blockId: string;
} | {
    readonly name: 'ChangeBlockType';
    readonly blockId: string;
    readonly newType: string;
    readonly newProperties?: Record<string, unknown>;
    readonly childPolicy?: 'rejectIfDisallowed' | 'liftToParent' | 'cascadeDelete';
} | {
    readonly name: 'IndentBlock';
    readonly blockId: string;
} | {
    readonly name: 'OutdentBlock';
    readonly blockId: string;
} | {
    readonly name: 'ToggleTodo';
    readonly blockId: string;
} | {
    readonly name: 'ToggleCollapse';
    readonly blockId: string;
} | {
    readonly name: 'InsertInlineNode';
    readonly kind: string;
    readonly attrs?: Record<string, string>;
} | {
    readonly name: 'UpdateBlockProperties';
    readonly blockId: string;
    readonly patch: Record<string, unknown>;
} | {
    readonly name: 'UpdateBlockContent';
    readonly blockId: string;
    readonly plainText: string;
} | {
    readonly name: 'UpdateDocumentMetadata';
    readonly patch: Record<string, unknown>;
} | {
    readonly name: 'Undo';
} | {
    readonly name: 'Redo';
} | {
    readonly name: 'Custom';
    readonly customName: string;
    readonly args?: Record<string, unknown>;
};
export type CommandPayload = BuiltinCommandPayload | CustomCommandPayloadMap[keyof CustomCommandPayloadMap];
export type IntentPayload = {
    readonly intentKind: 'insert_text';
    readonly text: string;
} | {
    readonly intentKind: 'delete_backward';
    readonly unit?: DeleteUnitWire;
} | {
    readonly intentKind: 'delete_forward';
    readonly unit?: DeleteUnitWire;
} | {
    readonly intentKind: 'insert_paragraph';
} | {
    readonly intentKind: 'insert_hard_break';
} | {
    readonly intentKind: 'replace_range';
    readonly blockId: string;
    readonly start: WireOffset;
    readonly end: WireOffset;
    readonly text: string;
} | {
    readonly intentKind: 'start_composition';
    readonly blockId: string;
    readonly offset: WireOffset;
} | {
    readonly intentKind: 'update_composition';
    readonly text: string;
    readonly selectionUtf16: number;
} | {
    readonly intentKind: 'commit_composition';
    readonly finalText: string;
} | {
    readonly intentKind: 'cancel_composition';
} | {
    readonly intentKind: 'paste_plain_text';
    readonly text: string;
} | {
    readonly intentKind: 'paste_slice';
    readonly sliceJson: string;
};
export type ProtocolRequest = {
    readonly kind: 'load_document';
    readonly payload: {
        readonly documentJson?: string;
        readonly documentBytesBase64?: string;
        readonly mode?: LoadMode;
        readonly cancelToken?: string;
    };
} | {
    readonly kind: 'replace_document';
    readonly payload: {
        readonly documentJson?: string;
        readonly documentBytesBase64?: string;
        readonly mode?: LoadMode;
        readonly cancelToken?: string;
    };
} | {
    readonly kind: 'export_document';
    readonly payload?: {
        readonly includeFingerprint?: boolean;
        readonly cancelToken?: string;
    };
} | {
    readonly kind: 'command';
    readonly payload: CommandPayload;
} | {
    readonly kind: 'intent';
    readonly payload: IntentPayload;
} | {
    readonly kind: 'set_selection';
    readonly payload: {
        readonly selection: WireSelection;
        readonly normalizeGrapheme?: boolean;
    };
} | {
    readonly kind: 'group';
    readonly payload: {
        readonly requests: readonly ProtocolRequest[];
    };
} | {
    readonly kind: 'query_capabilities';
    readonly payload?: {
        readonly commands?: readonly string[];
    };
} | {
    readonly kind: 'query_state';
    readonly payload?: {
        readonly slices?: readonly string[];
    };
} | {
    readonly kind: 'query_snapshot';
    readonly payload?: Record<string, never>;
} | {
    readonly kind: 'set_mode';
    readonly payload: {
        readonly mode: EditorMode;
    };
} | {
    readonly kind: 'set_host_info';
    readonly payload: {
        readonly timestampMs: string;
    };
} | {
    readonly kind: 'cancel';
    readonly payload: {
        readonly tokenId: string;
    };
} | {
    readonly kind: 'move_caret_layout';
    readonly payload: {
        readonly direction: string;
    };
} | {
    readonly kind: 'register_extension';
    readonly payload: {
        readonly manifest: Record<string, unknown> | string;
    };
} | {
    readonly kind: 'activate_extension';
    readonly payload?: {
        readonly extensionId?: string | null;
    };
} | {
    readonly kind: 'deactivate_extension';
    readonly payload: {
        readonly extensionId: string;
    };
} | {
    readonly kind: 'dispose_extension';
    readonly payload: {
        readonly extensionId: string;
    };
} | {
    readonly kind: 'reenable_extension';
    readonly payload: {
        readonly extensionId: string;
    };
} | {
    readonly kind: 'ext_command';
    readonly payload: {
        readonly commandId: string;
        readonly args?: Record<string, unknown>;
    };
} | {
    readonly kind: 'query_extensions';
    readonly payload?: Record<string, never>;
} | {
    readonly kind: 'query_ui_items';
    readonly payload?: {
        readonly kind?: string;
        readonly platform?: ExtensionKeymapPlatform;
    };
} | {
    readonly kind: 'resolve_keymap';
    readonly payload: {
        readonly chord: string;
        readonly previousChord?: string | null;
    };
} | {
    readonly kind: 'fault_inject';
    readonly payload: {
        readonly target: 'panic_in_request' | 'panic_mid_render_update' | 'force_internal_error' | 'trigger_host_callback_check';
    };
};
export interface ExtensionDiagnosticWire {
    readonly canonical: string;
    readonly code: string;
    readonly contribution: string | null;
    readonly extension: string;
    readonly relatedExtension: string | null;
    readonly severity: 'error' | 'warning';
}
export interface ExtensionStatusWire {
    readonly contentHash: string;
    readonly id: string;
    readonly priority: number;
    readonly quarantined: boolean;
    readonly state: ExtensionStateWire;
    readonly totalFaults: string;
    readonly usesExperimental: boolean;
    readonly version: string;
}
export interface ExtensionQueryResultWire {
    readonly canonicalMarkOrder: readonly string[];
    readonly diagnostics: readonly ExtensionDiagnosticWire[];
    readonly resolvedOrder: readonly string[];
    readonly schemaFingerprint: string;
    readonly statuses: readonly ExtensionStatusWire[];
}
export interface ResolvedUiItemWire {
    readonly accessibleName: string;
    readonly active: boolean;
    readonly commandId: string | null;
    readonly enabled: boolean;
    readonly extensionId: string;
    readonly group: string;
    readonly i18nKey: string | null;
    readonly icon: string | null;
    readonly id: string;
    readonly kind: string;
    readonly label: string;
    readonly order: number;
    readonly shortcutHint: string | null;
    readonly tooltip: string | null;
}
export interface UiItemsQueryResultWire {
    readonly items: readonly ResolvedUiItemWire[];
}
export interface KeymapResolveResultWire {
    readonly commandId: string | null;
}
export interface BatchEnvelope {
    readonly protocol: string;
    readonly batchId: string;
    readonly onError: BatchFailurePolicy;
    readonly hostInfo?: {
        readonly timestampMs?: string;
    };
    readonly requests: readonly ProtocolRequest[];
}
export interface BoundaryErrorWire {
    readonly code: string;
    readonly errorClass: ErrorClass;
    readonly message?: string;
    readonly context: Record<string, string>;
}
export type RequestResultWire = {
    readonly status: 'ok';
    readonly data: Record<string, unknown>;
} | {
    readonly status: 'not_applicable';
    readonly data: {
        readonly reason: string;
    };
} | {
    readonly status: 'rejected';
    readonly error: BoundaryErrorWire;
} | {
    readonly status: 'error';
    readonly error: BoundaryErrorWire;
} | {
    readonly status: 'skipped';
};
export type BoundaryEventKind = 'snapshot' | 'patch' | 'slice_update' | 'resync_required';
export interface BoundaryEventWire {
    readonly epoch: string;
    readonly seq: string;
    readonly revision: string;
    readonly kind: BoundaryEventKind;
    readonly payload: Record<string, unknown>;
}
export interface SliceFlags {
    readonly selection: boolean;
    readonly mode: boolean;
    readonly capabilities: boolean;
    readonly metadata: boolean;
    readonly composition: boolean;
    readonly history: boolean;
}
export interface StateSlicesWire {
    readonly selection?: Record<string, unknown>;
    readonly mode?: EditorMode;
    readonly capabilities?: Record<string, unknown>;
    readonly metadata?: Record<string, unknown>;
    readonly composition?: Record<string, unknown> | null;
    readonly history?: {
        readonly canUndo: boolean;
        readonly canRedo: boolean;
        readonly undoDepth: number;
        readonly redoDepth: number;
    };
}
export interface BatchResultWire {
    readonly protocol: string;
    readonly batchId: string;
    readonly replayed: boolean;
    readonly envelopeError: BoundaryErrorWire | null;
    readonly results: readonly RequestResultWire[];
    readonly events: readonly BoundaryEventWire[];
    readonly slices: StateSlicesWire;
    readonly sliceFlags: SliceFlags;
}
export declare const REGISTERED_ERROR_CODES: ReadonlySet<string>;
