package io.github.umutkocak.copyard.keyboard

import android.media.AudioManager
import android.os.SystemClock
import androidx.annotation.DrawableRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.changedToDown
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.changedToUpIgnoreConsumed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.getSystemService
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Glide
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.Palette
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import java.util.Locale
import kotlin.math.roundToInt

private val GAP_X = 4.8.dp
private val GAP_Y = 8.dp
private val CORNER = 6.4.dp
private val BUBBLE = 53.dp

/** How wide the trail is under the finger. */
private val TRACE = 12.8.dp

/** How far what comes up over a key stays away from it. */
private val ABOVE = 6.dp

/**
 * The keys themselves. One place looks after all fingers, because they touch more than one key at a time and
 * slide from one to the next. `onAct` gets every key that does not write, and whether it was held.
 */
@Composable
internal fun Pad(
    rows: List<List<Key>>,
    height: Dp,
    writer: Writer,
    caps: Caps,
    locale: Locale,
    spaceLabel: String,
    @DrawableRes enterIcon: Int,
    modifier: Modifier = Modifier,
    hasPreview: Boolean = true,
    onGlide: ((Glide, Boolean) -> Unit)? = null,
    onAct: (Act, Boolean) -> Unit,
) {
    val density = LocalDensity.current
    val haptics = LocalHapticFeedback.current
    val audio = LocalContext.current.getSystemService<AudioManager>()
    val scope = rememberCoroutineScope()
    val fingers = remember(density) {
        Fingers(scope, with(density) { Lengths(cell = 40.dp.toPx(), slip = 9.dp.toPx(), swipe = 18.dp.toPx(), step = 9.dp.toPx(), word = 24.dp.toPx(), glide = 15.dp.toPx()) })
    }
    fingers.writer = writer
    fingers.caps = caps
    fingers.locale = locale
    SideEffect {
        fingers.onAct = onAct
        fingers.onTap = { isLong ->
            if (Prefs.vibrates) haptics.performHapticFeedback(if (isLong) HapticFeedbackType.LongPress else HapticFeedbackType.KeyboardTap)
            if (Prefs.sounds && !isLong) audio?.playSoundEffect(AudioManager.FX_KEYPRESS_STANDARD, 0.35f)
        }
        fingers.holdAfter = Prefs.holdAfter.toLong()
        fingers.onGlide = if (onGlide == null) null else ({ path, isOver ->
            val letters = fingers.spots.filter { it.key.act == Act.Type && it.key.text.singleOrNull()?.isLetter() == true }
            val places = letters.flatMap { listOf(it.middle, (it.top + it.bottom) / 2) }
            val width = letters.minOfOrNull { it.right - it.left } ?: 1f
            onGlide(Glide(letters.joinToString("") { it.key.text }, places, path, width, caps.isLarge(writer)), isOver)
        })
    }
    Box(modifier.fillMaxWidth().height(height)) {
        Layout(
            {
                var index = 0
                rows.forEach { row ->
                    row.forEach { one ->
                        val at = index++
                        key(at) { Cap(one, caps, writer, fingers, spaceLabel, enterIcon) { at in fingers.down } }
                    }
                }
            },
            Modifier.fillMaxSize().pointerInput(fingers) {
                awaitPointerEventScope {
                    while (true) {
                        val event = awaitPointerEvent()
                        event.changes.forEach { change ->
                            val (x, y) = change.position
                            when {
                                change.changedToDown() -> fingers.press(change.id.value, x, y, change.uptimeMillis)
                                change.changedToUpIgnoreConsumed() -> fingers.lift(change.id.value, x, y, isLost = !change.changedToUp())
                                change.positionChanged() -> {
                                    // Where the finger was since the last picture, so that a fast one cuts no corners.
                                    change.historical.forEach { fingers.move(change.id.value, it.position.x, it.position.y, it.uptimeMillis) }
                                    fingers.move(change.id.value, x, y, change.uptimeMillis)
                                }
                            }
                            change.consume()
                        }
                    }
                }
            },
        ) { caps, constraints ->
            val (width, high) = constraints.maxWidth to constraints.maxHeight
            val spots = place(rows, width.toFloat(), high.toFloat())
            fingers.spots = spots
            fingers.width = width.toFloat()
            val gaps = GAP_X.toPx() to GAP_Y.toPx()
            // The numbers stand a little closer to the letters than those to each other.
            val near = if (rows.size == 5) rows[0].size else 0
            val placed = caps.mapIndexed { at, cap ->
                val spot = spots[at]
                val gap = if (at < near) gaps.second * 0.87f else gaps.second
                cap.measure(Constraints.fixed((spot.right - spot.left - gaps.first).roundToInt().coerceAtLeast(0), (spot.bottom - spot.top - gap).roundToInt().coerceAtLeast(0)))
            }
            layout(width, high) {
                placed.forEachIndexed { at, cap -> cap.place((spots[at].left + gaps.first / 2).roundToInt(), (spots[at].top + gaps.second / 2).roundToInt()) }
            }
        }
        if (Prefs.showsTrail && fingers.isTraced) Trail(fingers)
        if (hasPreview && Prefs.hasBubble) Preview(fingers)
        Options(fingers)
    }
}

