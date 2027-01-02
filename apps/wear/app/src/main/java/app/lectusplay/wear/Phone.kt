package app.lectusplay.wear

import android.content.Context
import android.os.Handler
import android.os.Looper
import com.google.android.gms.wearable.CapabilityClient
import com.google.android.gms.wearable.DataEvent
import com.google.android.gms.wearable.DataEventBuffer
import com.google.android.gms.wearable.Wearable
import com.google.android.gms.wearable.WearableListenerService
import org.json.JSONObject

/** What came back: [near] is false when the phone was not reached at all. */
class Answer(val ok: Boolean, val said: String, val state: String?, val near: Boolean = true)

/** Asks the phone, which asks the TV. The tests put a pretend one in its place. */
interface Phone {
    fun ask(what: JSONObject, then: (Answer) -> Unit)
    /** The newest state that the phone left, also while it is away. */
    fun left(then: (String) -> Unit) {}

    companion object { var make: (Context) -> Phone = { Nearby(it.applicationContext) } }
}

private class Nearby(private val c: Context) : Phone {
    private val main = Handler(Looper.getMainLooper())
    private var node: String? = null

    override fun ask(what: JSONObject, then: (Answer) -> Unit) {
        var open = true
        fun end(a: Answer) { if (open) { open = false; then(a) } }
        val away = Answer(false, "", null, false)
        main.postDelayed({ node = null; end(away) }, 15000)
        fun send(to: String) {
            Wearable.getMessageClient(c).sendRequest(to, "/lectusplay/do", what.toString().toByteArray()).addOnCompleteListener { t ->
                val o = if (t.isSuccessful) runCatching { JSONObject(String(t.result)) }.getOrNull() else null
                if (o == null) node = null
                end(if (o == null) away else Answer(o.optBoolean("ok"), o.optString("said"), o.optJSONObject("state")?.toString()))
            }
        }
        node?.let { return send(it) }
        runCatching {
            Wearable.getCapabilityClient(c).getCapability("lectusplay_phone", CapabilityClient.FILTER_REACHABLE).addOnCompleteListener { t ->
                val to = if (t.isSuccessful) t.result.nodes.let { n -> n.firstOrNull { it.isNearby } ?: n.firstOrNull() } else null
                if (to == null) end(away) else { node = to.id; send(to.id) }
            }
        }.onFailure { end(away) }
    }

    override fun left(then: (String) -> Unit) {
        runCatching {
            Wearable.getDataClient(c).dataItems.addOnSuccessListener { all ->
                try { all.firstOrNull { it.uri.path == "/lectusplay/state" }?.data?.let { then(String(it)) } } finally { all.release() }
            }
        }
    }
}

/** Google Play services wake this when the phone sent something. */
class Hears : WearableListenerService() {
    override fun onDataChanged(all: DataEventBuffer) {
        for (e in all) if (e.type == DataEvent.TYPE_CHANGED && e.dataItem.uri.path == "/lectusplay/state") e.dataItem.data?.let { Keep.take(this, String(it), true) }
    }
}
