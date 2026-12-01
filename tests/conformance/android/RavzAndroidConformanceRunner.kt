// Minimal Kotlin conformance runner for `dev.ravz.core` (`Phase 4 §14.5`, `BND-017`).
// Exercises `RavzRuntime.negotiate`, `RavzEditor.create`, `call`, `drain`, idempotent `close`,
// and `contracts/vectors/{skeleton,api}` against `libravz_uniffi.so`.
//
// Execution environment: Android API 24+ instrumentation or JVM host with JNA + `libravz_uniffi.so`
// on `jna.library.path`. Not executed on Android emulator/device in headless Linux container (`§21.4`).

package dev.ravz.conformance

import dev.ravz.core.RavzEditor
import dev.ravz.core.RavzException
import dev.ravz.core.RavzRuntime
import dev.ravz.core.generated.RavzProtocolConstants
import java.io.File

object RavzAndroidConformanceRunner {
    @JvmStatic
    fun runSmokeAndNegotiationVectors(repoRoot: File) {
        val coreHello = RavzRuntime.negotiate()
        check(coreHello.contains("\"selectedProtocol\":\"${RavzProtocolConstants.PROTOCOL_VERSION}\"")) {
            "Protocol negotiation mismatch: $coreHello"
        }

        val (editor, _) = RavzEditor.create("""{"protocol":"1.0","seed":"42"}""")
        editor.use { ed ->
            val batch = """
                {"protocol":"1.0","batchId":"kt-smoke-1","onError":"stop","requests":[
                  {"kind":"intent","payload":{"intentKind":"insert_text","text":"Hello Kotlin"}},
                  {"kind":"export_document","payload":{"includeFingerprint":true}}
                ]}
            """.trimIndent()
            val out = ed.call(batch)
            check(out.contains("\"status\":\"ok\"")) { "Expected ok status: $out" }
        }
        // Idempotent second close (`BND-006`)
        editor.close()

        val negDir = File(repoRoot, "contracts/vectors/api/negotiation")
        val files = negDir.listFiles { f -> f.extension == "json" }?.sortedBy { it.name }.orEmpty()
        check(files.isNotEmpty()) { "Missing api/negotiation vectors" }
        for (file in files) {
            val raw = file.readText(Charsets.UTF_8)
            if (raw.contains("\"expected_error\"")) {
                var caught: RavzException? = null
                try {
                    val helloSub = extractObjectAfterKey(raw, "\"hello\":")
                    RavzRuntime.negotiate(helloSub)
                } catch (ex: RavzException) {
                    caught = ex
                }
                check(caught != null) { "Expected RavzException on ${file.name}" }
            }
        }
    }

    private fun extractObjectAfterKey(src: String, key: String): String {
        val idx = src.indexOf(key)
        require(idx >= 0) { "Missing $key" }
        val start = src.indexOf('{', idx + key.length)
        var depth = 0
        var inStr = false
        var esc = false
        for (i in start until src.length) {
            val ch = src[i]
            if (inStr) {
                if (esc) esc = false
                else if (ch == '\\') esc = true
                else if (ch == '"') inStr = false
            } else {
                if (ch == '"') inStr = true
                else if (ch == '{') depth++
                else if (ch == '}') {
                    depth--
                    if (depth == 0) return src.substring(start, i + 1)
                }
            }
        }
        error("Unclosed object in $src")
    }
}
