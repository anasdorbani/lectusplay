package app.lectusplay.wear

import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.InputDevice
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.addCallback
import androidx.wear.ambient.AmbientLifecycleObserver
import androidx.wear.widget.SwipeDismissFrameLayout
import org.json.JSONObject

/** The whole app: the remote and what is on, one under the other, and single pages that lie on top of them until they are swiped away. */
class Main : ComponentActivity(), Remote.Does {
    private val main = Handler(Looper.getMainLooper())
    private lateinit var look: Look; private lateinit var phone: Phone
    private lateinit var root: FrameLayout; private lateinit var remote: Remote; private lateinit var onNow: Rows; lateinit var pages: Pages; private lateinit var edge: Edge; private lateinit var note: TextView
    /** One page on top: [id] says which, [draw] shows the newest state on it. */
    private class Top(val id: String, val frame: SwipeDismissFrameLayout, val list: Rows?, val draw: () -> Unit)
    private val tops = ArrayList<Top>()
    private lateinit var state: State
    private var near = true; private var lastNear = 0L; private var sent = 0; private var volume = 0; private var turned = 0f; private var dimmed = false; private var here = false

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        look = Look(this); phone = Phone.make(this); state = Keep.state(this); lastNear = now()
        root = FrameLayout(this).apply { setBackgroundColor(Color.BLACK) }
        remote = Remote(look, this); onNow = Rows(look) { edges() }
        pages = Pages(this, remote, onNow) { edges() }
        edge = Edge(look)
        note = look.text("", 15f, 600, lines = 3, middle = true).apply { background = look.shape(0xFF2A2435.toInt(), look.px(22).toFloat()); setPadding(look.px(16), look.px(12), look.px(16), look.px(12)); visibility = View.GONE; accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE }
        root.addView(swipes(pages) { finish() })
        root.addView(edge, FrameLayout.LayoutParams(-1, -1)); root.addView(note, FrameLayout.LayoutParams(look.part(.82f), -2, Gravity.CENTER))
        setContentView(root)
        onBackPressedDispatcher.addCallback(this) { if (tops.isNotEmpty()) pop() else if (pages.page == 1) pages.go(0) else finish() }
        // The screen stays, dimmed, while the wrist is down. A watch without that simply goes dark.
        if (runCatching { Class.forName("com.google.android.wearable.compat.WearableActivityController") }.isSuccess) lifecycle.addObserver(AmbientLifecycleObserver(this, object : AmbientLifecycleObserver.AmbientLifecycleCallback {
            override fun onEnterAmbient(d: AmbientLifecycleObserver.AmbientDetails) = dim(true)
            override fun onExitAmbient() = dim(false)
            override fun onUpdateAmbient() = show()
        }))
        show(); open(intent)
        if (!state.ready) phone.left { Keep.take(this, it, true) }
    }

    override fun onNewIntent(i: Intent) { super.onNewIntent(i); setIntent(i); open(i) }
    override fun onResume() { super.onResume(); here = true; Keep.heard = { if (near && state.ready && now() - lastNear < 15000) look() else { state = Keep.state(this); show(); look() } }; state = Keep.state(this); show(); main.removeCallbacks(tick); tick.run() }
    override fun onPause() { super.onPause(); here = false; main.removeCallbacks(tick) }
    override fun onDestroy() { super.onDestroy(); if (!isChangingConfigurations) Keep.heard = null; main.removeCallbacksAndMessages(null) }

    private fun now() = clock()
    private val tick = object : Runnable { override fun run() { if (!here || dimmed) return; show(); look(); main.postDelayed(this, if (state.now != null) 5000 else 10000) } }

    fun dim(yes: Boolean) {
        dimmed = yes
        if (yes) { main.removeCallbacks(tick); note.visibility = View.GONE; while (tops.isNotEmpty()) pop(); pages.go(0, true) }
        remote.dim(yes); edge.dimmed = yes; show()
        if (yes) remote.dim(true) else if (here) { main.removeCallbacks(tick); tick.run() }
    }

    // ---- asking

    private fun look() = ask(JSONObject().put("do", "look"), true)

    private fun ask(what: JSONObject, quiet: Boolean = false, then: (Answer) -> Unit = {}) {
        val mine = if (quiet) sent else ++sent
        phone.ask(what) { a ->
            if (isDestroyed) return@ask
            if (a.near) { near = true; lastNear = now() } else if (!quiet || now() - lastNear > 12000) near = false
            if (mine == sent && a.state != null) { Keep.take(this, a.state); state = Keep.state(this) }      // otherwise something was pressed meanwhile, so this is old
            if (!quiet && !a.ok) { say(if (a.near) a.said.ifEmpty { "That did not work. Try again." } else "Your phone does not answer."); root.performHapticFeedback(HapticFeedbackConstants.REJECT) }
            then(a); show()
        }
    }

    private fun say(words: String) { note.text = words; note.visibility = View.VISIBLE; main.removeCallbacks(quiet); main.postDelayed(quiet, 3500) }
    private val quiet = Runnable { note.visibility = View.GONE }

    override fun send(what: String) {
        when (what) { "pause" -> state.now?.turn(now()); "back" -> state.now?.move(-10, now()); "on" -> state.now?.move(10, now()) }      // seen at once; the answer puts it right
        show(); ask(JSONObject().put("do", what))
    }
    override fun again() { ask(JSONObject().put("do", "look"), false) { if (!it.near) near = false } }
    override fun goOn(r: State.Resume) = ask(JSONObject().put("do", "resume").put("id", r.id)) { if (it.ok) root.performHapticFeedback(HapticFeedbackConstants.CONFIRM) }

    /** Not on a phone in somebody's pocket when there is a TV. */
    private fun place(): State.Device? = state.chosen?.takeIf { it.kind != "phone" } ?: state.devices.firstOrNull { it.kind == "tv" } ?: state.chosen

    private fun watch(channel: String, button: View) {
        button.isEnabled = false; button.alpha = .5f
        fun end(a: Answer) { button.isEnabled = true; button.alpha = 1f; if (a.ok) { root.performHapticFeedback(HapticFeedbackConstants.CONFIRM); while (tops.isNotEmpty()) pop(); pages.go(0) } }
        val to = place(); val play = JSONObject().put("do", "watch").put("id", channel)
        if (to != null && to.id != state.chosen?.id) ask(JSONObject().put("do", "device").put("id", to.id)) { if (it.ok) ask(play, then = ::end) else end(it) } else ask(play, then = ::end)
    }

    // ---- the crown or the bezel

    override fun dispatchGenericMotionEvent(e: MotionEvent): Boolean {
        if (e.action != MotionEvent.ACTION_SCROLL || !e.isFromSource(InputDevice.SOURCE_ROTARY_ENCODER)) return super.dispatchGenericMotionEvent(e)
        val by = -e.getAxisValue(MotionEvent.AXIS_SCROLL); val top = tops.lastOrNull(); val list = if (top != null) top.list else if (pages.page == 1) onNow else null
        if (list != null) list.turn(by * ViewConfiguration.get(this).getScaledVerticalScrollFactor()) else if (top == null && remote.shows == Remote.Shows.PLAYS) loud(by)
        return true
    }

    /** One step for each notch. While the TV is slow only a few wait, so it never runs on. */
    private fun loud(by: Float) {
        if (by * turned < 0) turned = 0f
        turned += by
        while (kotlin.math.abs(turned) >= 1) {
            val up = turned > 0; turned += if (up) -1 else 1
            root.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK); remote.turned = if (up) 1 else -1; edges()
            if (volume < 3) { volume++; ask(JSONObject().put("do", if (up) "louder" else "quieter")) { volume-- } }
        }
        main.removeCallbacks(still); main.postDelayed(still, 1200)
    }
    private val still = Runnable { turned = 0f; remote.turned = 0; edges() }

    // ---- what is seen

    private fun show() {
        val t = now(); edge.time = Look.clock(this, t)
        remote.show(state, near, t)
        if (dimmed) { remote.dim(true); return }
        what(t); for (x in tops.toList()) x.draw()
        edges()
    }

    private fun edges() {
        if (!::edge.isInitialized) return
        val top = tops.lastOrNull(); val list = if (top != null) top.list else if (pages.page == 1) onNow else null
        if (list != null) { edge.from = list.seenFrom; edge.to = list.seenTo }
        edge.clockAway = if (list == null) 0f else (list.scrollY / look.px(26).toFloat()).coerceIn(0f, 1f)
        edge.side = when {
            top != null -> if (list != null && list.canScroll) Edge.Side.LIST else Edge.Side.NONE
            remote.shows == Remote.Shows.FIRST && pages.page == 0 -> Edge.Side.NONE
            pages.page == 1 -> if (onNow.scrollY > 0) Edge.Side.LIST else Edge.Side.SECOND
            remote.turned > 0 -> Edge.Side.LOUDER; remote.turned < 0 -> Edge.Side.QUIETER
            else -> Edge.Side.FIRST
        }
        edge.invalidate()
    }
    private val Rows.canScroll get() = rows.height > height

    private fun part(s: State.Show, t: Long) = (t - s.from).toFloat() / (s.to - s.from).coerceAtLeast(1)

    /** The favourite channels, and under them the next reminders. */
    private fun what(t: Long) {
        val bells = state.coming(t).take(5)
        val sign = state.on.joinToString("\n") { c -> val s = c.at(t); "${c.id} ${c.name} ${s?.name} ${s?.let { (part(it, t) * 50).toInt() }} ${state.playing(c, t)}" } + bells.joinToString { "${it.id}${it.title}${it.from}" } + Look.day(t, 0) + state.ready
        onNow.show(sign) {
            onNow.head("On now")
            if (state.on.isEmpty()) {
                onNow.row(look.icon(R.drawable.heart, Hue.LILAC).apply { scaleType = android.widget.ImageView.ScaleType.FIT_CENTER }.also { it.layoutParams = LinearLayout.LayoutParams(-1, look.px(40)) }, 2)
                onNow.row(look.text("No favourites yet", 19f, 700, lines = 2, middle = true), 6)
                onNow.row(look.text("Tap the heart of a channel on your phone.", 14.5f, 500, Hue.SOFT, 3, true).apply { setPadding(look.px(20), 0, look.px(20), 0) }, 4)
            }
            for (c in state.on) { val s = c.at(t); val here = state.playing(c, t)
                onNow.item(s?.name ?: c.name, if (s == null) "" else c.name, last = if (here) Remote.icon(state.chosen?.kind) else 0, here = here, part = if (s == null) -1f else part(s, t)) { channel(c.id) } }
            if (bells.isNotEmpty()) onNow.head("Reminders")
            for (b in bells) onNow.item(b.title, whenOn(b, t)) { bell(b.id) }
        }
    }

    private fun whenOn(b: State.Bell, t: Long) = listOf(Look.day(b.from, t), Look.clock(this, b.from), b.on).filter { it.isNotEmpty() }.joinToString(" ")

    private fun swipes(v: View, away: () -> Unit) = SwipeDismissFrameLayout(this).apply {
        setBackgroundColor(Color.BLACK); addView(v, FrameLayout.LayoutParams(-1, -1)); layoutParams = FrameLayout.LayoutParams(-1, -1)
        addCallback(object : SwipeDismissFrameLayout.Callback() { override fun onDismissed(l: SwipeDismissFrameLayout) = away() })
    }

    private fun push(id: String, v: View, list: Rows?, draw: () -> Unit) {
        tops.firstOrNull { it.id == id }?.let { root.removeView(it.frame); tops.remove(it) }
        val f = swipes(v) { tops.firstOrNull { it.id == id }?.let { remove(it) } }; tops += Top(id, f, list, draw)
        root.addView(f, root.indexOfChild(edge)); cover()
        draw(); f.alpha = 0f; f.animate().alpha(1f).setDuration(140); edges()
    }
    private fun pop() = remove(tops.last())
    private fun remove(t: Top) { tops.remove(t); root.removeView(t.frame); cover(); edges() }
    /** Only the page on top is read aloud. */
    private fun cover() { for (i in 0 until root.indexOfChild(edge)) root.getChildAt(i).importantForAccessibility = if (i == root.indexOfChild(edge) - 1) View.IMPORTANT_FOR_ACCESSIBILITY_AUTO else View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS }

    override fun devices() {
        val l = Rows(look) { edges() }
        push("devices", l, l) {
            l.show(state.devices.joinToString { "${it.id} ${it.name} ${it.sub} ${it.there} ${it.id == state.chosen?.id}" }) {
                l.head("Devices")
                for (d in state.devices) { val on = d.id == state.chosen?.id
                    l.item(d.name, if (!d.there) "Does not answer" else d.sub.ifEmpty { "Nothing playing" }, Remote.icon(d.kind), if (on) R.drawable.check else 0, on, !d.there, lines = 1) {
                        if (on) pop() else ask(JSONObject().put("do", "device").put("id", d.id)) { if (it.ok) pop() }
                    } }
            }
        }
    }

    /** One page with a title and the button that starts a channel. */
    private fun single(id: String, channel: () -> String, fill: (LinearLayout) -> Unit, sign: () -> String) {
        val page = FrameLayout(this); val words = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER }
        page.addView(words, FrameLayout.LayoutParams(look.part(.78f), look.part(.53f), Gravity.CENTER_HORIZONTAL).apply { topMargin = look.part(.105f) })
        val to = place(); var b: View? = null
        b = look.wide(Remote.icon(to?.kind), when (to?.kind) { null, "", "tv" -> "Watch on TV"; "phone" -> "Watch on phone"; else -> "Watch there" }, "", Hue.PURPLE, look.part(.78f)) { if (channel().isNotEmpty()) watch(channel(), b!!) }
        if (channel().isEmpty()) b.visibility = View.GONE
        page.addView(b, FrameLayout.LayoutParams(look.part(.78f), look.px(50), Gravity.CENTER_HORIZONTAL).apply { topMargin = look.part(.645f) })
        var shown = ""; push(id, page, null) { if (sign() != shown) { shown = sign(); words.removeAllViews(); fill(words) } }
    }

    fun channel(id: String) {
        val first = state.on.firstOrNull { it.id == id } ?: return
        fun c() = state.on.firstOrNull { it.id == id } ?: first
        single("channel $id", { id }, { w ->
            val t = now(); val s = c().at(t); val next = c().after(t)
            if (s != null) w.addView(look.text(c().name, 15f, 500, Hue.SOFT, middle = true), LinearLayout.LayoutParams(-2, -2))
            w.addView(look.text(s?.name ?: c().name, 20f, 700, lines = 2, middle = true), LinearLayout.LayoutParams(-1, -2))
            if (s != null) {
                w.addView(Bar(this, part(s, t)), LinearLayout.LayoutParams(look.part(.6f), look.px(4)).apply { topMargin = look.px(7); bottomMargin = look.px(5) })
                w.addView(look.text("${Look.clock(this, s.from)} to ${Look.clock(this, s.to)}", 15f, 500, Hue.SOFT, middle = true))
            } else if (next != null) w.addView(look.text("${Look.clock(this, next.from)} ${next.name}", 15f, 500, Hue.SOFT, 2, true))
        }) { val t = now(); "${c().at(t)?.let { it.name + (part(it, t) * 50).toInt() }}${c().after(t)?.name}" }
    }

    fun bell(id: String) {
        val b = state.bells.firstOrNull { it.id == id } ?: return
        single("bell $id", { b.channel }, { w ->
            if (b.one.isNotEmpty() && b.two.isNotEmpty()) w.addView(Duel(look, b), LinearLayout.LayoutParams(look.part(.54f), look.px(33)).apply { bottomMargin = look.px(5) })
            else w.addView(look.icon(R.drawable.bell, Hue.LILAC), LinearLayout.LayoutParams(look.px(32), look.px(32)).apply { bottomMargin = look.px(4) })
            w.addView(look.text(b.title, 17f, 700, lines = 2, middle = true), LinearLayout.LayoutParams(-1, -2))
            val t = now(); val d = Look.day(b.from, t)
            w.addView(look.text("${if (d.isEmpty()) "At" else d} ${Look.clock(this, b.from)}${if (b.on.isEmpty()) "" else " on ${b.on}"}", 14.5f, 500, Hue.SOFT, middle = true).also { look.whole(it, 14.5f, look.part(.78f)) }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = look.px(2) })
        }) { b.id }
    }

    /** From the tile and the watch face. */
    private fun open(i: Intent?) { i?.getStringExtra(BELL)?.let { bell(it) } }

    companion object {
        const val BELL = "bell"
        fun to(c: Context, bell: String?): Intent = Intent(c, Main::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK).apply { if (bell != null) putExtra(BELL, bell) }
    }
}
