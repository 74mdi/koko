package app.koko

import android.content.Context
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey

/** Keystore-backed storage for the session token. The core never writes it to disk on Android. */
class Store(ctx: Context) {
    private val prefs = EncryptedSharedPreferences.create(
        ctx, "koko_session",
        MasterKey.Builder(ctx).setKeyScheme(MasterKey.KeyScheme.AES256_GCM).build(),
        EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
        EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
    )

    fun save(server: String, user: String, token: String) =
        prefs.edit().putString("server", server).putString("user", user).putString("token", token).apply()

    /**
     * A Keystore key can be invalidated behind the app's back (a lock screen change, a restore).
     * Reading then throws, so a broken store reads as no session instead of crashing the start.
     */
    fun load(): Triple<String, String, String>? = try {
        val s = prefs.getString("server", null)
        val u = prefs.getString("user", null)
        val t = prefs.getString("token", null)
        if (s == null || u == null || t == null) null else Triple(s, u, t)
    } catch (e: Exception) { null }

    fun endpoint(): String? = prefs.getString("endpoint", null)
    fun saveEndpoint(e: String?) = prefs.edit().apply { if (e == null) remove("endpoint") else putString("endpoint", e) }.apply()

    fun clear() = prefs.edit().clear().apply()
}
