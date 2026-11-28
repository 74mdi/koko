package app.koko

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateListOf
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.launch
import uniffi.koko_ffi.*

class Model(ctx: Context) : ViewModel(), EventListener {
    private val store = Store(ctx)
    val core: KokoCore = KokoCore.open(ctx.filesDir.resolve("koko").apply { mkdirs() }.path, false)

    var state by mutableStateOf<FfiState?>(null)
    var loggedIn by mutableStateOf(false)
    var online by mutableStateOf(false)
    var error by mutableStateOf<String?>(null)
    var busy by mutableStateOf(false)
    var serverId by mutableStateOf<Long?>(null)
    var channelId by mutableStateOf<Long?>(null)
    val messages = mutableStateListOf<FfiMessage>()
    var typing by mutableStateOf<String?>(null)

    init {
        core.startEvents(this)
        store.load()?.let { (s, u, t) ->
            core.restoreSession(s, u, t)
            loggedIn = true
            refresh()
        }
    }

    // Called on a core thread: hop to the main dispatcher before touching Compose state.
    override fun onEvent(event: FfiEvent) {
        viewModelScope.launch {
            when (event) {
                is FfiEvent.Connected -> online = true
                is FfiEvent.Disconnected -> online = false
                is FfiEvent.SignedOut -> { store.clear(); loggedIn = false; state = null; error = event.reason }
                is FfiEvent.StateChanged -> refresh()
                is FfiEvent.MessagesChanged -> if (event.channelId == channelId) reload()
                is FfiEvent.Typing -> if (event.channelId == channelId) typing = event.username
                else -> {}
            }
        }
    }

    private fun refresh() { state = core.state(); online = core.isOnline() }

    private fun reload() {
        val id = channelId ?: return
        val list = core.cached(id, null, 100u).sortedBy { it.id.takeIf { i -> i > 0 } ?: Long.MAX_VALUE }
        messages.clear(); messages.addAll(list)
        core.markRead(id)
    }

    fun signIn(server: String, user: String, pass: String, register: Boolean) {
        busy = true; error = null
        viewModelScope.launch {
            try {
                core.signIn(server.trim(), user.trim(), pass, register)
                core.sessionToken()?.let { store.save(server.trim(), user.trim(), it) }
                loggedIn = true; refresh()
            } catch (e: Exception) { error = e.message ?: "sign in failed" }
            busy = false
        }
    }

    fun signOut() = viewModelScope.launch {
        try { core.signOut() } catch (_: Exception) {}
        store.clear(); loggedIn = false; state = null; serverId = null; channelId = null
    }

    fun open(channel: Long?) {
        channelId = channel
        core.setForeground(channel)
        messages.clear()
        typing = null
        if (channel != null) {
            reload()
            viewModelScope.launch {
                try { core.page(channel, null, 50u); reload() } catch (e: Exception) { error = e.message }
            }
        }
    }

    fun send(text: String) {
        val id = channelId ?: return
        if (text.isBlank()) return
        try { core.send(id, text.trim(), null); reload() } catch (e: Exception) { error = e.message }
    }
}
