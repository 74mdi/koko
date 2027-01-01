package app.koko

import android.util.Log

/** Debug-only trace for the emulator job, with the same lines the iOS SimTrace writes so one grep reads both. A
 *  screenshot says what a screen looked like; this says which state the app was in when it did, and a frame whose line
 *  is missing fails the run instead of being published as evidence of something it does not show. */
object SimLog {
    private const val TAG = "koko-sim"
    fun note(line: String) {
        if (BuildConfig.DEBUG) Log.i(TAG, line)
    }
}
