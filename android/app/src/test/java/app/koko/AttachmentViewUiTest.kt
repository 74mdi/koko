package app.koko

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import app.koko.design.KokoTheme
import app.koko.design.ShapeName
import app.koko.design.ThemeName
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import uniffi.koko_ffi.FfiAttachment
import java.io.File

/**
 * Which of the two things a file on a message is drawn as. This is a proof of the branch, not of the pixels: Robolectric
 * decodes to a stand-in bitmap, so "the picture node exists" says the image path was taken, and the name and size
 * staying on screen under it says nothing the card used to show was lost.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], application = android.app.Application::class)
class AttachmentViewUiTest {
    @get:Rule val rule = createComposeRule()

    private fun file(name: String, mime: String) =
        FfiAttachment(messageId = 9, name = name, mime = mime, size = 74, sha256 = "")

    private fun realFile(): String {
        val f = File.createTempFile("koko-picture", ".png")
        f.writeBytes(ByteArray(64) { it.toByte() })
        return f.absolutePath
    }

    @Test fun anImageWithItsBytesHereIsDrawnAsAPicture() {
        rule.setContent { KokoTheme(ThemeName.Dark, ShapeName.Sharp, null) { AttachmentView(file("koko-mark.png", "image/png"), realFile()) } }
        rule.onNodeWithTag("attachment-picture").assertIsDisplayed()
        // Nothing the card said is lost: the name and the size are still on screen under the picture.
        rule.onNodeWithText("koko-mark.png · 74 B").assertIsDisplayed()
    }

    @Test fun anImageWhoseBytesAreStillComingStaysACard() {
        rule.setContent { KokoTheme(ThemeName.Dark, ShapeName.Sharp, null) { AttachmentView(file("koko-mark.png", "image/png"), null) } }
        rule.onNodeWithTag("attachment-card").assertIsDisplayed()
        rule.onNodeWithText("koko-mark.png").assertIsDisplayed()
        rule.onNodeWithText("74 B").assertIsDisplayed()
    }

    @Test fun tappingAPictureHandsTheWholeFileToAViewer() {
        // The picture must not take away the card's other job: the file itself is one tap away. The bytes live in the
        // app's private storage, so the provider has to be able to see them - which is why the file is made where the
        // provider's configured path points, not in a temp directory.
        val ctx = androidx.test.core.app.ApplicationProvider.getApplicationContext<android.app.Application>()
        val dir = java.io.File(ctx.filesDir, "koko/files").apply { mkdirs() }
        val f = java.io.File(dir, "koko-mark.png").apply { writeBytes(ByteArray(64) { it.toByte() }) }
        rule.setContent { KokoTheme(ThemeName.Dark, ShapeName.Sharp, null) { AttachmentView(file("koko-mark.png", "image/png"), f.absolutePath) } }
        rule.onNodeWithTag("attachment-picture").performClick()
        val started = org.robolectric.Shadows.shadowOf(ctx).nextStartedActivity
        org.junit.Assert.assertEquals(android.content.Intent.ACTION_VIEW, started?.action)
        org.junit.Assert.assertEquals("image/png", started?.type)
    }

    @Test fun aFileThatIsNotAnImageStaysACard() {
        rule.setContent { KokoTheme(ThemeName.Dark, ShapeName.Sharp, null) { AttachmentView(file("notes.pdf", "application/pdf"), realFile()) } }
        rule.onNodeWithTag("attachment-card").assertIsDisplayed()
        rule.onNodeWithText("notes.pdf").assertIsDisplayed()
        rule.onNodeWithText("74 B").assertIsDisplayed()
    }
}
