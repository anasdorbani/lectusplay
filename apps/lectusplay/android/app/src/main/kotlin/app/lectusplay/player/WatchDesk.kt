package app.lectusplay.player

import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.Proxy
import java.net.URL

/** The way to the TV: lib/tv_link.dart found it, with the code on the TV. */
data class WatchLink(val host: String, val port: Int, val pass: String, val name: String) {
    /** Only a device of the home network, as in TvLink.parse. */
    val sound: Boolean get() {
        val n = host.split('.').map { p -> p.toIntOrNull()?.takeIf { it in 0..255 && p.length <= 3 } ?: return false }
        return n.size == 4 && port in 1..65535 && pass.isNotEmpty() && pass.none { it < ' ' || it > '~' } && (n[0] == 10 || n[0] == 127 || n[0] == 192 && n[1] == 168 || n[0] == 172 && n[1] in 16..31)
    }
}

/** What is kept for the watch while the app is closed. */
interface WatchKept { var state: String?; var link: WatchLink? }

/** What the TV said: the number of the answer and its words. */
class TvSaid(val code: Int, val words: String)

/**
 * Answers the watch: docs/watch.md. It asks the TV itself, so the app does not have to be open. No Flutter and no Google in here; the tests are in apps/wear.
 * [post] throws IOException when the TV does not answer. All of it waits for the network: never on the main thread.
 */
class WatchDesk(private val kept: WatchKept, private val now: () -> Long = System::currentTimeMillis, private val rest: (Long) -> Unit = Thread::sleep, private val post: (WatchLink, String, JSONObject) -> TvSaid = ::toTv) {
    /** [dart] asks the open app, and gives null when it is not open. */
    @Synchronized fun answer(ask: String, dart: (String) -> String?): String {
        val o = runCatching { JSONObject(ask) }.getOrNull() ?: return say(false, "That did not work. Try again.", known())
        val state = known()
        if (!state.optBoolean("ready")) return dart(ask) ?: say(o.optString("do") == "look", if (o.optString("do") == "look") "" else OPEN, state)
        return if (o.optString("do") == "device") choose(o.optString("id"), ask, state, dart) else act(o, ask, state, dart)
    }

    private fun known() = kept.state?.let { runCatching { JSONObject(it) }.getOrNull() } ?: JSONObject().put("v", 1).put("ready", false)

    private fun choose(id: String, ask: String, state: JSONObject, dart: (String) -> String?): String {
        val all = state.each("devices")
        if (all.none { it.optString("id") == id }) return say(false, "This device is no longer there.", state)
        val said = dart(ask)
        if (said != null) {
            // The app knows its own player and other screens; what plays on the TV is asked here.
            val a = runCatching { JSONObject(said) }.getOrNull(); val s = a?.optJSONObject("state")
            return if (a == null || s == null || !a.optBoolean("ok")) said else act(JSONObject().put("do", "look"), LOOK, s) { said }
        }
        for (d in all) if (d.optString("id") == id) d.put("chosen", true) else d.remove("chosen")
        kept.state = state.toString()
        return act(JSONObject().put("do", "look"), LOOK, state, dart)
    }

    private fun act(o: JSONObject, ask: String, state: JSONObject, dart: (String) -> String?): String {
        val what = o.optString("do"); val on = state.each("devices").firstOrNull { it.optBoolean("chosen") }; val link = kept.link
        if (link != null && on != null && on.optString("kind") == "tv" && (on.optString("id") == "tv" || on.optString("name") == link.name)) return onTv(link, on, o, what, state)
        dart(ask)?.let { return it }
        state.remove("now")                                       // the app is closed, so nothing plays in it
        return say(what == "look", if (what == "look") "" else OPEN, state)
    }

