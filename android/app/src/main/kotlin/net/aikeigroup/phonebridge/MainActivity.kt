package net.aikeigroup.phonebridge

import android.content.Intent
import android.os.Bundle
import android.widget.Button
import android.widget.LinearLayout
import android.widget.SeekBar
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

        listOf(
            status,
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
}
