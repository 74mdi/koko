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

class Model(private val app: App) : ViewModel() {
    private val store = app.store
    val core: KokoCore = app.core
    private val listener: (FfiEvent) -> Unit = { onEvent(it) }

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
        app.subscribe(listener)
        if (store.load() != null) { loggedIn = true; refresh(); ConnectionService.start(app); Push.register(app) }
    }

    override fun onCleared() { app.unsubscribe(listener) }

    // Called on a core thread: hop to the main dispatcher before touching Compose state.
    private fun onEvent(event: FfiEvent) {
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
                loggedIn = true; refresh(); ConnectionService.start(app); Push.register(app)
            } catch (e: Exception) { error = e.message ?: "sign in failed" }
            busy = false
        }
    }

    fun signOut() = viewModelScope.launch {
        try { Push.unregister(app); core.signOut() } catch (_: Exception) {}
        store.clear(); app.stopService(android.content.Intent(app, ConnectionService::class.java)); loggedIn = false; state = null; serverId = null; channelId = null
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
