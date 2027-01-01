package io.github.umutkocak.copyard.keyboard

import android.view.View
import android.view.ViewGroup
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyHorizontalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Clip
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Face
import io.github.umutkocak.copyard.core.Found
import io.github.umutkocak.copyard.core.Lexicon
import io.github.umutkocak.copyard.core.Lock
import io.github.umutkocak.copyard.core.Overview
import io.github.umutkocak.copyard.core.Parts
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Scope
import io.github.umutkocak.copyard.core.Stack
import io.github.umutkocak.copyard.core.labelOf
import io.github.umutkocak.copyard.ui.CardSize
import io.github.umutkocak.copyard.ui.Chip
import io.github.umutkocak.copyard.ui.ClipCard
import io.github.umutkocak.copyard.ui.FilledButton
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.PiecesRow
import io.github.umutkocak.copyard.ui.QuietButton
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import io.github.umutkocak.copyard.ui.collectAsStateNow
import io.github.umutkocak.copyard.ui.iconOfTopic
import io.github.umutkocak.copyard.ui.nameOf
import io.github.umutkocak.copyard.ui.pressable
import io.github.umutkocak.copyard.ui.thumbnail
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/** What the keyboard shows. Everything has the same height, so that the app behind it stays where it is. */
enum class Mode { Clips, Search, Letters, Emoji, Menu, Edit, Resize, Translate, Gifs, GifSearch, Theme, EmojiSearch }

internal val BAR = 50.dp

/** The row of numbers is a little lower than the letters. */
internal const val DIGITS_ROW = 0.92f

/** A turned phone is low, and the field has to stay in sight. */
@Composable
internal fun isLow() = LocalConfiguration.current.screenHeightDp < 480

/** Where there is no room for a row of numbers, they are on the letters below it. */
@Composable
internal fun hasDigits() = Prefs.hasDigits && !isLow()

@Composable
fun KeyboardView(keyboard: ClipKeyboard) {
    val isLow = isLow()
    val row = Prefs.rowHeight.dp * if (isLow) 0.78f else 1f
    val keys = row * 4 + if (hasDigits()) row * DIGITS_ROW else 0.dp
    Frame(keyboard, isLow) { Panel(keyboard, row, keys) }
}

