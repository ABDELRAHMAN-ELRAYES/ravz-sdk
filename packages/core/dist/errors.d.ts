/**
 * Typed boundary error taxonomy & UTF-16 lone-surrogate guard (`@ravz/core/errors.ts`, §10.2, §13.7).
 */
import { type BoundaryErrorWire, type ErrorClass, type ErrorCode } from './generated/protocol.js';
export declare class RavzError extends Error {
    readonly code: ErrorCode;
    readonly rawCode: string;
    readonly errorClass: ErrorClass;
    readonly context: Readonly<Record<string, string>>;
    constructor(rawCode: string, errorClass: ErrorClass, message?: string, context?: Record<string, string>, options?: {
        cause?: unknown;
    });
    static fromWire(wire: BoundaryErrorWire, cause?: unknown): RavzError;
}
export declare function isRavzError(err: unknown, code?: ErrorCode): err is RavzError;
/**
 * Rejects JavaScript strings containing unpaired UTF-16 surrogates (`0xD800..0xDFFF`) before
 * crossing the boundary so lone surrogates are never silently replaced with U+FFFD (§13.7).
 */
export declare function assertNoLoneSurrogates(input: string, fieldName?: string): void;
