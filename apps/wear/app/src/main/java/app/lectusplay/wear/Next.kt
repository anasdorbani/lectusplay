package app.lectusplay.wear

import android.app.PendingIntent
import android.content.Context
import android.graphics.drawable.Icon
import androidx.concurrent.futures.CallbackToFutureAdapter
import androidx.wear.protolayout.ActionBuilders
import androidx.wear.protolayout.ColorBuilders.argb
import androidx.wear.protolayout.DimensionBuilders.dp
import androidx.wear.protolayout.DimensionBuilders.expand
import androidx.wear.protolayout.DimensionBuilders.sp
import androidx.wear.protolayout.DimensionBuilders.wrap
import androidx.wear.protolayout.LayoutElementBuilders
import androidx.wear.protolayout.ModifiersBuilders
import androidx.wear.protolayout.ResourceBuilders
import androidx.wear.protolayout.TimelineBuilders
import androidx.wear.tiles.RequestBuilders
import androidx.wear.tiles.TileBuilders
import androidx.wear.tiles.TileService
import androidx.wear.watchface.complications.data.ComplicationData
import androidx.wear.watchface.complications.data.ComplicationType
import androidx.wear.watchface.complications.data.LongTextComplicationData
import androidx.wear.watchface.complications.data.MonochromaticImage
import androidx.wear.watchface.complications.data.NoDataComplicationData
import androidx.wear.watchface.complications.data.PlainComplicationText
import androidx.wear.watchface.complications.data.ShortTextComplicationData
import androidx.wear.watchface.complications.datasource.ComplicationDataSourceService
import androidx.wear.watchface.complications.datasource.ComplicationDataTimeline
import androidx.wear.watchface.complications.datasource.ComplicationRequest
import androidx.wear.watchface.complications.datasource.TimeInterval
import androidx.wear.watchface.complications.datasource.TimelineEntry
import com.google.common.util.concurrent.ListenableFuture
import java.time.Instant

/** The next reminder at each time from now on: when it begins to be the next, when that ends, and the reminder, or none after the last. Worked out once, so the watch changes it without waking anything. */
internal fun turns(s: State, now: Long): List<Triple<Long, Long, State.Bell?>> {
    val out = ArrayList<Triple<Long, Long, State.Bell?>>(); var from = now
    for (b in s.coming(now).take(8)) { val to = b.from + State.LATE; if (to > from) { out += Triple(from, to, b); from = to } }
    return out + Triple(from, Long.MAX_VALUE, null)
}

/** A tile: the next match that somebody wants to be reminded of. A tap opens it, with the button for the TV. */
class NextTile : TileService() {
    override fun onTileRequest(r: RequestBuilders.TileRequest): ListenableFuture<TileBuilders.Tile> = done(tile(this, Keep.state(this), clock()))
    override fun onTileResourcesRequest(r: RequestBuilders.ResourcesRequest): ListenableFuture<ResourceBuilders.Resources> = done(ResourceBuilders.Resources.Builder().setVersion("1")
        .addIdToImageMapping("bell", ResourceBuilders.ImageResource.Builder().setAndroidResourceByResId(ResourceBuilders.AndroidImageResourceByResId.Builder().setResourceId(R.drawable.bell).build()).build()).build())

    private fun <T : Any> done(v: T): ListenableFuture<T> = CallbackToFutureAdapter.getFuture { it.set(v); "tile" }

