package net.aikeigroup.phonebridge.video

import android.media.MediaCodec
import android.media.MediaFormat
import android.view.Surface

class VideoDecoder(
    private val surface: Surface,
    private val width: Int = 1280,
    private val height: Int = 720,
) {
    private var codec: MediaCodec? = null

    fun start() {
        val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, width, height)
        format.setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
        codec = MediaCodec.createDecoderByType(MediaFormat.MIMETYPE_VIDEO_AVC).apply {
            configure(format, surface, null, 0)
            start()
        }
    }

    fun feed(h264Data: ByteArray, presentationTimeUs: Long) {
        val c = codec ?: return
        val inIndex = c.dequeueInputBuffer(5_000)
        if (inIndex >= 0) {
            val buf = c.getInputBuffer(inIndex) ?: return
            buf.clear()
            buf.put(h264Data)
            c.queueInputBuffer(inIndex, 0, h264Data.size, presentationTimeUs, 0)
        }
        val info = MediaCodec.BufferInfo()
        var outIndex = c.dequeueOutputBuffer(info, 0)
        while (outIndex >= 0) {
            c.releaseOutputBuffer(outIndex, true)
            outIndex = c.dequeueOutputBuffer(info, 0)
        }
    }

    fun stop() {
        codec?.stop()
        codec?.release()
        codec = null
    }
}
