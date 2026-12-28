package app.koko

import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CrashLogTest {
    @Test fun noFilesMeansNoCrash() {
        val dir = Files.createTempDirectory("koko-crash").toFile()
        assertNull(CrashLog(dir).text())
    }

    @Test fun bothLogsAreReadAndCleared() {
        val dir = Files.createTempDirectory("koko-crash").toFile()
        val log = CrashLog(dir)
        log.writeKotlin("main\njava.lang.IllegalStateException: boom")
        log.rust.parentFile.mkdirs()
        log.rust.writeText("koko-db/src/lib.rs:412\ndatabase is locked")
        val all = log.text()!!
        assertTrue(all, all.contains("boom"))
        assertTrue(all, all.contains("database is locked"))
        log.clear()
        assertNull(log.text())
    }

    @Test fun headKeepsTheFirstLinesAndCutsTheWidth() {
        val text = (1..40).joinToString("\n") { "line $it" + "x".repeat(200) }
        val head = CrashLog.head(text, lines = 3, width = 20)
        assertEquals(3, head.lines().size)
        assertTrue(head.lines().all { it.length <= 20 })
        assertTrue(head.startsWith("line 1"))
    }

    @Test fun blankLinesDoNotEatTheSummary() {
        assertEquals("crash\nmain", CrashLog.head("\n\ncrash\n\nmain\nrest", lines = 2))
    }
}