    companion object {
        fun tile(c: Context, s: State, now: Long): TileBuilders.Tile {
            val line = TimelineBuilders.Timeline.Builder()
            for ((from, to, b) in turns(s, now)) line.addTimelineEntry(TimelineBuilders.TimelineEntry.Builder().setLayout(LayoutElementBuilders.Layout.Builder().setRoot(page(c, b, from)).build())
                .setValidity(TimelineBuilders.TimeInterval.Builder().setStartMillis(from).setEndMillis(to).build()).build())
            return TileBuilders.Tile.Builder().setResourcesVersion("1").setTileTimeline(line.build()).build()
        }

        fun page(c: Context, b: State.Bell?, now: Long): LayoutElementBuilders.LayoutElement {
            fun text(s: String, size: Float, weight: Int, color: Int, lines: Int = 1) = LayoutElementBuilders.Text.Builder().setText(s).setMaxLines(lines).setOverflow(LayoutElementBuilders.TEXT_OVERFLOW_ELLIPSIZE_END)
                .setMultilineAlignment(LayoutElementBuilders.TEXT_ALIGN_CENTER).setFontStyle(LayoutElementBuilders.FontStyle.Builder().setSize(sp(size)).setWeight(weight).setColor(argb(color)).build()).build()
            fun gap(h: Float) = LayoutElementBuilders.Spacer.Builder().setHeight(dp(h)).build()
            val bold = LayoutElementBuilders.FONT_WEIGHT_BOLD; val medium = LayoutElementBuilders.FONT_WEIGHT_MEDIUM
            val open = ModifiersBuilders.Clickable.Builder().setId("open").setOnClick(ActionBuilders.LaunchAction.Builder().setAndroidActivity(ActionBuilders.AndroidActivity.Builder().setPackageName(c.packageName).setClassName(Main::class.java.name)
                .apply { if (b != null) addKeyToExtraMapping(Main.BELL, ActionBuilders.stringExtra(b.id)) }.build()).build()).build()
            val col = LayoutElementBuilders.Column.Builder().setWidth(expand()).setHeight(wrap()).setHorizontalAlignment(LayoutElementBuilders.HORIZONTAL_ALIGN_CENTER)
                .addContent(LayoutElementBuilders.Image.Builder().setResourceId("bell").setWidth(dp(26f)).setHeight(dp(26f)).setColorFilter(LayoutElementBuilders.ColorFilter.Builder().setTint(argb(Hue.LILAC)).build()).build()).addContent(gap(4f))
            if (b == null) col.addContent(text("No reminders", 18f, bold, -1)).addContent(gap(4f)).addContent(text("Set one at a match on your phone.", 14f, medium, Hue.SOFT, 3))
            else {
                val d = Look.day(b.from, now)
                col.addContent(text(listOf(d, Look.clock(c, b.from)).filter { it.isNotEmpty() }.joinToString(" "), 16f, medium, Hue.LILAC)).addContent(gap(2f)).addContent(text(b.title, 19f, bold, -1, 2))
                if (b.on.isNotEmpty()) col.addContent(gap(2f)).addContent(text(b.on, 14f, medium, Hue.SOFT))
                col.addContent(gap(8f)).addContent(LayoutElementBuilders.Box.Builder().setWidth(dp(96f)).setHeight(dp(48f)).setModifiers(ModifiersBuilders.Modifiers.Builder()
                    .setBackground(ModifiersBuilders.Background.Builder().setColor(argb(Hue.PURPLE)).setCorner(ModifiersBuilders.Corner.Builder().setRadius(dp(24f)).build()).build()).build()).addContent(text("Watch", 16f, medium, -1)).build())
            }
            return LayoutElementBuilders.Box.Builder().setWidth(expand()).setHeight(expand()).setModifiers(ModifiersBuilders.Modifiers.Builder().setClickable(open)
                .setPadding(ModifiersBuilders.Padding.Builder().setStart(dp(24f)).setEnd(dp(24f)).build()).build()).addContent(col.build()).build()
        }
    }
}

/** The next reminder on the watch face: its time in a small place, who plays as well in a wide one. */
class NextOnFace : ComplicationDataSourceService() {
    override fun onComplicationRequest(r: ComplicationRequest, l: ComplicationRequestListener) {
        val now = clock(); val all = turns(Keep.state(this), now)
        l.onComplicationDataTimeline(ComplicationDataTimeline(data(this, r.complicationType, all.last().third, now) ?: NoDataComplicationData(),
            all.filter { it.third != null }.mapNotNull { (from, to, b) -> data(this, r.complicationType, b, from)?.let { TimelineEntry(TimeInterval(Instant.ofEpochMilli(from), Instant.ofEpochMilli(to)), it) } }))
    }

    /** What the watch shows while somebody chooses. The match is invented. */
    override fun getPreviewData(type: ComplicationType): ComplicationData? = data(this, type, State.Bell(org.json.JSONObject().put("title", "Lakeside v Eastferry").put("on", "Pitch One").put("from", java.util.Calendar.getInstance().apply { set(java.util.Calendar.HOUR_OF_DAY, 21); set(java.util.Calendar.MINUTE, 15) }.timeInMillis)), clock())

    companion object {
        fun data(c: Context, type: ComplicationType, b: State.Bell?, now: Long): ComplicationData? {
            fun words(s: String) = PlainComplicationText.Builder(s).build()
            val bell = MonochromaticImage.Builder(Icon.createWithResource(c, R.drawable.bell)).build()
            val tap = PendingIntent.getActivity(c, b?.id?.hashCode() ?: 0, Main.to(c, b?.id?.ifEmpty { null }), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            val time = b?.let { Look.clock(c, it.from) } ?: ""; val day = b?.let { Look.day(it.from, now) } ?: ""
            return when (type) {
                ComplicationType.SHORT_TEXT -> ShortTextComplicationData.Builder(words(if (b == null) "None" else time), words(if (b == null) "No reminders" else "${b.title}, $day $time")).setMonochromaticImage(bell).apply { if (day.isNotEmpty()) setTitle(words(day)) }.setTapAction(tap).build()
                ComplicationType.LONG_TEXT -> LongTextComplicationData.Builder(words(b?.title ?: "No reminders"), words(if (b == null) "No reminders" else "${b.title}, $day $time ${b.on}")).setMonochromaticImage(bell)
                    .apply { if (b != null) setTitle(words(listOf(day, time, b.on).filter { it.isNotEmpty() }.joinToString(" "))) }.setTapAction(tap).build()
                else -> null
            }
        }
    }
}
