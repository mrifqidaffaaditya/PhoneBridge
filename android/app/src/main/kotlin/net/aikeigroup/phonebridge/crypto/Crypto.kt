package net.aikeigroup.phonebridge.crypto

import net.aikeigroup.phonebridge.net.Header
import net.aikeigroup.phonebridge.net.PacketConstants
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.Mac
import javax.crypto.spec.IvParameterSpec
import javax.crypto.spec.SecretKeySpec

object HkdfSha256 {
    fun derive(ikm: ByteArray, salt: ByteArray, info: ByteArray, length: Int = 32): ByteArray {
        val actualSalt = if (salt.isEmpty()) ByteArray(32) else salt
        val mac = Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(actualSalt, "HmacSHA256"))
        val prk = mac.doFinal(ikm)

        val okm = ByteArray(length)
        var t = ByteArray(0)
        var offset = 0
        var counter = 1
        while (offset < length) {
            mac.init(SecretKeySpec(prk, "HmacSHA256"))
            mac.update(t)
            mac.update(info)
            mac.update(counter.toByte())
            t = mac.doFinal()
            val copy = minOf(t.size, length - offset)
            System.arraycopy(t, 0, okm, offset, copy)
            offset += copy
            counter++
        }
        return okm
    }
}

class ReplayWindow {
    private var initialized = false
    private var highest = 0L
    private var bitmap = 0L

    fun check(counter: Long): Boolean {
        if (!initialized) return true
        if (counter > highest) return true
        val diff = highest - counter
        if (diff >= 64) return false
        return (bitmap and (1L shl diff.toInt())) == 0L
    }

    fun accept(counter: Long) {
        if (!initialized) {
            initialized = true
            highest = counter
            bitmap = 1L
            return
        }
        if (counter > highest) {
            val shift = counter - highest
            bitmap = if (shift >= 64) 1L else (bitmap shl shift.toInt()) or 1L
            highest = counter
        } else {
            val diff = highest - counter
            if (diff < 64) {
                bitmap = bitmap or (1L shl diff.toInt())
            }
        }
    }
}

class Crypto(
    private val sendKey: ByteArray,
    private val recvKey: ByteArray,
) {
    private var sendCounter = 0L
    private val replay = ReplayWindow()

    fun seal(header: Header, plaintext: ByteArray): ByteArray {
        val counter = ++sendCounter
        val finalHeader = header.copy(counter = counter).encode()
        val nonce = sessionNonce(counter)
        val cipher = Cipher.getInstance("ChaCha20-Poly1305")
        cipher.init(Cipher.ENCRYPT_MODE, SecretKeySpec(sendKey, "ChaCha20"), IvParameterSpec(nonce))
        cipher.updateAAD(finalHeader)
        val ctTag = cipher.doFinal(plaintext)
        return finalHeader + ctTag
    }

    fun open(datagram: ByteArray, expectedSession: Int): Pair<Header, ByteArray> {
        require(datagram.size >= PacketConstants.HEADER_LEN + PacketConstants.TAG_LEN) {
            "datagram too short"
        }
        val headerBytes = datagram.copyOfRange(0, PacketConstants.HEADER_LEN)
        val header = Header.decode(headerBytes)
        require(header.session == expectedSession) { "session mismatch" }
        require(replay.check(header.counter)) { "replayed counter" }

        val nonce = sessionNonce(header.counter)
        val cipher = Cipher.getInstance("ChaCha20-Poly1305")
        cipher.init(Cipher.DECRYPT_MODE, SecretKeySpec(recvKey, "ChaCha20"), IvParameterSpec(nonce))
        cipher.updateAAD(headerBytes)
        val plaintext = cipher.doFinal(datagram, PacketConstants.HEADER_LEN, datagram.size - PacketConstants.HEADER_LEN)
        replay.accept(header.counter)
        return Pair(header, plaintext)
    }

    companion object {
        val INFO_HANDSHAKE_C2S = "phonebridge-v1-handshake-c2s".toByteArray(Charsets.UTF_8)
        val INFO_HANDSHAKE_S2C = "phonebridge-v1-handshake-s2c".toByteArray(Charsets.UTF_8)
        val INFO_SESSION_C2S = "phonebridge-v1-session-c2s".toByteArray(Charsets.UTF_8)
        val INFO_SESSION_S2C = "phonebridge-v1-session-s2c".toByteArray(Charsets.UTF_8)

        fun deriveHandshakeKeys(pairingKey: ByteArray): Pair<ByteArray, ByteArray> {
            return Pair(
                HkdfSha256.derive(pairingKey, ByteArray(0), INFO_HANDSHAKE_C2S),
                HkdfSha256.derive(pairingKey, ByteArray(0), INFO_HANDSHAKE_S2C),
            )
        }

        fun deriveSessionKeys(
            pairingKey: ByteArray,
            clientNonce: ByteArray,
            serverNonce: ByteArray,
        ): Pair<ByteArray, ByteArray> {
            val salt = clientNonce + serverNonce
            return Pair(
                HkdfSha256.derive(pairingKey, salt, INFO_SESSION_C2S),
                HkdfSha256.derive(pairingKey, salt, INFO_SESSION_S2C),
            )
        }

        fun sessionNonce(counter: Long): ByteArray {
            val buf = ByteBuffer.allocate(12).order(ByteOrder.BIG_ENDIAN)
            buf.putInt(0)
            buf.putLong(counter)
            return buf.array()
        }

        fun sealHandshake(key: ByteArray, header: Header, plaintext: ByteArray): ByteArray {
            val nonce = ByteArray(PacketConstants.HANDSHAKE_NONCE_LEN)
            SecureRandom().nextBytes(nonce)
            val headerBytes = header.encode()
            val cipher = Cipher.getInstance("ChaCha20-Poly1305")
            cipher.init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "ChaCha20"), IvParameterSpec(nonce))
            cipher.updateAAD(headerBytes)
            val ctTag = cipher.doFinal(plaintext)
            return headerBytes + nonce + ctTag
        }

        fun openHandshake(key: ByteArray, datagram: ByteArray): Pair<Header, ByteArray> {
            val minLen = PacketConstants.HEADER_LEN + PacketConstants.HANDSHAKE_NONCE_LEN + PacketConstants.TAG_LEN
            require(datagram.size >= minLen) { "handshake datagram too short" }
            val headerBytes = datagram.copyOfRange(0, PacketConstants.HEADER_LEN)
            val header = Header.decode(headerBytes)
            val nonce = datagram.copyOfRange(
                PacketConstants.HEADER_LEN,
                PacketConstants.HEADER_LEN + PacketConstants.HANDSHAKE_NONCE_LEN,
            )
            val ctOffset = PacketConstants.HEADER_LEN + PacketConstants.HANDSHAKE_NONCE_LEN
            val cipher = Cipher.getInstance("ChaCha20-Poly1305")
            cipher.init(Cipher.DECRYPT_MODE, SecretKeySpec(key, "ChaCha20"), IvParameterSpec(nonce))
            cipher.updateAAD(headerBytes)
            val plaintext = cipher.doFinal(datagram, ctOffset, datagram.size - ctOffset)
            return Pair(header, plaintext)
        }

        fun hexDecode(hex: String): ByteArray {
            val clean = hex.trim()
            require(clean.length % 2 == 0) { "odd hex length" }
            return ByteArray(clean.length / 2) { i ->
                clean.substring(i * 2, i * 2 + 2).toInt(16).toByte()
            }
        }
    }
}
