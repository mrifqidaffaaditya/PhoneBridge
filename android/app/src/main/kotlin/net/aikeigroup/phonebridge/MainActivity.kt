package net.aikeigroup.phonebridge

import android.content.Intent
import android.os.Bundle
import android.widget.Button
import android.widget.LinearLayout
import android.widget.Switch
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity

class MainActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val settings = Settings(this)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(48, 64, 48, 48)
        }

        val status = TextView(this).apply {
            text = "PhoneBridge · Terputus"
            textSize = 20f
        }
        val scanBtn = Button(this).apply {
            text = "Pindai QR"
            setOnClickListener { startActivity(Intent(this@MainActivity, ScanActivity::class.java)) }
        }
        val speakerSwitch = Switch(this).apply {
            text = "Speaker"
            isChecked = settings.speakerEnabled
            setOnCheckedChangeListener { _, checked -> settings.speakerEnabled = checked }
        }
        val micSwitch = Switch(this).apply {
            text = "Mikrofon"
            isChecked = settings.micEnabled
            setOnCheckedChangeListener { _, checked -> settings.micEnabled = checked }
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
            setOnClickListener {
                startForegroundService(Intent(this@MainActivity, BridgeService::class.java))
                status.text = "PhoneBridge · Berjalan"
            }
        }
        val stopBtn = Button(this).apply {
            text = "BERHENTI"
            setOnClickListener {
                startService(Intent(this@MainActivity, BridgeService::class.java).apply {
                    action = BridgeService.ACTION_STOP
                })
                status.text = "PhoneBridge · Terputus"
            }
        }

        listOf(status, scanBtn, speakerSwitch, micSwitch, monitorBtn, touchpadBtn, stats, startBtn, stopBtn)
            .forEach { root.addView(it) }
        setContentView(root)
    }
}
