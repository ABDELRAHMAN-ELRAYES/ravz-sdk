import { readRawStorage, writeRawStorage } from './storage';
import type { HostSavedRecord } from './types';

const STORAGE_KEY = 'ravz_demo_host_db_v1';

/**
 * Host-Application Persistence Layer (strictly outside the Ravz SDK).
 *
 * Demonstrates the SDK Ownership Boundary (`§2.2`):
 * - The host application owns its database, save cadence, autosave debounce, and reload flow.
 * - The SDK never persists documents or runs timers automatically.
 */
export class HostApplicationDatabase {
  async loadDocument(): Promise<HostSavedRecord | null> {
    const raw = readRawStorage(STORAGE_KEY);
    if (!raw) return null;
    try {
      const parsed = JSON.parse(raw) as HostSavedRecord;
      if (typeof parsed.serializedJson === 'string') {
        return parsed;
      }
    } catch {
      // Ignore corrupt demo storage record
    }
    return null;
  }

  async saveDocument(serializedJson: string, revision: number): Promise<HostSavedRecord> {
    let documentId = '00000000000000000000000000000001';
    try {
      const env = JSON.parse(serializedJson) as { documentId?: unknown };
      if (typeof env.documentId === 'string') {
        documentId = env.documentId;
      }
    } catch {
      // Keep default id
    }
    const record: HostSavedRecord = {
      documentId,
      revision,
      savedAtIso: new Date().toISOString(),
      byteLength: serializedJson.length,
      serializedJson,
    };
    writeRawStorage(STORAGE_KEY, JSON.stringify(record));
    return record;
  }

  async clear(): Promise<void> {
    writeRawStorage(STORAGE_KEY, null);
  }
}

export const hostDb = new HostApplicationDatabase();
