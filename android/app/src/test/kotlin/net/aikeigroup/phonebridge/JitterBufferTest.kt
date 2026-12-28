package net.aikeigroup.phonebridge

import net.aikeigroup.phonebridge.audio.JitterBuffer
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class JitterBufferTest {
    @Test
    fun reordersAndFillsMissingWithSilence() {
        val jb = JitterBuffer(frameMs = 5, frameBytes = 4)
        jb.push(0, byteArrayOf(1, 1, 1, 1))
        jb.push(2, byteArrayOf(3, 3, 3, 3))
        assertArrayEquals(byteArrayOf(1, 1, 1, 1), jb.pop())
        assertArrayEquals(byteArrayOf(0, 0, 0, 0), jb.pop())
        assertTrue(jb.targetMs > 20)
        assertArrayEquals(byteArrayOf(3, 3, 3, 3), jb.pop())
    }
}
