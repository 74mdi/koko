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

private val themes = setOf("system", "light", "dark", "amoled", "contrast")
private val shapes = setOf("rounded", "sharp", "pill")

class Model(private val app: App) : ViewModel() {
    private val store = app.store
    val core: KokoCore = app.core
    private val listener: (FfiEvent) -> Unit = { onEvent(it) }

    var state by mutableStateOf<FfiState?>(null)
    var loggedIn by mutableStateOf(false)
    var online by mutableStateOf(false)
    var error by mutableStateOf<String?>(null)
    /** The words of a message the server refused, so they survive the notice that says it failed. */
    var failedText by mutableStateOf<String?>(null)
    private val lastSent = HashMap<Long, String>()
    var busy by mutableStateOf(false)
    var serverId by mutableStateOf<Long?>(null)
    var channelId by mutableStateOf<Long?>(null)
    var dmMode by mutableStateOf(false)
    val messages = mutableStateListOf<FfiMessage>()
    var notice by mutableStateOf<String?>(null)

    /** Whether the last account write of theme, accent and shape reached the account. Starts from what the last run
     *  recorded, so a launch does not quietly turn a refused save back into a promise. */
    var appearanceSave by mutableStateOf(AppearanceSave.stored(app.prefs.appearanceFailed))
    var typing by mutableStateOf<String?>(null)
    var theme by mutableStateOf(app.prefs.theme)
    var shape by mutableStateOf(app.prefs.shape)
    var accent by mutableStateOf(app.prefs.accent)
    var notifyOn by mutableStateOf(app.prefs.notify)
    var hideText by mutableStateOf(app.prefs.hideText)
    var updateCheckOn by mutableStateOf(app.prefs.updateCheck)
    var stayConnected by mutableStateOf(app.prefs.stayConnected)
    var update by mutableStateOf<UpdateUi>(UpdateUi.Idle)
    var settingsOpen by mutableStateOf(false)
    /** Hooks per channel for the server whose settings are open. Loaded on open, admins only. */
    var hooks by mutableStateOf<Map<Long, List<FfiWebhook>>>(emptyMap())
    var serverSettings by mutableStateOf<Long?>(null)
    var loadingFirst by mutableStateOf(false)
    var searchOpen by mutableStateOf(false)
    var membersOf by mutableStateOf<Long?>(null)
    var memberOf by mutableStateOf<Pair<Long, String>?>(null)
    var newMessageOpen by mutableStateOf(false)
    var addServerOpen by mutableStateOf(false)
    var reply by mutableStateOf<FfiMessage?>(null)
    var editing by mutableStateOf<FfiMessage?>(null)
    private var presenceTick by mutableStateOf(0)
    /** Bumped to ask the composer to take focus (and so raise the keyboard) again. */
    var refocus by mutableStateOf(0)
    /** Unread count the channel had when it was opened, for the divider. */
    var openUnread by mutableStateOf(0)
    /** Unsent text per channel. Kept for the life of the process. */
    val drafts = HashMap<Long, String>()
    /** The server this device signed in to last, prefilled on the sign-in form. */
    val lastServer: String get() = app.prefs.lastServer

