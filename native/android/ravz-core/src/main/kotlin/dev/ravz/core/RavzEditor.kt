// Thin ergonomic Kotlin layer over `libravz_uniffi.so` (`Phase 4 §14.2`, `Phase 5 §12–§13` Freeze Candidate).
// Contains zero Kotlin Flow, Android View/Compose, or InputConnection logic (owned by Phase 8).

package dev.ravz.core

import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer
import com.sun.jna.Structure
import dev.ravz.core.generated.RavzErrorClass
import dev.ravz.core.generated.RavzProtocolConstants
import dev.ravz.core.generated.RavzRegisteredErrorCode
import java.io.Closeable
import java.lang.ref.Cleaner
import java.util.concurrent.atomic.AtomicBoolean

/** @tier stable */
class RavzException(
    val rawCode: String,
    val errorClass: RavzErrorClass,
    override val message: String = "[$rawCode] Ravz boundary error",
    val context: Map<String, String> = emptyMap(),
) : RuntimeException(message) {
    val knownCode: RavzRegisteredErrorCode? = RavzRegisteredErrorCode.fromWire(rawCode)
    val code: String get() = knownCode?.wireCode ?: "unknown"
}

internal object RavzUniffiBridge {
    @Structure.FieldOrder("capacity", "len", "data")
    open class RustBuffer : Structure() {
        @JvmField var capacity: Long = 0
        @JvmField var len: Long = 0
        @JvmField var data: Pointer? = null

        class ByValue : RustBuffer(), Structure.ByValue
    }

    @Structure.FieldOrder("code", "error_buf")
    open class RustCallStatus : Structure() {
        @JvmField var code: Byte = 0
        @JvmField var error_buf: RustBuffer.ByValue = RustBuffer.ByValue()
    }

    interface NativeLib : Library {
        fun ravz_uniffi_rustbuffer_from_bytes(bytes: ByteArray?, len: Long, outStatus: RustCallStatus): RustBuffer.ByValue
        fun ravz_uniffi_rustbuffer_free(buf: RustBuffer.ByValue, outStatus: RustCallStatus)
        fun ravz_uniffi_negotiate(helloJson: RustBuffer.ByValue, outStatus: RustCallStatus): RustBuffer.ByValue
        fun ravz_uniffi_create(configJson: RustBuffer.ByValue, servicesOpt: Pointer?, outStatus: RustCallStatus): RustBuffer.ByValue
        fun ravz_uniffi_call(handleId: Long, batchJson: RustBuffer.ByValue, outStatus: RustCallStatus): RustBuffer.ByValue
        fun ravz_uniffi_drain(handleId: Long, outStatus: RustCallStatus): RustBuffer.ByValue
        fun ravz_uniffi_dispose(handleId: Long, outStatus: RustCallStatus)
    }

    val lib: NativeLib by lazy {
        Native.load("ravz_uniffi", NativeLib::class.java)
    }

    fun toRustBuffer(utf8: String): RustBuffer.ByValue {
        val bytes = utf8.toByteArray(Charsets.UTF_8)
        val st = RustCallStatus()
        return lib.ravz_uniffi_rustbuffer_from_bytes(bytes, bytes.size.toLong(), st)
    }

    fun consumeString(buf: RustBuffer.ByValue): String {
        val freeSt = RustCallStatus()
        try {
            val ptr = buf.data ?: return ""
            if (buf.len <= 0L) return ""
            return String(ptr.getByteArray(0, buf.len.toInt()), Charsets.UTF_8)
        } finally {
            lib.ravz_uniffi_rustbuffer_free(buf, freeSt)
        }
    }

    fun checkStatus(st: RustCallStatus) {
        if (st.code.toInt() == 0) return
        val errJson = consumeString(st.error_buf)
        val codeMatch = Regex("\"code\":\"([^\"]+)\"").find(errJson)?.groupValues?.get(1) ?: "INTERNAL_PANIC"
        val clsMatch = Regex("\"errorClass\":\"([^\"]+)\"").find(errJson)?.groupValues?.get(1) ?: "internal"
        val msgMatch = Regex("\"message\":\"([^\"]*)\"").find(errJson)?.groupValues?.get(1) ?: errJson
        throw RavzException(codeMatch, RavzErrorClass.fromWire(clsMatch), msgMatch)
    }
}

