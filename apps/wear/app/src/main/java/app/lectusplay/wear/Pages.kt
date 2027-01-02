package app.lectusplay.wear

import android.content.Context
import android.os.Bundle
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.View
import android.view.ViewConfiguration
import android.view.accessibility.AccessibilityNodeInfo
import android.view.animation.DecelerateInterpolator
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import kotlin.math.abs
import kotlin.math.min
import kotlin.math.sqrt

/** Two pages, one under the other: the remote, and what is on. The crown belongs to what is on the page, so a finger changes it. */
class Pages(c: Context, private val first: View, private val second: Rows, private val changed: (Int) -> Unit) : FrameLayout(c) {
    var page = 0; private set
    private val slop = ViewConfiguration.get(c).scaledTouchSlop
    private var x = 0f; private var y = 0f; private var drag = false; private var speed: VelocityTracker? = null

    init { addView(first); addView(second); second.visibility = INVISIBLE; isFocusable = false }

    override fun onLayout(ch: Boolean, l: Int, t: Int, r: Int, b: Int) { super.onLayout(ch, l, t, r, b); if (!drag) put(if (page == 0) 0f else -height.toFloat()) }
    private fun put(at: Float) { first.translationY = at; second.translationY = at + height }

    override fun onInterceptTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> { x = e.x; y = e.y; drag = false }
            MotionEvent.ACTION_MOVE -> {
                val d = e.y - y
                if (!drag && abs(d) > slop && abs(d) > abs(e.x - x) && (page == 0 && d < 0 || page == 1 && d > 0 && second.scrollY == 0)) begin(e)
            }
        }
        return drag
    }

    private fun begin(e: MotionEvent) { drag = true; y = e.y; speed = VelocityTracker.obtain(); first.visibility = VISIBLE; second.visibility = VISIBLE; parent?.requestDisallowInterceptTouchEvent(true) }

    override fun onTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> return true
            MotionEvent.ACTION_MOVE -> if (drag) { speed?.addMovement(e); put(((if (page == 0) 0f else -height.toFloat()) + e.y - y).coerceIn(-height.toFloat(), 0f)) } else onInterceptTouchEvent(e)
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> if (drag) {
                speed?.addMovement(e); speed?.computeCurrentVelocity(1000); val v = speed?.yVelocity ?: 0f; speed?.recycle(); speed = null; drag = false
                val at = first.translationY
                go(if (e.actionMasked == MotionEvent.ACTION_CANCEL) page else if (abs(v) > 400) (if (v < 0) 1 else 0) else if (-at > height / 2f) 1 else 0)
            }
        }
        return true
    }

    fun go(to: Int, now: Boolean = false) {
        val was = page; page = to; if (was == 0 && to == 1) second.scrollTo(0, 0)      // it always opens at its top
        first.visibility = VISIBLE; second.visibility = VISIBLE
        fun rest() { first.visibility = if (page == 0) VISIBLE else INVISIBLE; second.visibility = if (page == 1) VISIBLE else INVISIBLE }
        if (now || height == 0) { first.animate().cancel(); second.animate().cancel(); put(if (to == 0) 0f else -height.toFloat()); rest() }
        else for ((v, at) in listOf(first to (if (to == 0) 0f else -height.toFloat()), second to (if (to == 0) height.toFloat() else 0f))) v.animate().translationY(at).setDuration(220).setInterpolator(DecelerateInterpolator(2f)).withEndAction(::rest)
        if (was != to) changed(to)
    }

    // For those who do not see the screen.
    override fun onInitializeAccessibilityNodeInfo(i: AccessibilityNodeInfo) { super.onInitializeAccessibilityNodeInfo(i); i.isScrollable = true; i.addAction(if (page == 0) AccessibilityNodeInfo.AccessibilityAction.ACTION_SCROLL_FORWARD else AccessibilityNodeInfo.AccessibilityAction.ACTION_SCROLL_BACKWARD) }
    override fun performAccessibilityAction(a: Int, b: Bundle?): Boolean = when {
        a == AccessibilityNodeInfo.ACTION_SCROLL_FORWARD && page == 0 -> { go(1); true }
        a == AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD && page == 1 -> { go(0); true }
        else -> super.performAccessibilityAction(a, b)
    }
}

/** A list for a round screen: rows become smaller towards the top and the bottom, so that nothing is cut off at the sides. */
class Rows(private val look: Look, private val moved: (Rows) -> Unit) : ScrollView(look.c) {
    val rows = LinearLayout(look.c).apply { orientation = LinearLayout.VERTICAL }
    private var shown = ""

