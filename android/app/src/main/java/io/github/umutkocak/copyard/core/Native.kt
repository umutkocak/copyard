package io.github.umutkocak.copyard.core

import android.content.Context

/** Hears about changes, on any thread: `clips`, `devices` or `removed`. */
fun interface Listener {
    fun onChange(what: String)
}

/** The functions of `crates/copyard-mobile`. Everything but [setOffset] can take a moment. */
internal object Native {
    init {
        System.loadLibrary("copyard_mobile")
    }

    const val THUMBNAIL = 0
    const val PICTURE = 1
    const val ICON = 2
    const val HTML = 3

    /** Returns what went wrong, or an empty text. */
    @JvmStatic
    external fun open(context: Context, dir: String, model: String, listener: Listener): String

    @JvmStatic
    external fun setOffset(minutes: Int)

    @JvmStatic
    external fun call(request: String): String

    @JvmStatic
    external fun bytes(what: Int, id: Long): ByteArray

    @JvmStatic
    external fun addPicture(png: ByteArray, key: String, name: String): Long

    @JvmStatic
    external fun setIcon(key: String, name: String, png: ByteArray)
}
