package app.lectusplay.player

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodChannel
import kotlin.concurrent.thread

/** One file for the backup, in the phone or in an app such as Google Drive (lib/auto_backup.dart). Android keeps the way to it after the person chose it once. */
object Keeping {
    const val ASKED = 7311
    private const val BOTH = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
    private var waits: MethodChannel.Result? = null

    fun listen(a: Activity, m: BinaryMessenger) = MethodChannel(m, "lectusplay/keep").setMethodCallHandler { c, r ->
        val uri = c.argument0("uri")?.let(Uri::parse)
        when (c.method) {
            "choose" -> {
                waits?.success(null)
                waits = r
                val i = Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("application/octet-stream").putExtra(Intent.EXTRA_TITLE, c.arguments as String)
                try { a.startActivityForResult(i, ASKED) } catch (e: Exception) { waits = null; r.error("keep", e.message, null) }
            }
            "write" -> away(r) { a.contentResolver.openOutputStream(uri!!, "wt")!!.use { it.write(c.argument<ByteArray>("bytes")!!) } }
            "read" -> away(r) { a.contentResolver.openInputStream(uri!!)!!.use { it.readBytes() } }
            else -> r.notImplemented()
        }
    }

    private fun io.flutter.plugin.common.MethodCall.argument0(k: String) = (arguments as? Map<*, *>)?.get(k) as? String

    private fun away(r: MethodChannel.Result, does: () -> Any?) {
        thread {
            val out = runCatching(does)
            Handler(Looper.getMainLooper()).post { out.fold({ r.success(it as? ByteArray) }, { r.error("keep", it.message, null) }) }
        }
    }

    fun chosen(a: Activity, ok: Boolean, uri: Uri?) {
        val r = waits ?: return
        waits = null
        if (!ok || uri == null) return r.success(null)
        try {
            a.contentResolver.takePersistableUriPermission(uri, BOTH)
            val name = a.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null }
            r.success(mapOf("uri" to uri.toString(), "name" to (name ?: "the file")))
        } catch (e: Exception) { r.error("keep", e.message, null) }
    }
}
