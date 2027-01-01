package io.github.umutkocak.copyard.keyboard

import androidx.annotation.DrawableRes
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyHorizontalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Found
import io.github.umutkocak.copyard.core.Overview
import io.github.umutkocak.copyard.core.Scope
import io.github.umutkocak.copyard.ui.CardSize
import io.github.umutkocak.copyard.ui.Chip
import io.github.umutkocak.copyard.ui.ClipCard
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.QuietButton
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import io.github.umutkocak.copyard.ui.iconOfTopic
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

/** What the keys are for at the moment. */
private enum class Mode { Clips, Search, Letters }

private val KEY = 46.dp
private val GAP = 6.dp

@Composable
fun KeyboardView(keyboard: ClipKeyboard) {
    val palette = LocalPalette.current
    var mode by remember { mutableStateOf(Mode.Clips) }
    var words by remember { mutableStateOf("") }
    var scope by remember { mutableStateOf<Scope>(Scope.All) }
    var found by remember { mutableStateOf(Found()) }
    var overview by remember { mutableStateOf(Overview()) }
    val grid = rememberLazyGridState()

    LaunchedEffect(keyboard.opened) {
        mode = Mode.Clips
        words = ""
        scope = Scope.All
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

    Box(Modifier.background(palette.ground)) {
        Column(Modifier.fillMaxWidth().navigationBarsPadding().padding(bottom = 6.dp)) {
            when (mode) {
                Mode.Clips -> Chips(keyboard, overview, scope, { scope = it }) { mode = Mode.Search }
                Mode.Search -> SearchLine(words, { words = "" }) {
                    words = ""
                    mode = Mode.Clips
                }
                Mode.Letters -> {}
            }
            if (mode == Mode.Letters) {
                Recent(keyboard, found) { mode = Mode.Clips }
            } else {
                val isLow = mode == Mode.Search
                if (found.clips.isEmpty()) {
                    Box(Modifier.fillMaxWidth().height(if (isLow) 92.dp else 196.dp), Alignment.Center) {
                        Words(stringResource(if (words.isEmpty()) R.string.empty_here else R.string.nothing_found), color = palette.ink3)
                    }
                } else {
                    LazyHorizontalGrid(
                        GridCells.Fixed(if (isLow) 1 else 2),
                        Modifier.fillMaxWidth().height(if (isLow) 92.dp else 196.dp),
                        grid,
                        PaddingValues(horizontal = 10.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        items(found.clips, { it.id }, contentType = { it.face::class }) { clip ->
                            ClipCard(clip, overview.folder(clip.group), Modifier.width(154.dp).fillMaxHeight(), CardSize.Small) { keyboard.insert(clip, isDone = true) }
                        }
                    }
                }
            }
            when (mode) {
                Mode.Clips -> BottomRow(keyboard, "abc") { mode = Mode.Letters }
                Mode.Search -> Letters(keyboard, { words += it }, { words = words.dropLast(1) }, { mode = Mode.Clips }, isSearch = true)
                Mode.Letters -> Letters(keyboard, keyboard::type, keyboard::erase, { mode = Mode.Clips }, isSearch = false)
            }
        }
        AnimatedVisibility(keyboard.message != null, Modifier.align(Alignment.TopCenter).padding(top = 8.dp), fadeIn(), fadeOut()) {
            var last by remember { mutableStateOf("") }
            keyboard.message?.let { last = it }
            Row(
                Modifier.background(palette.accent, CircleShape).padding(horizontal = 16.dp, vertical = 9.dp),
                Arrangement.spacedBy(8.dp),
                Alignment.CenterVertically,
            ) {
                Symbol(R.drawable.ic_check, tint = Color.White, size = 17.dp)
                Words(last, style = Type.label, color = Color.White, lines = 1)
            }
        }
    }
}

@Composable
private fun Chips(keyboard: ClipKeyboard, overview: Overview, scope: Scope, onPick: (Scope) -> Unit, onSearch: () -> Unit) {
    val palette = LocalPalette.current
    Row(Modifier.fillMaxWidth().height(50.dp), verticalAlignment = Alignment.CenterVertically) {
        LazyRow(
            Modifier.weight(1f),
            contentPadding = PaddingValues(start = 10.dp, end = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(7.dp),
        ) {
            if (keyboard.hasSelection) {
                item("selection") { Chip(stringResource(R.string.save_selection), true, icon = R.drawable.ic_add, height = 34.dp, onClick = keyboard::saveSelection) }
            }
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
        QuietButton(R.drawable.ic_search, stringResource(R.string.search), tint = palette.ink, onClick = onSearch)
    }
}

@Composable
private fun SearchLine(words: String, onClear: () -> Unit, onClose: () -> Unit) {
    val palette = LocalPalette.current
    Row(Modifier.fillMaxWidth().height(52.dp).padding(start = 10.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Row(
            Modifier.weight(1f).height(38.dp).background(palette.sheet, CircleShape).border(0.5.dp, palette.line, CircleShape).padding(start = 13.dp, end = 2.dp),
            Arrangement.spacedBy(8.dp),
            Alignment.CenterVertically,
        ) {
            Symbol(R.drawable.ic_search, size = 17.dp)
            Words(words.ifEmpty { stringResource(R.string.search_hint) }, Modifier.weight(1f), color = if (words.isEmpty()) palette.ink3 else palette.ink, lines = 1)
            if (words.isNotEmpty()) QuietButton(R.drawable.ic_dismiss, stringResource(R.string.clear), size = 16.dp, area = 34.dp, onClick = onClear)
        }
        QuietButton(R.drawable.ic_chevron_down, stringResource(R.string.done), onClick = onClose)
    }
}

/** While one types, the last clips stay one tap away. */
@Composable
private fun Recent(keyboard: ClipKeyboard, found: Found, onClips: () -> Unit) {
    val palette = LocalPalette.current
    Row(Modifier.fillMaxWidth().height(50.dp).padding(start = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        QuietButton(R.drawable.ic_clipboard, stringResource(R.string.clips), tint = palette.accentInk, onClick = onClips)
        LazyRow(contentPadding = PaddingValues(end = 10.dp), horizontalArrangement = Arrangement.spacedBy(7.dp)) {
            val short = found.clips.filter { !it.isSecret && labelOf(it) != null }.take(8)
            items(short.size, { short[it].id }) { at -> Chip(labelOf(short[at]).orEmpty(), false, height = 34.dp) { keyboard.insert(short[at], isDone = false) } }
        }
    }
}

private fun labelOf(clip: io.github.umutkocak.copyard.core.Clip): String? {
    val face = clip.face
    val text = clip.title ?: when (face) {
        is io.github.umutkocak.copyard.core.Face.Short -> face.text
        is io.github.umutkocak.copyard.core.Face.Text -> face.text
        is io.github.umutkocak.copyard.core.Face.Link -> face.title
        is io.github.umutkocak.copyard.core.Face.Mail -> "${face.name}@${face.host}"
        is io.github.umutkocak.copyard.core.Face.Phone -> face.number
        is io.github.umutkocak.copyard.core.Face.Color -> face.value
        else -> null
    }
    return text?.lineSequence()?.firstOrNull { it.isNotBlank() }?.trim()?.take(22)
}

@Composable
private fun BottomRow(keyboard: ClipKeyboard, label: String, onLabel: () -> Unit) {
    Row(Modifier.fillMaxWidth().padding(start = 10.dp, end = 10.dp, top = 10.dp), Arrangement.spacedBy(GAP)) {
        Key(label, 1.25f, isQuiet = true, onPress = onLabel)
        IconKey(R.drawable.ic_globe, stringResource(R.string.other_keyboard), 1f, onPress = keyboard::leave)
        Key(stringResource(R.string.space), 4f, isLabel = true) { keyboard.type(" ") }
        IconKey(R.drawable.ic_backspace, stringResource(R.string.erase), 1.25f, repeats = true, onPress = keyboard::erase)
        IconKey(keyboard.enterIcon, stringResource(R.string.enter), 1.4f, isMain = true, onPress = keyboard::enter)
    }
}

/** Letters, numbers and signs. They go into the field of the app, or into the search. */
@Composable
private fun Letters(keyboard: ClipKeyboard, onType: (String) -> Unit, onErase: () -> Unit, onDone: () -> Unit, isSearch: Boolean) {
    val locale = LocalConfiguration.current.locales[0]
    var hasNumbers by remember { mutableStateOf(false) }
    // `null` follows the sentence, until the user decides something else for the next letter.
    var shift by remember { mutableStateOf<Boolean?>(null) }
    val isLarge = shift ?: (!isSearch && keyboard.beginsSentence)
    val rows = if (hasNumbers) numbers else letters(locale)
    val widest = rows.maxOf { it.length }
    Column(Modifier.fillMaxWidth().padding(horizontal = 4.dp).padding(top = if (isSearch) 8.dp else 0.dp), Arrangement.spacedBy(8.dp)) {
        rows.forEachIndexed { at, row ->
            val isLast = at == rows.lastIndex
            Row(
                Modifier.fillMaxWidth().padding(horizontal = if (isLast) 0.dp else ((widest - row.length) * 9).dp),
                Arrangement.spacedBy(5.dp),
            ) {
                if (isLast && !hasNumbers) {
                    IconKey(if (isLarge) R.drawable.ic_shift_on else R.drawable.ic_shift, stringResource(R.string.shift), 1.4f) { shift = !isLarge }
                }
                row.forEach { letter ->
                    val text = if (isLarge && !hasNumbers) letter.toString().uppercase(locale) else letter.toString()
                    Key(text, 1f) {
                        onType(text)
                        shift = null
                    }
                }
                if (isLast) IconKey(R.drawable.ic_backspace, stringResource(R.string.erase), 1.4f, repeats = true, onPress = onErase)
            }
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = 2.dp), Arrangement.spacedBy(GAP)) {
            Key(if (hasNumbers) "abc" else "123", 1.5f, isQuiet = true) { hasNumbers = !hasNumbers }
            if (!isSearch) IconKey(R.drawable.ic_globe, stringResource(R.string.other_keyboard), 1f, onPress = keyboard::leave)
            if (!isSearch) Key(",", 1f) { onType(",") }
            Key(stringResource(R.string.space), 4f, isLabel = true) { onType(" ") }
            if (!isSearch) Key(".", 1f) { onType(".") }
            if (isSearch) {
                IconKey(R.drawable.ic_check, stringResource(R.string.done), 1.6f, isMain = true, onPress = onDone)
            } else {
                IconKey(keyboard.enterIcon, stringResource(R.string.enter), 1.6f, isMain = true, onPress = keyboard::enter)
            }
        }
    }
}

@Composable
private fun RowScope.Key(text: String, weight: Float, isQuiet: Boolean = false, isLabel: Boolean = false, onPress: () -> Unit) {
    val palette = LocalPalette.current
    Cap(weight, text, if (isQuiet) Cap.Quiet else Cap.Letter, false, onPress) {
        val size = if (isLabel || isQuiet) 14.sp else 21.sp
        Words(text, style = Type.body.copy(fontSize = size, fontWeight = if (isQuiet) FontWeight.Medium else FontWeight.Normal), color = if (isLabel) palette.ink2 else palette.ink, lines = 1)
    }
}

@Composable
private fun RowScope.IconKey(@DrawableRes icon: Int, label: String, weight: Float, isMain: Boolean = false, repeats: Boolean = false, onPress: () -> Unit) {
    val palette = LocalPalette.current
    Cap(weight, label, if (isMain) Cap.Main else Cap.Quiet, repeats, onPress) {
        Symbol(icon, tint = if (isMain) Color.White else palette.ink, size = 21.dp)
    }
}

private enum class Cap { Letter, Quiet, Main }

/** A key acts when the finger comes down, because that is when it is felt. */
@Composable
private fun RowScope.Cap(weight: Float, label: String, look: Cap, repeats: Boolean, onPress: () -> Unit, content: @Composable () -> Unit) {
    val palette = LocalPalette.current
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val press by rememberUpdatedState(onPress)
    var isDown by remember { mutableStateOf(false) }
    val ground = when (look) {
        Cap.Letter -> if (palette.isDark) Color(0xFF343A45) else Color.White
        Cap.Quiet -> if (palette.isDark) Color(0xFF262B34) else Color(0xFFD8DFEC)
        Cap.Main -> palette.accent
    }
    val shade = if (palette.isDark) Color.Black.copy(alpha = 0.4f) else Color(0xFF8C97AC).copy(alpha = 0.55f)
    Box(
        Modifier
            .weight(weight)
            .height(KEY)
            .semantics {
                role = Role.Button
                contentDescription = label
                onClick {
                    press()
                    true
                }
            }
            .pointerInput(repeats) {
                awaitEachGesture {
                    awaitFirstDown()
                    isDown = true
                    haptics.performHapticFeedback(HapticFeedbackType.KeyboardTap)
                    press()
                    val again: Job? = if (!repeats) null else scope.launch {
                        delay(380)
                        while (true) {
                            press()
                            delay(45)
                        }
                    }
                    waitForUpOrCancellation()
                    again?.cancel()
                    isDown = false
                }
            }
            .drawBehind { drawRoundRect(shade, Offset(0f, 1.dp.toPx()), size, CornerRadius(9.dp.toPx())) }
            .background(ground, RoundedCornerShape(9.dp))
            .background(if (isDown) palette.ink.copy(alpha = 0.14f) else Color.Transparent, RoundedCornerShape(9.dp)),
        Alignment.Center,
    ) { content() }
}
