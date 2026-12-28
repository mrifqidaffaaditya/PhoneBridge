package net.aikeigroup.phonebridge

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.widget.Button
import android.widget.LinearLayout
import android.widget.SeekBar
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat

class MainActivity : AppCompatActivity() {
    private lateinit var settings: Settings
    private lateinit var statusView: TextView

    private val scanLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        if (result.resultCode == RESULT_OK && result.data?.getBooleanExtra(ScanActivity.EXTRA_AUTO_CONNECT, false) == true) {
            val host = result.data?.getStringExtra(ScanActivity.EXTRA_HOST).orEmpty()
            val port = result.data?.getIntExtra(ScanActivity.EXTRA_PORT, 50505) ?: 50505
            statusView.text = "PhoneBridge · Menghubungkan ke $host:$port..."
            ensurePermissionsAndStart()
        }
    }

    private val permissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) {
        startBridgeServiceSafe()
    }

    private val cameraPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        if (granted) {
            scanLauncher.launch(Intent(this, ScanActivity::class.java))
        } else {
            Toast.makeText(this, "Izin kamera dibutuhkan untuk memindai QR", Toast.LENGTH_LONG).show()
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        settings = Settings(this)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(48, 64, 48, 48)
        }

        statusView = TextView(this).apply {
            text = currentStatusText()
            textSize = 20f
        }
        val scanBtn = Button(this).apply {
            text = "Pindai QR"
            setOnClickListener {
                if (ContextCompat.checkSelfPermission(this@MainActivity, Manifest.permission.CAMERA) ==
                    PackageManager.PERMISSION_GRANTED
                ) {
                    scanLauncher.launch(Intent(this@MainActivity, ScanActivity::class.java))
                } else {
                    cameraPermissionLauncher.launch(Manifest.permission.CAMERA)
                }
            }
        }
        val speakerSwitch = Switch(this).apply {
            text = "Speaker"
            isChecked = settings.speakerEnabled
            setOnCheckedChangeListener { _, checked -> settings.speakerEnabled = checked }
        }
        val speakerBoostLabel = TextView(this).apply {
            text = "Boost Output (Speaker): ${settings.speakerGainPercent}%"
        }
        val speakerBoostBar = SeekBar(this).apply {
            max = 300
            progress = settings.speakerGainPercent
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(bar: SeekBar?, value: Int, fromUser: Boolean) {
                    settings.speakerGainPercent = value
                    speakerBoostLabel.text = "Boost Output (Speaker): ${value}%"
                }
                override fun onStartTrackingTouch(bar: SeekBar?) {}
                override fun onStopTrackingTouch(bar: SeekBar?) {}
            })
        }
        val micSwitch = Switch(this).apply {
            text = "Mikrofon"
            isChecked = settings.micEnabled
            setOnCheckedChangeListener { _, checked -> settings.micEnabled = checked }
        }
        val micBoostLabel = TextView(this).apply {
            text = "Boost Input (Mikrofon): ${settings.micGainPercent}%"
        }
        val micBoostBar = SeekBar(this).apply {
            max = 300
            progress = settings.micGainPercent
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(bar: SeekBar?, value: Int, fromUser: Boolean) {
                    settings.micGainPercent = value
                    micBoostLabel.text = "Boost Input (Mikrofon): ${value}%"
                }
                override fun onStartTrackingTouch(bar: SeekBar?) {}
                override fun onStopTrackingTouch(bar: SeekBar?) {}
            })
        }
        val monitorBtn = Button(this).apply {
            text = "Monitor tambahan"
            setOnClickListener { startActivity(Intent(this@MainActivity, DisplayActivity::class.java)) }
        }
        val touchpadBtn = Button(this).apply {
            text = "Touchpad & keyboard"
            setOnClickListener { startActivity(Intent(this@MainActivity, TouchpadActivity::class.java)) }
        }
        val stats = TextView(this).apply {
            text = "Delay -- ms | Loss -- %"
        }
        val startBtn = Button(this).apply {
            text = "MULAI"
            setOnClickListener { ensurePermissionsAndStart() }
        }
        val stopBtn = Button(this).apply {
            text = "BERHENTI"
            setOnClickListener {
                try {
                    startService(Intent(this@MainActivity, BridgeService::class.java).apply {
                        action = BridgeService.ACTION_STOP
                    })
                } catch (_: Exception) {
                }
                BridgeService.lastStatus = "Terputus"
                statusView.text = "PhoneBridge · Terputus"
            }
        }

        listOf(
            statusView,
            scanBtn,
            speakerSwitch,
            speakerBoostLabel,
            speakerBoostBar,
            micSwitch,
            micBoostLabel,
            micBoostBar,
            monitorBtn,
            touchpadBtn,
            stats,
            startBtn,
            stopBtn,
        ).forEach { root.addView(it) }
        setContentView(root)
    }

    override fun onResume() {
        super.onResume()
        statusView.text = currentStatusText()
    }

    private fun currentStatusText(): String {
        val target = if (settings.host.isNotBlank()) " (${settings.host}:${settings.port})" else ""
        return "PhoneBridge · ${BridgeService.lastStatus}$target"
    }

    private fun ensurePermissionsAndStart() {
        if (settings.host.isBlank() || settings.pairingKeyHex.length != 64) {
            Toast.makeText(this, "Pindai QR dari laptop Windows terlebih dahulu", Toast.LENGTH_LONG).show()
            return
        }

        val missing = mutableListOf<String>()
        if (settings.micEnabled &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED
        ) {
            missing += Manifest.permission.RECORD_AUDIO
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            missing += Manifest.permission.POST_NOTIFICATIONS
        }

        if (missing.isNotEmpty()) {
            permissionLauncher.launch(missing.toTypedArray())
        } else {
            startBridgeServiceSafe()
        }
    }

    private fun startBridgeServiceSafe() {
        try {
            val intent = Intent(this, BridgeService::class.java)
            ContextCompat.startForegroundService(this, intent)
            statusView.text = "PhoneBridge · Menghubungkan ke ${settings.host}:${settings.port}..."
        } catch (e: Exception) {
            Toast.makeText(this, "Gagal memulai service: ${e.message}", Toast.LENGTH_LONG).show()
            statusView.text = "PhoneBridge · Gagal memulai"
        }
    }
}
