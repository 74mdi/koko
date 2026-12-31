package app.koko

import java.time.LocalDate
import java.time.ZoneOffset
import org.junit.Assert.*
import org.junit.Test
import uniffi.koko_ffi.FfiMessage

class ChatLogicTest {
    private fun msg(id: Long, who: String, at: Long, text: String = "x", reply: Long? = null) =
        FfiMessage(id, 1, who, "c$id", text, reply, at, null, false)

    // A refusal that is not about the session must reach the screen, and in the core's own words. This pins the
    // pass-through: re-wording it here would make the same refusal read differently on each client, and dropping
    // it is the silent refusal that the desktop fix was about.
    @Test fun refusalIsShownAsTheCoreWroteIt() {
        val said = refusalNotice(uniffi.koko_ffi.FfiEvent.Refused("That is no longer there."))
        assertEquals("That is no longer there.", said)
        assertFalse(said.contains("not found"))
        assertFalse(said.contains("forbidden"))
    }

    @Test fun mentionIsWholeWord() {
        assertTrue(mentionsMe("yo @Alice check", "alice"))
        assertTrue(mentionsMe("@alice", "alice"))
        assertFalse(mentionsMe("@alicia hi", "alice"))
        assertFalse(mentionsMe("email@alice.com", "bob"))
        assertTrue(mentionsMe("@alicia and @alice!", "alice"))
    }

    @Test fun mentionRangesOnlyKnownNames() {
        val r = mentionRanges("hi @bob and @nobody and @everyone", setOf("bob"), true)
        assertEquals(listOf(3..6, 24..32), r)
        assertEquals(listOf(3..6), mentionRanges("hi @bob and @everyone", setOf("bob"), false))
        assertTrue(mentionRanges("a@bob", setOf("bob"), false).isEmpty())
    }

    @Test fun inviteCodeNeedsTwelveHex() {
        assertEquals("a1b2c3d4e5f6", inviteCode("Join HQ with invite code a1b2c3d4e5f6"))
        assertNull(inviteCode("Join HQ with invite code nothex"))
        assertNull(inviteCode("just chatting"))
    }

    @Test fun autocomplete() {
        assertEquals(listOf("bob", "bella"), mentionCandidates("hello @b", listOf("alice", "bob", "bella"), false))
        assertEquals(listOf("everyone"), mentionCandidates("@ev", listOf("alice"), true))
        assertTrue(mentionCandidates("@bob", listOf("bob"), false).isEmpty())
        assertTrue(mentionCandidates("no mention", listOf("bob"), false).isEmpty())
        assertEquals("hello @bob ", pickMention("hello @b", "bob"))
        assertEquals("@bob ", pickMention("@b", "bob"))
    }

    @Test fun daysAndUnread() {
        val day = 86_400_000L
        val list = listOf(
            msg(1, "a", 10 * day), msg(2, "a", 10 * day + 1000), msg(3, "b", 10 * day + 2000),
            msg(4, "a", 10 * day + 400_000), msg(5, "a", 11 * day), msg(6, "a", 11 * day + 1000, reply = 2),
        )
        val rows = buildRows(list, 2, ZoneOffset.UTC, LocalDate.ofEpochDay(12))
        assertEquals(listOf("1970-01-11", null, null, null, "yesterday", null), rows.map { it.day })
        assertEquals(listOf(false, false, false, false, true, false), rows.map { it.unreadHere })
    }

    /// The case the line exists for: someone has been away longer than the page that was loaded. Every message here is
    /// unread, so the line belongs above the first one - not nowhere, which is what the old `i > 0` guard produced.
    @Test fun unreadAtOrPastTheListPutsTheLineOnTheFirstRow() {
        val day = 86_400_000L
        val list = listOf(msg(1, "a", 10 * day), msg(2, "a", 10 * day + 1000), msg(3, "a", 10 * day + 2000))
        assertEquals(listOf(true, false, false), buildRows(list, 3, ZoneOffset.UTC, LocalDate.ofEpochDay(12)).map { it.unreadHere })
        assertEquals(listOf(true, false, false), buildRows(list, 40, ZoneOffset.UTC, LocalDate.ofEpochDay(12)).map { it.unreadHere })
    }

    @Test fun unsentMessagesStayInTheDay() {
        val rows = buildRows(listOf(msg(1, "a", 5 * 86_400_000L), msg(-1, "a", 0)), 0, ZoneOffset.UTC, LocalDate.ofEpochDay(5))
        assertNull(rows[1].day)
    }

    @Test fun gutterFallsBackWhenCrampedOrScaled() {
        assertTrue(useGutter(411f, 1f, 6))
        assertTrue(useGutter(360f, 1f, 5))
        assertFalse(useGutter(360f, 1f, 16))
        assertFalse(useGutter(411f, 1.31f, 4))
        assertTrue(useGutter(840f, 1.3f, 16))
    }
}
