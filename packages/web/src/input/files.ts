/**
 * Host File Intake Seam (`@ravz/web/src/input/files.ts`, §7.6).
 *
 * The SDK never uploads, persists, or reads binary file contents into the document.
 * Dropped or pasted files are validated against count/size limits and delivered to the host's
 * `onFiles` callback with the mapped target `WirePosition`.
 */

import type { WirePosition } from '@ravz/core';

/** @public */
export interface FileIntake {
  readonly files: readonly File[];
  readonly position: WirePosition | null;
  readonly source: 'paste' | 'drop';
}

/** @public */
export type FileIntakeHandler = (intake: FileIntake) => void;

export const DEFAULT_MAX_FILE_COUNT = 32;
export const DEFAULT_MAX_SINGLE_FILE_BYTES = 100 * 1024 * 1024; // 100 MiB sanity guard

export function extractAndDeliverFiles(
  dt: DataTransfer | null,
  source: 'paste' | 'drop',
  position: WirePosition | null,
  onFiles: FileIntakeHandler | undefined,
  onDiagnostic?: (code: string, detail: string) => void,
): boolean {
  if (!dt || !dt.files || dt.files.length === 0) {
    return false;
  }
  const files = Array.from(dt.files);
  if (files.length > DEFAULT_MAX_FILE_COUNT) {
    onDiagnostic?.('WEB-015', `File intake count (${files.length}) exceeds maximum (${DEFAULT_MAX_FILE_COUNT})`);
    return true;
  }
  for (const f of files) {
    if (f.size > DEFAULT_MAX_SINGLE_FILE_BYTES || f.name.includes('\0')) {
      onDiagnostic?.('WEB-015', 'Rejected hostile or oversized file in FileIntake');
      return true;
    }
  }
  if (onFiles) {
    try {
      onFiles(Object.freeze({ files: Object.freeze(files), position, source }));
    } catch {
      onDiagnostic?.('WEB-015', 'Host onFiles callback threw an exception');
    }
  }
  return true;
}
