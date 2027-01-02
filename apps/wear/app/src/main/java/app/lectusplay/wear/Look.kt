package app.lectusplay.wear

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.InsetDrawable
import android.graphics.drawable.RippleDrawable
import android.text.TextUtils
import android.util.TypedValue
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale
import kotlin.math.PI
import kotlin.math.min

/** LectusPlay's colours, as in apps/lectusplay/lib/look.dart: true black, white and one purple. */
object Hue {
    const val PURPLE = 0xFF7C3AED.toInt(); const val LILAC = 0xFFC4A5FF.toInt(); const val SOFT = 0xFFC9C3D6.toInt(); const val DIM = 0xFFA39CB3.toInt()
    const val CARD = 0xFF1F1A28.toInt(); const val HERE = 0xFF4A2390.toInt(); const val ON_HERE = 0xFFE3D5FF.toInt(); const val GLASS = 0xFF26242B.toInt(); const val REST = 0x38FFFFFF
}

/** Sizes follow the round screen: [u] is 1 on a watch of 208 dp. */
class Look(val c: Context) {
    private val m = c.resources.displayMetrics
    val side = min(m.widthPixels, m.heightPixels)
    val u = (side / m.density / 208f).coerceIn(.9f, 1.15f)
    /** Somebody who wants larger letters gets them: a little on the pages that have to fit, all of it in the lists. */
    private val wanted = c.resources.configuration.fontScale; private val larger = wanted.coerceIn(1f, 1.1f); val inLists = wanted.coerceIn(1f, 1.24f) / larger
    private val faces = intArrayOf(R.font.w500, R.font.w600, R.font.w700).map { c.resources.getFont(it) }
    fun face(weight: Int): Typeface = faces[(weight - 500) / 100]
    fun px(dp: Float) = (dp * u * m.density).toInt()
    fun px(dp: Int) = px(dp.toFloat())
    /** Of the height or width of the screen. */
    fun part(p: Float) = (side * p).toInt()
    fun size(v: Float) = v * u * larger * m.density

    fun text(words: String, size: Float, weight: Int = 500, color: Int = Color.WHITE, lines: Int = 1, middle: Boolean = false) = TextView(c).apply {
        text = words; typeface = face(weight); setTextColor(color); setTextSize(TypedValue.COMPLEX_UNIT_PX, size(size)); includeFontPadding = false
        maxLines = lines; ellipsize = TextUtils.TruncateAt.END; setLineSpacing(0f, .94f); if (middle) { gravity = Gravity.CENTER_HORIZONTAL; breakStrategy = android.text.Layout.BREAK_STRATEGY_BALANCED }
    }
    fun icon(id: Int, color: Int = Color.WHITE) = ImageView(c).apply { setImageResource(id); imageTintList = ColorStateList.valueOf(color); importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO }

    fun shape(color: Int, round: Float): RippleDrawable {
        val s = GradientDrawable().apply { setColor(color); cornerRadius = round }
        return RippleDrawable(ColorStateList.valueOf(0x40FFFFFF), s, null)
    }

    /** A round key with only an icon. What is said aloud is [name]. */
    fun key(id: Int, name: String, size: Int, glyph: Int, color: Int, press: () -> Unit) = ImageView(c).apply {
        setImageResource(id); contentDescription = name; background = shape(color, size / 2f); val p = (size - glyph) / 2; setPadding(p, p, p, p)
        layoutParams = ViewGroup.LayoutParams(size, size); pressed(this, press)
    }

    /** A smaller key with room around it, so that a finger still finds it. */
    fun small(id: Int, name: String, size: Int, room: Int, glyph: Int, press: () -> Unit) = key(id, name, size + 2 * room, glyph, 0, press).also { inset(it, shape(Hue.GLASS, size / 2f), room) }
    /** A background with its own room would take the place of the key's. */
    fun inset(v: View, d: android.graphics.drawable.Drawable, room: Int) { val p = v.paddingLeft; v.background = InsetDrawable(d, room); v.setPadding(p, p, p, p) }