/** @tier stable */
object RavzRuntime {
    fun negotiate(
        helloJson: String =
            """{"supportedProtocols":["${RavzProtocolConstants.PROTOCOL_VERSION}"],"contractBuildHash":"${RavzProtocolConstants.CONTRACT_BUILD_HASH}","hostPlatform":"android"}"""
    ): String {
        val st = RavzUniffiBridge.RustCallStatus()
        val out = RavzUniffiBridge.lib.ravz_uniffi_negotiate(RavzUniffiBridge.toRustBuffer(helloJson), st)
        RavzUniffiBridge.checkStatus(st)
        return RavzUniffiBridge.consumeString(out)
    }
}

/**
 * Explicit-disposal Kotlin handle (`AutoCloseable` / `Closeable` primary, `Cleaner` backstop only per `§11`).
 * @tier stable
 */
class RavzEditor private constructor(val handleId: Long) : AutoCloseable, Closeable {
    private val closed = AtomicBoolean(false)
    private val cleanable = cleaner.register(this, DisposeBackstop(handleId, closed))

    private class DisposeBackstop(
        private val handleId: Long,
        private val closed: AtomicBoolean,
    ) : Runnable {
        override fun run() {
            if (closed.compareAndSet(false, true)) {
                val st = RavzUniffiBridge.RustCallStatus()
                RavzUniffiBridge.lib.ravz_uniffi_dispose(handleId, st)
            }
        }
    }

    fun call(batchJson: String): String {
        val st = RavzUniffiBridge.RustCallStatus()
        val out = RavzUniffiBridge.lib.ravz_uniffi_call(handleId, RavzUniffiBridge.toRustBuffer(batchJson), st)
        RavzUniffiBridge.checkStatus(st)
        return RavzUniffiBridge.consumeString(out)
    }

    fun drain(): String {
        val st = RavzUniffiBridge.RustCallStatus()
        val out = RavzUniffiBridge.lib.ravz_uniffi_drain(handleId, st)
        RavzUniffiBridge.checkStatus(st)
        return RavzUniffiBridge.consumeString(out)
    }

    /** Queries registered extension statuses, topological order, and diagnostics (`Phase 5 §15.2`). */
    fun queryExtensions(): String =
        call("""{"protocol":"1.0","batchId":"kt-qext","onError":"stop","requests":[{"kind":"query_extensions","payload":{}}]}""")

    /** Queries plain-data UI items (toolbar, menu, slash) from active extensions (`Phase 5 §9.5`). */
    fun queryUiItems(kind: String? = null): String {
        val payload = if (kind != null) """{"kind":"$kind"}""" else "{}"
        return call("""{"protocol":"1.0","batchId":"kt-qui","onError":"stop","requests":[{"kind":"query_ui_items","payload":$payload}]}""")
    }

    /** Dispatches an extension command (`T1` template or `T2` host handler) (`Phase 5 §9.2`). */
    fun executeExtensionCommand(commandId: String, argsJson: String = "{}"): String =
        call("""{"protocol":"1.0","batchId":"kt-extcmd","onError":"stop","requests":[{"kind":"ext_command","payload":{"commandId":"$commandId","args":$argsJson}}]}""")

    override fun close() {
        cleanable.clean()
    }

    companion object {
        private val cleaner: Cleaner = Cleaner.create()

        fun create(configJson: String = """{"protocol":"1.0"}"""): Pair<RavzEditor, String> {
            RavzRuntime.negotiate()
            val st = RavzUniffiBridge.RustCallStatus()
            val out = RavzUniffiBridge.lib.ravz_uniffi_create(RavzUniffiBridge.toRustBuffer(configJson), null, st)
            RavzUniffiBridge.checkStatus(st)
            val createdJson = RavzUniffiBridge.consumeString(out)
            val handleStr = Regex("\"handle\":\"([0-9]+)\"").find(createdJson)?.groupValues?.get(1)
                ?: throw RavzException("INVALID_ARGUMENT", RavzErrorClass.SEMANTIC, "Missing handle in create response")
            return RavzEditor(handleStr.toLong()) to createdJson
        }
    }
}
