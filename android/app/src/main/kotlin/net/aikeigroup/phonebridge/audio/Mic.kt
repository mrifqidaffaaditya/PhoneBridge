package net.aikeigroup.phonebridge.audio

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder

class Mic {
    private val sampleRate = 48_000
    private val packetBytes = 960 // 10 ms mono s16le
    private var recorder: AudioRecord? = null

    @SuppressLint("MissingPermission")
    fun start() {
        val minBuf = AudioRecord.getMinBufferSize(
            sampleRate,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT,
        )
        recorder = AudioRecord(
            MediaRecorder.AudioSource.MIC,
            sampleRate,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT,
            maxOf(minBuf, packetBytes * 2),
        ).also { it.startRecording() }
    }

    fun read(): ByteArray? {
        val rec = recorder ?: return null
        val buf = ByteArray(packetBytes)
        val n = rec.read(buf, 0, buf.size)
        return if (n > 0) buf.copyOf(n) else null
    }

    fun stop() {
        recorder?.stop()
        recorder?.release()
        recorder = null
    }
}
