package net.aikeigroup.phonebridge

import android.os.Bundle
import android.view.MotionEvent
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import androidx.appcompat.app.AppCompatActivity

class TouchpadActivity : AppCompatActivity() {
    private var lastX = 0f
    private var lastY = 0f

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(24, 24, 24, 24)
        }

        val pad = View(this).apply {
            setBackgroundColor(0xFF1E232D.toInt())
            layoutParams = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                0,
                1f,
            )
            setOnTouchListener { _, ev ->
                when (ev.actionMasked) {
                    MotionEvent.ACTION_DOWN -> {
                        lastX = ev.x
                        lastY = ev.y
                    }
                    MotionEvent.ACTION_MOVE -> {
                        val dx = (ev.x - lastX).toInt().coerceIn(-32768, 32767).toShort()
                        val dy = (ev.y - lastY).toInt().coerceIn(-32768, 32767).toShort()
                        BridgeService.sendCursorDelta(dx, dy)
                        lastX = ev.x
                        lastY = ev.y
                    }
                }
                true
            }
        }

        val buttons = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            addView(Button(this@TouchpadActivity).apply {
                text = "Klik Kiri"
                setOnClickListener {
                    BridgeService.sendTouchEvent(2, 0f, 0f, 1)
                    BridgeService.sendTouchEvent(3, 0f, 0f, 1)
                }
            })
            addView(Button(this@TouchpadActivity).apply {
                text = "Klik Kanan"
                setOnClickListener {
                    BridgeService.sendTouchEvent(2, 0f, 0f, 2)
                    BridgeService.sendTouchEvent(3, 0f, 0f, 2)
                }
            })
            addView(Button(this@TouchpadActivity).apply {
                text = "Esc"
                setOnClickListener { finish() }
            })
        }

        root.addView(pad)
        root.addView(buttons)
        setContentView(root)
    }
}
