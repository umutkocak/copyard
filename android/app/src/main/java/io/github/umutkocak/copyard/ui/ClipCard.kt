package io.github.umutkocak.copyard.ui

import android.text.format.DateUtils
import androidx.annotation.DrawableRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.material3.Text
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Clip
import io.github.umutkocak.copyard.core.Face
import io.github.umutkocak.copyard.core.Folder
import io.github.umutkocak.copyard.core.labelOf
import kotlinx.coroutines.delay

/** How much room a card has: in the app, or on the keyboard. */
enum class CardSize(val padding: Dp, val corner: Dp, val scale: Float) {
    Normal(14.dp, 18.dp, 1f),
    Small(10.dp, 14.dp, 0.82f),
}

private val Mono = FontFamily.Monospace

/**
 * A clip at a glance. What it is decides how it looks: a color fills the card, a link tells where it
 * leads, and a few words are large enough to be read from afar.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun ClipCard(
    clip: Clip,
    folder: Folder?,
    modifier: Modifier = Modifier,
    size: CardSize = CardSize.Normal,
    /** Its place among the chosen ones, from 1 on. */
    place: Int? = null,
    copyLabel: String? = null,
    onCopy: (() -> Unit)? = null,
    onLongClick: (() -> Unit)? = null,
    onClick: () -> Unit,
) {
    val palette = LocalPalette.current
    val isChosen = place != null
    val shape = RoundedCornerShape(size.corner)
    val face = clip.face
    val isFull = face is Face.Image || face is Face.Color
    val onDark = face is Face.Image || (face is Face.Color && !isLightOn(face, palette))
    // The foot of a card has a breath of color: that of its folder, or the blue of Copyard.
    val tone = folder?.let { palette.folder(it.color) } ?: palette.accentInk
    val touches = remember { MutableInteractionSource() }
    val isPressed by touches.collectIsPressedAsState()
    val scale by androidx.compose.animation.core.animateFloatAsState(if (isPressed) 0.97f else 1f, label = "press")

    Box(
        modifier
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
            }
            .clip(shape)
            .background(palette.sheet)
            .then(
                if (isFull) Modifier
                else Modifier.background(Brush.verticalGradient(0.45f to Color.Transparent, 1f to tone.copy(alpha = if (palette.isDark) 0.16f else 0.11f))),
            )
            .border(if (isChosen) 2.dp else 0.5.dp, if (isChosen) palette.accentInk else palette.line, shape)
            .semantics { selected = isChosen }
            .combinedClickable(touches, null, role = Role.Button, onLongClick = onLongClick, onClick = onClick),
    ) {
        when (face) {
            is Face.Image -> Picture(clip)
            is Face.Color -> ColorField(face)
            else -> {}
        }
        Column(Modifier.fillMaxSize().padding(start = size.padding, end = size.padding, top = size.padding)) {
            if (face is Face.Color) {
                Spacer(Modifier.weight(1f))
                ColorWords(face, size, if (onDark) Color.White else Color(0xFF15191B))
            } else if (!isFull) {
                clip.title?.let {
                    Words(it, Modifier.padding(bottom = 3.dp), Type.head.scaled(size, 16f), lines = 2)
                }
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    Column { FaceWords(face, size, hasTitle = clip.title != null) }
                }
            } else {
                Spacer(Modifier.weight(1f))
            }
            Foot(clip, folder, size, onDark, isFull, copyLabel, onCopy)
        }
        if (isChosen) {
            Box(
                Modifier.align(Alignment.TopEnd).padding(8.dp).size(24.dp).background(palette.accent, CircleShape),
                Alignment.Center,
            ) { Words("$place", style = Type.small.copy(fontWeight = FontWeight.SemiBold), color = Color.White) }
        }
    }
}

