package app.koko

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The settings footer's two answers. The second is the point: a refused write must not leave the promise that the
 * choice follows to other devices standing, because nothing was saved anywhere but this phone.
 */
class AppearanceSaveTest {
    @Test fun aWriteThatWorkedKeepsThePromise() {
        val state = AppearanceSave.after(null)
        assertEquals(AppearanceSave.Idle, state)
        assertEquals("Theme, accent and shape are saved on your account so your other devices follow, never messages.", state.footer)
        assertFalse("a successful write must not mention a failure", state.footer.lowercase().contains("could not"))
    }

    @Test fun aRefusedWriteReplacesThePromise() {
        val state = AppearanceSave.after(IllegalStateException("forbidden"))
        assertEquals(AppearanceSave.Failed, state)
        assertEquals("Could not save this on your account. It applies on this device; other devices will not follow.", state.footer)
        // It has to say both things the promise said, in the negative: not on the account, and the other devices do
        // not follow. "Could not save" alone would leave the reader wondering whether it still follows them around.
        assertTrue(state.footer.contains("other devices will not follow"))
        assertFalse(state.footer.contains("saved on your account so your other devices follow"))
    }

    /**
     * The question a launch asks: does the footer go back to the promise after a refused save? It must not - the flag
     * is stored, so a new process starts from what actually happened, and only a save that succeeds clears it.
     */
    @Test fun aNewProcessStartsFromWhatTheLastRunRecorded() {
        assertEquals(AppearanceSave.Failed, AppearanceSave.stored(true))
        assertEquals(AppearanceSave.Failed.footer, AppearanceSave.stored(true).footer)
        assertEquals(AppearanceSave.Idle, AppearanceSave.stored(false))
    }

    @Test fun theTwoStatesDoNotReadTheSame() {
        assertNotEquals(AppearanceSave.Idle.footer, AppearanceSave.Failed.footer)
    }
}
