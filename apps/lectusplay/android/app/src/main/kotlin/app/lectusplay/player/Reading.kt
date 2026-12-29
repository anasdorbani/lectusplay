package app.lectusplay.player

import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import java.io.InterruptedIOException
import java.util.concurrent.Semaphore
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong

/**
 * Everything the player reads comes through here, one connection at a time: services count each one as a screen.
 * HLS and DASH would otherwise fetch a list, sound and picture side by side.
 */
@UnstableApi
class Reading {
    private val turn = Semaphore(1, true)
    private val open = AtomicInteger()
    private val bytes = AtomicLong()

    /** False once the last connection is closed. */
    val busy get() = open.get() > 0

    /** What came since the last time this was asked. */
    fun take() = bytes.getAndSet(0)

    /** Whether anything came at all. A broken service says yes and sends nothing. */
    @Volatile var any = false

    /** Looks at what comes by, with its place in the file. */
    @Volatile var chapters: Chapters? = null

    fun of(f: DataSource.Factory) = DataSource.Factory { One(f.createDataSource()) }

    private inner class One(private val from: DataSource) : DataSource by from {
        private val mine = AtomicBoolean()
        private var place = 0L

        override fun open(what: DataSpec): Long {
            if (!mine.get()) {
                try { turn.acquire() } catch (e: InterruptedException) { Thread.currentThread().interrupt(); throw InterruptedIOException() }
                mine.set(true)
                open.incrementAndGet()
            }
            place = what.position
            try { return from.open(what) } catch (e: Throwable) { done(); throw e }
        }

        override fun read(to: ByteArray, at: Int, most: Int): Int = from.read(to, at, most).also { if (it > 0) { any = true; bytes.addAndGet(it.toLong()); chapters?.feed(place, to, at, it); place += it } }

        // Kotlin passes on only what has no body of its own in Java.
        override fun getResponseHeaders(): Map<String, List<String>> = from.responseHeaders

        override fun close() { try { from.close() } finally { done() } }

        private fun done() { if (mine.getAndSet(false)) { open.decrementAndGet(); turn.release() } }
    }
}
