package io.github.umutkocak.copyard.keyboard

import android.view.MotionEvent
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInteropFilter
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Prefs.Stand
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.QuietButton
import io.github.umutkocak.copyard.ui.RoundButton
import io.github.umutkocak.copyard.ui.Symbol
import kotlin.math.roundToInt

/** Where the keyboard stands: over the whole width, on the side of one thumb, or floating over the app. */
@Composable
internal fun Frame(keyboard: ClipKeyboard, isLow: Boolean, content: @Composable () -> Unit) {
    val palette = LocalPalette.current
    val density = LocalDensity.current
    val bars = with(density) { keyboard.bars.let { PaddingValues(it.left.toDp(), 0.dp, it.right.toDp(), it.bottom.toDp()) } }
    SideEffect { keyboard.palette = palette }
    LaunchedEffect(palette.isDark, keyboard.opened) { keyboard.tellLook(palette.isDark) }
    val stand = Prefs.stand
    if (stand == Stand.Floating) {
        Floating(keyboard, bars, content)
        return
    }
    val backdrop = LocalBackdrop.current
    val picture = if (backdrop == Backdrop.Picture) KeyboardPicture.get(LocalContext.current) else null
    Box(Modifier.backdrop(palette.ground, backdrop, picture)) {
        Row(Modifier.fillMaxWidth().padding(bars).padding(bottom = if (isLow) 0.dp else Prefs.raise.dp), verticalAlignment = Alignment.CenterVertically) {
            val isNarrow = !isLow && stand != Stand.Full
            if (isNarrow && stand == Stand.Right) Side(Stand.Left, R.drawable.ic_chevron_left)
            Box(Modifier.weight(1f)) { content() }
            if (isNarrow && stand == Stand.Left) Side(Stand.Right, R.drawable.ic_chevron_right)
        }
    }
}

/** What is beside a keyboard for one hand: the whole width again, or the other hand. */
@Composable
private fun Side(other: Stand, icon: Int) {
    Column(Modifier.width(58.dp), Arrangement.spacedBy(26.dp), Alignment.CenterHorizontally) {
        QuietButton(R.drawable.ic_maximize, stringResource(R.string.whole_width), tint = LocalPalette.current.ink, size = 25.dp, area = 48.dp) { Prefs.changeStand(Stand.Full) }
        QuietButton(icon, stringResource(R.string.other_side), tint = LocalPalette.current.ink, size = 25.dp, area = 48.dp) { Prefs.changeStand(other) }
    }
}

/**
 * The window of the keyboard is as large as the screen then, but only the panel takes touches. See
 * `onComputeInsets`.
 */
@Composable
private fun Floating(keyboard: ClipKeyboard, bars: PaddingValues, content: @Composable () -> Unit) {
    val palette = LocalPalette.current
    val backdrop = LocalBackdrop.current
    val picture = if (backdrop == Backdrop.Picture) KeyboardPicture.get(LocalContext.current) else null
    BoxWithConstraints(Modifier.fillMaxSize().padding(bars)) {
        var panel by remember { mutableStateOf(IntSize.Zero) }
        val room = IntSize(constraints.maxWidth, constraints.maxHeight)
        Column(
            Modifier
                .offset { IntOffset(((room.width - panel.width) * Prefs.floatsAt.first).roundToInt(), ((room.height - panel.height) * Prefs.floatsAt.second).roundToInt()) }
                .width(minOf(maxWidth * 0.82f, 420.dp))
                .onSizeChanged { panel = it }
                .onGloballyPositioned { keyboard.seePanel(it.boundsInWindow()) }
                .shadow(14.dp, RoundedCornerShape(22.dp))
                .clip(RoundedCornerShape(22.dp))
                .backdrop(palette.ground, backdrop, picture)
                // What falls beside a key is not for the app behind.
                .pointerInput(Unit) {},
        ) {
            content()
            val label = stringResource(R.string.move)
            Box(
                Modifier.fillMaxWidth().height(28.dp).semantics { contentDescription = label }.dragOnScreen { dx, dy ->
                    val (x, y) = Prefs.floatsAt
                    val (width, height) = room.width - panel.width to room.height - panel.height
                    Prefs.changeFloatsAt(if (width > 0) x + dx / width else x, if (height > 0) y + dy / height else y)
                },
                Alignment.Center,
            ) { Box(Modifier.width(44.dp).height(4.dp).background(palette.ink3, CircleShape)) }
        }
    }
}

