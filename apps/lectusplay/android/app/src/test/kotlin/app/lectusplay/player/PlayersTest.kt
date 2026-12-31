package app.lectusplay.player

import android.net.Uri
import androidx.media3.common.PlaybackException
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.HttpDataSource
import androidx.media3.datasource.TransferListener
import androidx.media3.extractor.Extractor
import androidx.media3.extractor.ExtractorInput
import androidx.media3.extractor.PositionHolder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.EOFException
import java.io.File
import java.io.IOException
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread

class PlayersTest {
    private val open = AtomicInteger()
    private val most = AtomicInteger()

    private inner class Fake(val fails: Boolean) : DataSource {
        override fun addTransferListener(l: TransferListener) {}
        override fun open(s: DataSpec): Long { if (fails) throw IOException(); most.accumulateAndGet(open.incrementAndGet(), ::maxOf); return -1 }
        override fun read(b: ByteArray, at: Int, n: Int) = 5
        override fun getUri(): Uri? = null
        override fun close() { open.decrementAndGet() }
    }

    /** Its makers want an Uri, which is Android's own and missing here. Nobody looks inside. */
    private val spec = Class.forName("sun.misc.Unsafe").let { c -> c.getMethod("allocateInstance", Class::class.java).invoke(c.getDeclaredField("theUnsafe").apply { isAccessible = true }.get(null), DataSpec::class.java) as DataSpec }

    @Test fun strayBytesAtTheEndAreNoError() {
        fun read(length: Long, position: Long, e: IOException): Int {
            fun <T> fake(c: Class<T>, answer: (String) -> Any?): T = c.cast(java.lang.reflect.Proxy.newProxyInstance(c.classLoader, arrayOf(c)) { _, m, _ -> answer(m.name) })
            val input = fake(ExtractorInput::class.java) { when (it) { "getLength" -> length; "getPosition" -> position; else -> null } }
            return Ends.End(fake(Extractor::class.java) { if (it == "read") throw e else null }).read(input, PositionHolder())
        }
        assertEquals(Extractor.RESULT_END_OF_INPUT, read(73339156, 73339100, EOFException()))
        // In the middle, and where nobody knows the length, it stays one.
        for ((length, position) in listOf(73339156L to 40000000L, -1L to 500L)) assertThrows(EOFException::class.java) { read(length, position, EOFException()) }
        assertThrows(java.io.InterruptedIOException::class.java) { read(100, 90, java.io.InterruptedIOException()) }
    }

    @Test fun oneConnectionAtATime() {
        val r = Reading()
        val f = r.of { Fake(false) }
        (1..6).map { thread { repeat(20) { f.createDataSource().run { open(spec); read(ByteArray(9), 0, 9); Thread.sleep(1); close(); close() } } } }.forEach { it.join() }
        assertEquals(1, most.get())
        assertFalse(r.busy)
        assertTrue(r.any)
        assertEquals(600, r.take())
        assertEquals(0, r.take())
    }

    @Test fun aRefusedConnectionGivesItsTurnAway() {
        val r = Reading()
        try { r.of { Fake(true) }.createDataSource().open(spec) } catch (_: IOException) {}
        assertFalse(r.busy)
        r.of { Fake(false) }.createDataSource().open(spec)
        assertTrue(r.busy)
    }

    @Test fun troubleTellsTheAnswerOfTheService() {
        val no = HttpDataSource.InvalidResponseCodeException(458, "limit", null, emptyMap(), spec, ByteArray(0))
        assertEquals(Trouble(458, false), Trouble.of(PlaybackException("x", no, PlaybackException.ERROR_CODE_IO_BAD_HTTP_STATUS)))
        assertEquals(Trouble(0, true), Trouble.of(PlaybackException("x", null, PlaybackException.ERROR_CODE_DECODING_FORMAT_UNSUPPORTED)))
        assertEquals(Trouble(204, false), Trouble.of(PlaybackException("x", null, PlaybackException.ERROR_CODE_PARSING_CONTAINER_UNSUPPORTED), came = false))
        assertEquals(Trouble(0, false), Trouble.of(PlaybackException("x", IOException(), PlaybackException.ERROR_CODE_IO_NETWORK_CONNECTION_FAILED)))
    }

    @Test fun kindsOfAddress() {
        assertEquals("application/x-mpegURL", listKind("http://a/live/u/p/1.m3u8?token=2"))
        assertEquals("application/dash+xml", listKind("http://a/x.MPD"))
        assertNull(listKind("http://a/live/u/p/1.ts"))
        assertNull(listKind("http://a/live/u p/1"))
    }

    /** The films of the pretend service, fed in odd sizes as a network does it. */
    @Test fun chaptersOfAFile() {
        val media = generateSequence(File("").absoluteFile) { it.parentFile }.map { File(it, "tests/media") }.first { it.exists() }
        fun read(name: String, step: Int): String {
            val b = File(media, name).readBytes()
            var out = ""
            val c = Chapters { l -> out = l.joinToString { "${it.at / 1000} ${it.name}" } }
            for (at in 0 until minOf(b.size, 3 shl 20) step step) c.feed(at.toLong(), b, at, minOf(step, b.size - at))
            return out
        }
        for (step in intArrayOf(7, 100, 65536, 3 shl 20)) {
            assertEquals("0 Previously on, 12 Opening, 45 Chapter 1, 150 End Credits", read("chap.mkv", step))
            assertEquals("0 Recap, 5 Intro, 15 Part A, 38 Credits, 44 Preview", read("chap.mp4", step))
        }
        assertEquals("", read("film.mkv", 4096))
        assertEquals("", read("live0.ts", 4096))
    }

    @Test fun delaysAreInMicroseconds() { val d = Delays(); d.set(-150, 300); assertEquals(listOf(-150_000L, 300_000L), listOf(d.sound, d.words)) }
}
