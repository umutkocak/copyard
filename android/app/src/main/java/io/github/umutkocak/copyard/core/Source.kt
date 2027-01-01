package io.github.umutkocak.copyard.core

import android.app.Activity
import android.content.Context
import android.graphics.Bitmap
import androidx.core.graphics.drawable.toBitmap
import java.io.ByteArrayOutputStream

/** The app something was copied in. */
class Source private constructor(private val context: Context, val key: String, val name: String) {
    /** Its icon as PNG. */
    fun icon(): ByteArray? = runCatching {
        context.packageManager.getApplicationIcon(key).toBitmap(ICON, ICON).toPng()
    }.getOrNull()

    companion object {
        private const val ICON = 96

        fun of(context: Context, packageName: String?): Source? {
            if (packageName.isNullOrEmpty() || packageName == context.packageName) return null
            val packages = context.packageManager
            // An app that is not on the home screen stays unknown, and then the clip has none.
            val name = runCatching { packages.getApplicationLabel(packages.getApplicationInfo(packageName, 0)) }
            return name.getOrNull()?.let { Source(context.applicationContext, packageName, it.toString()) }
        }

        /** The app an activity was opened from. */
        fun of(activity: Activity): Source? =
            activity.referrer?.takeIf { it.scheme == "android-app" }?.let { of(activity, it.host) }
    }
}

fun Bitmap.toPng(): ByteArray =
    ByteArrayOutputStream().also { compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
