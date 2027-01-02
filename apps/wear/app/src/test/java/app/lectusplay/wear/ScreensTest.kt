package app.lectusplay.wear

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Shader
import android.os.Looper
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.wear.watchface.complications.data.ComplicationType
import androidx.wear.watchface.complications.data.ShortTextComplicationData
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.Robolectric
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.android.controller.ActivityController
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.io.FileOutputStream
import java.util.concurrent.TimeUnit

/** Runs the real app on a small and a large round watch, presses and turns it, and saves pictures to app/build/sim. Names are invented. */
@RunWith(ParameterizedRobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [34])
class ScreensTest(private val size: Int) {
    companion object {
        @JvmStatic @ParameterizedRobolectricTestRunner.Parameters(name = "{0} dp") fun sizes() = listOf(arrayOf(192), arrayOf(227))
        const val NOW = 1798836420000L                            // 20:47 UTC
        const val MIN = 60_000L
        fun show(name: String, from: Long, to: Long) = """{"name":"$name","from":${NOW + from * MIN},"to":${NOW + to * MIN}}"""
        const val DEVICES = """{"id":"tv","name":"Living room","kind":"tv","sub":"Northlight","there":true,"chosen":true},{"id":"phone","name":"Your phone","kind":"phone","sub":"","there":true},{"id":"bed","name":"Bedroom","kind":"screen","sub":"","there":false},{"id":"k","name":"Kitchen","kind":"screen","sub":"","there":true}"""
        val FILM = """"now":{"title":"Northlight","sub":"","live":false,"paused":false,"at":2400,"length":5280,"told":$NOW}"""
        val LIVE = """"now":{"title":"Harbour City v Northgate","sub":"Pitch One","live":true,"paused":false,"at":6420,"length":7200,"told":$NOW}"""
        const val RESUME = """"resume":{"id":"film-3","title":"Northlight","sub":"48 min left"}"""
        val ON = """"on":[{"id":"c3","name":"Pitch One","shows":[${show("Harbour City v Northgate", -107, 13)},${show("Late Kick-off", 13, 60)}]},{"id":"c9","name":"Channel Nine","shows":[${show("The Far Tide", -37, 23)}]},{"id":"n","name":"Newsroom 24","shows":[${show("World in Brief", -17, 13)}]},{"id":"g","name":"Green Planet","shows":[${show("Slow Rivers", -17, 43)}]},{"id":"q","name":"Quiet Radio","shows":[]}]"""
        val BELLS = """"bells":[{"id":"m1","title":"Lakeside v Eastferry","one":"LA","two":"EA","oneColor":"#2E4A8C","twoColor":"#A93B52","channel":"c3","on":"Pitch One","from":${NOW + 28 * MIN}},{"id":"m2","title":"Hillford v Port Amber","one":"HI","two":"PA","channel":"c9","on":"Channel Nine","from":${NOW + 1500 * MIN}}]"""
        fun state(vararg more: String, ready: Boolean = true, devices: String = DEVICES) = "{\"v\":1,\"ready\":$ready,\"devices\":[$devices]${more.joinToString("") { ",$it" }}}"
    }

    /** A phone that remembers what it was asked. */
    private class Pretend : Phone {
        val asked = ArrayList<String>(); var near = true; var ok = true; var said = ""; var state: String? = null
        override fun ask(what: JSONObject, then: (Answer) -> Unit) {
            if (what.getString("do") != "look") asked += what.getString("do") + (if (what.has("id")) " " + what.getString("id") else "")
            then(if (near) Answer(ok || what.getString("do") == "look", if (what.getString("do") == "look") "" else said, state) else Answer(false, "", null, false))
        }
    }
    private val phone = Pretend(); private var watch: ActivityController<Main>? = null
    private val app get() = watch!!.get()
    private val c: Context get() = RuntimeEnvironment.getApplication()

    @Before fun start() {
        java.util.TimeZone.setDefault(java.util.TimeZone.getTimeZone("UTC"))
        val began = SystemClock.uptimeMillis(); clock = { NOW + SystemClock.uptimeMillis() - began }
        android.provider.Settings.System.putString(c.contentResolver, android.provider.Settings.System.TIME_12_24, "24")
        RuntimeEnvironment.setQualifiers("w${size}dp-h${size}dp-small-notlong-round-watch-xhdpi")
        Phone.make = { phone }
    }
    @After fun end() { watch?.pause()?.stop()?.destroy(); idle() }

