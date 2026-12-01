/**
 * Storage port types ONLY (`@ravz/core/storage.ts`, §7.7 & §13.4).
 *
 * Phase 4 defines the host persistence contract types (`ADR-D11` synchronous core export + host
 * async/sync persistence). Concrete storage adapters and compaction belong to Phase 10.
 */
export interface StoredDocumentSnapshot {
    readonly documentBytes: Uint8Array;
    readonly revision: string;
    readonly storageVersion: string;
    readonly fingerprintHex?: string;
}
export interface CommitLogEntry {
    readonly txId: string;
    readonly revision: string;
    readonly forwardOpsJson: string;
    readonly timestampMs: string;
}
export interface DocumentStoragePort {
    loadLatest(): Promise<StoredDocumentSnapshot | null> | StoredDocumentSnapshot | null;
    saveSnapshot(snapshot: StoredDocumentSnapshot): Promise<void> | void;
    appendCommit?(entry: CommitLogEntry): Promise<void> | void;
}
