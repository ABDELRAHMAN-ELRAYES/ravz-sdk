const memoryFallback = new Map<string, string>();

export function readRawStorage(key: string): string | null {
  try {
    if (typeof globalThis !== 'undefined' && 'localStorage' in globalThis && globalThis.localStorage) {
      return globalThis.localStorage.getItem(key);
    }
  } catch {
    // Ignore storage access restrictions and fall back to memory map
  }
  return memoryFallback.get(key) ?? null;
}

export function writeRawStorage(key: string, value: string | null): void {
  try {
    if (typeof globalThis !== 'undefined' && 'localStorage' in globalThis && globalThis.localStorage) {
      if (value === null) {
        globalThis.localStorage.removeItem(key);
      } else {
        globalThis.localStorage.setItem(key, value);
      }
      return;
    }
  } catch {
    // Fall back to memory map
  }
  if (value === null) memoryFallback.delete(key);
  else memoryFallback.set(key, value);
}
