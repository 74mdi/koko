package app.koko

import android.content.Intent
import android.provider.Settings
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.core.app.NotificationManagerCompat
import app.koko.design.*

/** `#rrggbb` to a color, or null when it is not six hex digits. */
fun parseAccent(s: String): Color? {
    val h = s.trim().removePrefix("#")
    if (h.length != 6 || !h.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }) return null
    return Color(0xFF000000L.toInt() or h.toInt(16))
}

fun accentHex(c: Color): String {
    val r = (c.red * 255f + 0.5f).toInt()
    val g = (c.green * 255f + 0.5f).toInt()
    val b = (c.blue * 255f + 0.5f).toInt()
    return "#%02x%02x%02x".format(r, g, b)
}

@Composable
private fun Label(text: String, style: TextStyle = KokoType.sm, color: Color = Koko.colors.ink2, modifier: Modifier = Modifier) =
    BasicText(text, modifier, style.copy(color = color))

@Composable
private fun Chip(label: String, on: Boolean, onClick: () -> Unit) {
    val c = Koko.colors
    Box(Modifier.minimumInteractiveComponentSize().semantics { selected = on }.clickable(role = Role.RadioButton, onClick = onClick)) {
        Box(Modifier.clip(RoundedCornerShape(Koko.shape.md.dp)).background(if (on) c.accent else c.surface2).padding(horizontal = 12.dp, vertical = 8.dp)) {
            Label(label, KokoType.sm, if (on) c.onAccent else c.ink)
        }
    }
}

@Composable
private fun Swatch(color: Color, desc: String, on: Boolean, onClick: () -> Unit) {
    val c = Koko.colors
    Box(Modifier.size(KokoTokens.TOUCH_MIN.dp).semantics { contentDescription = desc; selected = on }.clickable(role = Role.RadioButton, onClick = onClick), contentAlignment = Alignment.Center) {
        Box(Modifier.size(28.dp).clip(RoundedCornerShape(Koko.shape.md.dp)).background(color).then(if (on) Modifier.border(2.dp, c.ink, RoundedCornerShape(Koko.shape.md.dp)) else Modifier))
    }
}

@Composable
private fun Toggle(label: String, on: Boolean, onChange: (Boolean) -> Unit) {
    val c = Koko.colors
    Row(
        Modifier.fillMaxWidth().heightIn(min = KokoTokens.TOUCH_MIN.dp)
            .clickable(role = Role.Switch) { onChange(!on) }.semantics { contentDescription = label; selected = on },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Label(label, KokoType.base, c.ink, Modifier.weight(1f))
        Box(Modifier.width(40.dp).height(22.dp).clip(CircleShape).background(if (on) c.accent else c.surface2), contentAlignment = if (on) Alignment.CenterEnd else Alignment.CenterStart) {
            Box(Modifier.padding(3.dp).size(16.dp).clip(CircleShape).background(if (on) c.onAccent else c.ink3))
        }
    }
}

@Composable
private fun Field(name: String, content: @Composable () -> Unit) {
    Column(Modifier.fillMaxWidth().padding(bottom = 16.dp)) {
        Label(name, KokoType.sm, Koko.colors.ink2, Modifier.padding(bottom = 4.dp))
        content()
    }
}

