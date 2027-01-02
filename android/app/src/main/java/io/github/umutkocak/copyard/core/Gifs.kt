package io.github.umutkocak.copyard.core

import android.content.Context
import android.graphics.ImageDecoder
import android.graphics.drawable.AnimatedImageDrawable
import android.graphics.drawable.Drawable
import android.net.Uri
import android.util.LruCache
import androidx.compose.runtime.Immutable
import androidx.core.content.FileProvider
import io.github.umutkocak.copyard.BuildConfig
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.nio.ByteBuffer
import java.util.Locale

/**
 * A GIF or a sticker. `files` has what an app can get of it, by the kind of the file, and `stickers` those that can
 * become a sticker of a messenger, the largest first.
 */
@Immutable
data class Gif(val slug: String, val title: String, val preview: String, val shape: Float, val files: Map<String, String>, val stickers: List<String> = emptyList()) {
    fun toJson(): JSONObject = JSONObject().put("slug", slug).put("title", title).put("preview", preview).put("shape", shape.toDouble())
        .put("files", JSONObject(files)).put("stickers", JSONArray(stickers))

    companion object {
        fun of(json: JSONObject) = Gif(
            json.getString("slug"), json.getString("title"), json.getString("preview"), json.getDouble("shape").toFloat(),
            json.getJSONObject("files").let { files -> files.keys().asSequence().associateWith(files::getString) },
            json.getJSONArray("stickers").let { list -> (0 until list.length()).map(list::getString) },
        )
    }
}

/** The largest file most messengers still take. */
private const val MOST_BYTES = 6_000_000

/**
 * GIFs and stickers of KLIPY. It is the only part of the keyboard that asks somebody on the internet, so nothing
 * happens before the user has agreed. KLIPY hears what is searched for and in which language, but nothing about
 * who asks. The key for KLIPY says which app asks, and is the same for everybody, unless somebody brings their own.
 * Without one there are no GIFs.
 */
object Gifs {
    private const val PLACE = "https://api.klipy.com/api/v1"
    private const val PAGE = 30

    private val key get() = Prefs.gifKey.ifEmpty { BuildConfig.GIF_KEY }
    val isPossible get() = key.isNotEmpty()

    /** The pictures that were on the screen last, as they came. */
    private val recent = object : LruCache<String, ByteArray>(8 shl 20) {
        override fun sizeOf(key: String, value: ByteArray) = value.size
    }

    /** What is found for a text, or what many people send at the moment. `null` when nobody answers. */
    suspend fun find(text: String, isSticker: Boolean, page: Int): List<Gif>? = withContext(Dispatchers.IO) {
        val kind = if (isSticker) "stickers" else "gifs"
        val locale = Locale.getDefault()
        val address = Uri.parse("$PLACE/$key/$kind/${if (text.isBlank()) "trending" else "search"}").buildUpon()
            .appendQueryParameter("page", "$page")
            .appendQueryParameter("per_page", "$PAGE")
            .appendQueryParameter("locale", "${locale.language}_${locale.country.ifEmpty { locale.language.uppercase(Locale.ROOT) }}")
            .appendQueryParameter("content_filter", "medium")
        if (text.isNotBlank()) address.appendQueryParameter("q", text.trim())
        runCatching { readGifs(JSONObject(load(address.build().toString()).decodeToString())) }.getOrNull()
    }

    private fun load(address: String): ByteArray {
        recent[address]?.let { return it }
        val connection = URL(address).openConnection() as HttpURLConnection
        connection.connectTimeout = 10_000
        connection.readTimeout = 15_000
        try {
            check(connection.responseCode == HttpURLConnection.HTTP_OK)
            return connection.inputStream.use { it.readBytes() }.also { recent.put(address, it) }
        } finally {
            connection.disconnect()
        }
    }

    /** A moving picture for the screen. */
    suspend fun picture(address: String): Drawable? = withContext(Dispatchers.IO) {
        runCatching { ImageDecoder.decodeDrawable(ImageDecoder.createSource(ByteBuffer.wrap(load(address)))) }.getOrNull()
            ?.also { (it as? AnimatedImageDrawable)?.repeatCount = AnimatedImageDrawable.REPEAT_INFINITE }
    }

    /** The file itself, for the app that gets it. */
    suspend fun file(context: Context, gif: Gif, kind: String): Uri? = withContext(Dispatchers.IO) {
        runCatching {
            val bytes = load(gif.files.getValue(kind))
            val file = context.cacheDir.resolve("shared").apply { mkdirs() }.resolve("${gif.slug.take(60)}.${kind.substringAfter('/')}")
            file.writeBytes(bytes)
            FileProvider.getUriForFile(context, "${context.packageName}.files", file)
        }.getOrNull()
    }

    /** The same as a sticker, see `Stickers.kt`. */
    suspend fun sticker(context: Context, gif: Gif): Uri? = withContext(Dispatchers.IO) {
        runCatching {
            val file = context.cacheDir.resolve("shared").apply { mkdirs() }.resolve("${gif.slug.take(60)}-sticker.webp")
            file.writeBytes(gif.stickers.firstNotNullOf { address -> sticker(load(address)) })
            FileProvider.getUriForFile(context, "${context.packageName}.files", file)
        }.getOrNull()
    }

    fun forget() = recent.evictAll()
}

/** What KLIPY answers, as far as there is something to show. */
internal fun readGifs(answer: JSONObject): List<Gif> {
    val found = answer.getJSONObject("data").getJSONArray("data")
    return (0 until found.length()).mapNotNull { at ->
        val one = found.getJSONObject(at)
        // Advertisements stand between the others. They have no files.
        val sizes = one.optJSONObject("file") ?: return@mapNotNull null
        fun file(size: String, kind: String) = sizes.optJSONObject(size)?.optJSONObject(kind)?.takeIf { it.has("url") }
        val preview = listOf("sm", "xs", "md").firstNotNullOfOrNull { file(it, "webp") ?: file(it, "gif") } ?: return@mapNotNull null
        val files = listOf("gif", "webp", "png").mapNotNull { kind ->
            val fitting = listOf("md", "hd", "sm", "xs").mapNotNull { file(it, kind) }
            (fitting.firstOrNull { it.optInt("size") in 1..MOST_BYTES } ?: fitting.lastOrNull())?.let { "image/$kind" to it.getString("url") }
        }
        val stickers = listOf("hd", "md", "sm", "xs").mapNotNull { file(it, "webp") }
            .filter { maxOf(it.optInt("width"), it.optInt("height")) in 1..STICKER && it.optInt("size") < MOST_STICKER_BYTES }
            .sortedByDescending { it.optInt("width") * it.optInt("height") }.map { it.getString("url") }.distinct()
        val shape = preview.optInt("width", 1).coerceAtLeast(1) / preview.optInt("height", 1).coerceAtLeast(1).toFloat()
        Gif(one.getString("slug"), one.optString("title"), preview.getString("url"), shape.coerceIn(0.5f, 2.2f), files.toMap(), stickers)
    }
}
