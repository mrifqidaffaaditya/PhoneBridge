package net.aikeigroup.phonebridge

import android.os.Bundle
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.WindowManager
import android.widget.Button
import android.widget.FrameLayout
import androidx.appcompat.app.AppCompatActivity
import net.aikeigroup.phonebridge.video.VideoDecoder

class DisplayActivity : AppCompatActivity() {
    private var decoder: VideoDecoder? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)

        val root = FrameLayout(this)
        val surfaceView = SurfaceView(this)
        surfaceView.holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(holder: SurfaceHolder) {
                decoder = VideoDecoder(holder.surface).also { it.start() }
            }

            override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {}

            override fun surfaceDestroyed(holder: SurfaceHolder) {
                decoder?.stop()
                decoder = null
            }
        })
        surfaceView.setOnTouchListener { v, ev ->
            val x = (ev.x / v.width.coerceAtLeast(1)).coerceIn(0f, 1f)
            val y = (ev.y / v.height.coerceAtLeast(1)).coerceIn(0f, 1f)
            when (ev.actionMasked) {
                MotionEvent.ACTION_DOWN -> BridgeService.sendTouchEvent(2, x, y, 1)
                MotionEvent.ACTION_UP -> BridgeService.sendTouchEvent(3, x, y, 1)
            }
            true
        }

        val exitBtn = Button(this).apply {
            text = "X"
            setOnClickListener { finish() }
        }
        root.addView(surfaceView)
        root.addView(exitBtn)
        setContentView(root)
    }
}