/** The way of a finger that writes without being lifted. The longer ago, the thinner and the paler it is. */
@Composable
private fun Trail(fingers: Fingers) {
    val color = LocalPalette.current.accentInk
    var now by remember { mutableLongStateOf(0L) }
    LaunchedEffect(fingers) {
        do withFrameMillis { now = it } while (fingers.fade(now))
    }
    // On a layer of its own, so that a piece takes the place of an older one instead of shining through.
    Canvas(Modifier.fillMaxSize().graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen)) {
        val (seen, trail) = now to fingers.trail
        for (at in 1 until trail.size) {
            val (from, to) = trail[at - 1] to trail[at]
            val share = (1 - (seen - to.at) / TRACE_LASTS.toFloat()).coerceIn(0f, 1f)
            if (!to.isFirst) drawLine(color.copy(alpha = share), Offset(from.x, from.y), Offset(to.x, to.y), TRACE.toPx() * share, StrokeCap.Round, blendMode = BlendMode.Src)
        }
    }
}

/** As large as its key allows, whatever size the texts of the phone have. A letter is never cut off. */
@Composable
private fun Letter(text: String, size: Dp, modifier: Modifier = Modifier, color: Color = LocalPalette.current.ink, style: TextStyle = Type.body) {
    val sized = with(LocalDensity.current) { style.copy(fontSize = size.toSp(), lineHeight = (size * 1.2f).toSp(), letterSpacing = 0.sp) }
    Words(text, modifier.wrapContentWidth(unbounded = true), sized, color, lines = 1)
}

/** The letter under the finger, where the finger does not cover it. */
@Composable
private fun Preview(fingers: Fingers) {
    val spot = fingers.preview ?: return
    val palette = LocalPalette.current
    Box(
        Modifier
            .offset {
                val left = (spot.middle - BUBBLE.toPx() / 2).coerceIn(0f, (fingers.width - BUBBLE.toPx()).coerceAtLeast(0f))
                // Nothing can be drawn above the keyboard, so over the first row it comes closer.
                val top = (spot.top + (GAP_Y / 2 - ABOVE - BUBBLE).toPx()).coerceAtLeast(-BAR.toPx())
                IntOffset(left.roundToInt(), top.roundToInt())
            }
            .size(BUBBLE)
            .shadow(4.dp, CircleShape)
            .background(palette.bubble, CircleShape)
            .clearAndSetSemantics {},
        Alignment.Center,
    ) {
        Letter(fingers.shown(spot.key.text), 26.dp)
        // There is more for those who hold it.
        if (spot.key.more.isNotEmpty()) Canvas(Modifier.fillMaxSize()) {
            for (at in -1..1) drawCircle(palette.ink, 1.dp.toPx(), center + Offset(at * 4.dp.toPx(), 20.dp.toPx()))
        }
    }
}

@Composable
private fun Options(fingers: Fingers) {
    val popup = fingers.popup ?: return
    val palette = LocalPalette.current
    val cell = with(LocalDensity.current) { popup.cell.toDp() }
    val lines = popup.options.chunked(popup.columns)
    val high = if (lines.size > 1) 36.dp else 46.dp
    val shape = RoundedCornerShape(27.dp)
    // The rest of the keyboard steps back.
    Canvas(Modifier.fillMaxSize()) { drawRect(palette.ground.copy(alpha = 0.6f), Offset(-40.dp.toPx(), -BAR.toPx()), Size(size.width + 80.dp.toPx(), size.height + BAR.toPx() + 8.dp.toPx())) }
    Column(
        Modifier
            .offset { IntOffset(popup.left.roundToInt(), (popup.spot.top + (GAP_Y / 2 - ABOVE - high * lines.size - 8.dp).toPx()).roundToInt()) }
            .shadow(6.dp, shape)
            .background(palette.bubble, shape)
            .padding(vertical = 4.dp)
            .clearAndSetSemantics {},
    ) {
        lines.forEachIndexed { line, options ->
            Row {
                options.forEachIndexed { column, option ->
                    val isChosen = line * popup.columns + column == popup.chosen
                    Box(Modifier.width(cell).height(high), Alignment.Center) {
                        // What is longer than a letter, such as `.com`, needs more than a circle.
                        if (isChosen) Box(Modifier.size(if (option.length > 2) cell else minOf(cell, 38.dp), minOf(high, 38.dp)).background(palette.accent, CircleShape))
                        Letter(option, if (option.length > 2) 13.dp else if (lines.size > 1) 18.dp else 21.dp, color = if (isChosen) palette.onAccent else palette.ink)
                    }
                }
            }
        }
    }
}

