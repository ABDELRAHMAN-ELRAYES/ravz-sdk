/**
 * Developer-style in-memory storage, asset resolver, and file-intake test doubles.
 * Explicitly non-durable; never claims persistence before host acknowledgement.
 */

import type {
  CommitLogEntry,
  DocumentStoragePort,
  StoredDocumentSnapshot,
} from '@ravz/core';

export interface InMemoryStoragePort extends DocumentStoragePort {
  latestSnapshot: StoredDocumentSnapshot | null;
  readonly appendedCommits: CommitLogEntry[];
}

export function createInMemoryDocumentStorage(): InMemoryStoragePort {
  const port: InMemoryStoragePort = {
    latestSnapshot: null,
    appendedCommits: [],
    async loadLatest(): Promise<StoredDocumentSnapshot | null> {
      return port.latestSnapshot;
    },
    async saveSnapshot(snapshot: StoredDocumentSnapshot): Promise<void> {
      port.latestSnapshot = snapshot;
    },
    async appendCommit(entry: CommitLogEntry): Promise<void> {
      port.appendedCommits.push(entry);
    },
  };
  return port;
}

export function createFakeAssetResolver(
  entries: Readonly<Record<string, { readonly url: string; readonly alt?: string }>> = {},
): (assetId: string) => { readonly url: string; readonly alt?: string } | null {
  return (assetId: string) => entries[assetId] ?? null;
}
