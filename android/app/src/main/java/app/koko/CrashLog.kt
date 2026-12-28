package app.koko

import java.io.File

/**
 * What a crash leaves on the device: `last-crash.txt` from Kotlin's handler and `koko/rust-panic.txt`
 * from the core's panic hook. A panic in the core aborts the process, so its message never reaches
 * the Kotlin handler; that file is the only place it survives.
 */
class CrashLog(private val dir: File) {
    val kotlin = File(dir, "last-crash.txt")
    val rust = File(dir, "koko/rust-panic.txt")

    /** Both logs, or null when the app has not crashed since the last clear. */
    fun text(): String? =
        listOf(kotlin, rust).mapNotNull { f -> if (f.isFile) runCatching { f.readText() }.getOrNull() else null }
            .filter { it.isNotBlank() }
            .joinToString("\n\n")
            .ifBlank { null }

    fun writeKotlin(text: String) { runCatching { kotlin.writeText(text) } }

    fun clear() { runCatching { kotlin.delete(); rust.delete() } }

    companion object {
        /** The first lines say what broke; the rest is a stack the user would have to scroll past. */
        fun head(text: String, lines: Int = 10, width: Int = 110): String =
            text.lineSequence().filter { it.isNotBlank() }.take(lines).joinToString("\n") { it.take(width) }
    }
}
