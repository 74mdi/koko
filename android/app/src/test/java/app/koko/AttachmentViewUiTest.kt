package app.koko

import androidx.compose.foundation.layout.width
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.platform.testTag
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

    /** A real 400x1200 PNG, because a stand-in byte array decodes to nothing and the picture branch never draws. */
    private fun realPng(name: String): String {
        val bytes = checkNotNull(javaClass.classLoader?.getResourceAsStream(name)) { "$name is missing from the test resources" }
            .use { it.readBytes() }
        val f = File.createTempFile("koko-picture", ".png")
        f.writeBytes(bytes)
        return f.absolutePath
    }

    /** A 400x1200 portrait, the shape that told the two behaviours apart on iOS: a picture that is fitted inside the
     *  cap draws about 80dp wide, one that fills the column draws the column's width. */
    private fun bigBitmap() = android.graphics.Bitmap.createBitmap(400, 1200, android.graphics.Bitmap.Config.ARGB_8888)

    private fun realFile(): String {
        val f = File.createTempFile("koko-picture", ".png")
        f.writeBytes(ByteArray(64) { it.toByte() })
        return f.absolutePath
    }

    @Test fun anImageWithItsBytesHereIsDrawnAsAPicture() {
        rule.setContent { KokoTheme(ThemeName.Dark, ShapeName.Sharp, null) { PictureBody(file("koko-mark.png", "image/png"), bigBitmap()) } }
        // The drawn image, not the box around it: the box exists whether the picture drew or the failure text did.
        rule.onNodeWithTag("picture").assertIsDisplayed()
        // Nothing the card said is lost: the name and the size are still on screen under the picture.
        rule.onNodeWithText("koko-mark.png · 74 B").assertIsDisplayed()
    }

    @Test fun thePictureFillsTheColumnAndIsCappedAtTwoHundredAndForty() {
        // The rule all four clients share: fill the column width, cap the height at 240, crop at the centre. Robolectric
        // draws a stand-in bitmap, so this proves the layout, not the pixels - which is the half a device frame would
        // prove and the half a screenshot cannot measure in dp.
        rule.setContent {
            KokoTheme(ThemeName.Dark, ShapeName.Sharp, null) {
                androidx.compose.foundation.layout.Box(androidx.compose.ui.Modifier.width(400.dp).testTag("column")) {
                    PictureBody(file("koko-big.png", "image/png"), bigBitmap())
                }
            }
        }
        val d = rule.density
        fun dp(n: Int) = with(d) { n.toDp().value }
        val col = rule.onNodeWithTag("column").fetchSemanticsNode()
        val pic = rule.onNodeWithTag("picture").fetchSemanticsNode()
        val colW = dp(col.size.width)
        val wDp = dp(pic.size.width)
        val hDp = dp(pic.size.height)
        val seen = "column=${colW}dp picture=${wDp}x${hDp}dp"
        // The fixture has to be able to fail: the picture is a 400x1200 portrait, so a client that fitted it inside the
        // cap would draw it about 80dp wide here, nowhere near the column.
        org.junit.Assert.assertTrue("the column is only ${colW}dp, too narrow to tell the two behaviours apart ($seen)", colW >= 300f)
        org.junit.Assert.assertTrue("the picture does not fill the column ($seen)", kotlin.math.abs(wDp - colW) <= 1f)
        // A 400x1200 portrait drawn across a 320dp column is 960dp tall, so the cap has to be what makes it 240: a
        // client that ignored the cap would be four times too tall here.
        org.junit.Assert.assertTrue("the picture is not capped at 240 ($seen)", kotlin.math.abs(hDp - 240f) <= 1f)
        println("measured: $seen")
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