/**
 * How far a finger goes on the screen. The thing under it moves along, so its own measure would be wrong.
 */
@OptIn(ExperimentalComposeUiApi::class)
private fun Modifier.dragOnScreen(onMove: (Float, Float) -> Unit): Modifier = composed {
    val move by rememberUpdatedState(onMove)
    val last = remember { FloatArray(2) }
    pointerInteropFilter { event ->
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                last[0] = event.rawX
                last[1] = event.rawY
            }
            MotionEvent.ACTION_MOVE -> {
                val (dx, dy) = event.rawX - last[0] to event.rawY - last[1]
                last[0] = event.rawX
                last[1] = event.rawY
                move(dx, dy)
            }
        }
        true
    }
}

/** Over the letters: the upper edge makes the keys higher or lower, and the middle lifts the whole keyboard. */
@Composable
internal fun ResizeFrame(modifier: Modifier, onDone: () -> Unit) {
    val palette = LocalPalette.current
    val density = LocalDensity.current.density
    // Whole dp would lose the small steps of a slow finger.
    var row by remember { mutableFloatStateOf(Prefs.rowHeight.toFloat()) }
    var raise by remember { mutableFloatStateOf(Prefs.raise.toFloat()) }
    val rows = 4 + if (hasDigits()) DIGITS_ROW else 0f
    Box(
        // The keys below rest for now.
        modifier.pointerInput(Unit) {}
            .background(palette.ground.copy(alpha = 0.86f))
            .border(2.dp, palette.accentInk, RoundedCornerShape(14.dp)),
    ) {
        val height = stringResource(R.string.key_size)
        Box(
            Modifier.align(Alignment.TopCenter).fillMaxWidth().height(44.dp).semantics { contentDescription = height }.dragOnScreen { _, dy ->
                row = (row - dy / density / rows).coerceIn(Prefs.ROWS.first.toFloat(), Prefs.ROWS.last.toFloat())
                if (row.roundToInt() != Prefs.rowHeight) Prefs.changeRowHeight(row.roundToInt())
            },
            Alignment.TopCenter,
        ) { Box(Modifier.padding(top = 9.dp).width(64.dp).height(6.dp).background(palette.accentInk, CircleShape)) }
        Row(Modifier.align(Alignment.Center), Arrangement.spacedBy(26.dp), Alignment.CenterVertically) {
            RoundButton(R.drawable.ic_reset, stringResource(R.string.reset)) {
                row = Prefs.ROW.toFloat()
                raise = 0f
                Prefs.changeRowHeight(Prefs.ROW)
                Prefs.changeRaise(0)
            }
            // A floating one goes anywhere by its own handle.
            val lift = stringResource(R.string.raise)
            if (Prefs.stand != Stand.Floating) Box(
                Modifier.size(66.dp).semantics { contentDescription = lift }.dragOnScreen { _, dy ->
                    raise = (raise - dy / density).coerceIn(Prefs.RAISES.first.toFloat(), Prefs.RAISES.last.toFloat())
                    if (raise.roundToInt() != Prefs.raise) Prefs.changeRaise(raise.roundToInt())
                }.background(palette.accent, CircleShape),
                Alignment.Center,
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Symbol(R.drawable.ic_arrow_up, tint = palette.onAccent)
                    Symbol(R.drawable.ic_arrow_down, tint = palette.onAccent)
                }
            }
            RoundButton(R.drawable.ic_check, stringResource(R.string.done), onClick = onDone)
        }
    }
}
