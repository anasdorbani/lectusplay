package app.lectusplay.wear

import org.json.JSONArray
import org.json.JSONObject

/** The time. The tests stop it at an evening with something on. */
internal var clock: () -> Long = System::currentTimeMillis

/** What the phone sent: docs/watch.md. Times are milliseconds since 1970, places in a film are seconds. */
class State(val json: JSONObject) {
    class Device(o: JSONObject) { val id = o.text("id"); val name = o.text("name"); val kind = o.text("kind"); val sub = o.text("sub"); val there = o.optBoolean("there"); val chosen = o.optBoolean("chosen") }
    class Show(o: JSONObject) { val name = o.text("name"); val from = o.optLong("from"); val to = o.optLong("to") }
    class Channel(o: JSONObject) {
        val id = o.text("id"); val name = o.text("name"); val shows = o.each("shows").map(::Show)
        fun at(t: Long) = shows.firstOrNull { it.from <= t && t < it.to }
        fun after(t: Long) = shows.filter { it.from > t }.minByOrNull { it.from }
    }
    class Bell(o: JSONObject) { val id = o.text("id"); val title = o.text("title"); val one = o.text("one"); val two = o.text("two"); val oneColor = o.text("oneColor"); val twoColor = o.text("twoColor"); val channel = o.text("channel"); val on = o.text("on"); val from = o.optLong("from") }
    class Resume(o: JSONObject) { val id = o.text("id"); val title = o.text("title"); val sub = o.text("sub") }
    class Now(private val o: JSONObject) {
        val title = o.text("title"); val sub = o.text("sub"); val live = o.optBoolean("live"); val length = o.optLong("length")
        val paused get() = o.optBoolean("paused")
        /** The place by now: the phone only tells it now and then. */
        fun at(t: Long): Long {
            val told = o.optLong("told"); val gone = if (told == 0L || paused && !live) 0 else ((t - told) / 1000).coerceAtLeast(0)
            return (o.optLong("at") + gone).coerceIn(0, if (length > 0) length else Long.MAX_VALUE)
        }
        fun move(by: Int, t: Long) { o.put("at", (at(t) + by).coerceIn(0, if (length > 0) length else Long.MAX_VALUE)).put("told", t) }
        fun turn(t: Long) { o.put("at", at(t)).put("told", t).put("paused", !paused) }
    }

    val ready = json.optBoolean("ready")
    val devices = json.each("devices").map(::Device)
    val now = json.optJSONObject("now")?.takeIf { it.text("title").isNotEmpty() }?.let(::Now)
    val resume = json.optJSONObject("resume")?.takeIf { it.text("title").isNotEmpty() }?.let(::Resume)
    val on = json.each("on").map(::Channel)
    val bells = json.each("bells").map(::Bell).sortedBy { it.from }
    val chosen get() = devices.firstOrNull { it.chosen } ?: devices.firstOrNull { it.kind == "tv" } ?: devices.firstOrNull()

    /** The channel that plays on the chosen device. */
    fun playing(c: Channel, t: Long) = now != null && now.live && (now.sub == c.name || now.title == c.name || now.sub.startsWith(c.name + ",") || c.at(t)?.name == now.title)
    /** Reminders that are still of use: a match that began is, for a while. */
    fun coming(t: Long) = bells.filter { it.from > t - LATE }

    companion object {
        const val LATE = 20 * 60_000L
        fun of(text: String?) = State(text?.let { runCatching { JSONObject(it) }.getOrNull() } ?: JSONObject())
    }
}

private fun JSONObject.text(key: String) = if (isNull(key)) "" else optString(key)
private fun JSONObject.each(key: String): List<JSONObject> = optJSONArray(key)?.let { a: JSONArray -> (0 until a.length()).mapNotNull { a.optJSONObject(it) } } ?: emptyList()
