package net.aikeigroup.phonebridge

import net.aikeigroup.phonebridge.audio.Gain
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test
import java.nio.ByteBuffer
import java.nio.ByteOrder

class GainTest {
    private fun pack(vararg samples: Short): ByteArray {
        val buf = ByteBuffer.allocate(samples.size * 2).order(ByteOrder.LITTLE_ENDIAN)
        samples.forEach { buf.putShort(it) }
        return buf.array()
    }

    private fun unpack(pcm: ByteArray): ShortArray {
        val buf = ByteBuffer.wrap(pcm).order(ByteOrder.LITTLE_ENDIAN)
        return ShortArray(pcm.size / 2) { buf.short }
    }

    @Test
    fun clampsAndBoostsS16Le() {
        assertEquals(300, Gain.clampPercent(500))
        assertEquals(0, Gain.clampPercent(-20))

        val input = pack(0, 1000, -1000, 20000, -20000)
        assertArrayEquals(input, Gain.applyS16Le(input, 100))

        val boosted = unpack(Gain.applyS16Le(input, 200))
        assertArrayEquals(
            shortArrayOf(0, 2000, -2000, Short.MAX_VALUE, Short.MIN_VALUE),
            boosted,
        )

        val muted = Gain.applyS16Le(input, 0)
        assertArrayEquals(ByteArray(input.size), muted)
    }
}
