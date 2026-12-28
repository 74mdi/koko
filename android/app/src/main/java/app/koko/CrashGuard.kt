package app.koko

/** Where the guard keeps its two numbers. Writes must be synchronous: the process may die right after. */
interface GuardStore {
    var strikes: Int
    var pending: Boolean
}

/** What to throw away before opening the core. */
enum class Recovery { NONE, CACHE, SESSION }

/**
 * Breaks startup crash loops. Two strikes drop the local cache, four drop the session as well, so a
 * poisoned state can never keep the app from opening.
 *
 * A strike is a crash, not a launch: from Android 11 the system says how the last process ended, so
 * [resume] counts only real crashes and the user closing the app stays free. Before that there is no
 * record, and [begin] falls back to counting launches that never reached [stable].
 */
class CrashGuard(private val s: GuardStore) {
    /** Android 11+: the OS knows whether the last process crashed. */
    fun resume(crashed: Boolean): Recovery {
        if (crashed) s.strikes += 1 else s.strikes = 0
        return recovery()
    }

    /** Older Android: a launch that never reached [stable] counts as a strike. */
    fun begin(): Recovery {
        if (s.pending) s.strikes += 1
        s.pending = true
        return recovery()
    }

    private fun recovery(): Recovery {
        val r = when {
            s.strikes >= 4 -> Recovery.SESSION
            s.strikes >= 2 -> Recovery.CACHE
            else -> Recovery.NONE
        }
        if (r == Recovery.SESSION) { s.strikes = 0; s.pending = false }
        return r
    }

    /** The app has stayed up long enough to trust. */
    fun stable() { s.strikes = 0; s.pending = false }

    companion object {
        fun message(r: Recovery) = when (r) {
            Recovery.NONE -> null
            Recovery.CACHE -> "koko crashed on start and cleared its local cache"
            Recovery.SESSION -> "koko kept crashing on start, so it cleared local data and signed you out"
        }
    }
}
