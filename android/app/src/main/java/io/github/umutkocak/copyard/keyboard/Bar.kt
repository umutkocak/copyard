package io.github.umutkocak.copyard.keyboard

import android.view.View
import android.view.ViewGroup
import androidx.annotation.DrawableRes
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Clip
import io.github.umutkocak.copyard.core.Face
import io.github.umutkocak.copyard.core.Phone
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Stack
import io.github.umutkocak.copyard.core.labelOf
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.QuietButton
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import io.github.umutkocak.copyard.ui.pressable
import io.github.umutkocak.copyard.ui.thumbnail
import kotlin.math.roundToInt

/** The line over the keys. */
internal val BAR = 47.7.dp

/** How large the circles and the pills in it are. */
internal val ROUND = 34.2.dp

/** What is in it stands a little above its middle, because the keys below bring some room of their own. */
@Composable
internal fun Bar(modifier: Modifier = Modifier, arrangement: Arrangement.Horizontal = Arrangement.Start, content: @Composable RowScope.() -> Unit) =
    Row(modifier.fillMaxWidth().height(BAR).padding(start = 1.2.dp, end = 1.2.dp, bottom = 4.6.dp), arrangement, Alignment.CenterVertically, content)

/** An icon in the bar, on a circle if it has a `ground`. */
@Composable
internal fun BarButton(
    @DrawableRes icon: Int,
    label: String,
    modifier: Modifier = Modifier,
    size: Dp = 24.dp,
    ground: Color = Color.Transparent,
    tint: Color = LocalPalette.current.ink,
    onClick: () -> Unit,
) {
    Box(
        modifier.size(44.dp, 43.dp).clickable(remember { MutableInteractionSource() }, ripple(bounded = false, radius = 21.dp), role = Role.Button, onClick = onClick),
        Alignment.Center,
    ) {
        Box(Modifier.size(ROUND).background(ground, CircleShape))
        Symbol(icon, tint = tint, size = size, label = label)
    }
}

/** The bar of a panel: the way back to the letters, and what the panel is called. */
@Composable
internal fun TitleBar(title: String, onBack: () -> Unit, more: @Composable RowScope.() -> Unit = {}) = Bar {
    BarButton(R.drawable.kb_back, stringResource(R.string.back), ground = LocalPalette.current.key, onClick = onBack)
    Title(title, Modifier.padding(start = 7.dp).weight(1f))
    more()
}

@Composable
internal fun Title(text: String, modifier: Modifier = Modifier) =
    Words(text, modifier, Type.body.copy(fontSize = 20.5.sp, lineHeight = 26.sp, letterSpacing = 0.sp), lines = 1)

/** A word or two in a pill of the bar. */
@Composable
private fun BarChip(text: String, modifier: Modifier = Modifier, start: Dp = 11.dp, label: String? = null, onClick: () -> Unit, icon: @Composable () -> Unit) {
    val palette = LocalPalette.current
    Row(
        modifier.height(ROUND).pressable(label = label, onClick = onClick).clip(CircleShape).background(palette.key).padding(start = start, end = 14.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        icon()
        Words(text, style = Type.body.copy(fontSize = 15.5.sp, letterSpacing = 0.sp), lines = 1)
    }
}

/**
 * Over the letters: what was just copied, words that fit what is being typed, or else the tools. Whatever it is, the
 * menu is on the left and the microphone on the right.
 */
@Composable
internal fun LettersBar(keyboard: ClipKeyboard) {
    // Somebody writes the password that unlocks the phone.
    if (Phone.isBarred) return Bar {}
    val palette = LocalPalette.current
    val tools = Tool.sorted(Prefs.tools).take(Tool.IN_BAR)
    val (copied, undo) = keyboard.copied to keyboard.undo
    val hints = keyboard.hints
    val guess = hints.guess
    // What is typed stands on the left, as it is, so that one can insist on it.
    val words = if (guess.typed.isEmpty()) guess.words else listOf(guess.typed) + guess.words
    val isQuiet = keyboard.fills.isEmpty() && copied == null && undo == null && !keyboard.stepsBack && words.isEmpty()
    Bar(arrangement = if (isQuiet) Arrangement.SpaceBetween else Arrangement.Start) {
        BarButton(R.drawable.kb_menu, stringResource(R.string.more), size = 25.dp) { keyboard.mode = Mode.Menu }
        when {
            isQuiet -> tools.forEach { tool ->
                // A picture can still be copied where a field takes none.
                val isPale = (tool == Tool.Gifs || tool == Tool.Stickers) && !keyboard.takesPictures
                BarButton(tool.icon, stringResource(tool.title), size = tool.size, tint = if (isPale) palette.ink.copy(alpha = 0.34f) else palette.ink) { keyboard.use(tool) }
            }
            keyboard.fills.isNotEmpty() -> Fills(keyboard.fills, Modifier.weight(1f).padding(horizontal = 4.dp))
            copied != null || undo != null || keyboard.stepsBack -> Row(Modifier.weight(1f), Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), Alignment.CenterVertically) {
                if (copied != null) CopiedChip(copied, Modifier.weight(1f, fill = false)) { keyboard.insertCopied() }
                if (undo != null) BarChip(stringResource(R.string.undo), onClick = undo) { Symbol(R.drawable.kb_undo, tint = palette.ink, size = 20.dp) }
                if (keyboard.stepsBack) {
                    BarChip(stringResource(R.string.undo), onClick = keyboard::stepBack) { Symbol(R.drawable.kb_undo, tint = palette.ink, size = 20.dp) }
                    BarChip(stringResource(R.string.redo), onClick = keyboard::stepOn) { Symbol(R.drawable.ic_redo, tint = palette.ink, size = 20.dp) }
                }
            }
            else -> Hints(keyboard, words)
        }
        VoiceButton(keyboard)
    }
}

