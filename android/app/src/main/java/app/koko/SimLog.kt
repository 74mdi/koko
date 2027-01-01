package app.koko

import android.content.pm.ApplicationInfo
import android.util.Log

/** Debug-only trace for the emulator job, with the same lines the iOS SimTrace writes so one grep reads both. A
 *  screenshot says what a screen looked like; this says which state the app was in when it did, and a frame whose line
 *  is missing fails the run instead of being published as evidence of something it does not show.
 *
 *  The switch is the application's own debuggable flag rather than `BuildConfig.DEBUG`: this module does not generate
 *  BuildConfig, and asking the manifest is the same question anyway - a trace in a release build is exactly what the
 *  iOS shipped-bundle check exists to prevent. */
object SimLog {
    private const val TAG = "koko-sim"
    var enabled: Boolean = false
    fun from(info: ApplicationInfo) { enabled = (info.flags and ApplicationInfo.FLAG_DEBUGGABLE) != 0 }
    fun note(line: String) { if (enabled) Log.i(TAG, line) }
}