/** A clip in a row: what it is on the left, what it says next to it, and below that where it comes from. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun ClipRow(
    clip: Clip,
    folder: Folder?,
    modifier: Modifier = Modifier,
    /** Its place among the chosen ones, from 1 on. */
    place: Int? = null,
    copyLabel: String? = null,
    onCopy: (() -> Unit)? = null,
    onLongClick: (() -> Unit)? = null,
    onClick: () -> Unit,
) {
    val palette = LocalPalette.current
    val isChosen = place != null
    val shape = RoundedCornerShape(16.dp)
    val face = clip.face
    Row(
        modifier
            .clip(shape)
            .background(palette.sheet)
            .border(if (isChosen) 2.dp else 0.5.dp, if (isChosen) palette.accentInk else palette.line, shape)
            .semantics { selected = isChosen }
            .combinedClickable(role = Role.Button, onLongClick = onLongClick, onClick = onClick)
            .heightIn(min = 66.dp)
            .padding(start = 11.dp, end = if (onCopy == null) 14.dp else 4.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Tile(clip, folder, place)
        Column(Modifier.weight(1f).padding(vertical = 10.dp), Arrangement.spacedBy(3.dp)) {
            val text = when {
                face is Face.Image -> clip.title ?: stringResource(R.string.picture)
                // A text may say more than its first line does.
                clip.title == null && face is Face.Text -> face.text.trim().replace(Regex("\\s*\\n\\s*"), " ")
                else -> labelOf(clip)
            }
            Words(text, style = Type.body.copy(fontSize = 15.sp, lineHeight = 19.5.sp, fontFamily = if (face is Face.Code || face is Face.Diff) Mono else Type.body.fontFamily), lines = 2)
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                Origin(clip, palette.ink3, CardSize.Normal)
                Words(ago(clip.usedAt), Modifier.weight(1f, fill = false), Type.small.copy(fontSize = 12.sp), palette.ink3, lines = 1)
                Marks(clip, folder, palette.ink3, CardSize.Normal)
            }
        }
        if (onCopy != null) QuietButton(R.drawable.ic_copy, copyLabel.orEmpty(), tint = palette.ink2, size = 19.dp, onClick = onCopy)
    }
}

/** What a clip is, as large as an icon: a picture and a color show themselves. */
@Composable
private fun Tile(clip: Clip, folder: Folder?, place: Int?) {
    val palette = LocalPalette.current
    val face = clip.face
    val tone = folder?.let { palette.folder(it.color) } ?: palette.accentInk
    Box(Modifier.size(44.dp).clip(RoundedCornerShape(11.dp)).background(if (place != null) palette.accent else tone.copy(alpha = if (palette.isDark) 0.18f else 0.12f)), Alignment.Center) {
        when {
            place != null -> Words("$place", style = Type.label.copy(fontWeight = FontWeight.SemiBold), color = palette.onAccent)
            face is Face.Image -> thumbnail(clip.id)?.let {
                Image(it, null, Modifier.matchParentSize(), if (it.width < it.height) Alignment.TopCenter else Alignment.Center, ContentScale.Crop)
            } ?: Symbol(R.drawable.ic_image, tint = tone)
            face is Face.Color -> ColorField(face)
            else -> Symbol(iconOf(face), tint = tone)
        }
    }
}

@DrawableRes
private fun iconOf(face: Face): Int = when (face) {
    is Face.Short, is Face.Text -> R.drawable.ic_text
    is Face.Link -> iconOf(face.service)
    is Face.Mail -> R.drawable.ic_mail
    is Face.Phone -> R.drawable.ic_call
    is Face.Secret -> if (face.isCard) R.drawable.ic_payment else R.drawable.ic_key
    is Face.Code, is Face.Diff -> R.drawable.ic_code
    is Face.Entries -> R.drawable.ic_braces
    is Face.Table -> R.drawable.ic_grid
    is Face.Tasks -> R.drawable.ic_checkbox_on
    is Face.Files -> R.drawable.ic_document
    is Face.Color -> R.drawable.ic_palette
    is Face.Image -> R.drawable.ic_image
}

private fun TextStyle.scaled(size: CardSize, points: Float) =
    copy(fontSize = (points * size.scale).sp, lineHeight = (points * size.scale * 1.32f).sp)

/** The color lies over the card, so a clear one is as light as the card is. */
private fun isLightOn(face: Face.Color, palette: Palette) =
    if (face.opacity < 45) !palette.isDark else face.isLight

