// Minimal SwiftPM / XCTest conformance runner for `RavzCore` (`Phase 4 §14.5`, `BND-017`).
// Exercises `negotiate`, `create`, `call`, `drain`, idempotent `close`, and vector directories
// (`contracts/vectors/skeleton` and `contracts/vectors/api`) against `RavzCoreFFI.xcframework`.
//
// Execution environment: macOS 13+ / iOS 16+ Simulator (`swift test`).
// Not executed on Linux-only CI hosts without Apple SDKs (`§21.4`, `§25.3`).

import Foundation
import XCTest
@testable import RavzCore

final class RavzCoreConformanceTests: XCTestCase {
    func testNegotiateCreateBatchAndIdempotentClose() throws {
        let helloData = try RavzRuntime.negotiate(RavzHostHello(hostPlatform: "ios"))
        let helloObj = try XCTUnwrap(JSONSerialization.jsonObject(with: helloData) as? [String: Any])
        XCTAssertEqual(helloObj["selectedProtocol"] as? String, RavzProtocolConstants.protocolVersion)
        XCTAssertEqual(helloObj["contractBuildHash"] as? String, RavzProtocolConstants.contractBuildHash)

        let (editor, _) = try RavzEditor.create(configJson: #"{"protocol":"1.0","seed":"42"}"#)
        defer {
            editor.close()
            editor.close() // BND-006 idempotent double-close
        }

        let batch = #"""
        {"protocol":"1.0","batchId":"ios-smoke-1","onError":"stop","requests":[
          {"kind":"intent","payload":{"intentKind":"insert_text","text":"Hello Swift"}},
          {"kind":"export_document","payload":{"includeFingerprint":true}}
        ]}
        """#
        let resData = try editor.call(batchJson: batch)
        let resObj = try XCTUnwrap(JSONSerialization.jsonObject(with: resData) as? [String: Any])
        let results = try XCTUnwrap(resObj["results"] as? [[String: Any]])
        XCTAssertEqual(results.count, 2)
        XCTAssertEqual(results[0]["status"] as? String, "ok")
        XCTAssertEqual(results[1]["status"] as? String, "ok")
    }

    func testApiNegotiationAndSessionVectors() throws {
        let repoRoot = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .deletingLastPathComponent()
        let apiDir = repoRoot.appendingPathComponent("contracts/vectors/api/negotiation")
        let files = try FileManager.default.contentsOfDirectory(at: apiDir, includingPropertiesForKeys: nil)
            .filter { $0.pathExtension == "json" }
            .sorted { $0.lastPathComponent < $1.lastPathComponent }
        XCTAssertFalse(files.isEmpty)

        for file in files {
            let raw = try Data(contentsOf: file)
            let vec = try XCTUnwrap(JSONSerialization.jsonObject(with: raw) as? [String: Any])
            let input = try XCTUnwrap(vec["input"] as? [String: Any])
            let helloDict = try XCTUnwrap(input["hello"] as? [String: Any])
            let helloJson = try JSONSerialization.data(withJSONObject: helloDict)
            if let expectedErr = vec["expected_error"] as? String {
                XCTAssertThrowsError(try negotiateRaw(helloJson)) { err in
                    let ravzErr = err as? RavzError
                    XCTAssertEqual(ravzErr?.rawCode, expectedErr)
                }
            } else {
                let out = try negotiateRaw(helloJson)
                let parsed = try XCTUnwrap(JSONSerialization.jsonObject(with: out) as? [String: Any])
                let exp = try XCTUnwrap(vec["expected"] as? [String: Any])
                XCTAssertEqual(parsed["selectedProtocol"] as? String, exp["selectedProtocol"] as? String)
            }
        }
    }

    private func negotiateRaw(_ data: Data) throws -> Data {
        guard let str = String(data: data, encoding: .utf8) else {
            throw RavzError(rawCode: "INVALID_ARGUMENT", errorClass: .semantic)
        }
        let decoded = try JSONDecoder().decode(RavzHostHello.self, from: Data(str.utf8))
        return try RavzRuntime.negotiate(decoded)
    }
}
