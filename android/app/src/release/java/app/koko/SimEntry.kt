package app.koko

import android.content.Intent

/** Release builds have no way in: the extras are not read, and none of their names are in this build. */
fun simFromIntent(model: Model, intent: Intent) {
    // deliberately empty
}