@Composable
private fun Cap(key: Key, caps: Caps, writer: Writer, fingers: Fingers, spaceLabel: String, @DrawableRes enterIcon: Int, isDown: () -> Boolean) {
    val palette = LocalPalette.current
    val ground = when {
        key.act == Act.Enter -> palette.enter
        // Without borders, only the space bar can still be seen.
        !Prefs.hasBorders && key.act != Act.Space -> Color.Transparent
        key.isQuiet -> palette.quietKey
        else -> palette.key
    }
    val wash = palette.ink.copy(alpha = 0.14f)
    val isLarge = (key.act == Act.Type || key.act == Act.Shift) && caps.isLarge(writer)
    val label = when (key.act) {
        Act.Type -> if (isLarge) large(key.text, fingers.locale) else key.text
        Act.Shift -> stringResource(R.string.shift)
        Act.Erase -> stringResource(R.string.erase)
        Act.Space -> stringResource(R.string.space)
        Act.Enter -> stringResource(R.string.enter)
        Act.Signs -> "?123"
        Act.MoreSigns -> "=\\<"
        Act.Numbers -> "1234"
        Act.Letters -> "ABC"
        Act.Emoji -> stringResource(R.string.emojis)
    }
    Box(
        Modifier
            .clearAndSetSemantics {
                role = Role.Button
                contentDescription = label
                onClick {
                    fingers.tap(key, SystemClock.uptimeMillis())
                    true
                }
            }
            .drawBehind {
                // The keys at both ends of the lowest row are round, so that the thumb aims at the right one.
                val corner = CornerRadius(if (key.isRound) size.height / 2 else CORNER.toPx())
                drawRoundRect(ground, Offset.Zero, size, corner)
                if (isDown()) drawRoundRect(wash, Offset.Zero, size, corner)
            },
        Alignment.Center,
    ) {
        when (key.act) {
            Act.Type -> {
                // Letters hang below their line, and numbers do not.
                val (size, lift) = when {
                    label.length > 1 -> 15.dp to 0.dp
                    label[0].isLetter() -> 22.4.dp to -1.2.dp
                    label[0].isDigit() -> 23.1.dp to 0.3.dp
                    key.isQuiet -> 20.dp to 1.dp
                    else -> 22.4.dp to 0.dp
                }
                val share = (if (Prefs.stand == Prefs.Stand.Full) 1f else 0.89f) * Prefs.letterSize / 100f
                Letter(label, size * share, Modifier.offset(y = lift), if (key.isQuiet) palette.quietInk else palette.ink)
                if (key.hint.isNotEmpty()) {
                    Words(key.hint, Modifier.align(Alignment.TopEnd).padding(end = 3.dp), Type.small.copy(fontSize = 9.5.sp, lineHeight = 13.sp), palette.ink3, 1)
                }
            }
            Act.Space -> Words(spaceLabel, style = Type.small.copy(fontSize = 13.sp), color = palette.ink2, lines = 1)
            Act.Signs, Act.MoreSigns, Act.Letters -> Letter(label, 14.9.dp, color = palette.quietInk, style = Type.label)
            Act.Numbers -> Column {
                for (two in listOf("1 2", "3 4")) Letter(two, 12.5.dp, color = palette.ink, style = Type.label)
            }
            Act.Shift -> Symbol(if (caps.isLocked) R.drawable.kb_shift_lock else if (isLarge) R.drawable.kb_shift_on else R.drawable.kb_shift, tint = palette.quietInk, size = 24.dp)
            Act.Erase -> Symbol(R.drawable.kb_backspace, tint = palette.quietInk, size = 37.dp)
            Act.Enter -> Symbol(enterIcon, tint = palette.onEnter, size = 28.5.dp)
            Act.Emoji -> Symbol(R.drawable.kb_emoji, tint = palette.ink, size = 23.dp)
        }
    }
}

/** What lies over the keys has to cover them, even where the keys let something through. */
private val Palette.bubble get() = key.compositeOver(ground)
