package io.github.umutkocak.copyard.keyboard

import android.view.KeyEvent
import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Gifs
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Prefs.Stand
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.QuietButton
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import io.github.umutkocak.copyard.ui.pressable
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Everything the keyboard can do besides typing. */
@Composable
internal fun MenuPanel(keyboard: ClipKeyboard, height: Dp) {
    val palette = LocalPalette.current
    Row(Modifier.fillMaxWidth().height(BAR).padding(horizontal = 4.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        QuietButton(R.drawable.ic_dismiss, stringResource(R.string.close), Modifier.padding(2.dp).background(palette.quietKey, CircleShape), palette.ink, area = 38.dp) { keyboard.mode = Mode.Letters }
        QuietButton(R.drawable.ic_clipboard, stringResource(R.string.clips), tint = palette.accentInk) { keyboard.mode = Mode.Clips }
        if (Gifs.isPossible) QuietButton(R.drawable.ic_gif, "GIF", tint = palette.ink, size = 24.dp) { keyboard.mode = Mode.Gifs }
        QuietButton(R.drawable.ic_translate, stringResource(R.string.translate), tint = palette.ink, onClick = keyboard::beginTranslation)
        QuietButton(R.drawable.ic_settings, stringResource(R.string.settings), tint = palette.ink, onClick = keyboard::openSettings)
        VoiceButton(keyboard)
    }
    LazyVerticalGrid(
        GridCells.Fixed(2),
        Modifier.fillMaxWidth().height(height),
        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        item { Tile(R.drawable.ic_resize, stringResource(R.string.resize)) { keyboard.mode = Mode.Resize } }
        item { Tile(R.drawable.ic_text_cursor, stringResource(R.string.edit_text)) { keyboard.mode = Mode.Edit } }
        item {
            val isOn = Prefs.stand == Stand.Left || Prefs.stand == Stand.Right
            Tile(R.drawable.ic_one_hand, stringResource(R.string.one_hand), isOn) {
                Prefs.changeStand(if (isOn) Stand.Full else Stand.Right)
                keyboard.mode = Mode.Letters
            }
        }
        item {
            val isOn = Prefs.stand == Stand.Floating
            Tile(R.drawable.ic_float, stringResource(R.string.floating), isOn) {
                Prefs.changeStand(if (isOn) Stand.Full else Stand.Floating)
                keyboard.mode = Mode.Letters
            }
        }
        item { Tile(R.drawable.ic_globe, stringResource(R.string.other_keyboard), onClick = keyboard::leave) }
        item { Tile(R.drawable.ic_digits, stringResource(R.string.digits), Prefs.hasDigits) { Prefs.changeDigits(!Prefs.hasDigits) } }
        item {
            val names = listOf(R.string.look_system, R.string.look_light, R.string.look_dark)
            Tile(R.drawable.ic_look, stringResource(names[Prefs.look.ordinal])) { Prefs.changeLook(Prefs.Look.entries[(Prefs.look.ordinal + 1) % names.size]) }
        }
        item { Tile(R.drawable.ic_undo, stringResource(R.string.undo)) { keyboard.press(KeyEvent.KEYCODE_Z, KeyEvent.META_CTRL_ON) } }
    }
}

@Composable
private fun Tile(@DrawableRes icon: Int, text: String, isOn: Boolean = false, onClick: () -> Unit) {
    val palette = LocalPalette.current
    Row(
        Modifier.fillMaxWidth().height(50.dp).pressable(onClick = onClick)
            .background(if (isOn) palette.accentInk.copy(alpha = 0.24f).compositeOver(palette.ground) else palette.key, CircleShape)
            .padding(horizontal = 18.dp),
        Arrangement.spacedBy(13.dp),
        Alignment.CenterVertically,
    ) {
        Symbol(icon, tint = if (isOn) palette.accentInk else palette.ink, size = 22.dp)
        Words(text, style = Type.label, lines = 1)
    }
}

/** For what is hard with a finger in the text itself: moving, choosing, copying. */
@Composable
internal fun EditPanel(keyboard: ClipKeyboard, height: Dp) {
    val palette = LocalPalette.current
    var selects by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth().height(BAR).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        QuietButton(R.drawable.ic_arrow_left, stringResource(R.string.back), tint = palette.ink) { keyboard.mode = Mode.Letters }
        Words(stringResource(R.string.edit_text), Modifier.padding(start = 4.dp).weight(1f), Type.label, lines = 1)
        QuietButton(R.drawable.ic_undo, stringResource(R.string.undo), tint = palette.ink) { keyboard.press(KeyEvent.KEYCODE_Z, KeyEvent.META_CTRL_ON) }
        QuietButton(R.drawable.ic_redo, stringResource(R.string.redo), tint = palette.ink) { keyboard.press(KeyEvent.KEYCODE_Z, KeyEvent.META_CTRL_ON or KeyEvent.META_SHIFT_ON) }
    }
    Column(Modifier.fillMaxWidth().height(height).padding(start = 6.dp, end = 6.dp, bottom = 6.dp), Arrangement.spacedBy(6.dp)) {
        val line = Modifier.fillMaxWidth().weight(1f)
        val gap = Arrangement.spacedBy(6.dp)
        Row(line, gap) {
            EditKey(R.drawable.ic_to_start, stringResource(R.string.to_start), repeats = false) { keyboard.go(KeyEvent.KEYCODE_MOVE_HOME, selects) }
            EditKey(R.drawable.ic_arrow_up, stringResource(R.string.up)) { keyboard.go(KeyEvent.KEYCODE_DPAD_UP, selects) }
            EditKey(R.drawable.ic_to_end, stringResource(R.string.to_end), repeats = false) { keyboard.go(KeyEvent.KEYCODE_MOVE_END, selects) }
            EditKey(R.drawable.ic_select_all, stringResource(R.string.all), 1.5f, repeats = false, hasText = true) { keyboard.ask(android.R.id.selectAll) }
        }
        Row(line, gap) {
            EditKey(R.drawable.ic_arrow_left, stringResource(R.string.left)) { keyboard.go(KeyEvent.KEYCODE_DPAD_LEFT, selects) }
            EditKey(null, stringResource(R.string.select), isOn = selects, repeats = false, hasText = true) { selects = !selects }
            EditKey(R.drawable.ic_arrow_right, stringResource(R.string.right)) { keyboard.go(KeyEvent.KEYCODE_DPAD_RIGHT, selects) }
            EditKey(R.drawable.ic_copy, stringResource(R.string.copy), 1.5f, repeats = false, hasText = true, isEnabled = keyboard.hasSelection) {
                keyboard.ask(android.R.id.copy)
                selects = false
            }
        }
        Row(line, gap) {
            EditKey(R.drawable.ic_cut, stringResource(R.string.cut), repeats = false, isEnabled = keyboard.hasSelection) {
                keyboard.ask(android.R.id.cut)
                selects = false
            }
            EditKey(R.drawable.ic_arrow_down, stringResource(R.string.down)) { keyboard.go(KeyEvent.KEYCODE_DPAD_DOWN, selects) }
            EditKey(R.drawable.ic_backspace, stringResource(R.string.erase)) { keyboard.erase() }
            EditKey(R.drawable.ic_paste, stringResource(R.string.stack_next), 1.5f, repeats = false, hasText = true) { keyboard.ask(android.R.id.paste) }
        }
    }
}

