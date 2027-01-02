package io.github.umutkocak.copyard.core

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.os.Build
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** What messengers ask of a sticker: a square WebP of this size, not too heavy and not too long. */
internal const val STICKER = 512
internal const val MOST_STICKER_BYTES = 490_000
private const val MOST_STICKER_MILLIS = 9_900

/** A WebP as a sticker. One that moves keeps moving. `null` if it cannot become one. */
internal fun sticker(webp: ByteArray): ByteArray? = framed(webp) ?: still(webp)

/** A picture that does not move is drawn in the middle of a square. */
private fun still(webp: ByteArray): ByteArray? {
    val picture = BitmapFactory.decodeByteArray(webp, 0, webp.size) ?: return null
    val scale = STICKER / maxOf(picture.width, picture.height).toFloat()
    val (wide, high) = picture.width * scale to picture.height * scale
    val square = Bitmap.createBitmap(STICKER, STICKER, Bitmap.Config.ARGB_8888)
    val place = RectF((STICKER - wide) / 2, (STICKER - high) / 2, (STICKER + wide) / 2, (STICKER + high) / 2)
    Canvas(square).drawBitmap(picture, null, place, Paint(Paint.FILTER_BITMAP_FLAG))
    @Suppress("DEPRECATION")
    val format = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) Bitmap.CompressFormat.WEBP_LOSSY else Bitmap.CompressFormat.WEBP
    return listOf(90, 75, 55, 35).firstNotNullOfOrNull { quality ->
        ByteArrayOutputStream().also { square.compress(format, quality, it) }.toByteArray().takeIf { it.size < 98_000 }
    }
}

/**
 * Puts a moving WebP in the middle of a larger square. Android cannot write such files, but that is not needed: the
 * pictures stay as they are, and only what says where they belong is changed. `null` if it does not move or is too
 * large. The parts of the file are described in https://developers.google.com/speed/webp/docs/riff_container.
 */
internal fun framed(webp: ByteArray): ByteArray? {
    val parts = parts(webp) ?: return null
    val head = parts.firstOrNull { it.first == "VP8X" }?.second ?: return null
    if (head.size < 10 || parts.none { it.first == "ANIM" }) return null
    val (wide, high) = head.three(4) + 1 to head.three(7) + 1
    if (wide > STICKER || high > STICKER) return null
    // Only even places can be written down.
    val (left, top) = (STICKER - wide) / 4 to (STICKER - high) / 4
    val out = ByteArrayOutputStream()
    // It moves, and one can see through what is around it.
    out.part("VP8X", ByteArray(10).apply {
        this[0] = 0x12
        three(4, STICKER - 1)
        three(7, STICKER - 1)
    })
    var millis = 0
    for ((name, body) in parts) {
        if (name == "ANIM") out.part(name, body)
        if (name != "ANMF" || body.size < 16) continue
        millis += body.three(12)
        if (millis > MOST_STICKER_MILLIS) break
        out.part(name, body.copyOf().apply {
            three(0, body.three(0) + left)
            three(3, body.three(3) + top)
        })
    }
    val all = ByteBuffer.allocate(12 + out.size()).order(ByteOrder.LITTLE_ENDIAN)
    all.put("RIFF".toByteArray()).putInt(4 + out.size()).put("WEBP".toByteArray()).put(out.toByteArray())
    return all.array()
}

/** The parts of a WebP by their names, or `null` if it is none. */
internal fun parts(webp: ByteArray): List<Pair<String, ByteArray>>? {
    if (webp.size < 20 || webp.name(0) != "RIFF" || webp.name(8) != "WEBP") return null
    val buffer = ByteBuffer.wrap(webp).order(ByteOrder.LITTLE_ENDIAN)
    return buildList {
        var at = 12
        while (at + 8 <= webp.size) {
            val size = buffer.getInt(at + 4)
            if (size < 0 || size > webp.size - at - 8) break
            add(webp.name(at) to webp.copyOfRange(at + 8, at + 8 + size))
            // Each begins at an even place.
            at += 8 + size + size % 2
        }
    }
}

private fun ByteArray.name(at: Int) = String(this, at, 4, Charsets.ISO_8859_1)

/** A number of three bytes, the smallest first. */
internal fun ByteArray.three(at: Int): Int = (this[at].toInt() and 0xFF) or (this[at + 1].toInt() and 0xFF shl 8) or (this[at + 2].toInt() and 0xFF shl 16)

private fun ByteArray.three(at: Int, value: Int) {
    for (byte in 0..2) this[at + byte] = (value shr 8 * byte).toByte()
}

private fun ByteArrayOutputStream.part(name: String, body: ByteArray) {
    write(name.toByteArray())
    write(ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putInt(body.size).array())
    write(body)
    if (body.size % 2 == 1) write(0)
}
