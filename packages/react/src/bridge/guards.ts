import { RavzSdkError } from '../types/wire';
import { getRavzWasmHost } from '../wasm/WasmBridge';
import type { RavzNativeHost } from './types';

export function utf8ByteLength(text: string): number {
  let bytes = 0;
  for (let i = 0; i < text.length; i++) {
    const code = text.charCodeAt(i);
    if (code < 0x80) {
      bytes += 1;
    } else if (code < 0x800) {
      bytes += 2;
    } else if (code >= 0xd800 && code <= 0xdbff) {
      bytes += 4;
      i += 1;
    } else {
      bytes += 3;
    }
  }
  return bytes;
}

export function parseNativeError(err: unknown): RavzSdkError {
  if (err instanceof RavzSdkError) {
    return err;
  }
  const raw = err instanceof Error ? err.message : String(err);
  const start = raw.indexOf('{');
  const end = raw.lastIndexOf('}');
  if (start >= 0 && end > start) {
    try {
      const parsed = JSON.parse(raw.slice(start, end + 1)) as {
        code?: unknown;
        message?: unknown;
      };
      if (typeof parsed.code === 'string' && typeof parsed.message === 'string') {
        return new RavzSdkError(parsed.code, parsed.message);
      }
    } catch {
      // fall through
    }
  }
  return new RavzSdkError('JSI-NATIVE-ERROR', raw);
}

export function assertBoundedPayload(json: string, maxBytes: number): void {
  const bytes = utf8ByteLength(json);
  if (bytes > maxBytes) {
    throw new RavzSdkError(
      'FFI-PAYLOAD-TOO-LARGE',
      `Bridge payload size ${bytes} exceeds ${maxBytes} bytes`,
    );
  }
}

export function resolveNativeHost(override?: RavzNativeHost): RavzNativeHost {
  if (override) {
    return override;
  }
  return getRavzWasmHost();
}