    private fun idle(ms: Long = 400) = shadowOf(Looper.getMainLooper()).idleFor(ms, TimeUnit.MILLISECONDS)
    private fun launch(state: String?, bell: String? = null) { phone.state = state; if (state != null) Keep.take(c, state); watch = Robolectric.buildActivity(Main::class.java, Main.to(c, bell)).setup(); idle() }
    private fun now(state: String) { phone.state = state; Keep.take(c, state, true); idle() }

    private fun all(v: View = app.window.decorView): List<View> = if (v.visibility != View.VISIBLE) emptyList() else listOf(v) + if (v is ViewGroup) (0 until v.childCount).flatMap { all(v.getChildAt(it)) } else emptyList()
    private fun shows(words: String) = all().any { it is TextView && it.text.contains(words) }
    private fun press(name: String) { all().last { it.isClickable && it.contentDescription?.startsWith(name) == true }.performClick(); idle() }
    private fun turn(by: Float) {
        val p = MotionEvent.PointerProperties().apply { id = 0 }; val at = MotionEvent.PointerCoords().apply { setAxisValue(MotionEvent.AXIS_SCROLL, by) }; val t = SystemClock.uptimeMillis()
        app.dispatchGenericMotionEvent(MotionEvent.obtain(t, t, MotionEvent.ACTION_SCROLL, 1, arrayOf(p), arrayOf(at), 0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_ROTARY_ENCODER, 0))
    }
    private fun drag(x1: Float, y1: Float, x2: Float, y2: Float) {
        val s = app.window.decorView.width; val t = SystemClock.uptimeMillis()
        fun e(a: Int, i: Int) = app.dispatchTouchEvent(MotionEvent.obtain(t, t + i * 16, a, s * (x1 + (x2 - x1) * i / 10), s * (y1 + (y2 - y1) * i / 10), 0))
        e(MotionEvent.ACTION_DOWN, 0); for (i in 1..10) { e(MotionEvent.ACTION_MOVE, i); idle(16) }; e(MotionEvent.ACTION_UP, 10); idle(900)
    }

