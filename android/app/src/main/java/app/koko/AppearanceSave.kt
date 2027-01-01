package app.koko

/**
 * What the settings screen says about the account write that saves theme, accent and shape.
 *
 * The label under those rows promises the choice follows to other devices, and the write that was meant to do it
 * swallowed its failure (`catch (_: Exception) {}`), so a refused write left the promise standing while nothing had
 * been saved on the account. This is the whole decision, kept out of the composable so both outcomes can be stated in
 * a test - the promise, and what replaces it.
 */
enum class AppearanceSave {
    /** Nothing has failed. The account holds what the screen shows. */
    Idle,

    /** A write was refused. The choice is on this device and nowhere else. */
    Failed;

    val footer: String
        get() = when (this) {
            Idle -> "Theme, accent and shape are saved on your account so your other devices follow, never messages."
            Failed -> "Could not save this on your account. It applies on this device; other devices will not follow."
        }

    companion object {
        /** The state after a write finishes. A nil error is the only thing that keeps the promise. */
        fun after(error: Throwable?): AppearanceSave = if (error == null) Idle else Failed

        /** The state a new process starts in: what the last run recorded, not a fresh promise. */
        fun stored(failed: Boolean): AppearanceSave = if (failed) Failed else Idle
    }
}
