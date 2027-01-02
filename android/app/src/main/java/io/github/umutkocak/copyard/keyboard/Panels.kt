package io.github.umutkocak.copyard.keyboard

import android.view.KeyEvent
import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.basicMarquee
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import io.github.umutkocak.copyard.ui.pressable
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

private const val LINES = 3

/** A tool on its way to another place. */
@Stable
private class Drag {
    var tool by mutableStateOf<Tool?>(null)
    var at by mutableStateOf(Offset.Zero)
    val places = HashMap<Tool, Rect>()
}

/** While the menu is put in order, a finger takes the tool along, and it changes places with the one it is left on. */
private fun Modifier.movable(tool: Tool, drag: Drag, isOn: Boolean): Modifier = composed {
    DisposableEffect(tool) { onDispose { drag.places.remove(tool) } }
    val place = onGloballyPositioned { drag.places[tool] = it.boundsInRoot() }
    if (!isOn) return@composed place
    place.alpha(if (drag.tool == tool) 0.3f else 1f).pointerInput(tool) {
        detectDragGestures(
            { start ->
                drag.tool = tool
                drag.at = (drag.places[tool]?.topLeft ?: Offset.Zero) + start
            },
            onDragCancel = { drag.tool = null },
            onDragEnd = {
                val other = drag.places.entries.firstOrNull { it.value.contains(drag.at) }?.key
                if (other != null && other != tool) Prefs.changeTools(Tool.swapped(Tool.sorted(Prefs.tools), tool, other).map { it.name })
                drag.tool = null
            },
        ) { change, by ->
            change.consume()
            drag.at += by
        }
    }
}

/** Everything the keyboard can do besides typing, in an order the user can change. */
@Composable
internal fun MenuPanel(keyboard: ClipKeyboard, height: Dp) {
    val palette = LocalPalette.current
    var isSorting by remember { mutableStateOf(false) }
    val drag = remember { Drag() }
    var origin by remember { mutableStateOf(Offset.Zero) }
    val tools = Tool.sorted(Prefs.tools)
    val pages = tools.drop(Tool.IN_BAR).chunked(LINES * 2)
    val pager = rememberPagerState { pages.size }
    Box(Modifier.onGloballyPositioned { origin = it.positionInRoot() }) {
        Column {
            Bar(arrangement = Arrangement.SpaceBetween) {
                BarButton(R.drawable.kb_close, stringResource(R.string.close), ground = palette.quietKey, tint = palette.quietInk, size = 23.dp) {
                    if (isSorting) isSorting = false else keyboard.mode = Mode.Letters
                }
                tools.take(Tool.IN_BAR).forEach { tool ->
                    BarButton(tool.icon, stringResource(tool.title), Modifier.movable(tool, drag, isSorting), tool.size, if (isSorting) palette.key else Color.Transparent) { if (!isSorting) keyboard.use(tool) }
                }
                VoiceButton(keyboard)
            }
            HorizontalPager(pager, Modifier.fillMaxWidth().height(height * 0.755f), userScrollEnabled = !isSorting) { page ->
                Column(Modifier.fillMaxSize().padding(start = 24.dp, end = 24.dp, top = height * 0.07f), Arrangement.spacedBy(8.dp)) {
                    val rows = pages.getOrElse(page) { emptyList() }.chunked(2)
                    for (at in 0 until LINES) Row(Modifier.weight(1f), Arrangement.spacedBy(8.dp)) {
                        for (side in 0..1) {
                            val tool = rows.getOrNull(at)?.getOrNull(side)
                            if (tool == null) Spacer(Modifier.weight(1f)) else MenuTile(tool, Modifier.weight(1f).movable(tool, drag, isSorting)) { if (!isSorting) keyboard.use(tool) }
                        }
                    }
                }
            }
            Box(Modifier.fillMaxWidth().height(height * 0.245f).padding(horizontal = 24.dp)) {
                if (isSorting) {
                    Words(stringResource(R.string.drag_hint), Modifier.align(Alignment.CenterStart), Type.small, palette.ink2)
                } else if (pages.size > 1) {
                    Row(Modifier.align(Alignment.Center).offset(y = 13.dp), Arrangement.spacedBy(6.dp)) {
                        pages.indices.forEach { Box(Modifier.size(6.dp).background(palette.ink.copy(alpha = if (it == pager.currentPage) 0.45f else 0.2f), CircleShape)) }
                    }
                }
                val edit = stringResource(if (isSorting) R.string.done else R.string.edit_menu)
                Box(
                    Modifier.align(Alignment.CenterEnd).offset(y = 13.dp).size(71.5.dp, 31.5.dp).pressable(label = edit) { isSorting = !isSorting }
                        .background(if (isSorting) palette.tonal else Color.Transparent, CircleShape).border(1.dp, if (isSorting) Color.Transparent else palette.ink.copy(alpha = 0.45f), CircleShape),
                    Alignment.Center,
                ) { Symbol(if (isSorting) R.drawable.kb_done else R.drawable.kb_pencil, tint = palette.ink.copy(alpha = if (isSorting) 1f else 0.5f), size = 22.dp, label = edit) }
            }
        }
        val moved = drag.tool
        if (moved != null) {
            Box(
                Modifier.offset { (drag.at - origin).let { IntOffset((it.x - 22.dp.toPx()).roundToInt(), (it.y - 22.dp.toPx()).roundToInt()) } }
                    .size(44.dp).shadow(6.dp, CircleShape).background(palette.quietKey.copy(alpha = 1f), CircleShape),
                Alignment.Center,
            ) { Symbol(moved.icon, tint = palette.ink, size = minOf(moved.size, 32.dp)) }
        }
    }
}

