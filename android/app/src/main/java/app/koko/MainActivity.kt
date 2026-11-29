package app.koko

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.viewModels
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.koko.design.*
import uniffi.koko_ffi.*
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory

private val Bg = Color(0xFF111214)
private val Panel = Color(0xFF1A1B1E)
private val Accent = Color(0xFF7C8CFF)
private val Dim = Color(0xFF8A8D94)

class MainActivity : ComponentActivity() {
    private val model: Model by viewModels {
        viewModelFactory { initializer { Model(applicationContext as App) } }
    }

    override fun onStart() { super.onStart(); Foreground.visible = true; model.core.setForeground(model.channelId) }
    // Leaving the screen must clear the core's foreground channel, or its messages never notify.
    override fun onStop() { Foreground.visible = false; model.core.setForeground(null); super.onStop() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (android.os.Build.VERSION.SDK_INT >= 33) requestPermissions(arrayOf(android.Manifest.permission.POST_NOTIFICATIONS), 1)
        intent.getLongExtra("channel", -1L).takeIf { it > 0 }?.let { model.open(it) }
        setContent {
            MaterialTheme(colorScheme = darkColorScheme(primary = Accent, background = Bg, surface = Panel)) {
                val night = androidx.compose.foundation.isSystemInDarkTheme()
                val theme = if (model.theme == "system") (if (night) ThemeName.Dark else ThemeName.Light) else ThemeName.from(model.theme)
                KokoTheme(theme, ShapeName.from(model.shape), parseAccent(model.accent)) {
                    val bg = Koko.colors.bg
                    // Status and navigation bars take the theme background, with icons that stay readable on it.
                    SideEffect {
                        window.statusBarColor = bg.toArgb(); window.navigationBarColor = bg.toArgb()
                        androidx.core.view.WindowCompat.getInsetsController(window, window.decorView).apply {
                            isAppearanceLightStatusBars = theme == ThemeName.Light; isAppearanceLightNavigationBars = theme == ThemeName.Light
                        }
                    }
                    Surface(Modifier.fillMaxSize().systemBarsPadding().imePadding(), color = bg, contentColor = Koko.colors.ink) {
                        Root(model)
                        if (model.settingsOpen && model.loggedIn) AppearanceSheet(model)
                    }
                }
            }
        }
    }
}

@Composable
fun Root(m: Model) {
    if (!m.loggedIn) return Login(m)
    val st = m.state
    val server = st?.servers?.firstOrNull { it.id == m.serverId }
    when {
        m.channelId != null -> { BackHandler { m.open(null) }; ChatScreen(m) }
        server != null -> { BackHandler { m.serverId = null }; Channels(m, server) }
        else -> Servers(m)
    }
}

@Composable
fun Login(m: Model) {
    var server by remember { mutableStateOf("http://10.0.2.2:8080") }
    var user by remember { mutableStateOf("") }
    var pass by remember { mutableStateOf("") }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(28.dp), verticalArrangement = Arrangement.Center) {
        Text("koko", fontSize = 34.sp, fontWeight = FontWeight.Bold)
        Spacer(Modifier.height(24.dp))
        OutlinedTextField(server, { server = it }, label = { Text("Server") }, singleLine = true, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(user, { user = it }, label = { Text("Username") }, singleLine = true, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(pass, { pass = it }, label = { Text("Password") }, singleLine = true,
            visualTransformation = PasswordVisualTransformation(), modifier = Modifier.fillMaxWidth())
        m.error?.let { Text(it, color = Color(0xFFFF6B6B), modifier = Modifier.padding(top = 8.dp)) }
        Spacer(Modifier.height(16.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Button({ m.signIn(server, user, pass, false) }, enabled = !m.busy) { Text("Sign in") }
            OutlinedButton({ m.signIn(server, user, pass, true) }, enabled = !m.busy) { Text("Register") }
        }
    }
}

@Composable
fun Header(title: String, sub: String? = null, trailing: @Composable () -> Unit = {}) {
    Row(Modifier.fillMaxWidth().background(Panel).padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(title, fontWeight = FontWeight.SemiBold, fontSize = 18.sp)
            sub?.let { Text(it, color = Dim, fontSize = 12.sp) }
        }
        trailing()
    }
}

@Composable
fun Unread(n: Long) {
    if (n > 0) Box(Modifier.background(Accent, RoundedCornerShape(10.dp)).padding(horizontal = 7.dp, vertical = 2.dp)) {
        Text("$n", color = Color.Black, fontSize = 12.sp)
    }
}

@Composable
fun Row2(label: String, unread: Long, onClick: () -> Unit) {
    Row(Modifier.fillMaxWidth().clickable(onClick = onClick).padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically) {
        Text(label, Modifier.weight(1f), fontWeight = if (unread > 0) FontWeight.Bold else FontWeight.Normal)
        Unread(unread)
    }
}

@Composable
fun Servers(m: Model) {
    val st = m.state
    Column(Modifier.fillMaxSize()) {
        Header(st?.username ?: "", if (m.online) "online" else "connecting...") {
            IconBtn("settings", "appearance", { m.settingsOpen = true })
            TextButton({ m.signOut() }) { Text("Sign out") }
        }
        LazyColumn {
            item { Text("Servers", color = Dim, modifier = Modifier.padding(16.dp, 12.dp, 16.dp, 4.dp), fontSize = 12.sp) }
            items(st?.servers ?: emptyList()) { s ->
                Row2(s.name, s.channels.sumOf { it.unread }) { m.serverId = s.id }
            }
            item { Text("Direct messages", color = Dim, modifier = Modifier.padding(16.dp, 16.dp, 16.dp, 4.dp), fontSize = 12.sp) }
            items(st?.dms ?: emptyList()) { c -> Row2(c.name, c.unread) { m.open(c.id) } }
        }
    }
}

@Composable
fun Channels(m: Model, s: FfiServer) {
    Column(Modifier.fillMaxSize()) {
        Header(s.name, "${s.members.size} members") { TextButton({ m.serverId = null }) { Text("Back") } }
        LazyColumn {
            val loose = s.channels.filter { c -> s.categories.none { it.id == c.category } }
            items(loose) { c -> Row2("# ${c.name}", c.unread) { m.open(c.id) } }
            s.categories.forEach { cat ->
                item { Text(cat.name.uppercase(), color = Dim, fontSize = 12.sp, modifier = Modifier.padding(16.dp, 16.dp, 16.dp, 4.dp)) }
                items(s.channels.filter { it.category == cat.id }) { c -> Row2("# ${c.name}", c.unread) { m.open(c.id) } }
            }
        }
    }
}