/** What was copied last, one tap away from the field. A picture shows itself. */
@Composable
private fun CopiedChip(clip: Clip, modifier: Modifier, onClick: () -> Unit) {
    val palette = LocalPalette.current
    val isPicture = clip.face is Face.Image
    val picture = if (isPicture) thumbnail(clip.id) else null
    // A picture from no app is one the phone has made of its screen.
    val name = if (isPicture) stringResource(if (clip.app == null && clip.device == null) R.string.screenshot else R.string.picture) else labelOf(clip)
    BarChip(name, modifier.widthIn(max = 150.dp), if (isPicture) 4.7.dp else 11.dp, stringResource(R.string.stack_next), onClick) {
        if (picture != null) {
            Image(picture, null, Modifier.size(25.dp).clip(CircleShape), Alignment.TopCenter, ContentScale.Crop)
        } else {
            Symbol(if (isPicture) R.drawable.ic_image else R.drawable.kb_clipboard, tint = palette.ink, size = 21.dp)
        }
    }
}

@Composable
private fun RowScope.Hints(keyboard: ClipKeyboard, words: List<String>) {
    val palette = LocalPalette.current
    val hints = keyboard.hints
    val emoji = hints.emoji
    val line = Modifier.width(1.dp).height(24.dp).background(palette.line)
    val shown = words.take(if (emoji == null) 3 else 2)
    shown.forEachIndexed { at, word ->
        if (at > 0) Box(line)
        // The one in the middle is the likeliest, and has the most room.
        Hint(word, if (at == 1) 1.13f else 1f, isAlone = shown.size == 1 && emoji == null, isSure = Prefs.corrects && word == hints.guess.fix, onHold = { keyboard.forget(word) }) { keyboard.complete(word) }
    }
    if (emoji != null) {
        Box(line)
        Box(Modifier.weight(0.7f).height(43.dp).pressable { keyboard.add(emoji) }, Alignment.Center) { Text(emoji, fontSize = 22.sp) }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun RowScope.Hint(word: String, share: Float, isAlone: Boolean, isSure: Boolean, onHold: () -> Unit, onPick: () -> Unit) {
    // A long word becomes smaller before it is cut.
    val size = if (isAlone && word.length < 18) 19.5.sp else if (word.length < 10) 17.5.sp else if (word.length < 12) 15.5.sp else if (word.length < 15) 13.sp else 11.5.sp
    val style = Type.body.copy(fontSize = size, lineHeight = 23.sp, letterSpacing = 0.sp, fontWeight = if (isSure) FontWeight.Medium else FontWeight.Normal)
    Box(Modifier.weight(share).height(43.dp).clip(CircleShape).combinedClickable(onLongClick = onHold, onClick = onPick).padding(horizontal = 4.dp), Alignment.Center) { Words(word, style = style, lines = 1) }
}

/** Somebody speaks, and the words go into the field at once. The circle grows with the voice. */
@Composable
internal fun HearingBar(keyboard: ClipKeyboard, hearing: Hearing) {
    val palette = LocalPalette.current
    val level by animateFloatAsState(hearing.level, label = "level")
    Bar {
        BarButton(R.drawable.kb_back, stringResource(R.string.back), ground = palette.key, onClick = keyboard::hush)
        // As much on the left as the other button takes on the right, so that the words are in the middle.
        Box(Modifier.padding(start = 44.dp).weight(1f), Alignment.Center) {
            Words(stringResource(if (hearing.hasWords) R.string.listening else R.string.speak_now), style = Type.label.copy(fontSize = 16.sp, lineHeight = 21.sp, letterSpacing = 0.sp), lines = 1)
        }
        BarButton(
            R.drawable.kb_fold,
            stringResource(if (keyboard.isFolded) R.string.show_keys else R.string.hide_keys),
            Modifier.rotate(if (keyboard.isFolded) 180f else 0f),
            ground = palette.key.copy(alpha = palette.key.alpha * 0.5f),
        ) { keyboard.isFolded = !keyboard.isFolded }
        val halo = palette.tonal
        BarButton(
            R.drawable.kb_mic,
            stringResource(R.string.done),
            Modifier.drawBehind { drawCircle(halo, ROUND.toPx() / 2 * (0.9f + 0.32f * level)) },
            ground = palette.quietKey.copy(alpha = palette.quietKey.alpha * 0.8f),
            onClick = keyboard::hush,
        )
    }
}

/** Speaking, or the way to the other keyboards on a phone that cannot write what one says. */
@Composable
internal fun VoiceButton(keyboard: ClipKeyboard) {
    val ground = LocalPalette.current.key
    if (keyboard.hasVoice) {
        BarButton(R.drawable.kb_mic, stringResource(R.string.speak), ground = ground, onClick = keyboard::speak)
    } else {
        BarButton(R.drawable.kb_globe, stringResource(R.string.other_keyboard), ground = ground, onClick = keyboard::leave)
    }
}

/**
 * What other apps offer for the field. They draw it on surfaces of their own over our window, so each has to be told
 * where the row ends.
 */
@Composable
private fun Fills(fills: List<View>, modifier: Modifier) {
    var row by remember { mutableStateOf(Rect.Zero) }
    Row(modifier.onGloballyPositioned { row = it.boundsInWindow() }.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(7.dp), Alignment.CenterVertically) {
        fills.forEach { view ->
            key(view) {
                AndroidView(
                    {
                        (view.parent as? ViewGroup)?.removeView(view)
                        view
                    },
                    Modifier.height(Autofill.HEIGHT.dp).onGloballyPositioned { place ->
                        val left = place.positionInWindow().x
                        val from = (row.left - left).roundToInt().coerceIn(0, place.size.width)
                        val to = (row.right - left).roundToInt().coerceIn(from, place.size.width)
                        view.clipBounds = android.graphics.Rect(from, 0, to, place.size.height)
                    },
                )
            }
        }
    }
}

/** Several clips, or the parts of one, that go into the fields one after the other. */
@Composable
internal fun StackBar(keyboard: ClipKeyboard, stack: Stack.State) {
    val palette = LocalPalette.current
    val ink = palette.onAccent
    Row(Modifier.fillMaxWidth().height(BAR).padding(bottom = 4.6.dp).background(palette.accent).padding(end = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        QuietButton(R.drawable.ic_dismiss, stringResource(R.string.stack_stop), tint = ink, size = 18.dp, area = 40.dp, onClick = Stack::stop)
        Column(Modifier.weight(1f).padding(end = 6.dp)) {
            Words(stack.current?.label.orEmpty().ifEmpty { stringResource(R.string.picture) }, style = Type.label, color = ink, lines = 1)
            Words("${stack.at + 1} / ${stack.entries.size}", style = Type.small, color = ink.copy(alpha = 0.85f), lines = 1)
        }
        if (stack.at > 0) QuietButton(R.drawable.kb_left, stringResource(R.string.stack_back), tint = ink, area = 38.dp, onClick = Stack::back)
        QuietButton(R.drawable.kb_right, stringResource(R.string.stack_skip), tint = ink, area = 38.dp, onClick = Stack::next)
        Row(
            Modifier.padding(start = 4.dp).height(ROUND).pressable(onClick = keyboard::pasteNext).background(ink, CircleShape).padding(horizontal = 15.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) { Words(stringResource(R.string.stack_next), style = Type.label, color = palette.accent.copy(alpha = 1f), lines = 1) }
    }
}