    init {
        isVerticalScrollBarEnabled = false; overScrollMode = OVER_SCROLL_NEVER; clipToPadding = false; isFocusable = false
        rows.setPadding(look.part(.075f), look.part(.155f), look.part(.075f), look.part(.28f)); rows.clipChildren = false; rows.clipToPadding = false; clipChildren = false
        addView(rows, LayoutParams(-1, -2))
    }

    /** Builds the rows anew, but only when [what] they show is something else, and stays at the same place. */
    fun show(what: String, build: () -> Unit) { if (what == shown) return; shown = what; val at = scrollY; rows.removeAllViews(); build(); post { scrollTo(0, at); fit() } }
    fun row(v: View, gap: Int = 5) { rows.addView(v, LinearLayout.LayoutParams(-1, v.layoutParams?.height ?: -2).apply { topMargin = if (rows.childCount == 0) 0 else look.px(gap) }) }
    fun head(words: String) = row(look.text(words, 16f, 700, middle = true).apply { isAccessibilityHeading = true; setPadding(0, 0, 0, look.px(3)) }, 14)

    /** One row: an icon or none, a title, what stands under it, and how far it is. */
    fun item(title: String, under: String, icon: Int = 0, last: Int = 0, here: Boolean = false, off: Boolean = false, part: Float = -1f, lines: Int = 2, press: () -> Unit) {
        val r = LinearLayout(look.c).apply {
            gravity = android.view.Gravity.CENTER_VERTICAL; minimumHeight = look.px(54); background = look.shape(if (here) Hue.HERE else Hue.CARD, look.px(20).toFloat())
            setPadding(look.px(14), look.px(8), look.px(13), look.px(8)); contentDescription = "$title, $under"; isSelected = here
            if (icon != 0) addView(look.icon(icon).apply { if (off) alpha = .5f }, LinearLayout.LayoutParams(look.px(20), look.px(20)).apply { rightMargin = look.px(8) })
            addView(LinearLayout(look.c).apply {
                orientation = LinearLayout.VERTICAL
                addView(look.text(title, 16f * look.inLists, 600, if (off) Hue.DIM else android.graphics.Color.WHITE, lines))
                if (under.isNotEmpty()) addView(look.text(under, 14f * look.inLists, 500, if (off) Hue.DIM else if (here) Hue.ON_HERE else Hue.SOFT))
                if (part >= 0) addView(Bar(look.c, part), LinearLayout.LayoutParams(-1, look.px(3)).apply { topMargin = look.px(5) })
            }, LinearLayout.LayoutParams(0, -2, 1f))
            if (last != 0) addView(look.icon(last), LinearLayout.LayoutParams(look.px(20), look.px(20)).apply { leftMargin = look.px(5) })
        }
        look.pressed(r, press); row(r)
    }

    /** A crown comes in many small steps and is followed at once, a bezel in large ones. */
    fun turn(by: Float) { if (abs(by) < look.px(30)) scrollBy(0, by.toInt()) else smoothScrollBy(0, by.toInt()) }
    override fun onLayout(ch: Boolean, l: Int, t: Int, r: Int, b: Int) { super.onLayout(ch, l, t, r, b); fit() }
    override fun onScrollChanged(l: Int, t: Int, ol: Int, ot: Int) { super.onScrollChanged(l, t, ol, ot); fit() }

    private fun fit() {
        val mid = height / 2f; if (mid == 0f) return
        for (i in 0 until rows.childCount) {
            val v = rows.getChildAt(i); val a = v.top - scrollY - mid; val b = a + v.height
            if (v !is LinearLayout) { v.alpha = ((mid - abs(a + b) / 2) / (mid * .3f)).coerceIn(0f, 1f); continue }
            // The end nearer to the middle stays where it is; the other one comes in until its round corners fit.
            val near = min(abs(a), abs(b)) * (if (a < 0 && b > 0) -1 else 1); var s = 1f
            repeat(4) { val far = near + v.height * s - look.px(14); s = ((if (far >= mid) 0f else if (far <= 0) mid else sqrt(mid * mid - far * far)) / (v.width / 2f)).coerceIn(.7f, 1f) }
            v.pivotX = v.width / 2f; v.pivotY = if (a + b > 0) 0f else v.height.toFloat(); v.scaleX = s; v.scaleY = s; v.alpha = (s - .7f) / .3f * .5f + .5f
        }
        moved(this)
    }
    val seenFrom get() = if (rows.height == 0) 0f else (scrollY.toFloat() / rows.height).coerceIn(0f, 1f)
    val seenTo get() = if (rows.height == 0) 1f else ((scrollY + height).toFloat() / rows.height).coerceIn(0f, 1f)
}