    /** One line that has to be seen whole becomes a little smaller before it is cut. */
    fun whole(v: TextView, size: Float, width: Int) { var s = size(size); val p = android.text.TextPaint(v.paint); do { p.textSize = s; s *= .96f } while (p.measureText(v.text.toString()) > width && s > size(size) * .68f); v.setTextSize(TypedValue.COMPLEX_UNIT_PX, p.textSize) }

    /** The wide button at the foot of a page. */
    fun wide(id: Int, words: String, under: String, color: Int, width: Int, press: () -> Unit) = LinearLayout(c).apply {
        gravity = Gravity.CENTER; background = shape(color, px(26).toFloat()); setPadding(px(8), 0, px(10), 0); contentDescription = if (under.isEmpty()) words else "$words $under"
        if (id != 0) addView(icon(id), LinearLayout.LayoutParams(px(20), px(20)).apply { rightMargin = px(7) })
        addView(LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            addView(text(words, 16f, 600).also { whole(it, 16f, width - px(24) - if (id == 0) 0 else px(29)) })
            if (under.isNotEmpty()) addView(text(under, 13f, 500, Hue.ON_HERE))
        }, LinearLayout.LayoutParams(-2, -2, 0f).apply { weight = 0f })
        pressed(this, press)
    }

    fun pressed(v: View, press: () -> Unit) {
        v.isClickable = true; v.isFocusable = true
        v.setOnClickListener { it.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP); press() }
    }

    companion object {
        fun clock(c: Context, t: Long): String = android.text.format.DateFormat.getTimeFormat(c).format(Date(t))
        /** 21:15, or the day as well when it is not today. */
        fun day(t: Long, now: Long): String {
            val a = Calendar.getInstance().apply { timeInMillis = t }; val b = Calendar.getInstance().apply { timeInMillis = now }
            if (a[Calendar.YEAR] == b[Calendar.YEAR] && a[Calendar.DAY_OF_YEAR] == b[Calendar.DAY_OF_YEAR]) return ""
            return SimpleDateFormat(if (t - now < 6 * 86_400_000L) "EEE" else "d MMM", Locale.ENGLISH).format(Date(t))
        }
        fun left(seconds: Long): String { val m = ((seconds + 59) / 60).coerceAtLeast(1); return if (m < 60) "$m min left" else if (m % 60 == 0L) "${m / 60} h left" else "${m / 60} h ${m % 60} min left" }
    }
}

/** A thin line that fills: how far a programme is. */
class Bar(c: Context, var part: Float, private val rest: Int = Hue.REST) : View(c) {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG)
    override fun onDraw(k: Canvas) {
        val r = height / 2f
        p.color = rest; k.drawRoundRect(0f, 0f, width.toFloat(), height.toFloat(), r, r, p)
        p.color = Color.WHITE; if (part > 0) k.drawRoundRect(0f, 0f, (width * part.coerceIn(0f, 1f)).coerceAtLeast(height.toFloat()), height.toFloat(), r, r, p)
    }
}

