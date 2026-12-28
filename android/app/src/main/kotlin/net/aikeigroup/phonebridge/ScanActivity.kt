package net.aikeigroup.phonebridge

import android.os.Bundle
import androidx.appcompat.app.AppCompatActivity
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions

class ScanActivity : AppCompatActivity() {
    private val launcher = registerForActivityResult(ScanContract()) { result ->
        val raw = result.contents
        if (raw != null) {
            Settings.parsePairingUri(raw)?.let { info ->
                val settings = Settings(this)
                settings.host = info.ip
                settings.port = info.port
                settings.pairingKeyHex = info.keyHex
            }
        }
        finish()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val options = ScanOptions().apply {
            setDesiredBarcodeFormats(ScanOptions.QR_CODE)
            setPrompt("Pindai QR PhoneBridge dari laptop")
            setBeepEnabled(false)
        }
        launcher.launch(options)
    }
}
