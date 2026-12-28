package net.aikeigroup.phonebridge

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import net.aikeigroup.phonebridge.audio.Gain
import net.aikeigroup.phonebridge.audio.JitterBuffer
import net.aikeigroup.phonebridge.audio.Mic
import net.aikeigroup.phonebridge.audio.Speaker
import net.aikeigroup.phonebridge.crypto.Crypto
import net.aikeigroup.phonebridge.net.Header
import net.aikeigroup.phonebridge.net.PacketConstants
import net.aikeigroup.phonebridge.net.Transport
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.atomic.AtomicBoolean

class BridgeService : Service() {
    private val running = AtomicBoolean(false)
    private var worker: Thread? = null
    private var transport: Transport? = null
    private var speaker: Speaker? = null
    private var mic: Mic? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            stopBridge()
            stopSelf()
            return START_NOT_STICKY
        }
        startForeground(NOTIF_ID, buildNotification("Menghubungkan..."))
        if (running.compareAndSet(false, true)) {
            worker = Thread(::runLoop, "PhoneBridge-IO").also { it.start() }
        }
        return START_STICKY
    }

    private fun runLoop() {
        val settings = Settings(this)
        if (settings.host.isBlank() || settings.pairingKeyHex.length != 64) {
            running.set(false)
            return
        }
        val key = Crypto.hexDecode(settings.pairingKeyHex)
        val session = Session(key)
        val jitter = JitterBuffer(frameMs = 5, frameBytes = 960)
        val net = Transport(settings.host, settings.port)
        transport = net

        if (settings.speakerEnabled) {
            speaker = Speaker().also { it.start() }
        }
        if (settings.micEnabled) {
            mic = Mic().also { it.start() }
        }

        activeService = this
        net.send(session.buildHello(Build.MODEL ?: "Android"))
        var lastPing = System.currentTimeMillis()
        var lastPong = lastPing
        var lastRetry = lastPing
        var micSeq = 0L
        var micSamplePos = 0L

        while (running.get()) {
            val now = System.currentTimeMillis()
            if (session.state == SessionState.CONNECTED && now - lastPing >= 1_000L) {
                session.crypto?.let { c ->
                    val ts = ByteBuffer.allocate(8).order(ByteOrder.BIG_ENDIAN).putLong(now).array()
                    val hdr = Header(PacketConstants.TYPE_PING, PacketConstants.STREAM_CONTROL, 0, session.sessionId, 0)
                    net.send(c.seal(hdr, ts))
                }
                lastPing = now
            }
            if (session.state == SessionState.CONNECTED && now - lastRetry >= 30L) {
                inputSender.tickRetries()
                lastRetry = now
            }
            if (session.state == SessionState.CONNECTED && now - lastPong > 5_000L) {
                session.disconnect(reconnect = true)
            }

            // Send queued input packets from DisplayActivity / TouchpadActivity
            if (session.state == SessionState.CONNECTED) {
                val c = session.crypto
                while (c != null) {
                    val payload = pendingInputs.poll() ?: break
                    val hdr = Header(PacketConstants.TYPE_INPUT, PacketConstants.STREAM_INPUT, 0, session.sessionId, 0)
                    net.send(c.seal(hdr, payload))
                }
                // Stream microphone uplink if enabled
                val m = mic
                if (m != null && c != null) {
                    val rawPcm = m.read()
                    if (rawPcm != null) {
                        val pcm = Gain.applyS16Le(rawPcm, settings.micGainPercent)
                        val audioPayload = ByteBuffer.allocate(8 + pcm.size).order(ByteOrder.BIG_ENDIAN)
                        audioPayload.putInt(micSeq.toInt())
                        audioPayload.putInt(micSamplePos.toInt())
                        audioPayload.put(pcm)
                        val hdr = Header(PacketConstants.TYPE_AUDIO, PacketConstants.STREAM_MIC, 0, session.sessionId, 0)
                        net.send(c.seal(hdr, audioPayload.array()))
                        micSeq++
                        micSamplePos += (pcm.size / 2)
                    }
                }
            }

            val incoming = net.receive() ?: continue
            if (session.state == SessionState.CONNECTING) {
                if (session.handleHelloAck(incoming)) {
                    lastPong = System.currentTimeMillis()
                }
                continue
            }

            val c = session.crypto ?: continue
            val (hdr, payload) = try {
                c.open(incoming, session.sessionId)
            } catch (_: Exception) {
                continue
            }

            when (hdr.type) {
                PacketConstants.TYPE_PONG -> lastPong = System.currentTimeMillis()
                PacketConstants.TYPE_ACK -> if (payload.size == 4) {
                    val eventId = ByteBuffer.wrap(payload, 0, 4).order(ByteOrder.BIG_ENDIAN).int
                    inputSender.onAck(eventId)
                }
                PacketConstants.TYPE_AUDIO -> if (hdr.stream == PacketConstants.STREAM_SPEAKER && payload.size >= 8) {
                    val seq = ByteBuffer.wrap(payload, 0, 4).order(ByteOrder.BIG_ENDIAN).int.toLong() and 0xFFFF_FFFFL
                    val pcm = payload.copyOfRange(8, payload.size)
                    jitter.push(seq, pcm)
                    val boosted = Gain.applyS16Le(jitter.pop(), settings.speakerGainPercent)
                    speaker?.write(boosted)
                }
                PacketConstants.TYPE_STOP -> running.set(false)
            }
        }
        stopBridge()
    }

    private fun stopBridge() {
        running.set(false)
        if (activeService === this) {
            activeService = null
        }
        pendingInputs.clear()
        speaker?.stop(); speaker = null
        mic?.stop(); mic = null
        transport?.close(); transport = null
    }

    private val pendingInputs = java.util.concurrent.ConcurrentLinkedQueue<ByteArray>()
    val inputSender = net.aikeigroup.phonebridge.input.InputSender { payload ->
        pendingInputs.offer(payload)
    }

    override fun onDestroy() {
        stopBridge()
        super.onDestroy()
    }

    private fun buildNotification(status: String): Notification {
        val mgr = getSystemService(NotificationManager::class.java)
        val channel = NotificationChannel(CHANNEL_ID, "PhoneBridge", NotificationManager.IMPORTANCE_LOW)
        mgr.createNotificationChannel(channel)

        val stopIntent = Intent(this, BridgeService::class.java).apply { action = ACTION_STOP }
        val stopPending = PendingIntent.getService(
            this,
            0,
            stopIntent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setContentTitle("PhoneBridge")
            .setContentText(status)
            .setSmallIcon(android.R.drawable.stat_sys_data_bluetooth)
            .setOngoing(true)
            .addAction(0, "Berhenti", stopPending)
            .build()
    }

    companion object {
        const val ACTION_STOP = "net.aikeigroup.phonebridge.STOP"
        private const val CHANNEL_ID = "phonebridge_service"
        private const val NOTIF_ID = 1001

        @Volatile
        private var activeService: BridgeService? = null

        fun enqueueInput(payload: ByteArray) {
            activeService?.pendingInputs?.offer(payload)
        }

        fun sendTouchEvent(kind: Byte, xNorm: Float, yNorm: Float, button: Byte) {
            val svc = activeService ?: return
            val payload = svc.inputSender.buildTouchEvent(kind, xNorm, yNorm, button)
            svc.inputSender.sendReliable(payload)
        }

        fun sendCursorDelta(dx: Short, dy: Short) {
            val svc = activeService ?: return
            svc.pendingInputs.offer(svc.inputSender.buildCursorDelta(dx, dy))
        }
    }
}
