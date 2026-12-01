package dev.ravz.consumer

import dev.ravz.core.RavzEditor

object ConsumerSmoke {
    fun verifyRoundtrip(): String {
        val (editor, _) = RavzEditor.create("""{"protocol":"1.0","seed":"606"}""")
        return editor.use { ed ->
            ed.call(
                """{"protocol":"1.0","batchId":"and-1","onError":"stop","requests":[{"kind":"intent","payload":{"intentKind":"insert_text","text":"Gradle R8 Consumer OK"}}]}"""
            )
        }
    }
}
