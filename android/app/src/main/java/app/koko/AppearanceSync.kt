package app.koko

/** One appearance: what a device shows and what the account stores. */
data class AppearanceChoice(val theme: String, val shape: String, val accent: String)

/** What a launch does with the account's appearance and this device's choice. */
sealed class AppearanceDecision {
    /** Send this device's choice to the account. */
    data class Publish(val choice: AppearanceChoice) : AppearanceDecision()

    /** Take the account's value and show it here. */
    data class Apply(val choice: AppearanceChoice) : AppearanceDecision()
}

/**
 * The order the launch sync works in, as a decision rather than a branch buried in a coroutine.
 *
 * The case that matters is the one a person actually hits: a choice made on this device was refused by the account,
 * and the account still holds an older value. Applying the older value would silently revert the newer choice, clear
 * the failure line and leave the account holding something nobody chose - a worse outcome than the original bug,
 * because it looks like it worked. So an unsaved local choice outranks the account, and the launch publishes it.
 */
object AppearanceSync {
    fun decide(unsaved: Boolean, account: AppearanceChoice?, local: AppearanceChoice): AppearanceDecision = when {
        unsaved -> AppearanceDecision.Publish(local)
        account != null -> AppearanceDecision.Apply(account)
        else -> AppearanceDecision.Publish(local)
    }
}
