package net.aikeigroup.phonebridge

import net.aikeigroup.phonebridge.crypto.Crypto
import net.aikeigroup.phonebridge.crypto.ReplayWindow
import net.aikeigroup.phonebridge.net.Header
import net.aikeigroup.phonebridge.net.Packet
import net.aikeigroup.phonebridge.net.PacketConstants
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ProtocolAndCryptoTest {
    @Test
    fun packetRoundtrip() {
        val pkt = Packet(
            Header(PacketConstants.TYPE_PING, PacketConstants.STREAM_CONTROL, 0, 42, 7L),
            byteArrayOf(1, 2, 3, 4, 5, 6, 7, 8),
        )
        val encoded = pkt.encode()
        val decoded = Packet.decode(encoded)
        assertEquals(pkt.header, decoded.header)
        assertArrayEquals(pkt.payload, decoded.payload)
    }

    @Test
    fun replayWindowChecks64Packets() {
        val rw = ReplayWindow()
        assertTrue(rw.check(10))
        rw.accept(10)
        assertFalse(rw.check(10))
        rw.accept(100)
        assertFalse(rw.check(36))
        assertTrue(rw.check(37))
    }

    @Test
    fun cryptoSealAndOpenRejectReplay() {
        val pairingKey = Crypto.hexDecode("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f")
        val clientNonce = Crypto.hexDecode("a0a1a2a3a4a5a6a7a8a9aaabacadaeaf")
        val serverNonce = Crypto.hexDecode("b0b1b2b3b4b5b6b7b8b9babbbcbdbebf")
        val (c2s, s2c) = Crypto.deriveSessionKeys(pairingKey, clientNonce, serverNonce)

        val client = Crypto(c2s, s2c)
        val server = Crypto(s2c, c2s)
        val hdr = Header(PacketConstants.TYPE_PING, PacketConstants.STREAM_CONTROL, 0, 0x12345678, 0)
        val sealed = client.seal(hdr, byteArrayOf(9, 8, 7))
        val (_, plain) = server.open(sealed, 0x12345678)
        assertArrayEquals(byteArrayOf(9, 8, 7), plain)

        var rejected = false
        try {
            server.open(sealed, 0x12345678)
        } catch (_: Exception) {
            rejected = true
        }
        assertTrue(rejected)
    }
}
