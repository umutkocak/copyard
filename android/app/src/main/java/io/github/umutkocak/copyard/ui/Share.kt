package io.github.umutkocak.copyard.ui

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.net.Uri
import io.github.umutkocak.copyard.core.Board
import io.github.umutkocak.copyard.core.Clip
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Face

/** Offers a clip to the other apps. */
suspend fun share(context: Context, clip: Clip) {
    val intent = Intent(Intent.ACTION_SEND)
    if (clip.face is Face.Image) {
        val uri = Board.fileOf(context, clip) ?: return
        intent.setType("image/png").putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        intent.clipData = ClipData.newRawUri(null, uri)
    } else {
        val detail = Clips.detail(clip.id) ?: return
        intent.setType("text/plain").putExtra(Intent.EXTRA_TEXT, detail.text)
    }
    context.startActivity(Intent.createChooser(intent, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
}

/** What a clip leads to: a page, a number to call, a place on a map. */
fun linkOf(face: Face, text: String): Uri? = when (face) {
    is Face.Link -> text.trim().let { if ("://" in it) it else "https://$it" }.let(Uri::parse)
    is Face.Mail -> Uri.parse("mailto:${face.name}@${face.host}")
    is Face.Phone -> Uri.fromParts("tel", face.number, null)
    else -> null
}

fun open(context: Context, uri: Uri): Boolean = try {
    val action = if (uri.scheme == "tel") Intent.ACTION_DIAL else if (uri.scheme == "mailto") Intent.ACTION_SENDTO else Intent.ACTION_VIEW
    context.startActivity(Intent(action, uri).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    true
} catch (_: ActivityNotFoundException) {
    false
}