@Composable
private fun BoxScope.Picture(clip: Clip) {
    val picture = thumbnail(clip.id)
    if (picture == null) {
        Box(Modifier.matchParentSize().background(LocalPalette.current.field))
        return
    }
    val ratio = picture.width / picture.height.toFloat()
    // A very long or very wide one is shown whole, before itself as a blur of color.
    val isOdd = ratio > 2.6f || ratio < 0.42f
    // One knows the picture of a screen by its top.
    val place = if (ratio < 0.8f) Alignment.TopCenter else Alignment.Center
    Image(picture, null, Modifier.matchParentSize().graphicsLayer { alpha = if (isOdd) 0.25f else 1f }, place, ContentScale.Crop)
    if (isOdd) Image(picture, null, Modifier.matchParentSize().padding(10.dp), contentScale = ContentScale.Fit)
    Box(Modifier.matchParentSize().background(Brush.verticalGradient(0.6f to Color.Transparent, 1f to Color.Black.copy(alpha = 0.42f))))
}

@Composable
private fun BoxScope.ColorField(face: Face.Color) {
    val color = Color(face.argb)
    if (face.opacity < 100) {
        val (light, dark) = if (LocalPalette.current.isDark) Color(0xFF3A404B) to Color(0xFF2B3038) else Color.White to Color(0xFFDFE3EA)
        Canvas(Modifier.matchParentSize()) {
            val side = 9.dp.toPx()
            drawRect(light)
            for (y in 0..(this.size.height / side).toInt()) {
                for (x in (y % 2)..(this.size.width / side).toInt() step 2) {
                    drawRect(dark, Offset(x * side, y * side), Size(side, side))
                }
            }
        }
        // The lower half is the color without the squares, so that the words on it can be read.
        Column(Modifier.matchParentSize()) {
            Box(Modifier.weight(0.34f).fillMaxWidth().background(color))
            Box(Modifier.weight(0.66f).fillMaxWidth().background(LocalPalette.current.sheet).background(color))
        }
    } else {
        Box(Modifier.matchParentSize().background(color))
    }
}

@Composable
private fun ColumnScope.ColorWords(face: Face.Color, size: CardSize, ink: Color) {
    val hex = "#%06X".format(face.argb and 0xFFFFFF)
    if (!face.value.equals(hex, ignoreCase = true)) {
        Words(hex, style = Type.small.copy(fontFamily = Mono), color = ink.copy(alpha = 0.75f), lines = 1)
    }
    Words(face.value, style = Type.head.scaled(size, 16.5f).copy(fontFamily = Mono), color = ink, lines = 2)
}

