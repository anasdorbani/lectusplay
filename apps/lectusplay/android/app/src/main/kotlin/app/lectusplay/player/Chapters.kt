package app.lectusplay.player

/** Where a named part of the file begins, in ms. */
data class Chapter(val at: Long, val name: String)

/**
 * Reads the chapters of a Matroska or MP4 file while the player reads the film, without asking for anything itself.
 * Media3 has no chapters of its own. The same way as Parts.Reader of the TV app.
 */
class Chapters(private val found: (List<Chapter>) -> Unit) {
    private var hold = ByteArray(16)
    private var have = 0
    private var want = 0                                         // the size of the piece being kept, or 0 while reading its header
    private var next = 0L                                        // where the next piece starts
    private var file = 0                                         // 1 Matroska, 2 MP4
    private var done = false

    @Synchronized fun feed(at: Long, b: ByteArray, off: Int, n: Int) {
        while (!done) {
            val from = next + have
            if (at > from || at + n <= from) return              // not there yet, or jumped ahead
            val skip = (from - at).toInt()
            val k = minOf(n - skip, hold.size - have)
            System.arraycopy(b, off + skip, hold, have, k)
            have += k
            while (!done && have == hold.size) piece()
        }
    }

    private fun piece() {
        if (want > 0) {
            val l = ArrayList<Chapter>()
            try { if (file == 1) atoms(hold, 0, want, l) else list(hold, l) } catch (_: RuntimeException) { l.clear() }
            done = true
            hold = ByteArray(0)
            if (l.isNotEmpty()) found(l.sortedBy { it.at })
            return
        }
        if (file == 0) file = if (u(hold, 0, 4) == 0x1A45DFA3L) 1 else if (u(hold, 4, 4) == 0x66747970L) 2 else 0          // "ftyp"
        val id: Long; var size: Long; var head: Int; val into: Boolean; val take: Boolean
        if (file == 1) {
            val a = width(hold[0]); val c = if (a > 4) 9 else width(hold[a])
            if (a > 4 || c > 8) { done = true; return }
            id = u(hold, 0, a)
            size = u(hold, a, c) and full(c)
            head = a + c
            into = id == 0x18538067L; take = id == 0x1043A770L
            if (id == 0x1F43B675L || !into && size == full(c)) { done = true; return }                                        // the film itself starts
        } else if (file == 2) {
            size = u(hold, 0, 4); id = u(hold, 4, 4); head = 8
            if (size == 1L) { size = u(hold, 8, 8); head = 16 }
            into = id == 0x6D6F6F76L || id == 0x75647461L; take = id == 0x6368706CL                                          // moov, udta, chpl
            size -= head
            if (size < 0) { done = true; return }
        } else { done = true; return }
        val keep = take && size in 1..(256L shl 10)
        val step = if (into || keep) head.toLong() else head + size
        val had = hold
        if (keep) { want = size.toInt(); hold = ByteArray(want) }
        have = (had.size - step).coerceAtMost(hold.size.toLong()).coerceAtLeast(0).toInt()                                    // part of the next piece came along
        if (have > 0) System.arraycopy(had, step.toInt(), hold, 0, have)
        next += step
    }

    private companion object {
        fun width(b: Byte) = Integer.numberOfLeadingZeros(b.toInt() and 0xff) - 23
        fun full(c: Int) = (1L shl 7 * c) - 1
        fun u(b: ByteArray, at: Int, n: Int): Long { var v = 0L; for (i in 0 until n) v = v shl 8 or (b[at + i].toLong() and 0xff); return v }

        /** Every piece inside another: its number, and where what is in it begins and ends. */
        inline fun each(b: ByteArray, from: Int, end: Int, what: (Long, Int, Int) -> Unit) {
            var at = from
            while (at < end) {
                val a = width(b[at]); val c = width(b[at + a]); val s = at + a + c
                val e = minOf(end.toLong(), s + (u(b, at + a, c) and full(c))).toInt()
                what(u(b, at, a), s, e)
                at = e
            }
        }

        /** Chapters, editions and atoms are nested; only the first edition counts. */
        fun atoms(b: ByteArray, from: Int, end: Int, out: MutableList<Chapter>) {
            var edition = false
            each(b, from, end) { id, s, e -> if (id == 0x45B9L && !edition) { edition = true; each(b, s, e) { i, x, y -> if (i == 0xB6L) atom(b, x, y, out) } } }
        }

        fun atom(b: ByteArray, from: Int, end: Int, out: MutableList<Chapter>) {
            var start = 0L
            var name = ""
            each(b, from, end) { id, s, e ->
                if (id == 0x91L) start = u(b, s, e - s) / 1000000
                else if (id == 0x80L && name.isEmpty()) each(b, s, e) { i, x, y -> if (i == 0x85L) name = String(b, x, y - x, Charsets.UTF_8) }
            }
            out += Chapter(start, name)
        }

        fun list(b: ByteArray, out: MutableList<Chapter>) {
            var at = if (b[0].toInt() == 0) 4 else 8
            var n = b[at++].toInt() and 0xff
            while (n-- > 0 && at + 9 <= b.size) {
                val len = b[at + 8].toInt() and 0xff
                out += Chapter(u(b, at, 8) / 10000, String(b, at + 9, minOf(len, b.size - at - 9), Charsets.UTF_8))
                at += 9 + len
            }
        }
    }
}
