/**
 * Typed boundary error taxonomy & UTF-16 lone-surrogate guard (`@ravz/core/errors.ts`, §10.2, §13.7).
 */
import { REGISTERED_ERROR_CODES, } from './generated/protocol.js';
export class RavzError extends Error {
    code;
    rawCode;
    errorClass;
    context;
    constructor(rawCode, errorClass, message, context = {}, options) {
        super(message && message.length > 0 ? message : `[${rawCode}] Ravz boundary error`, options);
        this.name = 'RavzError';
        this.rawCode = rawCode;
        // Unknown code from a newer core maps to 'unknown' while preserving `rawCode` (§10.2)
        this.code = REGISTERED_ERROR_CODES.has(rawCode) ? rawCode : 'unknown';
        this.errorClass = errorClass;
        this.context = Object.freeze({ ...context });
    }
    static fromWire(wire, cause) {
        return new RavzError(wire.code, wire.errorClass, wire.message, wire.context ?? {}, cause !== undefined ? { cause } : undefined);
    }
}
export function isRavzError(err, code) {
    if (!(err instanceof RavzError))
        return false;
    return code === undefined || err.code === code;
}
/**
 * Rejects JavaScript strings containing unpaired UTF-16 surrogates (`0xD800..0xDFFF`) before
 * crossing the boundary so lone surrogates are never silently replaced with U+FFFD (§13.7).
 */
export function assertNoLoneSurrogates(input, fieldName = 'text') {
    for (let i = 0; i < input.length; i++) {
        const code = input.charCodeAt(i);
        if (code >= 0xd800 && code <= 0xdbff) {
            const next = i + 1 < input.length ? input.charCodeAt(i + 1) : 0;
            if (next < 0xdc00 || next > 0xdfff) {
                throw new RavzError('TXT-INVALID-UTF8-BOUNDARY', 'syntax', `Unpaired high surrogate at UTF-16 index ${i} in ${fieldName}`, { field: fieldName, index: String(i) });
            }
            i++;
        }
        else if (code >= 0xdc00 && code <= 0xdfff) {
            throw new RavzError('TXT-INVALID-UTF8-BOUNDARY', 'syntax', `Unpaired low surrogate at UTF-16 index ${i} in ${fieldName}`, { field: fieldName, index: String(i) });
        }
    }
}
