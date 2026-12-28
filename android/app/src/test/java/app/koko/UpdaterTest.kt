package app.koko

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdaterTest {
    // Runs on every push that touches android/ or the crates the app links, from .github/workflows/android-tests.yml.
    @Test fun versionsCompareNumerically() {
        assertTrue(Updater.newer("v4.2.5", "4.2.4"))
        assertTrue(Updater.newer("v4.10.0", "4.9.9"))
        assertTrue(Updater.newer("v5", "4.9.9"))
        assertFalse(Updater.newer("v4.2.4", "4.2.4"))
        assertFalse(Updater.newer("v4.2.3", "4.2.4"))
        assertFalse(Updater.newer("v4.2", "4.2.0"))
    }

    @Test fun aBuildWhoseVersionCannotBeReadIsNeverToldToUpdate() {
        // A dispatch build carries its branch name as versionName. It must not be offered any release.
        assertFalse(Updater.newer("v4.3.14", "main"))
        assertFalse(Updater.newer("v4.3.14", ""))
        assertFalse(Updater.newer("v4.3.14", "4.3.x"))
        assertTrue(Updater.newer("v4.3.15", "4.3.14"))
        assertTrue(Updater.isVersion("4.3.14"))
        assertTrue(Updater.isVersion("v4.3.14-rc1"))
        assertFalse(Updater.isVersion("main"))
    }

    @Test fun hashIsReadFromTheSumsFile() {
        val sums = "AAA111  koko-4.2.5.deb\nbbb222 *app-release.apk\nccc333  other\n"
        assertEquals("bbb222", Updater.hashFor(sums, "app-release.apk"))
        assertNull(Updater.hashFor(sums, "missing.apk"))
    }
}
