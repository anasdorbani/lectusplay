package app.lectusplay.player

import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.HttpDataSource
import androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy
import androidx.media3.exoplayer.upstream.LoadErrorHandlingPolicy
import java.net.URI

/** What went wrong: the answer of the service, 0 without one, 204 when it said yes and sent nothing, and whether the film came but can't be shown here. */
data class Trouble(val code: Int, val strange: Boolean) {
    companion object {
        @OptIn(UnstableApi::class)
        fun of(e: PlaybackException, came: Boolean = true): Trouble {
            val code = generateSequence<Throwable>(e) { it.cause }.take(10).filterIsInstance<HttpDataSource.InvalidResponseCodeException>().firstOrNull()?.responseCode ?: 0
            val strange = code == 0 && e.errorCode in 3000..4999
            return if (strange && !came) Trouble(204, false) else Trouble(code, strange)
        }
    }
}

/** A cut is tried once more at once. An answer of the service is not: lib/engines/steady.dart knows how long to wait. */
@UnstableApi
object Patience : DefaultLoadErrorHandlingPolicy(1) {
    override fun getRetryDelayMsFor(info: LoadErrorHandlingPolicy.LoadErrorInfo) = if (info.exception is HttpDataSource.InvalidResponseCodeException) C.TIME_UNSET else super.getRetryDelayMsFor(info)
}

/** The kind of list an address leads to, or null for a film or a plain stream. */
fun listKind(url: String): String? {
    val path = (runCatching { URI(url).path }.getOrNull() ?: url.substringBefore('?')).orEmpty().lowercase()
    return when {
        path.endsWith(".m3u8") || url.contains("m3u8", true) -> MimeTypes.APPLICATION_M3U8
        path.endsWith(".mpd") -> MimeTypes.APPLICATION_MPD
        else -> null
    }
}
