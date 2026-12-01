/**
 * Typed boundary error taxonomy & UTF-16 lone-surrogate guard (`@ravz/core/errors.ts`, §10.2, §13.7).
 */

import {
  REGISTERED_ERROR_CODES,
  type BoundaryErrorWire,
  type ErrorClass,
  type ErrorCode,
} from './generated/protocol';

export class RavzError extends Error {
  public readonly code: ErrorCode;
  public readonly rawCode: string;
  public readonly errorClass: ErrorClass;
  public readonly context: Readonly<Record<string, string>>;

  public constructor(
    rawCode: string,
    errorClass: ErrorClass,
    message?: string,
    context: Record<string, string> = {},
    options?: { cause?: unknown },
  ) {
    super(message && message.length > 0 ? message : `[${rawCode}] Ravz boundary error`, options);
    this.name = 'RavzError';
    this.rawCode = rawCode;
    // Unknown code from a newer core maps to 'unknown' while preserving `rawCode` (§10.2)
    this.code = REGISTERED_ERROR_CODES.has(rawCode) ? (rawCode as ErrorCode) : 'unknown';
    this.errorClass = errorClass;
    this.context = Object.freeze({ ...context });
  }

  public static fromWire(wire: BoundaryErrorWire, cause?: unknown): RavzError {
    return new RavzError(
      wire.code,
      wire.errorClass,
      wire.message,
      wire.context ?? {},
      cause !== undefined ? { cause } : undefined,
    );
  }
}

export function isRavzError(err: unknown, code?: ErrorCode): err is RavzError {
  if (!(err instanceof RavzError)) return false;
  return code === undefined || err.code === code;
}

/**
 * Rejects JavaScript strings containing unpaired UTF-16 surrogates (`0xD800..0xDFFF`) before
 * crossing the boundary so lone surrogates are never silently replaced with U+FFFD (§13.7).
 */
export function assertNoLoneSurrogates(input: string, fieldName = 'text'): void {
  for (let i = 0; i < input.length; i++) {
    const code = input.charCodeAt(i);
    if (code >= 0xd800 && code <= 0xdbff) {
      const next = i + 1 < input.length ? input.charCodeAt(i + 1) : 0;
      if (next < 0xdc00 || next > 0xdfff) {
        throw new RavzError(
          'TXT-INVALID-UTF8-BOUNDARY',
          'syntax',
          `Unpaired high surrogate at UTF-16 index ${i} in ${fieldName}`,
          { field: fieldName, index: String(i) },
        );
      }
      i++;
    } else if (code >= 0xdc00 && code <= 0xdfff) {
      throw new RavzError(
        'TXT-INVALID-UTF8-BOUNDARY',
        'syntax',
        `Unpaired low surrogate at UTF-16 index ${i} in ${fieldName}`,
        { field: fieldName, index: String(i) },
      );
    }
  }
}
