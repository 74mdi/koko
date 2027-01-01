package app.koko

import android.content.Context

/** Per-device choices that are not secrets. Theme, shape and accent also sync to the account; the rest stay here. */
class UiPrefs(ctx: Context) {
    private val p = ctx.getSharedPreferences("koko_ui", Context.MODE_PRIVATE)

    var theme: String
        get() = p.getString("theme", "system") ?: "system"
        set(v) = p.edit().putString("theme", v).apply()
    var shape: String
        get() = p.getString("shape", "sharp") ?: "sharp"
        set(v) = p.edit().putString("shape", v).apply()
    /** `#rrggbb`, or empty for the theme's own accent. */
    var accent: String
        get() = p.getString("accent", "") ?: ""
        set(v) = p.edit().putString("accent", v).apply()
    /** True while this device's theme, accent and shape have never been accepted by the account. Outlives the process
     *  on purpose: the footer must not go back to promising the account on the next launch while the device is
     *  running a choice the account has never seen. Cleared only by a save that succeeds. */
    var appearanceFailed: Boolean
        get() = p.getBoolean("appearance_failed", false)
        set(v) = p.edit().putBoolean("appearance_failed", v).apply()
    var notify: Boolean
        get() = p.getBoolean("notify", true)
        set(v) = p.edit().putBoolean("notify", v).apply()
    /** Check GitHub for a newer release when you sign in or open the app. */
    var updateCheck: Boolean
        get() = p.getBoolean("update_check", true)
        set(v) = p.edit().putBoolean("update_check", v).apply()
    /** Keep the connection (and so your online dot and notifications) after the app is swiped away. Off means closing the app signs you off. */
    var stayConnected: Boolean
        get() = p.getBoolean("stay_connected", false)
        set(v) = p.edit().putBoolean("stay_connected", v).apply()
    /** The server this device signed in to last: the sign-in form starts there, not at a placeholder. */
    var lastServer: String
        get() = p.getString("last_server", "") ?: ""
        set(v) = p.edit().putString("last_server", v).apply()
    /** Notifications say "New message" and nothing else. */
    var hideText: Boolean
        get() = p.getBoolean("hide_text", false)
        set(v) = p.edit().putBoolean("hide_text", v).apply()
}
