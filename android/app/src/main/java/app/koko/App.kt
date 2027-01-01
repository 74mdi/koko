package app.koko

import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.os.Handler
import android.os.Looper
import uniffi.koko_ffi.*
import java.util.concurrent.CopyOnWriteArrayList

/** Owns the one core for the process. The UI and the service both subscribe to its events. */
class App : Application(), EventListener {
    lateinit var core: KokoCore
    lateinit var store: Store
    lateinit var prefs: UiPrefs
    /** Set when the last start had to throw local data away; the login screen shows it once. */
    var recovered: String? = null
    private val subs = CopyOnWriteArrayList<(FfiEvent) -> Unit>()

    override fun onCreate() {
        super.onCreate()
        SimLog.from(applicationInfo)
        val gp = getSharedPreferences("koko_guard", Context.MODE_PRIVATE)
        val guard = CrashGuard(object : GuardStore {
            override var strikes: Int
                get() = gp.getInt("strikes", 0)
                set(v) { gp.edit().putInt("strikes", v).commit() }
            override var pending: Boolean
                get() = gp.getBoolean("pending", false)
                set(v) { gp.edit().putBoolean("pending", v).commit() }
        })
        val log = CrashLog(filesDir)
        val prior = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { t, e ->
            log.writeKotlin("${t.name}\n${e.stackTraceToString()}")
            prior?.uncaughtException(t, e)
        }
        // How the last process ended decides whether this start is a strike. The system's record is
        // exact from Android 11 (a crash, an ANR, a low-memory kill); older devices fall back to
        // counting launches that never reached stable.
        val exit = LastExit.since(this, gp.getLong("exit_at", 0L))
        if (exit != null) gp.edit().putLong("exit_at", exit.at).commit()
        if (exit != null && exit.crashed) log.writeKotlin(exit.text)
        val recovery = if (LastExit.supported()) guard.resume(exit?.crashed == true) else guard.begin()
        recovered = CrashGuard.message(recovery)
        val dir = filesDir.resolve("koko")
        if (recovery != Recovery.NONE) dir.deleteRecursively()
        store = openStore(recovery == Recovery.SESSION)
        prefs = UiPrefs(this)
        core = openCore(dir)
        store.load()?.let { (s, u, t) -> core.restoreSession(s, u, t) }
        core.startEvents(this)
        Handler(Looper.getMainLooper()).postDelayed({ guard.stable() }, 8000)
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(CH_MSG, "Messages", NotificationManager.IMPORTANCE_HIGH))
        nm.createNotificationChannel(NotificationChannel(CH_SVC, "Connection", NotificationManager.IMPORTANCE_MIN))
    }

    /** A Keystore that no longer opens the stored session is the same as no session. */
    private fun openStore(wipe: Boolean): Store {
        if (!wipe) runCatching { return Store(this) }
        deleteSharedPreferences("koko_session")
        return Store(this)
    }

    /** A cache the core cannot open is rebuilt from the server. */
    private fun openCore(dir: java.io.File): KokoCore =
        try { KokoCore.open(dir.apply { mkdirs() }.path, false) }
        catch (e: Throwable) {
            dir.deleteRecursively()
            KokoCore.open(dir.apply { mkdirs() }.path, false)
        }

    override fun onEvent(event: FfiEvent) { subs.forEach { it(event) } }
    fun subscribe(f: (FfiEvent) -> Unit) = subs.add(f)
    fun unsubscribe(f: (FfiEvent) -> Unit) = subs.remove(f)

    companion object {
        const val CH_MSG = "messages"
        const val CH_SVC = "connection"
    }
}
