/**
 * Internal low-level pure-std WebAssembly carrier (`@ravz/wasm`, Phase 4 §13.2–§13.3).
 * SSR-safe: touches zero browser/DOM globals on module import.
 */
const textEncoder = new TextEncoder();
const textDecoder = new TextDecoder('utf-8', { fatal: false });
async function loadWasmModule(options) {
    if (options?.wasmBytes) {
        const view = options.wasmBytes instanceof Uint8Array ? options.wasmBytes : new Uint8Array(options.wasmBytes);
        return WebAssembly.compile(view);
    }
    if (options?.wasmUrl) {
        const fetcher = options.fetchImpl ??
            (globalThis.fetch);
        if (!fetcher) {
            throw new Error('WASM_LOAD_FAILED: wasmUrl provided but no fetch implementation available');
        }
        const resp = await fetcher(options.wasmUrl);
        if (!resp.ok) {
            throw new Error(`WASM_LOAD_FAILED: HTTP ${resp.status} loading ${String(options.wasmUrl)}`);
        }
        // Streaming instantiation when supported and MIME is application/wasm, with ArrayBuffer fallback (§13.3)
        const mime = resp.headers?.get('content-type') ?? '';
        const compileStreaming = WebAssembly.compileStreaming;
        if (compileStreaming && mime.includes('application/wasm')) {
            try {
                return await compileStreaming(resp);
            }
            catch {
                // Fallback to arrayBuffer() when streaming fails
            }
        }
        const ab = await resp.arrayBuffer();
        return WebAssembly.compile(ab);
    }
    // Node.js local artifact loader (never executed in browsers when wasmBytes/wasmUrl is passed)
    const fsModuleName = 'node:fs/promises';
    const urlModuleName = 'node:url';
    const fsMod = (await import(fsModuleName));
    const urlMod = (await import(urlModuleName));
    const metaUrl = import.meta.url;
    const wasmFileUrl = new URL('../wasm/ravz_wasm.wasm', metaUrl);
    const wasmPath = urlMod.fileURLToPath(wasmFileUrl);
    const buf = await fsMod.readFile(wasmPath);
    return WebAssembly.compile(buf);
}
export async function instantiateRavzWasm(options) {
    let mod;
    try {
        mod = await loadWasmModule(options);
    }
    catch (cause) {
        const msg = cause instanceof Error ? cause.message : String(cause);
        throw Object.assign(new Error(`Failed to load @ravz/wasm module: ${msg}`), {
            code: 'WASM_LOAD_FAILED',
            cause,
        });
    }
    let exportsRef = null;
    let activeCallbacks;
    let trapped = false;
    const imports = {
        ravz_host: {
            ravz_host_entropy(destPtr, destLen) {
                try {
                    if (!exportsRef)
                        return -1;
                    const view = new Uint8Array(exportsRef.memory.buffer, destPtr, destLen);
                    if (activeCallbacks?.onEntropy) {
                        activeCallbacks.onEntropy(view);
                        return 0;
                    }
                    const gCrypto = globalThis
                        .crypto;
                    if (gCrypto?.getRandomValues) {
                        gCrypto.getRandomValues(view);
                        return 0;
                    }
                    return -1;
                }
                catch {
                    // Never allow host exception to unwind through WASM frame (§9.3, BND-011)
                    return -1;
                }
            },
            ravz_host_geometry(queryPtr, queryLen, ansPtr, ansCap) {
                try {
                    if (!exportsRef || !activeCallbacks?.onGeometry)
                        return 0;
                    const qBytes = new Uint8Array(exportsRef.memory.buffer, queryPtr, queryLen);
                    const query = JSON.parse(textDecoder.decode(qBytes));
                    const ans = activeCallbacks.onGeometry(query);
                    if (!ans)
                        return 0;
                    const formatted = `${ans.epoch}:${ans.targetBlockId}:${ans.targetUtf8Offset}`;
                    const encoded = textEncoder.encode(formatted);
                    if (encoded.byteLength > ansCap)
                        return -1;
                    new Uint8Array(exportsRef.memory.buffer, ansPtr, encoded.byteLength).set(encoded);
                    return encoded.byteLength;
                }
                catch {
                    return -1;
                }
            },
            ravz_host_notify(handleLo, handleHi, revLo, revHi) {
                try {
                    if (!activeCallbacks?.onNotify)
                        return;
                    const h = (BigInt(handleHi >>> 0) << 32n) | BigInt(handleLo >>> 0);
                    const r = (BigInt(revHi >>> 0) << 32n) | BigInt(revLo >>> 0);
                    activeCallbacks.onNotify(h.toString(10), r.toString(10));
                }
                catch {
                    // Swallow notify observer error
                }
            },
            ravz_host_ext_identity(extPtr, extLen, outPtr, outCap) {
                try {
                    if (!exportsRef || !activeCallbacks?.onExtensionIdentity)
                        return 0;
                    const extId = textDecoder.decode(new Uint8Array(exportsRef.memory.buffer, extPtr, extLen));
                    const idStr = activeCallbacks.onExtensionIdentity(extId);
                    if (!idStr)
                        return 0;
                    const encoded = textEncoder.encode(idStr);
                    if (encoded.byteLength > outCap)
                        return -1;
                    new Uint8Array(exportsRef.memory.buffer, outPtr, encoded.byteLength).set(encoded);
                    return encoded.byteLength;
                }
                catch {
                    return -1;
                }
            },
            ravz_host_ext_handler(reqPtr, reqLen, respPtr, respCap) {
                if (!exportsRef || !activeCallbacks?.onExtensionHandler)
                    return -1;
                try {
                    const reqStr = textDecoder.decode(new Uint8Array(exportsRef.memory.buffer, reqPtr, reqLen));
                    const respStr = activeCallbacks.onExtensionHandler(reqStr);
                    const encoded = textEncoder.encode(respStr);
                    if (encoded.byteLength > respCap)
                        return -1;
                    new Uint8Array(exportsRef.memory.buffer, respPtr, encoded.byteLength).set(encoded);
                    return encoded.byteLength;
                }
                catch (err) {
                    // Catch any JS host exception before it reaches the WASM frame (§10.2, §15.2, BND-011)
                    const msg = err instanceof Error ? err.message : String(err);
                    const errCode = err?.code;
                    const isReentrant = errCode === 'REENTRANT_CALL' || msg.includes('REENTRANT_CALL');
                    const faultJson = JSON.stringify({
                        status: 'fault',
                        faultKind: isReentrant ? 'reentrant' : 'threw',
                        detail: isReentrant ? `REENTRANT_CALL: ${msg}` : msg,
                        elapsedUs: 10,
                    });
                    const encoded = textEncoder.encode(faultJson);
                    if (!exportsRef || encoded.byteLength > respCap)
                        return -1;
                    new Uint8Array(exportsRef.memory.buffer, respPtr, encoded.byteLength).set(encoded);
                    return encoded.byteLength;
                }
            },
        },
    };
    const instance = await WebAssembly.instantiate(mod, imports);
    exportsRef = instance.exports;
    function trapErrorResult(detail) {
        return {
            ok: false,
            error: {
                code: 'INTERNAL_PANIC',
                errorClass: 'internal',
                message: detail,
                context: { trapped: 'true' },
            },
        };
    }
    function invokeWithString(input, fn) {
        if (trapped || !exportsRef) {
            return trapErrorResult('WebAssembly instance is trapped; re-instantiate module (§10.4)');
        }
        const bytes = textEncoder.encode(input);
        let inPtr = 0;
        try {
            if (bytes.byteLength > 0) {
                inPtr = exportsRef.ravz_wasm_alloc(bytes.byteLength);
                new Uint8Array(exportsRef.memory.buffer, inPtr, bytes.byteLength).set(bytes);
            }
            const boxPtr = fn(exportsRef, inPtr, bytes.byteLength);
            return consumeResultBox(exportsRef, boxPtr);
        }
        catch (err) {
            if (err instanceof WebAssembly.RuntimeError) {
                trapped = true;
                return trapErrorResult(`WASM trap caught: ${err.message}`);
            }
            throw err;
        }
        finally {
            if (inPtr !== 0 && !trapped && exportsRef) {
                exportsRef.ravz_wasm_dealloc(inPtr, bytes.byteLength);
            }
        }
    }
    function invokeHandleOnly(handleId, fn) {
        if (trapped || !exportsRef) {
            return trapErrorResult('WebAssembly instance is trapped; re-instantiate module (§10.4)');
        }
        let hBig;
        try {
            if (!/^[0-9]+$/.test(handleId)) {
                return {
                    ok: false,
                    error: { code: 'INVALID_ARGUMENT', errorClass: 'semantic', context: { handle: handleId } },
                };
            }
            hBig = BigInt(handleId);
        }
        catch {
            return {
                ok: false,
                error: { code: 'INVALID_ARGUMENT', errorClass: 'semantic', context: { handle: handleId } },
            };
        }
        try {
            const boxPtr = fn(exportsRef, hBig);
            return consumeResultBox(exportsRef, boxPtr);
        }
        catch (err) {
            if (err instanceof WebAssembly.RuntimeError) {
                trapped = true;
                return trapErrorResult(`WASM trap caught: ${err.message}`);
            }
            throw err;
        }
    }
    function consumeResultBox(ex, boxPtr) {
        try {
            const ptr = ex.ravz_wasm_result_ptr(boxPtr);
            const len = ex.ravz_wasm_result_len(boxPtr);
            const isErr = ex.ravz_wasm_result_is_err(boxPtr);
            const json = len > 0 ? textDecoder.decode(new Uint8Array(ex.memory.buffer, ptr, len)) : '{}';
            if (isErr !== 0) {
                return { ok: false, error: JSON.parse(json) };
            }
            return { ok: true, json };
        }
        finally {
            ex.ravz_wasm_result_free(boxPtr);
        }
    }
    return {
        get isTrapped() {
            return trapped;
        },
        memoryBytes() {
            return exportsRef ? exportsRef.memory.buffer.byteLength : 0;
        },
        crossingCount() {
            return exportsRef && !trapped ? Number(exportsRef.ravz_wasm_crossing_count()) : 0;
        },
        resetCrossingCount() {
            if (exportsRef && !trapped) {
                exportsRef.ravz_wasm_reset_crossing_count();
            }
        },
        setActiveCallbacks(cb) {
            activeCallbacks = cb;
        },
        negotiate(helloJson) {
            return invokeWithString(helloJson, (ex, ptr, len) => ex.ravz_wasm_negotiate(ptr, len));
        },
        create(configJson, flags) {
            return invokeWithString(configJson, (ex, ptr, len) => ex.ravz_wasm_create(ptr, len, flags.hasGeometry ? 1 : 0, flags.hasNotify ? 1 : 0, flags.hasEntropy ? 1 : 0, flags.hasExtensionHandlers ? 1 : 0));
        },
        call(handleId, batchJson) {
            if (!/^[0-9]+$/.test(handleId)) {
                return {
                    ok: false,
                    error: { code: 'INVALID_ARGUMENT', errorClass: 'semantic', context: { handle: handleId } },
                };
            }
            const hBig = BigInt(handleId);
            return invokeWithString(batchJson, (ex, ptr, len) => ex.ravz_wasm_call(hBig, ptr, len));
        },
        drain(handleId) {
            return invokeHandleOnly(handleId, (ex, h) => ex.ravz_wasm_drain(h));
        },
        dispose(handleId) {
            return invokeHandleOnly(handleId, (ex, h) => ex.ravz_wasm_dispose(h));
        },
        simulateTrapForTesting() {
            trapped = true;
        },
    };
}