@Composable
private fun ColumnScope.FaceWords(face: Face, size: CardSize, hasTitle: Boolean) {
    val palette = LocalPalette.current
    val small = Type.small.scaled(size, 12.5f)
    when (face) {
        is Face.Short -> {
            val isSymbol = face.text.length <= 8 && face.text.none { it.isLetterOrDigit() || it.code in 32..126 }
            val points = when {
                isSymbol -> 40f
                hasTitle -> 15f
                face.text.length <= (if (size == CardSize.Small) 9 else 14) -> 23f
                else -> 18.5f
            }
            Words(face.text, style = Type.title.scaled(size, points).let { if (hasTitle) it.copy(fontWeight = FontWeight.Normal) else it }, color = if (hasTitle) palette.ink2 else palette.ink, lines = 4)
        }
        is Face.Text -> Words(face.text, style = Type.body.scaled(size, 14.5f), color = if (hasTitle) palette.ink2 else palette.ink, lines = if (hasTitle) 4 else 6)
        is Face.Link -> {
            Kicker(iconOf(face.service), face.context ?: face.host, size)
            val badge = @Composable { face.badge?.let { Badge(it, palette.accentInk, style = small.copy(fontWeight = FontWeight.Medium)) } }
            if (size == CardSize.Small) {
                // There is only room for two lines.
                Row(Modifier.padding(top = 2.dp), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
                    Words(face.title, Modifier.weight(1f, fill = false), Type.head.scaled(size, 16.5f), lines = if (face.badge == null) 2 else 1)
                    badge()
                }
            } else {
                Words(face.title, Modifier.padding(top = 2.dp), Type.head.scaled(size, 16.5f), lines = 3)
                Row(Modifier.padding(top = 5.dp), Arrangement.spacedBy(7.dp), Alignment.CenterVertically) {
                    badge()
                    if (face.context != null) Words(face.host, style = small, color = palette.ink3, lines = 1)
                }
            }
        }
        is Face.Mail -> {
            Kicker(R.drawable.ic_mail, face.host, size)
            Words(face.name, Modifier.padding(top = 2.dp), Type.head.scaled(size, 18f), lines = 2)
        }
        is Face.Phone -> {
            Kicker(R.drawable.ic_call, stringResource(R.string.phone_number), size)
            Words(face.number, Modifier.padding(top = 2.dp), Type.head.scaled(size, 18f), lines = 2)
        }
        is Face.Secret -> {
            Kicker(if (face.isCard) R.drawable.ic_payment else R.drawable.ic_key, stringResource(if (face.isCard) R.string.card else R.string.secret), size)
            Row(Modifier.padding(top = 9.dp), Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
                repeat(if (face.isCard) 4 else 8) { Box(Modifier.size(7.dp).background(palette.ink3, CircleShape)) }
                face.last?.let { Words(it, Modifier.padding(start = 6.dp), Type.head.scaled(size, 17f), lines = 1) }
            }
        }
        is Face.Code -> {
            Kicker(R.drawable.ic_code, face.language ?: stringResource(R.string.code), size)
            Lines(face.lines, size) { palette.ink2 }
        }
        is Face.Diff -> {
            Row(Modifier.padding(bottom = 4.dp), Arrangement.spacedBy(8.dp)) {
                Words("+${face.added}", style = small.copy(fontWeight = FontWeight.SemiBold), color = palette.good)
                Words("−${face.removed}", style = small.copy(fontWeight = FontWeight.SemiBold), color = palette.danger)
            }
            Lines(face.lines, size) { if (it.startsWith('+')) palette.good else palette.danger }
        }
        is Face.Entries -> {
            Kicker(R.drawable.ic_braces, "JSON", size)
            val style = small.copy(fontFamily = Mono)
            face.entries.take(5).forEach { (key, value) ->
                Row(Modifier.fillMaxWidth().padding(top = 2.dp), Arrangement.SpaceBetween) {
                    Words(key, Modifier.weight(1f, fill = false).padding(end = 8.dp), style, palette.accentInk, lines = 1)
                    Words(value, Modifier.weight(1f, fill = false), style, palette.ink2, lines = 1)
                }
            }
        }
        is Face.Table -> {
            val columns = (face.rows.maxOfOrNull { it.size } ?: 1).coerceAtMost(3)
            face.rows.take(5).forEachIndexed { at, row ->
                Row(Modifier.fillMaxWidth().padding(vertical = 2.5.dp), Arrangement.spacedBy(8.dp)) {
                    for (column in 0 until columns) {
                        Words(
                            row.getOrElse(column) { "" },
                            Modifier.weight(1f),
                            small.copy(fontWeight = if (at == 0) FontWeight.SemiBold else FontWeight.Normal),
                            if (at == 0) palette.ink else palette.ink2,
                            lines = 1,
                        )
                    }
                }
                if (at == 0) Box(Modifier.fillMaxWidth().height(0.5.dp).background(palette.ink3.copy(alpha = 0.4f)))
            }
        }
        is Face.Tasks -> {
            Kicker(R.drawable.ic_checkbox_on, "${face.done}/${face.all}", size)
            face.tasks.take(4).forEach { (isDone, text) ->
                Row(Modifier.padding(top = 3.dp), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
                    Symbol(if (isDone) R.drawable.ic_checkbox_on else R.drawable.ic_checkbox_off, tint = if (isDone) palette.accentInk else palette.ink3, size = 15.dp)
                    Words(text, style = Type.body.scaled(size, 13.5f), color = if (isDone) palette.ink3 else palette.ink, lines = 1)
                }
            }
        }
        is Face.Files -> {
            Kicker(R.drawable.ic_document, stringResource(R.string.files), size)
            face.names.take(3).forEach { Words(it, Modifier.padding(top = 2.dp), Type.label.scaled(size, 14f), lines = 2) }
        }
        is Face.Image, is Face.Color -> {}
    }
}

/** What stands small above the words of a card. */
@Composable
private fun Kicker(@DrawableRes icon: Int, text: String, size: CardSize) {
    val palette = LocalPalette.current
    Row(Modifier.padding(bottom = 1.dp), Arrangement.spacedBy(5.dp), Alignment.CenterVertically) {
        Symbol(icon, tint = palette.accentInk, size = (15 * size.scale).dp)
        Words(text, style = Type.small.scaled(size, 12.5f), color = palette.ink2, lines = 1)
    }
}

