package net.aikeigroup.phonebridge.input

import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

class InputSender(
    private val sendPacket: (ByteArray) -> Unit,
) {
    private val nextEventId = AtomicInteger(1)
    private val pendingAck = ConcurrentHashMap<Int, Pair<ByteArray, Int>>()

    fun buildCursorDelta(dx: Short, dy: Short): ByteArray {
        val eventId = nextEventId.getAndIncrement()
        val buf = ByteBuffer.allocate(9).order(ByteOrder.BIG_ENDIAN)
        buf.putInt(eventId)
        buf.put(4) // CURSOR_DELTA
        buf.putShort(dx)
        buf.putShort(dy)
        return buf.array()
    }

    fun buildTouchEvent(kind: Byte, xNorm: Float, yNorm: Float, button: Byte): ByteArray {
        val eventId = nextEventId.getAndIncrement()
        val x = (xNorm.coerceIn(0f, 1f) * 65535f).toInt().toShort()
        val y = (yNorm.coerceIn(0f, 1f) * 65535f).toInt().toShort()
        val buf = ByteBuffer.allocate(10).order(ByteOrder.BIG_ENDIAN)
        buf.putInt(eventId)
        buf.put(kind)
        buf.putShort(x)
        buf.putShort(y)
        buf.put(button)
        val payload = buf.array()
        if (kind == 2.toByte() || kind == 3.toByte()) {
            pendingAck[eventId] = Pair(payload, 0)
        }
        return payload
    }

    fun sendReliable(payload: ByteArray) {
        sendPacket(payload)
    }

    fun onAck(eventId: Int) {
        pendingAck.remove(eventId)
    }

    /** Retries pending reliable events up to 5 times (called every 30 ms). */
    fun tickRetries() {
        val it = pendingAck.entries.iterator()
        while (it.hasNext()) {
            val (id, entry) = it.next()
            val (payload, attempts) = entry
            if (attempts >= 5) {
                it.remove()
            } else {
                sendPacket(payload)
                pendingAck[id] = Pair(payload, attempts + 1)
            }
        }
    }
}
