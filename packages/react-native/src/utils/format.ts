import type { PropertyValueJson } from '../types/wire';

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function extractMatrix(raw: PropertyValueJson | undefined, cols: number): string[][] {
  if (Array.isArray(raw)) {
    const out: string[][] = [];
    for (const row of raw) {
      if (Array.isArray(row)) {
        const cells = row.map((c) => (typeof c === 'string' ? c : String(c ?? '')));
        while (cells.length < cols) cells.push('');
        out.push(cells.slice(0, cols));
      }
    }
    if (out.length > 0) return out;
  }
  return [
    Array.from({ length: cols }, (_, i) => `Column ${i + 1}`),
    Array.from({ length: cols }, () => ''),
  ];
}