@Composable
private fun Lines(lines: List<String>, size: CardSize, color: (String) -> Color) {
    val text = buildAnnotatedString {
        lines.take(7).forEachIndexed { at, line ->
            if (at > 0) append('\n')
            withStyle(SpanStyle(color = color(line))) { append(line) }
        }
    }
    Text(text, Modifier.padding(top = 3.dp), style = Type.small.scaled(size, 11f).copy(fontFamily = Mono), softWrap = false, maxLines = 7, overflow = TextOverflow.Clip)
}

@DrawableRes
fun iconOf(service: String?): Int = when (service) {
    "code" -> R.drawable.ic_code
    "video" -> R.drawable.ic_play
    "music" -> R.drawable.ic_music
    "map" -> R.drawable.ic_location
    "meeting" -> R.drawable.ic_video
    "chat" -> R.drawable.ic_chat
    "document" -> R.drawable.ic_document
    "design" -> R.drawable.ic_palette
    "questions" -> R.drawable.ic_question
    "encyclopedia" -> R.drawable.ic_book
    "post" -> R.drawable.ic_person
    "shop" -> R.drawable.ic_bag
    else -> R.drawable.ic_globe
}

/** Where the clip comes from and how old it is, and the button that copies it. */
@Composable
private fun ColumnScope.Foot(
    clip: Clip,
    folder: Folder?,
    size: CardSize,
    onDark: Boolean,
    isFull: Boolean,
    copyLabel: String?,
    onCopy: (() -> Unit)?,
) {
    val palette = LocalPalette.current
    val ink = when {
        clip.face is Face.Image || (isFull && onDark) -> Color.White
        isFull -> Color(0xFF15191B)
        else -> palette.ink3
    }
    Row(
        Modifier.fillMaxWidth().height(if (size == CardSize.Normal) 44.dp else 27.dp),
        Arrangement.spacedBy(6.dp),
        Alignment.CenterVertically,
    ) {
        Origin(clip, ink, size)
        Words(ago(clip.usedAt), Modifier.weight(1f), Type.small.scaled(size, 12f), ink, lines = 1)
        Marks(clip, folder, ink, size)
        if (onCopy != null) {
            QuietButton(
                R.drawable.ic_copy,
                copyLabel.orEmpty(),
                Modifier.offset(x = 11.dp),
                tint = if (isFull) ink else palette.ink2,
                size = 19.dp,
                onClick = onCopy,
            )
        }
    }
}

/** The app it was copied in, or the device. */
@Composable
private fun Origin(clip: Clip, ink: Color, size: CardSize) {
    val icon = appIcon(clip.app)
    when {
        icon != null -> Image(icon, null, Modifier.size((17 * size.scale).dp).clip(RoundedCornerShape(4.dp)))
        clip.device != null -> Symbol(R.drawable.ic_devices, tint = ink, size = (15 * size.scale).dp)
        else -> Symbol(R.drawable.ic_smartphone, tint = ink, size = (15 * size.scale).dp)
    }
}

@Composable
private fun RowScope.Marks(clip: Clip, folder: Folder?, ink: Color, size: CardSize) {
    val palette = LocalPalette.current
    if (clip.isPinned) Symbol(R.drawable.ic_pin_filled, tint = if (ink == Color.White) ink else palette.pin, size = (14 * size.scale).dp)
    if (folder != null) {
        Box(Modifier.size((9 * size.scale).dp).background(palette.folder(folder.color), CircleShape).border(1.dp, Color.White.copy(alpha = if (ink == Color.White) 0.8f else 0f), CircleShape))
    }
}

/** “5 min. ago” in the language of the phone. It goes on while one looks at it. */
@Composable
fun ago(time: Long): String {
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(30_000)
            now = System.currentTimeMillis()
        }
    }
    if (now - time < DateUtils.MINUTE_IN_MILLIS) return stringResource(R.string.just_now)
    return DateUtils.getRelativeTimeSpanString(time, now, DateUtils.MINUTE_IN_MILLIS, DateUtils.FORMAT_ABBREV_RELATIVE).toString()
}
