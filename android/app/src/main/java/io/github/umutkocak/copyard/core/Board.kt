package io.github.umutkocak.copyard.core

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.net.Uri
import android.os.Build
import android.os.PersistableBundle
import androidx.core.content.FileProvider
import androidx.core.content.getSystemService
import androidx.core.text.HtmlCompat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlin.math.max

/** The clipboard of the phone. */
object Board {
    /** Marks what comes from Copyard, so that it does not come back as a new copy. */
    private const val LABEL = "Copyard"
    private const val LARGEST = 4096
    private const val SENSITIVE = "android.content.extra.IS_SENSITIVE"

    enum class Taken { Saved, Nothing, Private }

    /** The number of the clip that was taken from the clipboard last. */
    var last: Long? = null
        private set

    /**
     * Keeps what was copied last, unless that was done before. Android only lets the app in front and the
     * chosen keyboard see it.
     */
    suspend fun take(context: Context, source: Source? = null, isAsked: Boolean = false): Taken {
        val board = context.getSystemService<ClipboardManager>() ?: return Taken.Nothing
        val description = board.primaryClipDescription ?: return Taken.Nothing
        if (description.label == LABEL) return Taken.Nothing
        if (!isAsked && description.timestamp == Prefs.lastCopy) return Taken.Nothing
        // Password managers mark what they copy.
        if (description.extras?.getBoolean(SENSITIVE) == true) {
            Prefs.lastCopy = description.timestamp
            return Taken.Private
        }
        // From here on Android may tell the user that Copyard has read the clipboard.
        val clip = runCatching { board.primaryClip }.getOrNull() ?: return Taken.Nothing
        Prefs.lastCopy = description.timestamp
        last = keep(context, clip, source, isAsked)
        return if (last != null) Taken.Saved else Taken.Nothing
    }

    /** Stores what is in `clip`. Returns the number of the last clip. */
    suspend fun keep(context: Context, clip: ClipData, source: Source?, isAsked: Boolean): Long? {
        var kept: Long? = null
        for (at in 0 until clip.itemCount) {
            val item = clip.getItemAt(at)
            val text = item.text?.toString()
            val picture = item.uri?.takeIf { clip.description.hasMimeType("image/*") || isPicture(context, it) }
            kept = when {
                picture != null -> read(context, picture)?.let { Clips.addPicture(it, source) }
                !text.isNullOrBlank() -> Clips.add(text, item.htmlText, source, isAsked)
                item.htmlText != null -> {
                    val plain = HtmlCompat.fromHtml(item.htmlText, HtmlCompat.FROM_HTML_MODE_COMPACT).toString().trim()
                    if (plain.isEmpty()) null else Clips.add(plain, item.htmlText, source, isAsked)
                }
                item.uri?.scheme?.startsWith("http") == true -> Clips.add(item.uri.toString(), null, source, isAsked)
                else -> null
            } ?: kept
        }
        return kept
    }

    private fun isPicture(context: Context, uri: Uri) =
        runCatching { context.contentResolver.getType(uri) }.getOrNull()?.startsWith("image/") == true

    /** What is a PNG of a good size already, such as most screenshots, stays as it is. */
    private fun png(context: Context, uri: Uri): ByteArray? {
        if (context.contentResolver.getType(uri) != "image/png") return null
        val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        context.contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, size) }
        if (size.outMimeType != "image/png" || max(size.outWidth, size.outHeight) > LARGEST) return null
        return context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
    }

    /** A picture from another app as PNG, made smaller when it is very large. */
    suspend fun read(context: Context, uri: Uri): ByteArray? = withContext(Dispatchers.IO) {
        runCatching {
            png(context, uri)?.let { return@runCatching it }
            val source = ImageDecoder.createSource(context.contentResolver, uri)
            val bitmap = ImageDecoder.decodeBitmap(source) { decoder, info, _ ->
                decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                val side = max(info.size.width, info.size.height)
                if (side > LARGEST) {
                    val scale = LARGEST / side.toFloat()
                    decoder.setTargetSize((info.size.width * scale).toInt().coerceAtLeast(1), (info.size.height * scale).toInt().coerceAtLeast(1))
                }
            }
            (if (bitmap.config == Bitmap.Config.ARGB_8888) bitmap else bitmap.copy(Bitmap.Config.ARGB_8888, false)).toPng()
        }.getOrNull()
    }

    /** Puts a clip on the clipboard, with its formatting. */
    suspend fun put(context: Context, clip: Clip, isPlain: Boolean = false): Boolean {
        val data = dataOf(context, clip, isPlain) ?: return false
        if (clip.isSecret && Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
            data.description.extras = PersistableBundle().apply { putBoolean(SENSITIVE, true) }
        }
        val isThere = runCatching { context.getSystemService<ClipboardManager>()?.setPrimaryClip(data) }.isSuccess
        if (isThere) Clips.used(clip.id)
        return isThere
    }

    /** Joins several clips, one below the other. */
    fun putText(context: Context, text: String) {
        runCatching { context.getSystemService<ClipboardManager>()?.setPrimaryClip(ClipData.newPlainText(LABEL, text)) }
    }

    /** Puts a file on the clipboard that other apps may read. It is none of the clips. */
    fun putFile(context: Context, uri: Uri, kind: String) = runCatching {
        context.getSystemService<ClipboardManager>()?.setPrimaryClip(ClipData(ClipDescription(LABEL, arrayOf(kind)), ClipData.Item(uri)))
    }.isSuccess

    private suspend fun dataOf(context: Context, clip: Clip, isPlain: Boolean): ClipData? {
        if (clip.face is Face.Image) {
            val uri = fileOf(context, clip) ?: return null
            return ClipData(ClipDescription(LABEL, arrayOf("image/png")), ClipData.Item(uri))
        }
        val detail = Clips.detail(clip.id) ?: return null
        val html = if (detail.hasHtml && !isPlain) Clips.bytes(Native.HTML, clip.id)?.decodeToString() else null
        return if (html != null) {
            ClipData.newHtmlText(LABEL, detail.text, html)
        } else {
            ClipData.newPlainText(LABEL, detail.text)
        }
    }

    /** The picture of a clip as a file other apps can read. Old ones go when the app starts. */
    suspend fun fileOf(context: Context, clip: Clip): Uri? {
        val png = Clips.bytes(Native.PICTURE, clip.id) ?: return null
        return withContext(Dispatchers.IO) {
            val folder = context.cacheDir.resolve("shared").apply { mkdirs() }
            val file = folder.resolve("copyard-${clip.id}.png").apply { writeBytes(png) }
            FileProvider.getUriForFile(context, "${context.packageName}.files", file)
        }
    }

    fun clearFiles(context: Context) {
        val before = System.currentTimeMillis() - 24 * 60 * 60 * 1000
        context.cacheDir.resolve("shared").listFiles()?.filter { it.lastModified() < before }?.forEach { it.delete() }
    }
}
