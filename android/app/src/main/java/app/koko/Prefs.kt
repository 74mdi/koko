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
    var notify: Boolean
        get() = p.getBoolean("notify", true)
        set(v) = p.edit().putBoolean("notify", v).apply()
    /** Notifications say "New message" and nothing else. */
    var hideText: Boolean
        get() = p.getBoolean("hide_text", false)
        set(v) = p.edit().putBoolean("hide_text", v).apply()
}
