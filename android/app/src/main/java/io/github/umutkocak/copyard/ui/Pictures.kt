package io.github.umutkocak.copyard.ui

import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Native
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Small pictures and icons that were drawn a moment ago. */
private val cache = object : LruCache<Long, ImageBitmap>(24 shl 20) {
    override fun sizeOf(key: Long, value: ImageBitmap) = value.width * value.height * 4
}

private fun keyOf(what: Int, id: Long) = id * 4 + what

fun forgetPictures() = cache.evictAll()

@Composable
private fun picture(what: Int, id: Long): ImageBitmap? {
    val key = keyOf(what, id)
    val picture by produceState(cache.get(key), key) {
        if (value == null) {
            value = decode(what, id)?.also { if (what != Native.PICTURE) cache.put(key, it) }
        }
    }
    return picture
}

private suspend fun decode(what: Int, id: Long): ImageBitmap? {
    val bytes = Clips.bytes(what, id) ?: return null
    return withContext(Dispatchers.Default) { BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.asImageBitmap() }
}

@Composable
fun thumbnail(clip: Long): ImageBitmap? = picture(Native.THUMBNAIL, clip)

/** The whole picture, for which the small one stands in until it is there. */
@Composable
fun wholePicture(clip: Long): ImageBitmap? = picture(Native.PICTURE, clip) ?: thumbnail(clip)

@Composable
fun appIcon(app: Long?): ImageBitmap? = if (app == null) null else picture(Native.ICON, app)
