package app.lectusplay.player

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import com.google.android.gms.tasks.Task
import com.google.android.gms.tasks.TaskCompletionSource
import com.google.android.gms.wearable.PutDataRequest
import com.google.android.gms.wearable.Wearable
import com.google.android.gms.wearable.WearableListenerService
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodChannel
import org.json.JSONObject
import java.security.KeyStore
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** The phone's side of the watch with Wear OS: docs/watch.md. What it answers is in WatchDesk. A phone without Google Play services only keeps what it is told. */
object Watch {
    private val line = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())
    @Volatile private var dart: MethodChannel? = null
    private var desk: WatchDesk? = null
    private var sent: String? = null

    fun listen(c: Context, m: BinaryMessenger): MethodChannel {
        val app = c.applicationContext; val kept = Kept(app)
        return MethodChannel(m, "lectusplay/watch").also { dart = it }.apply {
            setMethodCallHandler { call, r ->
                when (call.method) {
                    "state" -> { val s = call.arguments as? String; line.execute { runCatching { if (s != null) { kept.state = s; send(app, s) } } }; r.success(null) }
                    "link" -> {
                        val a = call.arguments as? Map<*, *>
                        val l = a?.let { WatchLink("${it["host"]}", (it["port"] as? Number)?.toInt() ?: 8090, "${it["pass"] ?: ""}", "${it["name"] ?: ""}") }
                        line.execute { runCatching { kept.link = l } }; r.success(null)
                    }
                    else -> r.notImplemented()
                }
            }
        }
    }

    /** The app closes. From now on the watch is answered without it. */
    fun free(mine: MethodChannel?) { mine?.setMethodCallHandler(null); if (dart === mine) dart = null }

    private fun send(app: Context, state: String) {
        if (WatchDesk.same(sent, state) || !google(app)) return
        val p = PutDataRequest.create("/lectusplay/state").setData(WatchDesk.fit(state, System.currentTimeMillis()).toByteArray()).setUrgent()
        Wearable.getDataClient(app).putDataItem(p)                // it fails on a phone that had never anything to do with a watch, and that is fine
        sent = state
    }

    private fun google(app: Context) = runCatching { GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(app) == ConnectionResult.SUCCESS }.getOrDefault(false)

    internal fun answer(c: Context, ask: String): Task<ByteArray> {
        val done = TaskCompletionSource<ByteArray>()
        line.execute {
            try {
                val d = desk ?: WatchDesk(Kept(c.applicationContext)).also { desk = it }
                done.setResult(d.answer(ask, ::open).toByteArray())
            } catch (e: Exception) { done.setException(e) }
        }
        return done.task
    }

    /** Asks lib/watch.dart, when the app is open. */
    private fun open(ask: String): String? {
        val to = dart ?: return null; val back = CountDownLatch(1); var said: String? = null
        main.post {
            to.invokeMethod("do", ask, object : MethodChannel.Result {
                override fun success(o: Any?) { said = o as? String; back.countDown() }
                override fun error(code: String, words: String?, more: Any?) = back.countDown()
                override fun notImplemented() = back.countDown()
            })
        }
        back.await(8, TimeUnit.SECONDS)
        return said
    }

    /** The state is no secret of the TV and lies in the app's own folder; the way to the TV is locked with a key that never leaves the phone's Keystore. */
    private class Kept(c: Context) : WatchKept {
        private val p = c.getSharedPreferences("watch", Context.MODE_PRIVATE)
        override var state: String?
            get() = p.getString("state", null)
            set(v) { p.edit().putString("state", v).apply() }
        override var link: WatchLink?
            get() = runCatching {
                val b = Base64.decode(p.getString("link", null) ?: return null, Base64.NO_WRAP)
                val o = JSONObject(String(Cipher.getInstance(HOW).apply { init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, b, 0, 12)) }.doFinal(b, 12, b.size - 12)))
                WatchLink(o.getString("host"), o.getInt("port"), o.getString("pass"), o.getString("name"))
            }.getOrNull()
            set(v) {
                if (v == null || !v.sound) { p.edit().remove("link").commit(); runCatching { store().deleteEntry(NAME) }; return }
                val c = Cipher.getInstance(HOW).apply { init(Cipher.ENCRYPT_MODE, key()) }
                val b = c.iv + c.doFinal(JSONObject().put("host", v.host).put("port", v.port).put("pass", v.pass).put("name", v.name).toString().toByteArray())
                p.edit().putString("link", Base64.encodeToString(b, Base64.NO_WRAP)).commit()
            }

        private fun store() = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        private fun key(): SecretKey = store().getKey(NAME, null) as? SecretKey ?: KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply {
            init(KeyGenParameterSpec.Builder(NAME, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT).setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build())
        }.generateKey()
        private companion object { const val NAME = "lectusplay-watch"; const val HOW = "AES/GCM/NoPadding" }
    }
}

/** Google Play services wake this when the watch asks, also while the app is closed. Without them nobody ever starts it. */
class WatchCalls : WearableListenerService() {
    override fun onRequest(node: String, path: String, data: ByteArray): Task<ByteArray>? = if (path == "/lectusplay/do") Watch.answer(this, String(data)) else null
}
