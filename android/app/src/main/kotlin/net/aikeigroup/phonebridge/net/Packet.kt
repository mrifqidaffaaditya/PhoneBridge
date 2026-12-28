package net.aikeigroup.phonebridge.net

import java.nio.ByteBuffer
import java.nio.ByteOrder

object PacketConstants {
    val MAGIC = byteArrayOf('P'.code.toByte(), 'B'.code.toByte())
    const val VERSION: Byte = 1
    const val HEADER_LEN = 20
    const val TAG_LEN = 16
    const val HANDSHAKE_NONCE_LEN = 12
    const val MAX_DATAGRAM = 1200
    const val MAX_DEVICE_NAME_LEN = 64
    const val FLAG_KEYFRAME: Byte = 0x01

    const val TYPE_HELLO: Byte = 1
    const val TYPE_HELLO_ACK: Byte = 2
    const val TYPE_AUDIO: Byte = 3
    const val TYPE_VIDEO: Byte = 4
    const val TYPE_INPUT: Byte = 5
    const val TYPE_ACK: Byte = 6
    const val TYPE_CONTROL: Byte = 7
    const val TYPE_PING: Byte = 8
    const val TYPE_PONG: Byte = 9
    const val TYPE_STOP: Byte = 10

    const val STREAM_CONTROL: Byte = 0
    const val STREAM_SPEAKER: Byte = 1
    const val STREAM_MIC: Byte = 2
    const val STREAM_VIDEO: Byte = 3
    const val STREAM_INPUT: Byte = 4
}

data class Header(
    val type: Byte,
    val stream: Byte,
    val flags: Byte,
    val session: Int,
    val counter: Long,
) {
    fun encode(): ByteArray {
        val buf = ByteBuffer.allocate(PacketConstants.HEADER_LEN).order(ByteOrder.BIG_ENDIAN)
        buf.put(PacketConstants.MAGIC)
        buf.put(PacketConstants.VERSION)
        buf.put(type)
        buf.put(stream)
        buf.put(flags)
        buf.putShort(0) // reserved
        buf.putInt(session)
        buf.putLong(counter)
        return buf.array()
    }

    companion object {
        fun decode(data: ByteArray): Header {
            require(data.size >= PacketConstants.HEADER_LEN) { "header too short" }
            require(data[0] == PacketConstants.MAGIC[0] && data[1] == PacketConstants.MAGIC[1]) {
                "invalid magic"
            }
            require(data[2] == PacketConstants.VERSION) { "unsupported version" }
            require(data[6].toInt() == 0 && data[7].toInt() == 0) { "non-zero reserved" }
            val buf = ByteBuffer.wrap(data, 0, PacketConstants.HEADER_LEN).order(ByteOrder.BIG_ENDIAN)
            buf.position(3)
            val type = buf.get()
            val stream = buf.get()
            val flags = buf.get()
            buf.short // reserved
            val session = buf.int
            val counter = buf.long
            return Header(type, stream, flags, session, counter)
        }
    }
}

data class Packet(val header: Header, val payload: ByteArray) {
    fun encode(): ByteArray {
        val hdr = header.encode()
        require(hdr.size + payload.size <= PacketConstants.MAX_DATAGRAM) { "packet too large" }
        return hdr + payload
    }

    companion object {
        fun decode(data: ByteArray): Packet {
            require(data.size <= PacketConstants.MAX_DATAGRAM) { "datagram too large" }
            val header = Header.decode(data)
            val payload = data.copyOfRange(PacketConstants.HEADER_LEN, data.size)
            return Packet(header, payload)
        }
    }
}