    /** Everything that can be pressed lies in the circle and is large enough; then the picture, cut round as the watch does. */
    private fun picture(name: String, check: Boolean = true) {
        idle(60); val v = app.window.decorView; val b = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888); v.draw(Canvas(b))
        val o = Bitmap.createBitmap(b.width, b.height, Bitmap.Config.ARGB_8888); val r = b.width / 2f
        Canvas(o).drawCircle(r, r, r, Paint(Paint.ANTI_ALIAS_FLAG).apply { shader = BitmapShader(b, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP) })
        val f = File("build/sim/$size-$name.png"); f.parentFile!!.mkdirs(); FileOutputStream(f).use { o.compress(Bitmap.CompressFormat.PNG, 100, it) }
        if (!check) return
        for (k in all()) if (k is TextView && k.text.isNotEmpty() && k.alpha > 0 && k.layout != null) for (l in 0 until k.layout.lineCount) {
            val at = IntArray(2); k.getLocationInWindow(at); val y = at[1] + k.totalPaddingTop + k.layout.getLineBaseline(l)
            if (y < 0 || y > b.height * .97) continue
            val from = at[0] + k.totalPaddingLeft + k.layout.getLineLeft(l) * k.scaleX; val to = at[0] + k.totalPaddingLeft + k.layout.getLineRight(l)
            val half = Math.sqrt((r * r - (y - r) * (y - r)).toDouble())
            if (all().any { it is Rows }) continue                // those are made smaller towards the edge
            assertTrue("$name: \"${k.text}\" goes over the edge", from >= r - half && to <= r + half)
        }
    }

    @Test fun aFilm() {
        launch(state(FILM, RESUME, ON, BELLS))
        assertTrue(shows("Northlight")); assertTrue(shows("48 min left")); picture("film")
        press("Pause"); assertEquals(listOf("pause"), phone.asked)
        press("Forward 10"); press("Back 10"); assertEquals(listOf("pause", "on", "back"), phone.asked)
        now(state(FILM.replace("\"paused\":false", "\"paused\":true"))); assertTrue(all().any { it.contentDescription == "Play" }); picture("paused")
    }

    @Test fun aLiveChannel() {
        launch(state(LIVE, ON, BELLS))
        assertTrue(shows("Harbour City v Northgate")); assertTrue(shows("Pitch One, until 21:00")); picture("live")
        press("Next channel"); press("Previous channel"); assertEquals(listOf("next", "before"), phone.asked)
    }

    @Test fun theCrownIsTheVolume() {
        launch(state(FILM, ON)); turn(-1f)
        assertEquals(listOf("louder"), phone.asked); assertTrue(shows("Louder")); picture("louder")
        turn(.5f); assertEquals(1, phone.asked.size); turn(.5f); assertEquals(listOf("louder", "quieter"), phone.asked); assertTrue(shows("Quieter"))
        idle(1500); assertTrue(shows("48 min left"))
    }

    @Test fun theWristIsDown() {
        launch(state(FILM, ON)); app.dim(true); idle(); assertTrue(shows("Northlight")); picture("dimmed")
        val v = app.window.decorView; val b = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888); v.draw(Canvas(b)); var lit = 0
        for (x in 0 until b.width step 2) for (y in 0 until b.height step 2) { val p = b.getPixel(x, y); val r = p shr 16 and 255; val g = p shr 8 and 255; val l = p and 255; assertTrue("colour at $x $y", maxOf(r, g, l) - minOf(r, g, l) < 40); if (maxOf(r, g, l) > 20) lit++ }
        assertTrue("$lit are lit", lit < b.width * b.height / 4 * .15)
        app.dim(false); idle(); assertTrue(all().any { it.contentDescription == "Pause" })
    }

    @Test fun whichDevice() {
        launch(state(FILM, ON)); press("Living room"); assertTrue(shows("Devices")); assertTrue(shows("Does not answer")); picture("devices")
        press("Kitchen"); assertEquals(listOf("device k"), phone.asked); assertFalse(shows("Devices"))
        press("Living room"); drag(.1f, .5f, .95f, .5f); assertFalse("a swipe to the right goes back", shows("Devices")); assertTrue(shows("Northlight"))
    }

    @Test fun whatIsOn() {
        launch(state(LIVE, ON, BELLS)); drag(.5f, .8f, .5f, .15f)
        assertEquals(1, app.pages.page); assertTrue(shows("On now")); assertTrue(shows("The Far Tide")); picture("on")
        turn(-3f); idle(600); picture("on-scrolled"); assertTrue("the crown scrolls", phone.asked.isEmpty())
        repeat(12) { turn(-3f); idle(300) }; assertTrue(shows("Reminders")); picture("on-end")
        repeat(20) { turn(3f); idle(300) }
        press("The Far Tide"); assertTrue(shows("20:10 to 21:10")); picture("channel"); assertTrue(phone.asked.isEmpty())
        press("Watch on TV"); assertEquals(listOf("watch c9"), phone.asked); assertEquals("the remote opens", 0, app.pages.page)
        app.pages.go(1, true); idle(); drag(.5f, .2f, .5f, .85f); assertEquals("at ${app.pages.getChildAt(1).scrollY}", 0, app.pages.page)
    }

    @Test fun watchDoesNotWork() {
        launch(state(LIVE, ON)); app.pages.go(1, true); idle(); press("The Far Tide"); phone.ok = false; phone.said = "The TV does not have this channel."
        press("Watch on TV"); assertTrue(shows("The TV does not have this channel.")); picture("refused"); idle(4000); assertFalse(shows("does not have")); assertTrue(shows("The Far Tide"))
    }

    @Test fun onThePhoneItGoesToTheTv() {
        launch(state(ON, devices = DEVICES.replace(",\"chosen\":true", "").replace("\"kind\":\"phone\"", "\"kind\":\"phone\",\"chosen\":true"))); app.channel("c9"); idle()
        press("Watch on TV"); assertEquals(listOf("device tv", "watch c9"), phone.asked)
    }

    @Test fun whatIsMissing() {
        launch(null); assertTrue(shows("Open LectusPlay on your phone")); picture("first")
        now(state(RESUME, ON)); assertTrue(shows("Nothing is playing")); picture("nothing"); press("Continue Northlight"); assertEquals(listOf("resume film-3"), phone.asked)
        now(state(devices = DEVICES.replaceFirst("\"there\":true", "\"there\":false"))); assertTrue(shows("Living room does not answer")); picture("away")
        app.pages.go(1, true); idle(); assertTrue(shows("No favourites yet")); picture("no-favourites"); app.pages.go(0, true)
        now(state(FILM)); phone.near = false; press("Pause"); assertTrue(shows("Your phone does not answer")); idle(4000); picture("no-phone")
        phone.near = true; press("Try again"); assertTrue(shows("Northlight"))
    }

    @Test fun whatThePhoneSendsByItself() {
        launch(state(FILM, ON)); Keep.take(c, state(ON, BELLS), true); assertTrue(shows("Northlight")); idle()
        assertTrue("it asks what plays on the TV before it says that nothing does", shows("Northlight")); assertFalse(shows("Nothing is playing"))
        phone.near = false; idle(30000); assertTrue(shows("Your phone does not answer")); app.pages.go(1, true); idle(); assertTrue("what is on stays", shows("The Far Tide"))
    }

    @Test fun aReminder() {
        launch(state(FILM, ON, BELLS), "m1"); assertTrue(shows("Lakeside v Eastferry")); assertTrue(shows("At 21:15 on Pitch One")); picture("reminder")
        press("Watch on TV"); assertEquals(listOf("watch c3"), phone.asked)
    }

    @Test fun largeLetters() { RuntimeEnvironment.setFontScale(1.24f); launch(state(LIVE, ON, BELLS)); picture("large-live"); app.channel("c3"); idle(); picture("large-channel"); app.bell("m1"); idle(); picture("large-reminder") }

    @Test fun theNextReminder() {
        val s = State.of(state(BELLS)); val t = turns(s, NOW)
        assertEquals(listOf("m1", "m2", null), t.map { it.third?.id }); assertEquals(NOW, t[0].first); assertEquals(NOW + 48 * MIN, t[0].second)
        assertEquals(1, turns(State.of(null), NOW).size); assertEquals("m2", turns(s, NOW + 49 * MIN)[0].third!!.id)
        val d = NextOnFace.data(c, ComplicationType.SHORT_TEXT, t[0].third, NOW) as ShortTextComplicationData
        assertEquals("21:15", d.text.getTextAt(c.resources, java.time.Instant.ofEpochMilli(NOW)).toString()); assertNull(d.title); assertNotNull(d.tapAction)
        assertNotNull((NextOnFace.data(c, ComplicationType.SHORT_TEXT, t[1].third, NOW) as ShortTextComplicationData).title)
        assertNotNull(NextOnFace.data(c, ComplicationType.LONG_TEXT, t[0].third, NOW)); assertNotNull(NextOnFace.data(c, ComplicationType.LONG_TEXT, null, NOW))
        val tile = NextTile.tile(c, s, NOW); assertEquals(3, tile.tileTimeline!!.timelineEntries.size); val said = tile.toString()
        assertTrue(said, said.contains("Lakeside v Eastferry") && said.contains("No reminders"))
    }

    @Test fun whatTheStateSays() {
        val s = State.of(state(FILM, LIVE.replace("now", "other"), ON, BELLS)); val n = s.now!!
        assertEquals(2400, n.at(NOW)); assertEquals(2460, n.at(NOW + MIN)); assertEquals(5280, n.at(NOW + 1000 * MIN)); n.turn(NOW + MIN); assertTrue(n.paused); assertEquals(2460, n.at(NOW + 9 * MIN)); n.move(-10, NOW + 9 * MIN); assertEquals(2450, n.at(NOW + 9 * MIN))
        assertEquals("Late Kick-off", s.on[0].after(NOW)!!.name); assertEquals("Late Kick-off", s.on[0].at(NOW + 20 * MIN)!!.name); assertEquals("tv", s.chosen!!.id)
        assertFalse(State.of("broken").ready); assertFalse(State.of("{\"ready\":null,\"on\":[1,null],\"devices\":{}}").ready)
        assertEquals("1 h 10 min left", Look.left(4200)); assertEquals("1 min left", Look.left(0))
        Keep.take(c, "not json"); assertFalse(Keep.state(c).ready)
    }
}
