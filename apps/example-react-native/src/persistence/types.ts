export interface HostSavedRecord {
  readonly documentId: string;
  readonly revision: number;
  readonly savedAtIso: string;
  readonly byteLength: number;
  readonly serializedJson: string;
}