    private fun onTv(link: WatchLink, on: JSONObject, o: JSONObject, what: String, state: JSONObject): String = try {
        var said = ""; var seen: JSONObject? = null
        when (what) {
            "look" -> {}
            "pause" -> { said = key(link, "playpause"); rest(300) }
            "next" -> { said = key(link, "next"); rest(900) }
            "before" -> { said = key(link, "prev"); rest(900) }
            "back", "on" -> { said = skip(link, if (what == "on") 10 else -10); rest(300) }
            "louder", "quieter" -> { seen = look(link); said = if (seen.optBoolean("vol", true)) key(link, what) else "This TV does not let apps change the volume." }
            "watch" -> { said = watch(link, o.optString("id"), state); rest(900) }
            "resume" -> { said = resume(link, o.optString("id")); rest(900) }
            else -> said = "That did not work. Try again."
        }
        merge(state, on, seen ?: look(link))
        say(said.isEmpty(), said, state)
    } catch (e: Refused) {
        on.put("there", false); state.remove("now")
        if (e.code == 403) { kept.link = null; say(false, "Connect your phone to the TV again.", state) } else { say(false, "That did not work. Try again.", state.also { on.put("there", true) }) }
    } catch (e: IOException) {
        on.put("there", false).put("sub", ""); state.remove("now")
        say(what == "look", if (what == "look") "" else "${on.optString("name").ifEmpty { "The TV" }} does not answer.", state)
    }

    private class Refused(val code: Int) : RuntimeException()

    private fun ask(link: WatchLink, path: String, what: JSONObject): String { val a = post(link, path, what); if (a.code != 200) throw Refused(a.code); return a.words }
    private fun tell(link: WatchLink, vararg what: Pair<String, Any>) = ask(link, "/do", JSONObject(what.toMap())).trim()
    private fun key(link: WatchLink, name: String) = tell(link, "what" to "key", "key" to name)
    private fun look(link: WatchLink) = runCatching { JSONObject(ask(link, "/state", JSONObject())) }.getOrElse { if (it is org.json.JSONException) throw IOException("not LectusPlay") else throw it }

    private fun skip(link: WatchLink, by: Int): String {
        val n = look(link).optJSONObject("now"); val len = n?.optInt("len") ?: 0
        return if (n == null || n.optBoolean("live") || len <= 0) key(link, if (by < 0) "rew" else "fwd") else tell(link, "what" to "seek", "to" to (n.optInt("pos") + by).coerceIn(0, len))
    }

    /** The TV may know the channel under another number (its own service), but under the same name. */
    private fun watch(link: WatchLink, id: String, state: JSONObject): String {
        val said = tell(link, "what" to "play", "key" to id)
        val name = state.each("on").firstOrNull { it.optString("id") == id }?.optString("name") ?: state.each("bells").firstOrNull { it.optString("channel") == id }?.optString("on")
        if (!said.contains("no longer") || name.isNullOrEmpty()) return said
        val found = JSONObject(ask(link, "/find", JSONObject().put("q", name))).each("groups").flatMap { it.each("items") }.firstOrNull { it.optBoolean("live") && it.optString("title").equals(name, true) }
        return if (found == null) "The TV does not have this channel." else tell(link, "what" to "play", "key" to found.optString("key"))
    }

    private fun resume(link: WatchLink, id: String): String {
        val said = if (id.isEmpty()) "no longer" else tell(link, "what" to "resume", "key" to id)
        return if (said.contains("no longer")) tell(link, "what" to "continue") else said
    }

