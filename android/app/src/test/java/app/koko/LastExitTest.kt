package app.koko

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The reason codes are ApplicationExitInfo's own; they are spelled out so this runs without the framework. */
class LastExitTest {
    private val crash = 4
    private val crashNative = 5
    private val anr = 6
    private val lowMemory = 3
    private val failedStart = 7
    private val userClosed = 10
    private val signaled = 2
    private val exitSelf = 1

    @Test fun realFailuresCount() {
        for (r in listOf(crash, crashNative, anr, lowMemory, failedStart)) assertTrue(LastExit.label(r), LastExit.isCrash(r))
    }

    @Test fun closingTheAppIsNotACrash() {
        for (r in listOf(userClosed, signaled, exitSelf)) assertFalse(LastExit.label(r), LastExit.isCrash(r))
    }

    @Test fun labelsSayWhatHappened() {
        assertEquals("crash", LastExit.label(crash))
        assertEquals("native crash", LastExit.label(crashNative))
        assertEquals("out of memory", LastExit.label(lowMemory))
        assertEquals("closed by you", LastExit.label(userClosed))
        assertEquals("exit 99", LastExit.label(99))
    }
}