@Composable
private fun Panel(keyboard: ClipKeyboard, row: Dp, keys: Dp) {
    val palette = LocalPalette.current
    var words by remember { mutableStateOf("") }
    var scope by remember { mutableStateOf<Scope>(Scope.All) }
    var found by remember { mutableStateOf(Found()) }
    var overview by remember { mutableStateOf(Overview()) }
    /** The clip that is held, with everything one can do with it. */
    var one by remember { mutableStateOf<Clip?>(null) }
    val grid = rememberLazyGridState()
    val stack by Stack.state.collectAsStateNow()
    val locale = LocalConfiguration.current.locales[0]
    val layout = Layout.of(Prefs.layout, locale)
    val mode = keyboard.mode

    LaunchedEffect(keyboard.opened) {
        words = ""
        scope = Scope.All
        one = null
        grid.scrollToItem(0)
    }
    suspend fun read() {
        overview = Clips.overview()
        found = Clips.find(words, scope, 80)
    }
    LaunchedEffect(words, scope, keyboard.opened) { read() }
    LaunchedEffect(Unit) { Clips.changes.collectLatest { read() } }
    LaunchedEffect(keyboard.message) {
        if (keyboard.message != null) {
            delay(1_800)
            keyboard.message = null
        }
    }

    val foot = @Composable { Foot(keyboard, row, layout) }
    Box {
        Column(Modifier.fillMaxWidth()) {
            val inHand = stack
            val clip = one
            when {
                mode == Mode.Emoji -> {
                    EmojiPanel(BAR + keys - row, locale.language, { keyboard.mode = Mode.EmojiSearch }) { keyboard.type(it) }
                    foot()
                }
                mode == Mode.EmojiSearch -> {
                    var wanted by remember { mutableStateOf("") }
                    val search = remember { SearchWriter({ wanted }) { wanted = it } }
                    SearchLine(wanted, R.string.emoji_search, { wanted = "" }) { keyboard.mode = Mode.Emoji }
                    EmojiRow(wanted, layout.language) { keyboard.type(it) }
                    Letters(search, keyboard, row * 4, layout, isSearch = true, onEnter = { keyboard.mode = Mode.Letters })
                }
                mode == Mode.Menu -> MenuPanel(keyboard, keys)
                mode == Mode.Edit -> EditPanel(keyboard, keys)
                mode == Mode.Theme -> ThemePanel(keyboard, keys)
                mode == Mode.Translate -> TranslatePanel(keyboard, keys) { Letters(keyboard.interpreter, keyboard, keys, layout, isSearch = false, onEnter = keyboard::enterTranslation) }
                mode == Mode.Gifs -> {
                    GifPanel(keyboard, BAR + keys - row)
                    foot()
                }
                mode == Mode.GifSearch -> {
                    GifRow(keyboard)
                    Letters(keyboard.gifs, keyboard, row * 4, layout, isSearch = true, onEnter = { keyboard.mode = Mode.Gifs })
                }
                mode == Mode.Search -> {
                    SearchLine(words, R.string.search_hint, { words = "" }) {
                        words = ""
                        keyboard.mode = Mode.Clips
                    }
                    Cards(found, overview, grid, CARD, 1, words.isNotEmpty(), { one = it }) { keyboard.insert(it, isDone = true) }
                    val search = remember { SearchWriter({ words }) { words = it } }
                    Letters(search, keyboard, row * 4, layout, isSearch = true)
                }
                mode == Mode.Letters || mode == Mode.Resize -> {
                    val hearing = keyboard.hearing
                    when {
                        hearing != null -> HearingBar(keyboard, hearing)
                        inHand != null && !Lock.isClosed -> StackBar(keyboard, inHand)
                        else -> LettersBar(keyboard, found)
                    }
                    Letters(keyboard, keyboard, keys, layout, isSearch = false)
                }
                Lock.isClosed -> {
                    Column(Modifier.fillMaxWidth().height(BAR + keys - row), Arrangement.spacedBy(12.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
                        Symbol(R.drawable.ic_lock, tint = palette.accentInk, size = 28.dp)
                        Words(stringResource(R.string.locked), style = Type.label)
                        FilledButton(stringResource(R.string.unlock), onClick = keyboard::unlock)
                    }
                    foot()
                }
                clip != null -> {
                    OneClip(keyboard, clip, keys - row) { one = null }
                    foot()
                }
                else -> {
                    if (inHand != null) StackBar(keyboard, inHand) else Chips(keyboard, overview, scope, words, { words = "" }) { scope = it }
                    Cards(found, overview, grid, keys - row, 2, words.isNotEmpty(), { one = it }) { keyboard.insert(it, isDone = true) }
                    foot()
                }
            }
        }
        if (mode == Mode.Resize) ResizeFrame(Modifier.matchParentSize()) { keyboard.mode = Mode.Letters }
        Message(keyboard.message, Modifier.align(Alignment.TopCenter))
    }
}

private val CARD = 88.dp

@Composable
private fun Message(text: String?, modifier: Modifier) {
    val palette = LocalPalette.current
    AnimatedVisibility(text != null, modifier.padding(top = 6.dp), fadeIn(), fadeOut()) {
        var last by remember { mutableStateOf("") }
        text?.let { last = it }
        Row(Modifier.background(palette.accent, CircleShape).padding(horizontal = 16.dp, vertical = 9.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            Symbol(R.drawable.ic_check, tint = palette.onAccent, size = 17.dp)
            Words(last, style = Type.label, color = palette.onAccent, lines = 1)
        }
    }
}

@Composable
private fun Cards(
    found: Found,
    overview: Overview,
    grid: androidx.compose.foundation.lazy.grid.LazyGridState,
    height: Dp,
    lines: Int,
    isSearch: Boolean,
    onHold: (Clip) -> Unit,
    onPick: (Clip) -> Unit,
) {
    val palette = LocalPalette.current
    if (found.clips.isEmpty()) {
        Box(Modifier.fillMaxWidth().height(height), Alignment.Center) {
            Words(stringResource(if (isSearch) R.string.nothing_found else R.string.empty_here), color = palette.ink3)
        }
        return
    }
    LazyHorizontalGrid(
        GridCells.Fixed(lines),
        Modifier.fillMaxWidth().height(height),
        grid,
        PaddingValues(start = 10.dp, end = 10.dp, top = 3.dp, bottom = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        items(found.clips, { it.id }, contentType = { it.face::class }) { clip ->
            ClipCard(clip, overview.folder(clip.group), Modifier.width(154.dp).fillMaxHeight(), CardSize.Small, onLongClick = { onHold(clip) }) { onPick(clip) }
        }
    }
}

@Composable
private fun Chips(keyboard: ClipKeyboard, overview: Overview, scope: Scope, words: String, onClear: () -> Unit, onPick: (Scope) -> Unit) {
    val palette = LocalPalette.current
    Row(Modifier.fillMaxWidth().height(BAR), verticalAlignment = Alignment.CenterVertically) {
        LazyRow(
            Modifier.weight(1f),
            stateAtStart(keyboard.hasSelection, words.isBlank()),
            contentPadding = PaddingValues(start = 10.dp, end = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(7.dp),
        ) {
            if (keyboard.hasSelection) item("selection") { SelectionChip(keyboard) }
            // What was searched for stays, until one taps it away.
            if (words.isNotBlank()) item("words") { Chip(words, true, icon = R.drawable.ic_dismiss, height = 34.dp, onClick = onClear) }
            item("all") { Chip(stringResource(R.string.all), scope == Scope.All, icon = R.drawable.ic_clipboard, height = 34.dp) { onPick(Scope.All) } }
            if (overview.pinned > 0) {
                item("pinned") { Chip(stringResource(R.string.pinned), scope == Scope.Pinned, icon = R.drawable.ic_pin, color = palette.pin, height = 34.dp) { onPick(Scope.Pinned) } }
            }
            items(overview.folders.size, { "f${overview.folders[it].id}" }) { at ->
                val folder = overview.folders[at]
                Chip(folder.name, scope == Scope.InFolder(folder.id), icon = R.drawable.ic_folder, color = palette.folder(folder.color), height = 34.dp) { onPick(Scope.InFolder(folder.id)) }
            }
            items(overview.topics.size, { "t${overview.topics[it].id}" }) { at ->
                val topic = overview.topics[at]
                Chip(topic.name, scope == Scope.About(topic.id), icon = iconOfTopic(topic.id), height = 34.dp) { onPick(Scope.About(topic.id)) }
            }
        }
        QuietButton(R.drawable.ic_search, stringResource(R.string.search), tint = palette.ink) { keyboard.mode = Mode.Search }
    }
}

/** A row keeps what it shows when something new comes in front of it. Here the new one is what matters. */
@Composable
private fun stateAtStart(vararg news: Any): LazyListState {
    val state = rememberLazyListState()
    LaunchedEffect(*news) { state.scrollToItem(0) }
    return state
}

@Composable
private fun SelectionChip(keyboard: ClipKeyboard) =
    Chip(stringResource(R.string.save_selection), true, icon = R.drawable.ic_add, height = 34.dp, onClick = keyboard::saveSelection)

@Composable
private fun SearchLine(words: String, hint: Int, onClear: () -> Unit, onClose: () -> Unit) {
    val palette = LocalPalette.current
    Row(Modifier.fillMaxWidth().height(52.dp).padding(start = 10.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Row(
            Modifier.weight(1f).height(38.dp).background(palette.sheet, CircleShape).border(0.5.dp, palette.line, CircleShape).padding(start = 13.dp, end = 2.dp),
            Arrangement.spacedBy(8.dp),
            Alignment.CenterVertically,
        ) {
            Symbol(R.drawable.ic_search, size = 17.dp)
            Words(words.ifEmpty { stringResource(hint) }, Modifier.weight(1f), color = if (words.isEmpty()) palette.ink3 else palette.ink, lines = 1)
            if (words.isNotEmpty()) QuietButton(R.drawable.ic_dismiss, stringResource(R.string.clear), size = 16.dp, area = 34.dp, onClick = onClear)
        }
        QuietButton(R.drawable.ic_chevron_down, stringResource(R.string.done), onClick = onClose)
    }
}

/**
 * Over the letters: words that fit what is being typed, or else the last clips, which so stay one tap away.
 */
@Composable
private fun LettersBar(keyboard: ClipKeyboard, found: Found) {
    val palette = LocalPalette.current
    Row(Modifier.fillMaxWidth().height(BAR).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        QuietButton(R.drawable.kb_menu, stringResource(R.string.more), tint = palette.ink, size = 25.dp, area = 44.dp) { keyboard.mode = Mode.Menu }
        QuietButton(R.drawable.kb_clipboard, stringResource(R.string.clips), tint = palette.ink, size = 25.dp, area = 44.dp) { keyboard.mode = Mode.Clips }
        if (keyboard.fills.isNotEmpty()) {
            Fills(keyboard.fills, Modifier.weight(1f).padding(horizontal = 4.dp))
            VoiceButton(keyboard)
            return@Row
        }
        val hints = keyboard.hints
        val guess = hints.guess
        // What is typed stands on the left, as it is, so that one can insist on it.
        val words = if (guess.typed.isEmpty()) guess.words else listOf(guess.typed) + guess.words
        if (words.isNotEmpty() || hints.clip != null) {
            val emoji = hints.emoji
            val shown = words.take(if (hints.clip == null && emoji == null) 3 else 2)
            shown.forEachIndexed { at, word ->
                if (at > 0) Box(Modifier.width(1.dp).height(22.dp).background(palette.line))
                Hint(word, isSure = Prefs.corrects && word == guess.fix, onHold = { keyboard.forget(word) }) { keyboard.complete(word) }
            }
            if (emoji != null && hints.clip == null) {
                Box(Modifier.width(1.dp).height(22.dp).background(palette.line))
                Box(Modifier.weight(0.7f).height(44.dp).pressable { keyboard.add(emoji) }, Alignment.Center) { Text(emoji, fontSize = 23.sp) }
            }
            hints.clip?.let { clip ->
                Chip(labelOf(clip), false, Modifier.padding(horizontal = 4.dp).weight(1.2f, fill = false), icon = R.drawable.ic_clipboard, color = palette.accentInk, height = 34.dp) { keyboard.complete(clip) }
            }
        } else {
            LazyRow(Modifier.weight(1f), stateAtStart(keyboard.hasSelection, found), contentPadding = PaddingValues(horizontal = 4.dp), horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                if (keyboard.hasSelection) item("selection") { SelectionChip(keyboard) }
                val last = if (Lock.isClosed || keyboard.field == Field.Secret) emptyList() else found.clips.filter { !it.isSecret && (it.face is Face.Image || labelOf(it).isNotEmpty()) }.take(8)
                items(last.size, { last[it].id }) { at ->
                    val clip = last[at]
                    if (clip.face is Face.Image) {
                        PictureChip(clip) { keyboard.insert(clip, isDone = false) }
                    } else {
                        Chip(labelOf(clip).take(22), false, height = 34.dp) { keyboard.insert(clip, isDone = false) }
                    }
                }
            }
        }
        VoiceButton(keyboard)
    }
}

/** A picture is known by how it looks, such as the screenshot somebody has just made. */
@Composable
private fun PictureChip(clip: Clip, onClick: () -> Unit) {
    val palette = LocalPalette.current
    val label = stringResource(R.string.picture)
    Box(Modifier.width(52.dp).height(34.dp).pressable(label = label, onClick = onClick).clip(CircleShape).background(palette.key).border(0.5.dp, palette.line, CircleShape), Alignment.Center) {
        val picture = thumbnail(clip.id)
        if (picture == null) {
            Symbol(R.drawable.ic_image, label = label, size = 18.dp)
        } else {
            Image(picture, label, Modifier.matchParentSize(), Alignment.TopCenter, ContentScale.Crop)
        }
    }
}

/** Somebody speaks, and the words go into the field at once. The circle grows with the voice. */
@Composable
private fun HearingBar(keyboard: ClipKeyboard, hearing: Hearing) {
    val palette = LocalPalette.current
    val level by animateFloatAsState(hearing.level, label = "level")
    Row(Modifier.fillMaxWidth().height(BAR).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        QuietButton(R.drawable.kb_back, stringResource(R.string.back), Modifier.padding(2.dp).background(palette.quietKey, CircleShape), palette.ink, size = 23.dp, area = 38.dp, onClick = keyboard::hush)
        Box(Modifier.weight(1f), Alignment.Center) {
            Words(stringResource(if (hearing.hasWords) R.string.listening else R.string.speak_now), style = Type.body, lines = 1)
        }
        val halo = palette.accentInk.copy(alpha = 0.28f)
        QuietButton(
            R.drawable.kb_mic,
            stringResource(R.string.done),
            Modifier.padding(3.dp).drawBehind { drawCircle(halo, size.minDimension / 2 * (1f + 0.32f * level)) }.background(palette.accent, CircleShape),
            palette.onAccent,
            area = 38.dp,
            onClick = keyboard::hush,
        )
    }
}

/** Speaking, or the way to the other keyboards on a phone that cannot write what one says. */
@Composable
internal fun VoiceButton(keyboard: ClipKeyboard) {
    val palette = LocalPalette.current
    if (keyboard.hasVoice) {
        QuietButton(R.drawable.kb_mic, stringResource(R.string.speak), Modifier.padding(3.dp).background(palette.key, CircleShape), palette.ink, size = 24.dp, area = 38.dp, onClick = keyboard::speak)
    } else {
        QuietButton(R.drawable.kb_globe, stringResource(R.string.other_keyboard), Modifier.padding(3.dp).background(palette.key, CircleShape), palette.ink, size = 24.dp, area = 38.dp, onClick = keyboard::leave)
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

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun RowScope.Hint(word: String, isSure: Boolean, onHold: () -> Unit, onPick: () -> Unit) {
    // A long word becomes smaller before it is cut.
    val size = if (word.length < 9) 18.sp else if (word.length < 11) 15.5.sp else if (word.length < 14) 13.sp else 11.5.sp
    val style = Type.body.copy(fontSize = size, lineHeight = 23.sp, letterSpacing = (-0.2).sp, fontWeight = if (isSure) FontWeight.SemiBold else FontWeight.Normal)
    Box(Modifier.weight(1f).height(44.dp).clip(CircleShape).combinedClickable(onLongClick = onHold, onClick = onPick).padding(horizontal = 4.dp), Alignment.Center) { Words(word, style = style, lines = 1) }
}

/** Several clips, or the parts of one, that go into the fields one after the other. */
@Composable
private fun StackBar(keyboard: ClipKeyboard, stack: Stack.State) {
    val palette = LocalPalette.current
    Row(Modifier.fillMaxWidth().height(BAR).background(palette.accent).padding(end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        QuietButton(R.drawable.ic_dismiss, stringResource(R.string.stack_stop), tint = palette.onAccent, size = 18.dp, area = 40.dp, onClick = Stack::stop)
        Column(Modifier.weight(1f).padding(end = 6.dp)) {
            Words(stack.current?.label.orEmpty().ifEmpty { stringResource(R.string.picture) }, style = Type.label, color = palette.onAccent, lines = 1)
            Words("${stack.at + 1} / ${stack.entries.size}", style = Type.small, color = palette.onAccent.copy(alpha = 0.85f), lines = 1)
        }
        if (stack.at > 0) QuietButton(R.drawable.ic_chevron_left, stringResource(R.string.stack_back), tint = palette.onAccent, area = 38.dp, onClick = Stack::back)
        QuietButton(R.drawable.ic_chevron_right, stringResource(R.string.stack_skip), tint = palette.onAccent, area = 38.dp, onClick = Stack::next)
        Row(
            Modifier.padding(start = 4.dp).height(36.dp).pressable(onClick = keyboard::pasteNext).background(palette.onAccent, CircleShape).padding(horizontal = 15.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) { Words(stringResource(R.string.stack_next), style = Type.label, color = palette.accent.copy(alpha = 1f), lines = 1) }
    }
}

/** What one can do with a clip besides putting it in as it is. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun OneClip(keyboard: ClipKeyboard, clip: Clip, height: Dp, onClose: () -> Unit) {
    val palette = LocalPalette.current
    val parts by produceState(Parts(), clip.id) { value = Clips.parts(clip.id) }
    Row(Modifier.fillMaxWidth().height(BAR).padding(end = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        QuietButton(R.drawable.ic_arrow_left, stringResource(R.string.back), onClick = onClose)
        Words(labelOf(clip).ifEmpty { stringResource(R.string.picture) }, Modifier.weight(1f), Type.label, lines = 1)
    }
    Column(Modifier.fillMaxWidth().height(height).verticalScroll(rememberScrollState()).padding(horizontal = 12.dp), Arrangement.spacedBy(8.dp)) {
        if (parts.pieces.isNotEmpty()) PiecesRow(parts.pieces) { keyboard.insert(it.text, clip.id) }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Chip(stringResource(R.string.stack_next), true, icon = R.drawable.ic_paste, height = 36.dp) { keyboard.insert(clip, isDone = true) }
            Chip(stringResource(if (clip.isPinned) R.string.unpin else R.string.pin), false, icon = R.drawable.ic_pin, color = palette.pin, height = 36.dp) {
                Clips.scope.launch { Clips.pin(listOf(clip.id), !clip.isPinned) }
                onClose()
            }
            parts.splits.filter { split -> split.parts.count(String::isNotBlank) > 1 }.forEach { split ->
                Chip(nameOf(split), false, icon = R.drawable.ic_stack, height = 36.dp) {
                    Stack.startWithParts(split.parts)
                    onClose()
                }
            }
            Chip(stringResource(R.string.translate), false, icon = R.drawable.ic_translate, height = 36.dp) { keyboard.translate(clip) }
            parts.ways.forEach { way -> Chip(way.name, false, height = 36.dp) { keyboard.insert(clip, way) } }
        }
    }
}

/** The space bar, the delete key and the way to the letters, under everything that has no letters. */
@Composable
private fun Foot(keyboard: ClipKeyboard, height: Dp, layout: Layout) {
    val caps = remember { Caps() }
    Pad(remember { footPad() }, height, keyboard, caps, layout.locale, stringResource(R.string.space), keyboard.enterIcon, Modifier.padding(horizontal = 2.dp)) { act, isHeld ->
        when (act) {
            Act.Letters -> keyboard.mode = Mode.Letters
            Act.Globe -> keyboard.leave()
            Act.Enter -> keyboard.enter()
            Act.Space -> if (isHeld) keyboard.chooseKeyboard()
            else -> {}
        }
    }
}

private enum class Page { Letters, Signs, MoreSigns }

/** Letters, numbers and signs. They go into the field of the app, or into the search. */
@Composable
private fun Letters(writer: Writer, keyboard: ClipKeyboard, height: Dp, layout: Layout, isSearch: Boolean, onEnter: (() -> Unit)? = null) {
    // Only the field of the app says what belongs into it.
    val field = if (isSearch || onEnter != null) Field.Text else keyboard.field
    val hasEmoji = onEnter == null
    val isNumber = field == Field.Number || field == Field.Phone
    var page by remember(keyboard.opened, field) { mutableStateOf(Page.Letters) }
    val caps = remember(keyboard.opened, field) { Caps() }
    // After a sign and a space one goes on with letters.
    val typist = remember(writer) {
        object : Writer by writer {
            private var hasSign = false

            override fun type(text: String) {
                writer.type(text)
                hasSign = page != Page.Letters
                if (text == "'") page = Page.Letters
            }

            override fun space() {
                writer.space()
                if (hasSign) page = Page.Letters
                hasSign = false
            }
        }
    }
    val hasDigits = hasDigits() && !isSearch
    val rows = remember(layout, page, field, isSearch, hasDigits) {
        when {
            isNumber && page == Page.Letters -> numberPad(field)
            page == Page.Signs -> signPad(layout.language, field, isSearch, hasEmoji)
            page == Page.MoreSigns -> moreSignPad(layout.language, field, isSearch, hasEmoji)
            else -> letterPad(layout, field, hasDigits, isSearch, hasEmoji)
        }
    }
    Pad(
        rows,
        height,
        typist,
        caps,
        layout.locale,
        // Who has chosen another one than that of the phone wants to know which it is.
        if (isNumber) "␣" else if (Prefs.layout != null) layout.title else "",
        if (isSearch || onEnter != null) R.drawable.kb_done else keyboard.enterIcon,
        Modifier.padding(horizontal = 2.dp),
        hasPreview = field != Field.Secret,
        onGlide = if (Prefs.glides && onEnter == null && !isSearch && page == Page.Letters && field == Field.Text && Lexicon.knows(layout.language)) keyboard::glide else null,
    ) { act, isHeld ->
        when (act) {
            Act.Signs -> page = Page.Signs
            Act.MoreSigns -> page = Page.MoreSigns
            Act.Letters -> page = Page.Letters
            Act.Emoji -> keyboard.mode = Mode.Emoji
            Act.Enter -> if (onEnter != null) onEnter() else if (isSearch) keyboard.mode = Mode.Clips else keyboard.enter()
            Act.Space -> if (isHeld) keyboard.chooseKeyboard()
            else -> {}
        }
    }
}

/** The search has no field of its own, so there is no cursor to move. */
private class SearchWriter(private val words: () -> String, private val onChange: (String) -> Unit) : Writer {
    override val beginsSentence get() = false

    override fun type(text: String) = onChange(words() + text)

    override fun space() = type(" ")

    override fun erase() = onChange(words().dropLast(1))

    override fun around(): Around? = null

    override fun stand(from: Int, to: Int) = Unit
}