/** What is drawn along the round edge: the clock on top, and on the right the page, the place in a list, or the volume while it is turned. */
class Edge(private val look: Look) : View(look.c) {
    enum class Side { NONE, FIRST, SECOND, LIST, LOUDER, QUIETER }
    var time = ""; set(v) { if (field != v) { field = v; invalidate() } }
    var side = Side.NONE; set(v) { if (field != v) { field = v; invalidate() } }
    /** Of a list: where the seen part begins and ends, from 0 to 1. */
    var from = 0f; var to = 1f
    var dimmed = false; set(v) { field = v; invalidate() }
    /** Over a list the clock goes up and away with it. */
    var clockAway = 0f; set(v) { if (field != v) { field = v; invalidate() } }
    private val words = Paint(Paint.ANTI_ALIAS_FLAG).apply { typeface = look.face(600); textAlign = Paint.Align.CENTER }
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND }
    private val path = Path(); private val box = RectF()
    init { importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO; isClickable = false }

    override fun onDraw(k: Canvas) {
        val w = width.toFloat(); val mid = w / 2
        words.textSize = look.px(13.5f).toFloat(); words.color = if (dimmed) 0xFFB9B4C4.toInt() else Color.WHITE
        val inset = look.px(16).toFloat()
        if (clockAway < 1) {
            path.reset(); box.set(inset, inset, w - inset, w - inset); path.addArc(box, 180f, 180f)
            k.save(); k.translate(0f, -clockAway * look.px(30)); k.drawTextOnPath(time, path, 0f, 0f, words); k.restore()
        }
        if (dimmed) return
        val r = look.px(5).toFloat(); box.set(r, r, w - r, w - r); line.strokeWidth = look.px(5).toFloat()
        fun arc(a: Float, sweep: Float, color: Int) { line.color = color; k.drawArc(box, a, sweep.coerceAtLeast(.6f), false, line) }
        val dot = (look.px(8) / (2 * PI * (mid - r)) * 360).toFloat()
        when (side) {
            Side.NONE -> {}
            Side.FIRST -> { arc(-dot * 1.2f, dot, Color.WHITE); arc(dot * 1.1f, 0f, 0x66FFFFFF) }
            Side.SECOND -> { arc(-dot * 1.1f, 0f, 0x66FFFFFF); arc(dot * .2f, dot, Color.WHITE) }
            Side.LIST -> { arc(-20f, 40f, Hue.REST); arc(-20 + 40 * from, 40 * (to - from), Color.WHITE) }
            // The TV does not tell how loud it is, so this only shows the way it goes.
            Side.LOUDER, Side.QUIETER -> { arc(-32f, 64f, Hue.REST); if (side == Side.LOUDER) arc(-32f, 30f, Color.WHITE) else arc(2f, 30f, Color.WHITE) }
        }
    }
}

/** The large key of the remote, with how far the film or the programme is around it. */
class Ring(look: Look, private val thick: Float) : FrameLayout(look.c) {
    var part = -1f; set(v) { field = v; invalidate() }
    var dimmed = false; set(v) { field = v; invalidate() }
    private val p = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = thick; strokeCap = Paint.Cap.ROUND }
    private val box = RectF()
    init { setWillNotDraw(false) }
    override fun onDraw(k: Canvas) {
        if (part < 0) return
        box.set(thick / 2, thick / 2, width - thick / 2, height - thick / 2)
        p.color = if (dimmed) 0x22FFFFFF else Hue.REST; k.drawOval(box, p)
        p.color = if (dimmed) 0xFF9A94A8.toInt() else Color.WHITE; k.drawArc(box, -90f, 360 * part.coerceIn(.005f, 1f), false, p)
    }
}

/** The two sides of a match: letters and colours, no badges. */
class Duel(private val look: Look, private val bell: State.Bell) : View(look.c) {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG); private val shield = Path()
    private fun color(s: String, or: Int) = runCatching { Color.parseColor(s) }.getOrDefault(or)
    override fun onDraw(k: Canvas) {
        val w = width.toFloat(); val h = height.toFloat()
        p.style = Paint.Style.FILL; p.shader = android.graphics.LinearGradient(0f, 0f, w, h, intArrayOf(color(bell.oneColor, Hue.PURPLE), color(bell.twoColor, Hue.HERE)), floatArrayOf(.3f, .7f), android.graphics.Shader.TileMode.CLAMP)
        k.drawRoundRect(0f, 0f, w, h, h * .36f, h * .36f, p); p.shader = null
        for ((i, s) in listOf(bell.one, bell.two).withIndex()) if (s.isNotEmpty()) {
            val e = h * .78f / 44; k.save(); k.translate(w * (if (i == 0) .29f else .71f) - 19 * e, h * .11f); k.scale(e, e)
            shield.reset(); shield.moveTo(1f, 4f); shield.quadTo(19f, -1f, 37f, 4f); shield.lineTo(37f, 23f); shield.cubicTo(37f, 34f, 27f, 39f, 19f, 43f); shield.cubicTo(11f, 39f, 1f, 34f, 1f, 23f); shield.close()
            p.style = Paint.Style.FILL; p.color = 0x33FFFFFF; k.drawPath(shield, p); p.style = Paint.Style.STROKE; p.strokeWidth = 1.5f; p.color = Color.WHITE; k.drawPath(shield, p)
            p.style = Paint.Style.FILL; p.typeface = look.face(700); p.textSize = if (s.length > 2) 12.5f else 15f; p.textAlign = Paint.Align.CENTER; k.drawText(s.take(3), 19f, 26f, p); k.restore()
        }
    }
}
