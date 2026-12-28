package net.aikeigroup.phonebridge

import android.content.Intent
import android.os.Bundle
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions

class ScanActivity : AppCompatActivity() {
    private val launcher = registerForActivityResult(ScanContract()) { result ->
        val raw = result.contents
        if (raw == null) {
            Toast.makeText(this, "Pemindaian QR dibatalkan", Toast.LENGTH_SHORT).show()
            finish()
            return@registerForActivityResult
        }

        val info = Settings.parsePairingUri(raw)
        if (info == null) {
            Toast.makeText(this, "QR tidak valid. Pastikan QR dari PhoneBridge Windows.", Toast.LENGTH_LONG).show()
            finish()
            return@registerForActivityResult
        }

        val settings = Settings(this)
        settings.host = info.ip
        settings.port = info.port
        settings.pairingKeyHex = info.keyHex

        Toast.makeText(this, "Terpasang ke ${info.ip}:${info.port} · Menghubungkan...", Toast.LENGTH_SHORT).show()
        setResult(
            RESULT_OK,
            Intent().apply {
                putExtra(EXTRA_AUTO_CONNECT, true)
                putExtra(EXTRA_HOST, info.ip)
                putExtra(EXTRA_PORT, info.port)
            },
        )
        finish()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val options = ScanOptions().apply {
            setDesiredBarcodeFormats(ScanOptions.QR_CODE)
            setPrompt("Pindai QR PhoneBridge dari laptop")
            setBeepEnabled(false)
            setOrientationLocked(false)
        }
        launcher.launch(options)
    }

    companion object {
        const val EXTRA_AUTO_CONNECT = "auto_connect"
        const val EXTRA_HOST = "host"
        const val EXTRA_PORT = "port"
    }
}
