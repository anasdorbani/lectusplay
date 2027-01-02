package app.lectusplay.wear

import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout

/** The first page: what plays and the keys for it, or why there are none. */
class Remote(private val look: Look, private val does: Does) : FrameLayout(look.c) {
    interface Does { fun send(what: String); fun devices(); fun again(); fun goOn(r: State.Resume) }
    enum class Shows { FIRST, PHONE, TV, NOTHING, PLAYS }

    private val ring = look.px(70); private val side = look.px(50)
    private val title = look.text("", 21f, 700, lines = 2, middle = true); private val under = look.text("", 15f, 500, Hue.SOFT, middle = true)
    private val words = LinearLayout(look.c).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER; addView(title, LinearLayout.LayoutParams(look.part(.7f), -2)); addView(under, LinearLayout.LayoutParams(-1, -2).apply { topMargin = look.px(2) }) }
    private val ringed = Ring(look, look.px(4).toFloat())
    private val go = look.key(R.drawable.pause, "Pause", ring - look.px(14), look.px(32), Hue.PURPLE) { does.send("pause") }
    private val back = look.key(R.drawable.back10, "Back 10 seconds", side, look.px(28), Hue.GLASS) { does.send(if (live) "before" else "back") }
    private val on = look.key(R.drawable.forward10, "Forward 10 seconds", side, look.px(28), Hue.GLASS) { does.send(if (live) "next" else "on") }
    private val device = look.small(R.drawable.tv, "Choose a device", look.px(39), look.px(7), look.px(20)) { does.devices() }
    private val keys = listOf(go, back, on)
    private val plays = FrameLayout(look.c); private val missing = FrameLayout(look.c)
    private var live = false; private var told = ""
    var shows = Shows.FIRST; private set
    /** While the crown is turned: +1 louder, -1 quieter. */
    var turned = 0; set(v) { field = v; last?.let { words(it) } }
    private var last: State.Now? = null

    init {
        val mid = look.part(.61f)
        plays.addView(words, LayoutParams(look.part(.88f), look.part(.335f), Gravity.CENTER_HORIZONTAL).apply { topMargin = look.part(.1f) })
        ringed.addView(go, LayoutParams(go.layoutParams.width, go.layoutParams.height, Gravity.CENTER))
        plays.addView(ringed, LayoutParams(ring, ring, Gravity.CENTER_HORIZONTAL).apply { topMargin = mid - ring / 2 })
        val off = ring / 2 + look.px(5) + side / 2
        for ((v, x) in listOf(back to -off, on to off)) plays.addView(v, LayoutParams(side, side, Gravity.CENTER_HORIZONTAL).apply { topMargin = mid - side / 2 }.also { v.translationX = x.toFloat() })
        addView(plays, LayoutParams(-1, -1)); addView(missing, LayoutParams(-1, -1))
        addView(device, LayoutParams(look.px(53), look.px(53), Gravity.CENTER_HORIZONTAL).apply { topMargin = look.part(.975f) - look.px(46) })
    }

    fun show(s: State, near: Boolean, t: Long) {
        val d = s.chosen
        shows = if (!s.ready) Shows.FIRST else if (!near) Shows.PHONE else if (d != null && !d.there) Shows.TV else if (s.now == null) Shows.NOTHING else Shows.PLAYS
        plays.visibility = if (shows == Shows.PLAYS) View.VISIBLE else View.GONE; missing.visibility = if (shows == Shows.PLAYS) View.GONE else View.VISIBLE
        device.visibility = if (shows == Shows.FIRST || shows == Shows.PHONE || s.devices.isEmpty()) View.GONE else View.VISIBLE
        device.setImageResource(icon(d?.kind)); device.contentDescription = if (d == null) "Choose a device" else "${d.name}. Choose another device"
        last = s.now.takeIf { shows == Shows.PLAYS }
        if (shows == Shows.PLAYS) plays(s.now!!, t) else miss(s, d)
    }

    private fun plays(n: State.Now, t: Long) {
        live = n.live; words(n, t)
        go.setImageResource(if (n.paused) R.drawable.play else R.drawable.pause); go.contentDescription = if (n.paused) "Play" else "Pause"
        back.setImageResource(if (live) R.drawable.previous else R.drawable.back10); back.contentDescription = if (live) "Previous channel" else "Back 10 seconds"
        on.setImageResource(if (live) R.drawable.next else R.drawable.forward10); on.contentDescription = if (live) "Next channel" else "Forward 10 seconds"
        ringed.part = if (n.length > 0) n.at(t).toFloat() / n.length else -1f
    }

    private fun words(n: State.Now, t: Long = clock()) {
        title.text = n.title; title.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, look.size(if (n.title.length > 30) 15f else if (n.title.length > 14) 17f else 22f))
        under.text = when { turned > 0 -> "Louder"; turned < 0 -> "Quieter"
            n.live && n.length > 0 -> "${n.sub}${if (n.sub.contains("until")) "" else ", until ${Look.clock(look.c, t + (n.length - n.at(t)) * 1000)}"}"
            n.sub.isNotEmpty() -> n.sub; n.length > 0 -> Look.left(n.length - n.at(t)); else -> if (n.paused) "Paused" else "" }
        under.visibility = if (under.text.isEmpty()) View.GONE else View.VISIBLE
        look.whole(under, 15f, look.part(.86f))
        val s = if (turned == 0) null else look.c.getDrawable(R.drawable.sound)!!.mutate().apply { setBounds(0, 0, look.px(17), look.px(17)); setTint(android.graphics.Color.WHITE) }
        under.setCompoundDrawables(s, null, null, null); under.compoundDrawablePadding = look.px(5)
        under.layoutParams = (under.layoutParams as LinearLayout.LayoutParams).apply { width = if (turned == 0) -1 else -2; gravity = Gravity.CENTER_HORIZONTAL }
    }

    private fun miss(s: State, d: State.Device?) {
        val what = "$shows ${d?.name} ${s.resume?.title}"; if (what == told && missing.childCount > 0) return
        told = what; missing.removeAllViews()
        val tall = shows == Shows.FIRST
        fun say(id: Int, big: String, small: String) {
            val box = LinearLayout(look.c).apply {
                orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER
                val i = look.px(if (tall) 42 else 24); addView(look.icon(id, Hue.LILAC), LinearLayout.LayoutParams(i, i).apply { bottomMargin = look.px(if (tall) 8 else 2); gravity = Gravity.CENTER_HORIZONTAL })
                addView(look.text(big, if (tall) 19f else 17f, 700, lines = 2, middle = true), LinearLayout.LayoutParams(-1, -2))
                addView(look.text(small, 14f, 500, Hue.SOFT, if (tall) 3 else 1, true), LinearLayout.LayoutParams(if (tall) look.part(.7f) else -1, -2).apply { topMargin = look.px(if (tall) 6 else 3) })
            }
            missing.addView(box, if (tall) LayoutParams(look.part(.84f), -2, Gravity.CENTER) else LayoutParams(look.part(.9f), look.part(.44f), Gravity.CENTER_HORIZONTAL).apply { topMargin = look.part(.105f) })
        }
        fun foot(b: View) = missing.addView(b, LayoutParams(look.part(.8f), look.px(46), Gravity.CENTER_HORIZONTAL).apply { topMargin = look.part(.552f) })
        when (shows) {
            Shows.FIRST -> say(R.drawable.phone, "Open LectusPlay on your phone", "Your TV and favourites come over by themselves.")
            Shows.PHONE -> { say(R.drawable.phone, "Your phone does not answer", "Is it on and near?"); foot(look.wide(0, "Try again", "", Hue.GLASS, look.part(.8f)) { does.again() }) }
            Shows.TV -> { say(R.drawable.unplug, "${d?.name?.ifEmpty { "The TV" }} does not answer", if (d?.kind == "phone") "Open LectusPlay there." else "Open LectusPlay on the TV."); foot(look.wide(0, "Try again", "", Hue.GLASS, look.part(.8f)) { does.again() }) }
            else -> { say(R.drawable.tv, "Nothing is playing", d?.name ?: ""); s.resume?.let { r -> foot(look.wide(R.drawable.play, "Continue", r.title, Hue.PURPLE, look.part(.8f)) { does.goOn(r) }) } }
        }
    }

    /** The wrist is down: no colour and no surfaces, and nothing moves to another place. */
    fun dim(yes: Boolean) {
        for (k in keys + device) {
            val d = if (!yes) look.shape(if (k === go) Hue.PURPLE else Hue.GLASS, look.side.toFloat()) else GradientDrawable().apply { shape = GradientDrawable.OVAL; setStroke(look.px(1.5f).coerceAtLeast(1), 0x40FFFFFF) }
            if (k === device) look.inset(k, d, look.px(7)) else k.background = d
            k.imageAlpha = if (yes) 115 else 255
        }
        ringed.dimmed = yes; title.setTextColor(if (yes) 0xFFD5D0DE.toInt() else android.graphics.Color.WHITE); under.setTextColor(if (yes) 0xFF8D879B.toInt() else Hue.SOFT)
        fun grey(v: View) { if (v is android.view.ViewGroup) for (i in 0 until v.childCount) grey(v.getChildAt(i)) else if (v is ImageView) v.imageTintList = android.content.res.ColorStateList.valueOf(if (yes) 0xFF8D879B.toInt() else Hue.LILAC) }
        told = ""; if (yes) { grey(missing); for (i in 0 until missing.childCount) if (missing.getChildAt(i).isClickable) missing.getChildAt(i).visibility = View.INVISIBLE }
    }

    companion object { fun icon(kind: String?) = when (kind) { "phone" -> R.drawable.phone; "tv", null, "" -> R.drawable.tv; else -> R.drawable.cast } }
}
