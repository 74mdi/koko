package app.koko

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context
import android.os.Build

/** How the previous process ended, as the OS recorded it. */
data class LastExit(val at: Long, val crashed: Boolean, val text: String)

/**
 * The system's own record of the last exit (Android 11+), so the crash guard counts real crashes
 * instead of guessing from launch timing. Closing the app by hand is not a crash.
 */
object LastExit {
    fun supported(): Boolean = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R

    /** A crash, an ANR, a low-memory kill or a failed start: the app did not get to close itself. */
    fun isCrash(reason: Int): Boolean = when (reason) {
        ApplicationExitInfo.REASON_CRASH,
        ApplicationExitInfo.REASON_CRASH_NATIVE,
        ApplicationExitInfo.REASON_ANR,
        ApplicationExitInfo.REASON_LOW_MEMORY,
        ApplicationExitInfo.REASON_INITIALIZATION_FAILURE,
        -> true
        else -> false
    }

    fun label(reason: Int): String = when (reason) {
        ApplicationExitInfo.REASON_CRASH -> "crash"
        ApplicationExitInfo.REASON_CRASH_NATIVE -> "native crash"
        ApplicationExitInfo.REASON_ANR -> "stopped responding"
        ApplicationExitInfo.REASON_LOW_MEMORY -> "out of memory"
        ApplicationExitInfo.REASON_INITIALIZATION_FAILURE -> "failed to start"
        ApplicationExitInfo.REASON_USER_REQUESTED -> "closed by you"
        ApplicationExitInfo.REASON_USER_STOPPED -> "stopped by you"
        ApplicationExitInfo.REASON_SIGNALED -> "killed by a signal"
        else -> "exit $reason"
    }

    /** The newest exit after [since], or null when there is none or the OS keeps no record. */
    fun since(ctx: Context, since: Long): LastExit? {
        if (!supported()) return null
        val am = ctx.getSystemService(ActivityManager::class.java) ?: return null
        val list = runCatching { am.getHistoricalProcessExitReasons(ctx.packageName, 0, 4) }.getOrNull() ?: return null
        val last = list.filter { it.timestamp > since }.maxByOrNull { it.timestamp } ?: return null
        val trace = runCatching { last.traceInputStream?.bufferedReader()?.use { it.readText() } }.getOrNull()
        val text = buildString {
            append(label(last.reason))
            append(" at ").append(java.time.Instant.ofEpochMilli(last.timestamp))
            last.description?.takeIf { it.isNotBlank() }?.let { append("\n").append(it) }
            if (!trace.isNullOrBlank()) append("\n").append(trace)
        }
        return LastExit(last.timestamp, isCrash(last.reason), text)
    }
}
