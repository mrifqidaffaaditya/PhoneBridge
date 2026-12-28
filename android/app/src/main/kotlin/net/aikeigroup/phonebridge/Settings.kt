package net.aikeigroup.phonebridge

import android.content.Context
import android.net.Uri

data class PairingInfo(
    val ip: String,
    val port: Int,
    val keyHex: String,
)

class Settings(context: Context) {
    private val prefs = context.getSharedPreferences("phonebridge", Context.MODE_PRIVATE)

    var host: String
        get() = prefs.getString("host", "") ?: ""
        set(value) = prefs.edit().putString("host", value).apply()

    var port: Int
        get() = prefs.getInt("port", 50505)
        set(value) = prefs.edit().putInt("port", value).apply()

    var pairingKeyHex: String
        get() = prefs.getString("key_hex", "") ?: ""
        set(value) = prefs.edit().putString("key_hex", value).apply()

    var speakerEnabled: Boolean
        get() = prefs.getBoolean("speaker", true)
        set(value) = prefs.edit().putBoolean("speaker", value).apply()

    var micEnabled: Boolean
        get() = prefs.getBoolean("mic", false)
        set(value) = prefs.edit().putBoolean("mic", value).apply()

    var speakerGainPercent: Int
        get() = prefs.getInt("speaker_gain_pct", 100).coerceIn(0, 300)
        set(value) = prefs.edit().putInt("speaker_gain_pct", value.coerceIn(0, 300)).apply()

    var micGainPercent: Int
        get() = prefs.getInt("mic_gain_pct", 100).coerceIn(0, 300)
        set(value) = prefs.edit().putInt("mic_gain_pct", value.coerceIn(0, 300)).apply()

    companion object {
        fun parsePairingUri(raw: String): PairingInfo? {
            val uri = Uri.parse(raw)
            if (uri.scheme != "phonebridge" || uri.host != "pair") return null
            val ip = uri.getQueryParameter("ip") ?: return null
            val port = uri.getQueryParameter("port")?.toIntOrNull() ?: 50505
            val key = uri.getQueryParameter("key") ?: return null
            if (key.length != 64) return null
            return PairingInfo(ip, port, key.lowercase())
        }
    }
}
