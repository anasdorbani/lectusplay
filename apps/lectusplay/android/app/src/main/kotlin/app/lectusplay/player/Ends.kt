package app.lectusplay.player

import android.net.Uri
import androidx.media3.common.ParserException
import androidx.media3.common.util.UnstableApi
import androidx.media3.extractor.Extractor
import androidx.media3.extractor.ExtractorInput
import androidx.media3.extractor.ExtractorsFactory
import androidx.media3.extractor.ForwardingExtractor
import androidx.media3.extractor.ForwardingExtractorsFactory
import androidx.media3.extractor.PositionHolder
import java.io.EOFException
import java.io.IOException

/** Some films have a few stray bytes behind their end, or were cut in their last piece. Media3 calls that an error, and the whole film would not play. */
@UnstableApi
class Ends(f: ExtractorsFactory) : ForwardingExtractorsFactory(f) {
    override fun createExtractors() = super.createExtractors().over()
    override fun createExtractors(uri: Uri, headers: Map<String, List<String>>) = super.createExtractors(uri, headers).over()
    private fun Array<Extractor>.over() = Array<Extractor>(size) { End(this[it]) }

    class End(from: Extractor) : ForwardingExtractor(from) {
        override fun read(input: ExtractorInput, place: PositionHolder): Int = try { super.read(input, place) } catch (e: IOException) {
            if ((e is EOFException || e is ParserException) && input.length - input.position in 0..NEAR) Extractor.RESULT_END_OF_INPUT else throw e
        }
    }

    companion object { const val NEAR = 1L shl 20 }
}
