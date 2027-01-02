package io.github.umutkocak.copyard.keyboard

import android.view.MotionEvent
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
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
import androidx.compose.ui.graphics.compositeOver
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
import androidx.compose.ui.unit.sp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Prefs.Stand
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.QuietButton
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import io.github.umutkocak.copyard.ui.pressable
import kotlin.math.roundToInt

/** Between the keys and what Android has below them. */
private val FOOT = 6.dp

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
        Row(Modifier.fillMaxWidth().padding(bars).padding(bottom = if (isLow) 0.dp else FOOT + Prefs.raise.dp), verticalAlignment = Alignment.CenterVertically) {
            val isNarrow = !isLow && stand != Stand.Full
            if (isNarrow && stand == Stand.Right) Side(keyboard, Stand.Left, R.drawable.kb_left)
            Box(Modifier.weight(1f)) { content() }
            if (isNarrow && stand == Stand.Left) Side(keyboard, Stand.Right, R.drawable.kb_right)
        }
    }
}

/** What is beside a keyboard for one hand: the whole width again, the other hand, or another size. */
@Composable
private fun Side(keyboard: ClipKeyboard, other: Stand, icon: Int) {
    val palette = LocalPalette.current
    val circle = Modifier.background(palette.key, CircleShape)
    Column(Modifier.width(72.dp), Arrangement.spacedBy(16.dp), Alignment.CenterHorizontally) {
        QuietButton(R.drawable.kb_expand, stringResource(R.string.whole_width), circle, palette.ink, 21.dp, 36.dp) { Prefs.changeStand(Stand.Full) }
        QuietButton(icon, stringResource(R.string.other_side), circle, palette.ink, 22.dp, 36.dp) { Prefs.changeStand(other) }
        QuietButton(R.drawable.kb_resize, stringResource(R.string.resize), circle, palette.ink, 21.dp, 36.dp) { keyboard.mode = Mode.Resize }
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

/** Over the letters: the upper edge makes the keys higher or lower, and the middle or the lower edge lifts them all. */
@Composable
internal fun ResizeFrame(modifier: Modifier, onDone: () -> Unit) {
    val palette = LocalPalette.current
    val density = LocalDensity.current.density
    // Whole dp would lose the small steps of a slow finger.
    var row by remember { mutableFloatStateOf(Prefs.rowHeight.toFloat()) }
    var raise by remember { mutableFloatStateOf(Prefs.raise.toFloat()) }
    val rows = rows()
    // A floating one goes anywhere by its own handle.
    val canRise = Prefs.stand != Stand.Floating
    val lift = { _: Float, dy: Float ->
        raise = (raise - dy / density).coerceIn(Prefs.RAISES.first.toFloat(), Prefs.RAISES.last.toFloat())
        if (raise.roundToInt() != Prefs.raise) Prefs.changeRaise(raise.roundToInt())
    }
    Box(
        // The keys below rest for now.
        modifier.pointerInput(Unit) {}
            .background(palette.ground.copy(alpha = 0.72f), FRAME)
            .border(2.dp, palette.accentInk, FRAME),
    ) {
        Handle(Alignment.TopCenter, stringResource(R.string.key_size)) { _, dy ->
            row = (row - dy / density / rows).coerceIn(Prefs.ROWS.first.toFloat(), Prefs.ROWS.last.toFloat())
            if (row.roundToInt() != Prefs.rowHeight) Prefs.changeRowHeight(row.roundToInt())
        }
        val rise = stringResource(R.string.raise)
        if (canRise) Handle(Alignment.BottomCenter, rise, lift)
        Row(Modifier.align(Alignment.Center), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
            Pill(R.drawable.kb_reset, stringResource(R.string.reset)) {
                row = Prefs.ROW.toFloat()
                raise = 0f
                Prefs.changeRowHeight(Prefs.ROW)
                Prefs.changeRaise(0)
            }
            if (canRise) {
                Box(Modifier.size(42.dp).semantics { contentDescription = rise }.dragOnScreen(lift).background(palette.ground, CircleShape), Alignment.Center) {
                    Symbol(R.drawable.kb_move, tint = palette.ink, size = 22.dp)
                }
            }
            Pill(R.drawable.kb_done, stringResource(R.string.done), onDone)
        }
    }
}

private val FRAME = RoundedCornerShape(24.dp)

@Composable
private fun BoxScope.Handle(place: Alignment, label: String, onMove: (Float, Float) -> Unit) = Box(
    Modifier.align(place).fillMaxWidth().height(46.dp).semantics { contentDescription = label }.dragOnScreen(onMove).padding(vertical = 15.dp),
    place,
) { Box(Modifier.size(40.dp, 4.dp).background(LocalPalette.current.accentInk, CircleShape)) }

@Composable
private fun Pill(icon: Int, text: String, onClick: () -> Unit) {
    val palette = LocalPalette.current
    Row(
        Modifier.height(40.dp).pressable(onClick = onClick).background(palette.quietKey.compositeOver(palette.ground), CircleShape).padding(start = 15.dp, end = 20.dp),
        Arrangement.spacedBy(9.dp),
        Alignment.CenterVertically,
    ) {
        Symbol(icon, tint = palette.quietInk, size = 19.dp)
        Words(text, style = Type.body.copy(fontSize = 14.5.sp, letterSpacing = 0.sp), color = palette.quietInk, lines = 1)
    }
}
