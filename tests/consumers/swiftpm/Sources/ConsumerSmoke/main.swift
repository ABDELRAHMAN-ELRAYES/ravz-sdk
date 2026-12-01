import Foundation
import RavzCore

@main
struct ConsumerSmoke {
    static func main() throws {
        let (editor, _) = try RavzEditor.create(configJson: #"{"protocol":"1.0","seed":"505"}"#)
        defer { editor.close() }
        let batch = #"{"protocol":"1.0","batchId":"c-1","onError":"stop","requests":[{"kind":"intent","payload":{"intentKind":"insert_text","text":"SwiftPM Consumer OK"}}]}"#
        _ = try editor.call(batchJson: batch)
        print("[consumer:swiftpm] OK")
    }
}
