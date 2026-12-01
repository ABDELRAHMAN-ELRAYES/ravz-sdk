// Thin ergonomic Swift layer over `RavzCoreFFI` (`Phase 4 §14.2`, `ADR-B01`, `ADR-B04`, `ADR-B07`).
// Contains zero Combine, AsyncSequence, UIKit/SwiftUI, or editing logic (owned by Phase 8).
// Stability tier: experimental (`§7.6`).

import Foundation
import RavzCoreFFI

public struct RavzError: Error, Equatable, Sendable {
    public let rawCode: String
    public let knownCode: RavzRegisteredErrorCode?
    public let errorClass: RavzErrorClass
    public let message: String
    public let context: [String: String]

    public var code: String {
        knownCode?.rawValue ?? "unknown"
    }

    public init(
        rawCode: String,
        errorClass: RavzErrorClass,
        message: String = "",
        context: [String: String] = [:]
    ) {
        self.rawCode = rawCode
        self.knownCode = RavzRegisteredErrorCode(rawValue: rawCode)
        self.errorClass = errorClass
        self.message = message
        self.context = context
    }
}

public enum RavzRuntime {
    public static func negotiate(_ hello: RavzHostHello = RavzHostHello()) throws -> Data {
        let input = try JSONEncoder().encode(hello)
        return try invokeReturningData { status in
            let inBuf = makeRustBuffer(from: input)
            return ravz_uniffi_negotiate(inBuf, &status)
        }
    }
}

/// Explicit-disposal Swift handle (`close()` primary, `deinit` backstop only per `§11`, `ADR-B07`).
public final class RavzEditor: @unchecked Sendable {
    public let handleId: UInt64
    private let lock = NSLock()
    private var closed = false

    private init(handleId: UInt64) {
        self.handleId = handleId
    }

    public static func create(configJson: String = "{\"protocol\":\"1.0\"}") throws -> (RavzEditor, Data) {
        _ = try RavzRuntime.negotiate(RavzHostHello(hostPlatform: "ios"))
        let cfgData = Data(configJson.utf8)
        let createdData = try invokeReturningData { status in
            let inBuf = makeRustBuffer(from: cfgData)
            return ravz_uniffi_create(inBuf, nil, &status)
        }
        guard
            let obj = try JSONSerialization.jsonObject(with: createdData) as? [String: Any],
            let handleStr = obj["handle"] as? String,
            let handle = UInt64(handleStr)
        else {
            throw RavzError(rawCode: "INVALID_ARGUMENT", errorClass: .semantic, message: "Malformed create payload")
        }
        return (RavzEditor(handleId: handle), createdData)
    }

    public func call(batchJson: String) throws -> Data {
        let batchData = Data(batchJson.utf8)
        return try invokeReturningData { status in
            let inBuf = makeRustBuffer(from: batchData)
            return ravz_uniffi_call(handleId, inBuf, &status)
        }
    }

    public func drain() throws -> Data {
        try invokeReturningData { status in
            ravz_uniffi_drain(handleId, &status)
        }
    }

    /// Deterministic idempotent disposal (`BND-006`, `BND-020`).
    public func close() {
        lock.lock()
        let alreadyClosed = closed
        closed = true
        lock.unlock()
        if !alreadyClosed {
            var status = RavzRustCallStatus(code: 0, error_buf: RavzRustBuffer(capacity: 0, len: 0, data: nil))
            ravz_uniffi_dispose(handleId, &status)
            if status.error_buf.data != nil {
                var freeStatus = RavzRustCallStatus(code: 0, error_buf: RavzRustBuffer(capacity: 0, len: 0, data: nil))
                ravz_uniffi_rustbuffer_free(status.error_buf, &freeStatus)
            }
        }
    }

    deinit {
        close()
    }
}

private func makeRustBuffer(from data: Data) -> RavzRustBuffer {
    var status = RavzRustCallStatus(code: 0, error_buf: RavzRustBuffer(capacity: 0, len: 0, data: nil))
    return data.withUnsafeBytes { rawPtr in
        let base = rawPtr.bindMemory(to: UInt8.self).baseAddress
        return ravz_uniffi_rustbuffer_from_bytes(base, UInt64(data.count), &status)
    }
}

private func invokeReturningData(_ body: (inout RavzRustCallStatus) -> RavzRustBuffer) throws -> Data {
    var status = RavzRustCallStatus(code: 0, error_buf: RavzRustBuffer(capacity: 0, len: 0, data: nil))
    let outBuf = body(&status)
    if status.code != 0 {
        defer {
            var freeStatus = RavzRustCallStatus(code: 0, error_buf: RavzRustBuffer(capacity: 0, len: 0, data: nil))
            ravz_uniffi_rustbuffer_free(status.error_buf, &freeStatus)
        }
        if let ptr = status.error_buf.data, status.error_buf.len > 0 {
            let errData = Data(bytes: ptr, count: Int(status.error_buf.len))
            if let decoded = try? JSONDecoder().decode(RavzBoundaryErrorPayload.self, from: errData) {
                throw RavzError(
                    rawCode: decoded.code,
                    errorClass: decoded.errorClass,
                    message: decoded.message ?? "",
                    context: decoded.context
                )
            }
        }
        throw RavzError(rawCode: "INTERNAL_PANIC", errorClass: .internal, message: "Unparseable boundary error")
    }
    defer {
        var freeStatus = RavzRustCallStatus(code: 0, error_buf: RavzRustBuffer(capacity: 0, len: 0, data: nil))
        ravz_uniffi_rustbuffer_free(outBuf, &freeStatus)
    }
    guard let ptr = outBuf.data, outBuf.len > 0 else {
        return Data()
    }
    return Data(bytes: ptr, count: Int(outBuf.len))
}
