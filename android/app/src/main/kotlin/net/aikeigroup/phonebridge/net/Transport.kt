package net.aikeigroup.phonebridge.net

import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress

class Transport(
    private val host: String,
    private val port: Int,
) {
    private val socket = DatagramSocket().apply { soTimeout = 200 }
    private val address = InetAddress.getByName(host)

    fun send(data: ByteArray) {
        val packet = DatagramPacket(data, data.size, address, port)
        socket.send(packet)
    }

    fun receive(): ByteArray? {
        val buf = ByteArray(PacketConstants.MAX_DATAGRAM + 64)
        val packet = DatagramPacket(buf, buf.size)
        return try {
            socket.receive(packet)
            buf.copyOf(packet.length)
        } catch (_: Exception) {
            null
        }
    }

    fun close() {
        socket.close()
    }
}
