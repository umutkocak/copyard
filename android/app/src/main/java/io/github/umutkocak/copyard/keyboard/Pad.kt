package io.github.umutkocak.copyard.keyboard

import android.media.AudioManager
import android.os.SystemClock
import androidx.annotation.DrawableRes
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.compositeOver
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
import androidx.compose.ui.text.font.FontWeight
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

private val GAP_X = 5.dp
private val GAP_Y = 9.dp
private val BUBBLE = 48.dp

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
        Fingers(scope, with(density) { Lengths(cell = 42.dp.toPx(), slip = 9.dp.toPx(), swipe = 18.dp.toPx(), step = 9.dp.toPx(), word = 24.dp.toPx(), glide = 15.dp.toPx()) })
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
                                change.positionChanged() -> fingers.move(change.id.value, x, y)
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
            val placed = caps.mapIndexed { at, cap ->
                val spot = spots[at]
                cap.measure(Constraints.fixed((spot.right - spot.left - gaps.first).roundToInt().coerceAtLeast(0), (spot.bottom - spot.top - gaps.second).roundToInt().coerceAtLeast(0)))
            }
            layout(width, high) {
                placed.forEachIndexed { at, cap -> cap.place((spots[at].left + gaps.first / 2).roundToInt(), (spots[at].top + gaps.second / 2).roundToInt()) }
            }
        }
        Trail(fingers)
        if (hasPreview && Prefs.hasBubble) Preview(fingers)
        Options(fingers)
    }
}

/** The way of a finger that writes without being lifted. It is thinner where the finger was first. */
@Composable
private fun Trail(fingers: Fingers) {
    val color = LocalPalette.current.accentInk
    Canvas(Modifier.fillMaxSize()) {
        val trail = fingers.trail
        for (at in 1 until trail.size) {
            val share = at / trail.size.toFloat()
            drawLine(color.copy(alpha = 0.15f + 0.6f * share), trail[at - 1], trail[at], (2 + 7 * share).dp.toPx(), StrokeCap.Round)
        }
    }
}

/** As large as its key allows, whatever size the texts of the phone have. A letter is never cut off. */
@Composable
private fun Letter(text: String, size: Dp, style: TextStyle = Type.body) {
    val sized = with(LocalDensity.current) { style.copy(fontSize = size.toSp(), lineHeight = (size * 1.2f).toSp()) }
    Words(text, Modifier.wrapContentWidth(unbounded = true), sized, lines = 1)
}

/** The letter under the finger, where the finger does not cover it. */
@Composable
private fun Preview(fingers: Fingers) {
    val spot = fingers.preview ?: return
    val palette = LocalPalette.current
    val density = LocalDensity.current
    val width = with(density) { maxOf((spot.right - spot.left).toDp() + 8.dp, 52.dp) }
    Box(
        Modifier
            .offset {
                val left = (spot.middle - width.toPx() / 2).coerceIn(0f, (fingers.width - width.toPx()).coerceAtLeast(0f))
                IntOffset(left.roundToInt(), (spot.top + GAP_Y.toPx() / 2 - BUBBLE.toPx()).roundToInt())
            }
            .width(width)
            .height(BUBBLE)
            .shadow(5.dp, CircleShape)
            .background(palette.bubble, CircleShape)
            .clearAndSetSemantics {},
        Alignment.Center,
    ) {
        Letter(fingers.shown(spot.key.text), 26.dp)
        // There is more for those who hold it.
        if (spot.key.more.isNotEmpty()) Words("…", Modifier.align(Alignment.BottomCenter).offset(y = 1.dp), Type.small.copy(lineHeight = 14.sp), palette.ink2, 1)
    }
}

@Composable
private fun Options(fingers: Fingers) {
    val popup = fingers.popup ?: return
    val palette = LocalPalette.current
    val cell = with(LocalDensity.current) { popup.cell.toDp() }
    Row(
        Modifier
            .offset { IntOffset(popup.left.roundToInt(), (popup.spot.top + GAP_Y.toPx() / 2 - BUBBLE.toPx()).roundToInt()) }
            .height(BUBBLE)
            .shadow(8.dp, RoundedCornerShape(14.dp))
            .background(palette.bubble, RoundedCornerShape(14.dp))
            .padding(vertical = 3.dp)
            .clearAndSetSemantics {},
    ) {
        popup.options.forEachIndexed { at, option ->
            val isChosen = at == popup.chosen
            Box(Modifier.width(cell).height(BUBBLE - 6.dp).padding(horizontal = 2.dp).background(if (isChosen) palette.accent else Color.Transparent, RoundedCornerShape(11.dp)), Alignment.Center) {
                Words(option, style = Type.body.copy(fontSize = if (option.length > 2) 13.sp else 21.sp), color = if (isChosen) palette.onAccent else palette.ink, lines = 1)
            }
        }
    }
}

@Composable
private fun Cap(key: Key, caps: Caps, writer: Writer, fingers: Fingers, spaceLabel: String, @DrawableRes enterIcon: Int, isDown: () -> Boolean) {
    val palette = LocalPalette.current
    val ground = when {
        key.act == Act.Enter -> palette.accent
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
        Act.Letters -> "ABC"
        Act.Emoji -> stringResource(R.string.emojis)
        Act.Globe -> stringResource(R.string.other_keyboard)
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
                val corner = CornerRadius(if (key.isRound) size.height / 2 else 8.dp.toPx())
                drawRoundRect(ground, Offset.Zero, size, corner)
                if (isDown()) drawRoundRect(wash, Offset.Zero, size, corner)
            },
        Alignment.Center,
    ) {
        when (key.act) {
            Act.Type -> {
                Letter(label, if (Prefs.stand == Prefs.Stand.Floating) 21.dp else 24.dp)
                if (key.hint.isNotEmpty()) {
                    Words(key.hint, Modifier.align(Alignment.TopEnd).padding(end = 3.dp), Type.small.copy(fontSize = 9.5.sp, lineHeight = 13.sp), palette.ink3, 1)
                }
            }
            Act.Space -> Words(spaceLabel, style = Type.small.copy(fontSize = 13.sp), color = palette.ink2, lines = 1)
            Act.Signs, Act.MoreSigns, Act.Letters -> Letter(label, 16.dp, Type.label.copy(fontWeight = FontWeight.Medium))
            Act.Shift -> Symbol(if (caps.isLocked) R.drawable.kb_shift_lock else if (isLarge) R.drawable.kb_shift_on else R.drawable.kb_shift, tint = palette.ink, size = 28.dp)
            Act.Erase -> Symbol(R.drawable.kb_backspace, tint = palette.ink, size = 27.dp)
            Act.Enter -> Symbol(enterIcon, tint = palette.onAccent, size = 26.dp)
            Act.Emoji -> Symbol(R.drawable.kb_emoji, tint = palette.ink, size = 26.dp)
            Act.Globe -> Symbol(R.drawable.kb_globe, tint = palette.ink, size = 25.dp)
        }
    }
}

/** What lies over the keys has to cover them, even where the keys let something through. */
private val Palette.bubble get() = quietKey.compositeOver(ground)
