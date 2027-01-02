package app.lectusplay.wear

import app.lectusplay.player.WatchDesk
import app.lectusplay.player.WatchKept
import app.lectusplay.player.WatchLink
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.net.InetAddress
import java.net.ServerSocket
import kotlin.concurrent.thread

/** What the phone answers to the watch, asking a pretend TV over real HTTP. It behaves like PhonePage and Handset of the TV app. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class DeskTest {
    private val asked = ArrayList<String>(); private var pass = "secret"; private var now: String? = null; private var vol = true; private var last = ""; private var knows = "c3"
    private val door = ServerSocket(0, 20, InetAddress.getByName("127.0.0.1"))
    private val tv = thread(isDaemon = true) {
        while (true) try {
            door.accept().use { s ->
                val i = s.getInputStream(); fun line(): String { val b = StringBuilder(); while (true) { val c = i.read(); if (c < 0 || c == 10) return b.toString().trim(); b.append(c.toChar()) } }
                val path = line().split(' ')[1]; val head = HashMap<String, String>(); while (true) { val l = line(); if (l.isEmpty()) break; head[l.substringBefore(':').lowercase()] = l.substringAfter(':').trim() }
                val body = ByteArray(head["content-length"]!!.toInt()); var n = 0; while (n < body.size) n += i.read(body, n, body.size - n)
                val o = JSONObject(String(body)); var code = 200
                val words = if (head["x-pass"] != pass) { code = 403; "Type the code from the TV again." } else when (path) {
                    "/state" -> JSONObject().put("tv", true).put("vol", vol).put("last", last).apply { now?.let { put("now", JSONObject(it)) } }.toString()
                    "/find" -> """{"groups":[{"name":"Channels","items":[{"key":"other","title":"Pitch One Plus","live":true},{"key":"t77","title":"Pitch One","live":true}]}]}"""
                    "/do" -> { asked += listOf("what", "key", "to").filter { o.has(it) }.joinToString(" ") { o.getString(it) }
                        if (o.getString("what") == "play" && o.getString("key") !in listOf(knows, "t77")) "It is no longer in your service" else if (o.getString("what") == "resume" && o.getString("key") == "old") "It is no longer there" else "" }
                    else -> { code = 404; "Not here" }
                }
                val out = words.toByteArray()
                s.getOutputStream().apply { write("HTTP/1.1 $code X\r\nContent-Length: ${out.size}\r\nConnection: close\r\n\r\n".toByteArray()); write(out); flush() }
            }
        } catch (e: java.net.SocketException) { break } catch (e: Exception) { e.printStackTrace() }
    }
    private val kept = object : WatchKept { override var state: String? = null; override var link: WatchLink? = WatchLink("127.0.0.1", door.localPort, "secret", "Living room") }
    private val t = ScreensTest.NOW
    private val desk = WatchDesk(kept, { t }, {})
    private var dart: ((String) -> String?) = { null }
    private fun ask(what: String, id: String? = null) = JSONObject(desk.answer(JSONObject().put("do", what).apply { if (id != null) put("id", id) }.toString()) { dart(it) })
    private val JSONObject.tv get() = getJSONObject("state").getJSONArray("devices").getJSONObject(0)

    @After fun end() { door.close() }
    private fun begin(vararg more: String) { kept.state = ScreensTest.state(*more) }

    @Test fun theKeys() {
        begin(ScreensTest.ON); now = """{"title":"Northlight","sub":"","live":false,"paused":false,"pos":100,"len":105}"""
        val a = ask("pause"); assertTrue(a.toString(), a.getBoolean("ok")); val n = a.getJSONObject("state").getJSONObject("now")
        assertEquals("Northlight", n.getString("title")); assertEquals(100, n.getInt("at")); assertEquals(105, n.getInt("length")); assertEquals(t, n.getLong("told")); assertEquals("Northlight", a.tv.getString("sub"))
        for (k in listOf("back", "on", "next", "before", "louder", "quieter")) assertTrue(ask(k).getBoolean("ok"))
        assertEquals(listOf("key playpause", "seek 90", "seek 105", "key next", "key prev", "key louder", "key quieter"), asked)
        now = null; asked.clear(); ask("on"); assertEquals(listOf("key fwd"), asked)
        vol = false; asked.clear(); val v = ask("louder"); assertFalse(v.getBoolean("ok")); assertTrue(v.getString("said").contains("volume")); assertTrue(asked.isEmpty())
        assertFalse(ask("explode").getBoolean("ok"))
    }

    @Test fun liveShowsTheProgramme() {
        begin(ScreensTest.ON); now = """{"title":"Pitch One","sub":"Harbour City v Northgate, until 21:00","live":true,"paused":false,"pos":3,"len":0}"""
        val n = ask("look").getJSONObject("state").getJSONObject("now")
        assertEquals("Harbour City v Northgate", n.getString("title")); assertEquals("Pitch One", n.getString("sub")); assertEquals(107 * 60, n.getInt("at")); assertEquals(7200, n.getInt("length"))
        now = now!!.replace("Pitch One", "Unknown"); val m = ask("look").getJSONObject("state").getJSONObject("now"); assertEquals("Unknown", m.getString("title")); assertFalse(m.has("length"))
    }

    @Test fun aChannelAndAFilm() {
        begin(ScreensTest.ON, ScreensTest.BELLS); assertTrue(ask("watch", "c3").getBoolean("ok")); assertEquals(listOf("play c3"), asked)
        knows = "x"; asked.clear(); assertTrue(ask("watch", "c3").getBoolean("ok")); assertEquals("the same name under another number", listOf("play c3", "play t77"), asked)
        val no = ask("watch", "c9"); assertFalse(no.getBoolean("ok")); assertEquals("The TV does not have this channel.", no.getString("said"))
        asked.clear(); ask("resume", "film-3"); ask("resume", "old"); ask("resume", ""); assertEquals(listOf("resume film-3", "resume old", "continue", "continue"), asked)
        last = "Salt Harbour"; assertEquals("Salt Harbour", ask("look").getJSONObject("state").getJSONObject("resume").getString("title"))
    }

    @Test fun theTvIsAway() {
        begin(ScreensTest.FILM); door.close(); tv.join(); val a = ask("look"); assertTrue(a.getBoolean("ok")); assertFalse(a.tv.getBoolean("there")); assertFalse(a.getJSONObject("state").has("now"))
        val p = ask("pause"); assertFalse(p.getBoolean("ok")); assertEquals("Living room does not answer.", p.getString("said")); assertTrue("only a wrong pass is forgotten", kept.link != null)
    }

    @Test fun thePassIsOld() {
        begin(ScreensTest.FILM); pass = "new"; val a = ask("pause"); assertFalse(a.getBoolean("ok")); assertEquals("Connect your phone to the TV again.", a.getString("said")); assertNull(kept.link)
        assertFalse(a.toString().contains("secret")); assertEquals(WatchDesk.OPEN, ask("pause").getString("said"))
    }

    @Test fun whatOnlyTheAppCan() {
        assertFalse(ask("look").getJSONObject("state").getBoolean("ready")); begin(ScreensTest.FILM)
        assertTrue(ask("device", "phone").getBoolean("ok")); assertFalse("the app is closed", ask("look").getJSONObject("state").has("now")); assertFalse(ask("pause").getBoolean("ok")); assertTrue(asked.isEmpty())
        dart = { """{"ok":true,"said":"","state":{"from":"dart"}}""" }; assertEquals("dart", ask("pause").getJSONObject("state").getString("from"))
        now = """{"title":"Northlight","live":false,"pos":1,"len":9}"""; dart = { """{"ok":true,"said":"","state":${ScreensTest.state()}}""" }; assertEquals("Northlight", ask("device", "tv").getJSONObject("state").getJSONObject("now").getString("title"))
        dart = { null }; assertTrue(ask("device", "tv").getBoolean("ok")); ask("pause"); assertEquals(listOf("key playpause"), asked); assertFalse(ask("device", "gone").getBoolean("ok"))
        assertFalse(JSONObject(desk.answer("nonsense") { null }).getBoolean("ok"))
    }

    @Test fun onlyAtHome() {
        for (h in listOf("8.8.8.8", "example.com", "192.168.1", "192.168.1.256", "172.32.0.1", "")) assertFalse(h, WatchLink(h, 8090, "p", "").sound)
        for (h in listOf("192.168.1.20", "10.0.0.2", "172.16.3.4")) assertTrue(h, WatchLink(h, 8090, "p", "").sound)
        assertFalse(WatchLink("10.0.0.2", 8090, "", "").sound); assertFalse(WatchLink("10.0.0.2", 8090, "a\r\nb: c", "").sound)
    }

    @Test fun whatIsSentToTheWatch() {
        val a = ScreensTest.state(ScreensTest.FILM); assertTrue(WatchDesk.same(a, a)); assertFalse(WatchDesk.same(null, a))
        assertTrue("a minute later the film is a minute further", WatchDesk.same(a, a.replace("2400", "2460").replace("$t", "${t + 60_000}"))); assertFalse(WatchDesk.same(a, a.replace("2400", "3000"))); assertFalse(WatchDesk.same(a, a.replace("Northlight", "Other")))
        val many = (0 until 60).joinToString(",") { ScreensTest.show("A programme with a rather long name $it", it * 10L - 30, it * 10L - 20) }
        val big = ScreensTest.state("\"on\":[" + (0 until 20).joinToString(",") { """{"id":"c$it","name":"Channel $it","shows":[$many]}""" } + "]")
        assertTrue(big.length > 90_000); val fits = WatchDesk.fit(big, t); assertTrue(fits.toByteArray().size <= 90_000); assertEquals(20, JSONObject(fits).getJSONArray("on").length()); assertTrue(State.of(fits).on[0].at(t) != null)
    }
}
