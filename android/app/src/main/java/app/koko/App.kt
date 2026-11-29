package app.koko

import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import uniffi.koko_ffi.*
import java.util.concurrent.CopyOnWriteArrayList

/** Owns the one core for the process. The UI and the service both subscribe to its events. */
class App : Application(), EventListener {
    lateinit var core: KokoCore
    lateinit var store: Store
    lateinit var prefs: UiPrefs
    private val subs = CopyOnWriteArrayList<(FfiEvent) -> Unit>()

    override fun onCreate() {
        super.onCreate()
        store = Store(this)
        prefs = UiPrefs(this)
        core = KokoCore.open(filesDir.resolve("koko").apply { mkdirs() }.path, false)
        store.load()?.let { (s, u, t) -> core.restoreSession(s, u, t) }
        core.startEvents(this)
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(CH_MSG, "Messages", NotificationManager.IMPORTANCE_HIGH))
        nm.createNotificationChannel(NotificationChannel(CH_SVC, "Connection", NotificationManager.IMPORTANCE_MIN))
    }

    override fun onEvent(event: FfiEvent) { subs.forEach { it(event) } }
    fun subscribe(f: (FfiEvent) -> Unit) = subs.add(f)
    fun unsubscribe(f: (FfiEvent) -> Unit) = subs.remove(f)

    companion object {
        const val CH_MSG = "messages"
        const val CH_SVC = "connection"
    }
}
