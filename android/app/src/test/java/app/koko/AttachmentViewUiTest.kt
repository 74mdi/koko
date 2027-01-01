package app.koko

import androidx.compose.foundation.layout.width
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.unit.dp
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

    @Test fun thePictureFillsTheColumnAndIsCappedAtTwoHundredAndForty() {
        // The rule all four clients share: fill the column width, cap the height at 240, crop at the centre. Robolectric
        // draws a stand-in bitmap, so this proves the layout, not the pixels - which is the half a device frame would
        // prove and the half a screenshot cannot measure in dp.
        val path = realFile()
        rule.setContent {
            KokoTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                androidx.compose.foundation.layout.Box(androidx.compose.ui.Modifier.width(400.dp)) {
                    AttachmentView(file("koko-big.png", "image/png"), path)
                }
            }
        }
        val node = rule.onNodeWithTag("attachment-picture").fetchSemanticsNode()
        val d = rule.density
        val wDp = with(d) { node.size.width.toDp().value }
        val hDp = with(d) { node.size.height.toDp().value }
        org.junit.Assert.assertTrue("the picture is ${wDp}dp wide, not the 400dp column", wDp > 300f)
        org.junit.Assert.assertTrue("the picture is ${hDp}dp tall, over the 240 cap", hDp <= 240.5f)
    }

    @Test fun anImageWhoseBytesAreStillComingStaysACard() {
        rule.setContent { KokoTheme(ThemeName.Dark, ShapeName.Sharp, null) { AttachmentView(file("koko-mark.png", "image/png"), null) } }
        rule.onNodeWithTag("attachment-card").assertIsDisplayed()
        rule.onNodeWithText("koko-mark.png").assertIsDisplayed()
        rule.onNodeWithText("74 B").assertIsDisplayed()
    }

    @Test fun aTapOnThePictureReachesTheOpener() {
        // One question, one test: does a click land on the composable and reach the callback. Whether the callback can
        // then build an intent the provider accepts is the next test, and a single assertion on a started activity
        // could only have told us "something in that chain broke", which is what the first attempt did.
        var opened: Pair<String, String>? = null
        val path = realFile()
        rule.setContent {
            KokoTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                AttachmentView(file("koko-mark.png", "image/png"), path) { p, m -> opened = p to m }
            }
        }
        rule.onNodeWithTag("attachment-picture").performClick()
        org.junit.Assert.assertEquals(path to "image/png", opened)
    }

    @Test fun aTapOnACardWhoseBytesAreNotHereDoesNothing() {
        var opened: Pair<String, String>? = null
        rule.setContent {
            KokoTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                AttachmentView(file("koko-mark.png", "image/png"), null) { p, m -> opened = p to m }
            }
        }
        rule.onNodeWithTag("attachment-card").performClick()
        org.junit.Assert.assertNull(opened)
    }

    @Test fun theIntentThatOpensAFileCarriesItsTypeAndReadPermission() {
        // The tap that calls this is wiring, not proved here - it needs a device. What is proved is the intent: the
        // provider's content URI, the file's own type, and read permission for that one file, which is what makes a
        // viewer able to open bytes that live in the app's private storage.
        val uri = android.net.Uri.parse("content://app.koko.updates/attachments/koko-mark.png")
        val i = viewIntent(uri, "image/png")
        org.junit.Assert.assertEquals(android.content.Intent.ACTION_VIEW, i.action)
        org.junit.Assert.assertEquals("image/png", i.type)
        org.junit.Assert.assertEquals(uri, i.data)
        org.junit.Assert.assertTrue(i.flags and android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION != 0)
        org.junit.Assert.assertEquals("*/*", viewIntent(uri, "").type)
    }

    @Test fun aFileThatIsNotAnImageStaysACard() {
        rule.setContent { KokoTheme(ThemeName.Dark, ShapeName.Sharp, null) { AttachmentView(file("notes.pdf", "application/pdf"), realFile()) } }
        rule.onNodeWithTag("attachment-card").assertIsDisplayed()
        rule.onNodeWithText("notes.pdf").assertIsDisplayed()
        rule.onNodeWithText("74 B").assertIsDisplayed()
    }
}
