package net.aikeigroup.phonebridge

import net.aikeigroup.phonebridge.crypto.Crypto
import net.aikeigroup.phonebridge.net.Header
import net.aikeigroup.phonebridge.net.PacketConstants
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.SecureRandom

enum class SessionState {
    IDLE,
    CONNECTING,
    CONNECTED,
    RECONNECTING,
}

class Session(pairingKey: ByteArray) {
    private val hsKeys = Crypto.deriveHandshakeKeys(pairingKey)
    private val pairingKeyCopy = pairingKey.copyOf()
    private val clientNonce = ByteArray(16).also { SecureRandom().nextBytes(it) }

    var state: SessionState = SessionState.IDLE
        private set
    var sessionId: Int = 0
        private set
    var crypto: Crypto? = null
        private set

    fun buildHello(deviceName: String): ByteArray {
        state = SessionState.CONNECTING
        val nameBytes = deviceName.toByteArray(Charsets.UTF_8).take(PacketConstants.MAX_DEVICE_NAME_LEN).toByteArray()
        val payload = ByteBuffer.allocate(17 + nameBytes.size).order(ByteOrder.BIG_ENDIAN)
        payload.put(clientNonce)
        payload.put(nameBytes.size.toByte())
        payload.put(nameBytes)
        val header = Header(
            type = PacketConstants.TYPE_HELLO,
            stream = PacketConstants.STREAM_CONTROL,
            flags = 0,
            session = 0,
            counter = 0,
        )
        return Crypto.sealHandshake(hsKeys.first, header, payload.array())
    }

    fun handleHelloAck(datagram: ByteArray): Boolean {
        val (hdr, plaintext) = Crypto.openHandshake(hsKeys.second, datagram)
        if (hdr.type != PacketConstants.TYPE_HELLO_ACK || plaintext.size != 20) return false
        val serverNonce = plaintext.copyOfRange(0, 16)
        val assignedSession = ByteBuffer.wrap(plaintext, 16, 4).order(ByteOrder.BIG_ENDIAN).int
        val (c2s, s2c) = Crypto.deriveSessionKeys(pairingKeyCopy, clientNonce, serverNonce)
        sessionId = assignedSession
        crypto = Crypto(sendKey = c2s, recvKey = s2c)
        state = SessionState.CONNECTED
        return true
    }

    fun disconnect(reconnect: Boolean) {
        state = if (reconnect) SessionState.RECONNECTING else SessionState.IDLE
        if (!reconnect) {
            crypto = null
            sessionId = 0
        }
    }

    companion object {
        fun reconnectBackoffMs(attempt: Int): Long = when (attempt) {
            0 -> 1_000L
            1 -> 2_000L
            2 -> 4_000L
            else -> 5_000L
        }
    }
}