@Composable
private fun MenuTile(tool: Tool, modifier: Modifier, onClick: () -> Unit) {
    val palette = LocalPalette.current
    val text = stringResource(tool.title)
    Row(
        modifier.fillMaxHeight().pressable(onClick = onClick).background(if (tool.isOn) palette.tonal else palette.key, CircleShape).padding(start = 16.dp, end = 16.5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(28.dp), Alignment.Center) { Symbol(tool.icon, tint = palette.ink, size = minOf(tool.size * 1.21f, 34.dp)) }
        // What is too long goes past once, so that one can read all of it.
        Words(text, Modifier.padding(start = 12.dp).weight(1f).fading().basicMarquee(iterations = 3, repeatDelayMillis = 900, initialDelayMillis = 900), Type.body.copy(fontSize = 14.5.sp, lineHeight = 20.sp, letterSpacing = 0.sp), lines = 1)
        if (tool.opens) Symbol(R.drawable.kb_chevron, tint = palette.ink, size = 24.dp)
    }
}

/** What goes on beyond the right edge grows pale there. */
private fun Modifier.fading() = graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen).drawWithContent {
    drawContent()
    val from = size.width - 10.dp.toPx()
    drawRect(Brush.horizontalGradient(listOf(Color.Black, Color.Transparent), from, size.width), Offset(from, 0f), blendMode = BlendMode.DstIn)
}