    init {
        error = app.recovered
        app.subscribe(listener)
        if (store.load() != null) { loggedIn = true; syncAppearance(); refresh(); ConnectionService.start(app); Push.register(app); checkUpdate() }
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
                is FfiEvent.MessagesChanged -> if (event.channelId == channelId) { typingJob?.cancel(); typing = null; reload() }
                is FfiEvent.PresenceChanged -> presenceTick++
                is FfiEvent.Typing -> if (event.channelId == channelId) showTyping(event.username)
                // A message the server refused leaves the outbox either way. The desktop says so in a notice and
                // the web sets its error; without this the message simply vanished from a list it had been
                // shown in as though it had been sent, which is the one thing a chat must never do.
                is FfiEvent.SendFailed -> {
                    error = "message not sent: ${event.message}"
                    // The words are the part a person cares about: put them back where they can be read and
                    // copied, in the composer when the channel still has one, on the screen when it does not.
                    lastSent.remove(event.channelId)?.let { words ->
                        failedText = words
                        drafts[event.channelId] = words
                    }
                    if (event.channelId == channelId) reload()
                }
                // A refusal that is not about the session. The core already turned the server's fragment into a
                // sentence ("forbidden", "not found", "slow down" never reach the screen), so it is shown as it
                // arrives. Without this the event reached the phone and nothing drew it, which is the same silent
                // refusal one layer out: the person believes the action worked.
                is FfiEvent.Refused -> notice = refusalNotice(event)
                is FfiEvent.OutboxChanged -> if (event.channelId == channelId) reload()
                else -> {}
            }
        }
    }

    /** True when `name` has a live socket on the server. Your own row follows your own connection. */
    fun userOnline(name: String): Boolean {
        presenceTick // read so composables that call this redraw on a presence event
        return if (name == state?.username) online else core.userOnline(name)
    }

    private var typingJob: kotlinx.coroutines.Job? = null

    /** The server only says "typing" and never "stopped", so the line clears itself 3 seconds after the last signal. */
    private fun showTyping(who: String) {
        typing = who
        typingJob?.cancel()
        typingJob = viewModelScope.launch { kotlinx.coroutines.delay(3000); typing = null }
    }

    /**
     * The server answers in codes, and every code gets a sentence here.
     *
     * When the server grows a new code and nobody adds a line, the code must not reach a person raw:
     * a bare word with no spaces falls to the vague default, which is visible in a screenshot and
     * gets fixed, where "forbidden" in the middle of a sentence looks like the app's own words.
     */
    private val serverWords = mapOf(
        "forbidden" to "you are not allowed to do that",
        "unauthorized" to "sign in again",
        "conflict" to "that name is taken",
        "not found" to "that is not there any more",
        "internal" to "the server had a problem",
    )

    /**
     * A sentence for a server answer, by this rule:
     *  - the table first, so a known code gets its own words;
     *  - anything with a space in it is a real sentence (the transport layer writes those) and passes through;
     *  - a bare token of 24 characters or fewer with no spaces is a code, and an unknown one says the vague
     *    default and is logged, so the next person can see which code produced it without a rebuild.
     */
    private fun words(raw: String): String {
        val m = raw.trim()
        serverWords[m.lowercase()]?.let { return it }
        if (m.isNotEmpty() && m.none { it.isWhitespace() } && m.length <= 24) {
            android.util.Log.w("koko", "no sentence for server code: $m")
            return "something went wrong"
        }
        return m
    }

    /** The generated errors print as "reason=...", show only the reason. */
    private fun clean(e: Exception): String? = e.message?.removePrefix("reason=")?.let { words(it) }

    private fun refresh() { state = core.state(); online = core.isOnline() }

    private var window = 100u
    private var paging = false

    private fun reload() {
        val id = channelId ?: return
        val list = core.cached(id, null, window).sortedBy { it.id.takeIf { i -> i > 0 } ?: Long.MAX_VALUE }
        messages.clear(); messages.addAll(list)
        core.markRead(id)
    }

    /** Called when the list is scrolled to its oldest row. Fetches 50 older messages if a full window is showing. */
    fun older() {
        val id = channelId ?: return
        val oldest = messages.firstOrNull { it.id > 0 }?.id ?: return
        if (paging || messages.size < window.toInt()) return
        paging = true
        viewModelScope.launch {
            try { core.page(id, oldest, 50u); window += 50u; reload() } catch (e: Exception) { error = clean(e) }
            paging = false
        }
    }

    fun signIn(server: String, user: String, pass: String, register: Boolean) {
        busy = true; error = null
        viewModelScope.launch {
            try {
                core.signIn(server.trim(), user.trim(), pass, register)
                core.sessionToken()?.let { store.save(server.trim(), user.trim(), it) }
                app.prefs.lastServer = server.trim()
                loggedIn = true; syncAppearance(); refresh(); ConnectionService.start(app); Push.register(app); checkUpdate()
            } catch (e: Exception) { error = clean(e) ?: "sign in failed" }
            busy = false
        }
    }

    fun signOut() = viewModelScope.launch {
        try { Push.unregister(app); core.signOut() } catch (_: Exception) {}
        store.clear(); app.stopService(android.content.Intent(app, ConnectionService::class.java)); loggedIn = false; state = null; serverId = null; channelId = null; dmMode = false
    }

    fun open(channel: Long?) {
        openUnread = state?.let { st -> (st.servers.flatMap { it.channels } + st.dms).firstOrNull { it.id == channel }?.unread?.toInt() } ?: 0
        channelId = channel
        reply = null; editing = null; failedText = null
        core.setForeground(channel)
        window = 100u
        messages.clear()
        typing = null
        if (channel != null) {
            reload()
            loadingFirst = messages.isEmpty()
            viewModelScope.launch {
                try { core.page(channel, null, 50u); reload() } catch (e: Exception) { error = clean(e) }
                // A File frame only reaches the connections that were there when the message was sent, so a channel
                // opened later has to ask for its files or every picture older than the socket looks like a message
                // with nothing on it.
                try { core.syncFiles(channel); reload() } catch (_: Exception) {}
                loadingFirst = false
            }
        }
    }

    val inviteRe = Regex("""invite code ([A-Za-z0-9]+)""")

    fun join(code: String) = viewModelScope.launch {
        try { core.joinServer(code); refresh() } catch (e: Exception) { error = clean(e) }
    }

    /** /invite shows a code, /invite name DMs it, /kick name removes a member. Same grammar as desktop. */
    private fun slash(id: Long, text: String): Boolean {
        val parts = text.trim().split(Regex("\\s+"))
        val server = state?.servers?.firstOrNull { sv -> sv.channels.any { it.id == id } }
        when (parts[0]) {
            "/invite" -> viewModelScope.launch {
                try {
                    val sv = server ?: throw IllegalStateException("not in a server channel")
                    val code = core.createInvite(sv.id)
                    if (parts.size == 1) notice = "Invite code: $code"
                    else {
                        val dm = core.openDm(parts[1])
                        core.send(dm, "Join ${sv.name} with invite code $code", null)
                        notice = "Invite sent to ${parts[1]}"
                    }
                } catch (e: Exception) { error = clean(e) }
            }
            "/kick" -> viewModelScope.launch {
                try {
                    val sv = server ?: throw IllegalStateException("not in a server channel")
                    if (parts.size < 2) throw IllegalArgumentException("usage: /kick name")
                    core.kick(sv.id, parts[1]); notice = "Kicked ${parts[1]}"
                } catch (e: Exception) { error = clean(e) }
            }
            "/webhook" -> viewModelScope.launch {
                try {
                    if (parts.size < 2) throw IllegalArgumentException("usage: /webhook name")
                    notice = "Webhook URL, shown once: " + core.createWebhook(id, parts[1])
                } catch (e: Exception) { error = clean(e) }
            }
            else -> return false
        }
        return true
    }

    fun send(text: String) {
        val id = channelId ?: return
        if (text.isBlank()) return
        if (text.startsWith("/") && editing == null && slash(id, text)) return
        failedText = null
        try {
            val e = editing
            if (e != null) core.edit(e.id, text.trim())
            else { lastSent[id] = text.trim(); core.send(id, text.trim(), reply?.id?.takeIf { it > 0 }) }
            reply = null; editing = null; reload()
        } catch (e: Exception) { error = clean(e) }
    }

    private fun applyAppearance(t: String, sh: String, ac: String) {
        theme = t; shape = sh; accent = ac
        app.prefs.theme = t; app.prefs.shape = sh; app.prefs.accent = ac
    }

    /** A change made here: apply, remember on the device, and send it to the account so other devices follow. */
    fun setAppearance(t: String = theme, sh: String = shape, ac: String = accent) {
        applyAppearance(t, sh, ac)
        SimLog.note("settings: chose theme=$t shape=$sh accent=$ac")
        // The footer's whole subject is whether this reached the account, so the result is read rather than dropped:
        // a refused write has to stop the screen promising that other devices will follow.
        viewModelScope.launch { recordAppearanceSave { core.appearanceSet(t, sh, ac) } }
    }

    /** The launch sync: which side of the appearance wins, decided by AppearanceSync rather than by a branch here. */
    private fun syncAppearance() = viewModelScope.launch {
        val a = try { core.appearanceGet() } catch (_: Exception) { return@launch }
        val local = AppearanceChoice(theme, shape, accent)
        val account = a?.let { AppearanceChoice(it.theme, it.shape, it.accent) }
        when (val d = AppearanceSync.decide(app.prefs.appearanceFailed, account, local)) {
            is AppearanceDecision.Apply -> {
                applyAppearance(d.choice.theme.takeIf { it in themes } ?: "system", d.choice.shape.takeIf { it in shapes } ?: "sharp", d.choice.accent)
                record(AppearanceSave.Idle)
            }
            is AppearanceDecision.Publish -> recordAppearanceSave { core.appearanceSet(d.choice.theme, d.choice.shape, d.choice.accent) }
        }
    }

    /** Runs one account write of the appearance and keeps the footer, and the stored flag, in step with its result. */
    private suspend fun recordAppearanceSave(write: suspend () -> Unit) {
        val state = try { write(); AppearanceSave.Idle } catch (e: Exception) { AppearanceSave.after(e) }
        record(state)
    }

    private fun record(state: AppearanceSave) {
        appearanceSave = state
        app.prefs.appearanceFailed = state == AppearanceSave.Failed
        SimLog.note("settings: footer failed=${state == AppearanceSave.Failed}")
    }

    /** Debug-only entry for the emulator job: sign in if needed, then open the screen the harness asked for. A flow
     *  driven by taps at coordinates proves where a finger landed, not what the app does, so the state is asked for
     *  through the same functions the buttons call. */
    fun simStart(server: String, user: String, pass: String, open: String?, theme: String? = null) = viewModelScope.launch {
        if (!loggedIn) {
            signIn(server, user, pass, false)
            for (i in 0 until 80) {
                if (loggedIn || error != null) break
                kotlinx.coroutines.delay(250)
            }
        }
        SimLog.note("sim: loggedIn=$loggedIn error=${error ?: ""}")
        if (loggedIn && open == "settings") {
            settingsOpen = true
            SimLog.note("sim: opened settings")
            if (theme != null) {
                // Long enough after the open for the shutter of the "before" frame to have closed: a screenshot on a
                // runner takes seconds, and a change made on open would be in the only picture.
                kotlinx.coroutines.delay(45_000)
                SimLog.note("sim: choosing theme=$theme")
                setAppearance(t = theme)
            }
        }
    }

    /** Runs a server call, shows its error in the notice bar, and refreshes state after. */
    fun act(inWords: ((String) -> String)? = null, done: () -> Unit = {}, call: suspend () -> Unit) = viewModelScope.launch {
        // A successful action makes the last failure stale; leaving it up shows an error for something that worked.
        try { call(); error = null; refresh(); done() } catch (e: Exception) {
            val raw = e.message?.removePrefix("reason=")?.trim()
            error = if (raw != null && inWords != null) inWords(raw) else clean(e)
        }
    }

    suspend fun memberInfo(server: Long, name: String): FfiMemberInfo = core.memberInfo(server, name)
    fun searchMessages(q: String): List<FfiMessage> {
        val id = channelId ?: return emptyList()
        return core.search(q, id, null, 50u)
    }

    suspend fun searchUsers(q: String): List<String> = core.searchUsers(q)

    /** Opens the server the user just made or joined, on its first channel: landing on an empty list reads as nothing happening. */
    private fun landOn(id: Long) {
        serverId = id; dmMode = false; addServerOpen = false
        val first = core.state()?.servers?.firstOrNull { it.id == id }?.channels?.firstOrNull()
        if (first != null) open(first.id) else channelId = null
    }
    /** Which sheet action is in flight, so its button can say so: a request can take fifteen seconds. */
    var pending: String? by mutableStateOf(null)

    fun createServer(name: String) {
        pending = "create"
        act(inWords = { if (it.equals("conflict", true)) "a server with that name is already here" else words(it) }) { landOn(core.createServer(name)) }.invokeOnCompletion { pending = null }
    }

    fun joinWithCode(code: String) {
        pending = "join"
        act(inWords = { if (it.equals("not found", true)) "no server has that invite code" else words(it) }) { landOn(core.joinServer(code)) }.invokeOnCompletion { pending = null }
    }

    fun startDm(name: String) = act { open(core.openDm(name)); dmMode = true; newMessageOpen = false }

    /** Reads every channel's hooks for the settings sheet. The server refuses a plain member, so this
     *  is only called for admins and owners. */
    fun loadHooks(serverId: Long) = act {
        val s = state?.servers?.firstOrNull { it.id == serverId } ?: return@act
        hooks = s.channels.associate { ch -> ch.id to core.webhooks(ch.id) }
    }

    fun deleteHook(serverId: Long, hookId: Long) = act {
        core.deleteWebhook(hookId)
        hooks = emptyMap()
        loadHooks(serverId)
    }

    /** Takes back one invite code, or every code on the server when `code` is null. */
    fun revokeInvites(serverId: Long, code: String?) = act { core.deleteInvites(serverId, code) }

    fun changeNotify(on: Boolean) { notifyOn = on; app.prefs.notify = on }
    fun changeHideText(on: Boolean) { hideText = on; app.prefs.hideText = on }
    fun changeUpdateCheck(on: Boolean) { updateCheckOn = on; app.prefs.updateCheck = on; if (on) checkUpdate() else update = UpdateUi.Idle }
    fun changeStayConnected(on: Boolean) { stayConnected = on; app.prefs.stayConnected = on }

    private var updateJob: kotlinx.coroutines.Job? = null

    /** Asks GitHub for the newest release. Silent when there is nothing newer or the network is down. */
    fun checkUpdate() {
        if (!updateCheckOn || update !is UpdateUi.Idle) return
        updateJob = viewModelScope.launch {
            val tag = try { kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { Updater.latestTag() } } catch (_: Exception) { return@launch }
            if (Updater.newer(tag, Updater.currentVersion(app))) update = UpdateUi.Available(tag)
        }
    }

    /** Downloads and installs `tag`. A failure leaves a Retry button; progress is 0..1. */
    fun applyUpdate(tag: String) {
        updateJob?.cancel()
        update = UpdateUi.Downloading(tag, 0f)
        updateJob = viewModelScope.launch {
            try {
                val apk = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
                    Updater.download(app, tag) { p -> update = UpdateUi.Downloading(tag, p) }
                }
                update = if (Updater.install(app, apk)) UpdateUi.Installing(tag) else UpdateUi.Failed(tag, "allow installs from koko, then tap retry")
            } catch (e: kotlinx.coroutines.CancellationException) { throw e
            } catch (e: Exception) { update = UpdateUi.Failed(tag, e.message ?: "download failed") }
        }
    }

    fun dismissUpdate() { updateJob?.cancel(); update = UpdateUi.Idle }

    fun delete(m: FfiMessage) {
        try { core.delete(m.id) } catch (e: Exception) { error = clean(e) }
    }
}
