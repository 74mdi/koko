package app.koko

import android.content.Intent
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * The debug-only way in for the emulator job: sign in, open a screen and choose a theme from `am start` extras.
 *
 * It lives in the `debug` source set rather than behind a runtime flag, and that is the whole point. A Kotlin
 * `if (debuggable)` keeps the behaviour out of a release build but not the strings: the literal `koko_sim_pass` would
 * still sit in the shipped dex, and anything on a device that can send an intent could then try to drive the app with
 * a server and a password of its own choosing. With this file compiled only into debug builds, the release APK carries
 * none of the five extra names, and `scripts/check-android-sim-strings.sh` can prove it from the artifact itself.
 */
fun simFromIntent(model: Model, intent: Intent) {
    val server = intent.getStringExtra("koko_sim_server") ?: return
    val user = intent.getStringExtra("koko_sim_user") ?: return
    val pass = intent.getStringExtra("koko_sim_pass") ?: return
    model.simStart(server, user, pass, intent.getStringExtra("koko_sim_open"), intent.getStringExtra("koko_sim_theme"))
}

/** Debug-only entry for the emulator job: sign in if needed, then open the screen the harness asked for. A flow
 *  driven by taps at coordinates proves where a finger landed, not what the app does, so the state is asked for
 *  through the same functions the buttons call. */
fun Model.simStart(server: String, user: String, pass: String, open: String?, theme: String? = null) = viewModelScope.launch {
    // Always, not only when signed out. A stored session keeps the core pointed at the server it was signed in to, so
    // a run that warms up against the real server and then relaunches through the proxy would keep talking to the real
    // one - the write would succeed and the frame would show a promise the proxy never refused. That is exactly what
    // happened on the run of 2027-01-01 that first got this far: `chose theme=dark` then `footer failed=false`.
    signIn(server, user, pass, false)
    for (i in 0 until 80) {
        if (loggedIn || error != null) break
        delay(250)
    }
    SimLog.note("sim: loggedIn=$loggedIn error=${error ?: ""}")
    if (loggedIn && open == "settings") {
        settingsOpen = true
        SimLog.note("sim: opened settings")
        if (theme != null) {
            // Long enough after the open for the shutter of the "before" frame to have closed: a screenshot on a
            // runner takes seconds, and a change made on open would be in the only picture.
            delay(45_000)
            SimLog.note("sim: choosing theme=$theme")
            setAppearance(t = theme)
        }
    }
}