/** Appearance and notifications as a full-height sheet. Changes apply at once; the check closes it. */
@Composable
fun AppearanceSheet(m: Model) {
    val c = Koko.colors
    val ctx = LocalContext.current
    val close = { m.settingsOpen = false }
    BackHandler(onBack = close)
    var hex by remember { mutableStateOf(m.accent) }
    // The OS can switch notifications off behind our back, so read it each time the sheet opens.
    val osAllowed = remember { NotificationManagerCompat.from(ctx).areNotificationsEnabled() }

    Box(Modifier.fillMaxSize().background(c.scrim).clickable(onClick = close), contentAlignment = Alignment.BottomCenter) {
        Column(
            Modifier.fillMaxWidth().fillMaxHeight(0.92f).clip(RoundedCornerShape(Koko.shape.lg.dp, Koko.shape.lg.dp, 0.dp, 0.dp))
                .background(c.surface).clickable(enabled = false) {},
        ) {
            Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                KIcon("settings", null)
                Spacer(Modifier.width(8.dp))
                Label("appearance", KokoType.mdMedium, c.ink, Modifier.weight(1f))
                IconBtn("close", "close", close)
            }
            Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
                Field("Theme") {
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        for (t in listOf("system", "light", "dark", "amoled", "contrast")) Chip(t, m.theme == t) { m.setAppearance(t = t) }
                    }
                }
                Field("Accent color") {
                    Row(Modifier.horizontalScroll(rememberScrollState())) {
                        val auto = Koko.colors.accent.takeIf { m.accent.isEmpty() } ?: paletteOf(ThemeName.Dark).accent
                        Swatch(auto, "theme default", m.accent.isEmpty()) { hex = ""; m.setAppearance(ac = "") }
                        for ((n, col) in KokoTokens.ACCENTS) Swatch(col, n, m.accent.equals(accentHex(col), true)) { hex = accentHex(col); m.setAppearance(ac = accentHex(col)) }
                    }
                    val bad = hex.isNotEmpty() && parseAccent(hex) == null
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        BasicTextField(
                            hex, { v -> hex = v; parseAccent(v)?.let { m.setAppearance(ac = accentHex(it)) } },
                            Modifier.width(120.dp).heightIn(min = KokoTokens.TOUCH_MIN.dp).clip(RoundedCornerShape(Koko.shape.md.dp)).background(c.surface2)
                                .then(if (bad) Modifier.border(2.dp, c.danger, RoundedCornerShape(Koko.shape.md.dp)) else Modifier)
                                .padding(horizontal = 10.dp, vertical = 14.dp),
                            textStyle = KokoType.sm.copy(color = c.ink), cursorBrush = SolidColor(c.accent), singleLine = true,
                            decorationBox = { inner -> Box { if (hex.isEmpty()) Label("#rrggbb", KokoType.sm, c.ink3); inner() } },
                        )
                        Spacer(Modifier.width(8.dp))
                        Label(if (bad) "use six hex digits" else "custom color", KokoType.xs, if (bad) c.danger else c.ink3)
                    }
                }
                Field("Button and panel shape") {
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        for (s in listOf("rounded", "sharp", "pill")) Chip(s, m.shape == s) { m.setAppearance(sh = s) }
                    }
                }
                Label("Theme, accent and shape are saved on your account so your other devices follow, never messages.", KokoType.xs, c.ink3, Modifier.padding(bottom = 24.dp))

                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(bottom = 4.dp)) {
                    KIcon(if (m.notifyOn && osAllowed) "bell" else "bell-off", null)
                    Spacer(Modifier.width(8.dp))
                    Label("notifications (this device)", KokoType.mdMedium, c.ink)
                }
                Toggle("Notify me about new messages", m.notifyOn) { m.changeNotify(it) }
                Toggle("Hide the text and sender", m.hideText) { m.changeHideText(it) }
                if (!osAllowed) Box(Modifier.minimumInteractiveComponentSize().clickable(role = Role.Button) {
                    ctx.startActivity(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, ctx.packageName).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                }) { Label("Blocked in system settings. Tap to open them.", KokoType.sm, c.warn) }
                Label(
                    "Notifications are made on this device while Koko is connected, and only when you are not looking at that channel. " +
                        "By default they show the sender and the message. With the second switch on they say \"New message\" and nothing else.",
                    KokoType.xs, c.ink3, Modifier.padding(top = 4.dp, bottom = 16.dp),
                )
            }
            Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp).navigationBarsPadding(), horizontalArrangement = Arrangement.End) {
                IconBtn("check", "done", close, tint = c.accent)
            }
        }
    }
}