@Composable
private fun RowScope.EditKey(
    @DrawableRes icon: Int?,
    label: String,
    width: Float = 1f,
    isOn: Boolean = false,
    repeats: Boolean = true,
    hasText: Boolean = false,
    isEnabled: Boolean = true,
    onPress: () -> Unit,
) {
    val palette = LocalPalette.current
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val press by rememberUpdatedState(onPress)
    val canPress by rememberUpdatedState(isEnabled)
    var isDown by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(12.dp)
    Row(
        Modifier.weight(width).fillMaxHeight()
            .semantics {
                role = Role.Button
                contentDescription = label
                onClick {
                    if (canPress) press()
                    true
                }
            }
            .pointerInput(repeats) {
                awaitEachGesture {
                    awaitFirstDown()
                    if (canPress) {
                        isDown = true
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
                        isDown = false
                    }
                }
            }
            .background(if (isOn) palette.accent else if (hasText) palette.quietKey else palette.key, shape)
            .background(if (isDown) palette.ink.copy(alpha = 0.14f) else Color.Transparent, shape),
        Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        Alignment.CenterVertically,
    ) {
        val ink = if (isOn) Color.White else if (isEnabled) palette.ink else palette.ink3.copy(alpha = 0.4f)
        if (icon != null) Symbol(icon, tint = ink, size = 21.dp)
        if (hasText) Words(label, style = Type.label, color = ink, lines = 1)
    }
}
