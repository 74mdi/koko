package app.koko

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * The order the launch sync works in, with the case a person actually hits: a choice refused by the account, then a
 * fresh launch while the account still holds an older value. Applying the older value would revert the newer choice,
 * clear the failure line and leave the account holding something nobody chose.
 */
class AppearanceSyncTest {
    private val dark = AppearanceChoice("dark", "sharp", "#ff8800")
    private val light = AppearanceChoice("light", "rounded", "")

    @Test fun anUnsavedChoiceOutranksTheAccountsOlderValue() {
        val d = AppearanceSync.decide(unsaved = true, account = light, local = dark)
        assertEquals(AppearanceDecision.Publish(dark), d)
    }

    @Test fun withoutAnUnsavedChoiceTheAccountWins() {
        assertEquals(AppearanceDecision.Apply(light), AppearanceSync.decide(unsaved = false, account = light, local = dark))
    }

    @Test fun withNothingOnTheAccountThisDevicePublishesItsOwn() {
        assertEquals(AppearanceDecision.Publish(dark), AppearanceSync.decide(unsaved = false, account = null, local = dark))
    }

    /** The wrong order, written down so the test can fail if the branch is ever swapped back. */
    @Test fun applyingTheOlderValueOverAnUnsavedChoiceIsNotWhatHappens() {
        val d = AppearanceSync.decide(unsaved = true, account = light, local = dark)
        assertEquals(false, d == AppearanceDecision.Apply(light))
    }
}