    /** What the TV says now, in the words of docs/watch.md. */
    private fun merge(state: JSONObject, on: JSONObject, tv: JSONObject) {
        val n = tv.optJSONObject("now")
        on.put("there", true).put("sub", n?.optString("title") ?: "")
        val last = tv.optString("last")
        if (last.isNotEmpty() && state.optJSONObject("resume")?.optString("title") != last) state.put("resume", JSONObject().put("id", "").put("title", last).put("sub", ""))
        if (n == null) { state.remove("now"); return }
        val live = n.optBoolean("live"); val t = now()
        val o = JSONObject().put("title", n.optString("title")).put("sub", n.optString("sub")).put("live", live).put("paused", n.optBoolean("paused")).put("at", n.optInt("pos")).put("told", t)
        if (!live && n.optInt("len") > 0) o.put("length", n.optInt("len"))
        if (live) {
            o.put("at", 0)
            // The programme is the title, as on the phone, when it is known what the channel shows.
            val c = state.each("on").firstOrNull { it.optString("name") == n.optString("title") }
            val s = c?.each("shows")?.firstOrNull { it.optLong("from") <= t && t < it.optLong("to") }
            if (s != null) o.put("title", s.optString("name")).put("sub", c.optString("name")).put("at", (t - s.optLong("from")) / 1000).put("length", (s.optLong("to") - s.optLong("from")) / 1000)
            if (s != null) on.put("sub", s.optString("name"))
        }
        state.put("now", o)
    }

    private fun say(ok: Boolean, said: String, state: JSONObject) = JSONObject().put("ok", ok).put("said", said).put("state", state).toString()

    companion object {
        const val OPEN = "Open LectusPlay on your phone first."
        private const val LOOK = "{\"do\":\"look\"}"

        /** Programmes that are over, and then the later ones, go until the text has room in what Google sends to a watch (100 KB). */
        fun fit(state: String, now: Long, most: Int = 90_000): String {
            if (state.toByteArray().size <= most) return state
            val o = JSONObject(state)
            for (keep in intArrayOf(12, 6, 3, 1)) {
                for (c in o.each("on")) c.put("shows", JSONArray(c.each("shows").filter { it.optLong("to") > now }.take(keep)))
                if (o.toString().toByteArray().size <= most) break
            }
            return o.toString()
        }

        /** The same, but for the place in the film, which the watch counts on by itself. */
        fun same(a: String?, b: String): Boolean {
            if (a == null) return false
            if (a == b) return true
            val x = runCatching { JSONObject(a) }.getOrNull() ?: return false; val y = JSONObject(b); val p = x.optJSONObject("now"); val q = y.optJSONObject("now")
            if (p != null && q != null) {
                val gone = if (p.optBoolean("paused")) 0 else (q.optLong("told") - p.optLong("told")) / 1000
                if (kotlin.math.abs(p.optLong("at") + gone - q.optLong("at")) > 5) return false
                for (n in listOf(p, q)) { n.remove("at"); n.remove("told") }
            }
            return x.toString() == y.toString()
        }

        private fun JSONObject.each(key: String): List<JSONObject> = optJSONArray(key)?.let { a -> (0 until a.length()).mapNotNull { a.optJSONObject(it) } } ?: emptyList()

        private fun toTv(to: WatchLink, path: String, what: JSONObject): TvSaid {
            if (!to.sound) throw IOException("not at home")
            val c = URL("http://${to.host}:${to.port}$path").openConnection(Proxy.NO_PROXY) as HttpURLConnection
            try {
                val body = what.toString().toByteArray()
                c.connectTimeout = 3000; c.readTimeout = 6000; c.instanceFollowRedirects = false; c.useCaches = false
                c.requestMethod = "POST"; c.doOutput = true; c.setFixedLengthStreamingMode(body.size)
                c.setRequestProperty("Content-Type", "application/json"); c.setRequestProperty("x-pass", to.pass); c.setRequestProperty("User-Agent", "LectusPlay Android")
                c.outputStream.use { it.write(body) }
                val code = c.responseCode; val out = ByteArrayOutputStream()
                (if (code < 400) c.inputStream else c.errorStream)?.use { s -> val b = ByteArray(8192); while (out.size() < 1 shl 20) { val n = s.read(b); if (n < 0) break; out.write(b, 0, n) } }
                return TvSaid(code, out.toString("UTF-8"))
            } finally { c.disconnect() }
        }
    }
}
