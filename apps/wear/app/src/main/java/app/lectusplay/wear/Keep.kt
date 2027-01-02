package app.lectusplay.wear

import android.content.ComponentName
import android.content.Context
import android.os.Handler
import android.os.Looper
import androidx.wear.tiles.TileService
import androidx.wear.watchface.complications.datasource.ComplicationDataSourceUpdateRequester

/** The last state, kept on the watch, so that it knows what is on and the next match without the phone. */
object Keep {
    private val main = Handler(Looper.getMainLooper())
    /** The open app, which then asks: what the phone sends by itself may not know what plays on the TV. */
    var heard: (() -> Unit)? = null

    fun state(c: Context) = State.of(box(c).getString("state", null))

    fun take(c: Context, text: String, pushed: Boolean = false) {
        if (runCatching { org.json.JSONObject(text) }.isFailure) return
        val before = bells(state(c))
        box(c).edit().putString("state", text).apply()
        if (before != bells(state(c))) refresh(c)
        if (pushed) main.post { heard?.invoke() }
    }

    private fun bells(s: State) = s.bells.joinToString { "${it.id} ${it.title} ${it.on} ${it.from}" }
    private fun box(c: Context) = c.getSharedPreferences("watch", Context.MODE_PRIVATE)

    /** The tile and the watch face show the next reminder. */
    private fun refresh(c: Context) {
        runCatching { TileService.getUpdater(c).requestUpdate(NextTile::class.java) }
        runCatching { ComplicationDataSourceUpdateRequester.create(c, ComponentName(c, NextOnFace::class.java)).requestUpdateAll() }
    }
}