/** For what is hard with a finger in the text itself: moving, choosing, copying. */
@Composable
internal fun EditPanel(keyboard: ClipKeyboard, height: Dp) {
    var selects by remember { mutableStateOf(false) }
    TitleBar(stringResource(R.string.edit_text), { keyboard.mode = Mode.Letters })
    val gap = Arrangement.spacedBy(8.dp)
    Column(Modifier.fillMaxWidth().height(height).padding(start = 6.4.dp, end = 6.4.dp, bottom = 4.dp), gap) {
        Row(Modifier.weight(3f), gap) {
            EditKey(R.drawable.kb_left, stringResource(R.string.left)) { keyboard.go(KeyEvent.KEYCODE_DPAD_LEFT, selects) }
            Column(Modifier.weight(1f), gap) {
                EditKey(R.drawable.kb_up, stringResource(R.string.up)) { keyboard.go(KeyEvent.KEYCODE_DPAD_UP, selects) }
                EditKey(null, stringResource(R.string.select), isOn = selects, repeats = false) { selects = !selects }
                EditKey(R.drawable.kb_down, stringResource(R.string.down)) { keyboard.go(KeyEvent.KEYCODE_DPAD_DOWN, selects) }
            }
            EditKey(R.drawable.kb_right, stringResource(R.string.right)) { keyboard.go(KeyEvent.KEYCODE_DPAD_RIGHT, selects) }
            Column(Modifier.weight(1f), gap) {
                // Once something is selected, there is nothing left to select, but something to cut.
                if (keyboard.hasSelection) {
                    EditKey(null, stringResource(R.string.cut), isQuiet = true, repeats = false) {
                        keyboard.ask(android.R.id.cut)
                        selects = false
                    }
                } else {
                    EditKey(null, stringResource(R.string.select_all), isQuiet = true, repeats = false) { keyboard.ask(android.R.id.selectAll) }
                }
                EditKey(null, stringResource(R.string.copy), isQuiet = true, repeats = false, isEnabled = keyboard.hasSelection) {
                    keyboard.ask(android.R.id.copy)
                    selects = false
                }
                EditKey(null, stringResource(R.string.stack_next), isQuiet = true, repeats = false) { keyboard.ask(android.R.id.paste) }
            }
        }
        Row(Modifier.weight(0.94f), gap) {
            // As wide as three keys above with what is between them.
            Row(Modifier.weight(3.18f), gap) {
                EditKey(R.drawable.kb_start, stringResource(R.string.to_start), repeats = false) { keyboard.go(KeyEvent.KEYCODE_MOVE_HOME, selects) }
                EditKey(R.drawable.kb_end, stringResource(R.string.to_end), repeats = false) { keyboard.go(KeyEvent.KEYCODE_MOVE_END, selects) }
            }
            Row(Modifier.weight(1f)) { EditKey(R.drawable.kb_backspace, stringResource(R.string.erase), isQuiet = true) { keyboard.erase() } }
        }
    }
}

@Composable
private fun ColumnScope.EditKey(
    @DrawableRes icon: Int?,
    label: String,
    isOn: Boolean = false,
    isQuiet: Boolean = false,
    repeats: Boolean = true,
    isEnabled: Boolean = true,
    onPress: () -> Unit,
) = Row(Modifier.weight(1f)) { EditKey(icon, label, isOn, isQuiet, repeats, isEnabled, onPress) }

@Composable
private fun RowScope.EditKey(
    @DrawableRes icon: Int?,
    label: String,
    isOn: Boolean = false,
    isQuiet: Boolean = false,
    repeats: Boolean = true,
    isEnabled: Boolean = true,
    onPress: () -> Unit,
) {
    val palette = LocalPalette.current
    var isDown by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(7.dp)
    Box(
        Modifier.weight(1f).fillMaxHeight()
            .repeating(label, repeats, isEnabled, { isDown = it }, onPress)
            .background(if (isOn) palette.accent else if (isQuiet) palette.quietKey else palette.key, shape)
            .background(if (isDown) palette.ink.copy(alpha = 0.14f) else Color.Transparent, shape),
        Alignment.Center,
    ) {
        val ink = if (isOn) palette.onAccent else if (isQuiet) palette.quietInk else palette.ink
        val tint = if (isEnabled) ink else ink.copy(alpha = 0.35f)
        if (icon != null) Symbol(icon, tint = tint, size = if (icon == R.drawable.kb_backspace) 34.dp else 26.dp) else Words(label, Modifier.padding(horizontal = 4.dp), Type.body.copy(fontSize = 14.5.sp, lineHeight = 18.sp, letterSpacing = 0.sp), tint, 1)
    }
}

/** A key that acts as soon as it is touched, and again and again while it is held. */
@Composable
internal fun Modifier.repeating(label: String, repeats: Boolean = true, isEnabled: Boolean = true, onDown: (Boolean) -> Unit = {}, onPress: () -> Unit): Modifier {
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val press by rememberUpdatedState(onPress)
    val canPress by rememberUpdatedState(isEnabled)
    val tell by rememberUpdatedState(onDown)
    return semantics {
        role = Role.Button
        contentDescription = label
        onClick {
            if (canPress) press()
            true
        }
    }.pointerInput(repeats) {
        awaitEachGesture {
            awaitFirstDown()
            if (canPress) {
                tell(true)
                if (Prefs.vibrates) haptics.performHapticFeedback(HapticFeedbackType.KeyboardTap)
                press()
                val again = if (!repeats) null else scope.launch {
                    delay(380)
                    while (true) {
                        press()
                        delay(55)
                    }
                }
                waitForUpOrCancellation()
                again?.cancel()
                tell(false)
            }
        }
    }
}
