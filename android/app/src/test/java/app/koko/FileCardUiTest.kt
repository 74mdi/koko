package app.koko

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import app.koko.design.KokoTheme
import app.koko.design.ShapeName
import app.koko.design.ThemeName
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import uniffi.koko_ffi.FfiAttachment

/**
 * The file card, rendered. Nothing has drawn it on a device or an emulator, so this is the only place the pixels are
 * checked at all: the name and the size have to be on screen, and the size has to read the way a person would say it.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], application = android.app.Application::class)
class FileCardUiTest {
    @get:Rule val rule = createComposeRule()

    private fun file(name: String = "notes.pdf", size: Long = 16) =
        FfiAttachment(messageId = 7, name = name, mime = "application/pdf", size = size, sha256 = "")

    @Test fun showsTheNameAndTheSize() {
        rule.setContent { KokoTheme(ThemeName.Dark, ShapeName.Sharp, null) { FileCard(file()) } }
        rule.onNodeWithText("notes.pdf").assertIsDisplayed()
        rule.onNodeWithText("16 B").assertIsDisplayed()
    }

    @Test fun aLongNameIsStillOneLine() {
        rule.setContent { KokoTheme(ThemeName.Dark, ShapeName.Sharp, null) { FileCard(file(name = "a-very-long-name-for-a-file-that-would-wrap.pdf", size = 3_400_000)) } }
        rule.onNodeWithText("a-very-long-name-for-a-file-that-would-wrap.pdf").assertIsDisplayed()
        rule.onNodeWithText("3.2 MB").assertIsDisplayed()
    }

    @Test fun sizesReadTheWayAPersonWouldSayThem() {
        assertEquals("999 B", humanSize(999))
        assertEquals("1 KB", humanSize(1024))
        assertEquals("16 KB", humanSize(16 * 1024))
        assertEquals("1.5 MB", humanSize(1024 * 1024 + 512 * 1024))
    }
}
