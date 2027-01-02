package io.github.umutkocak.copyard.keyboard

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.staggeredgrid.rememberLazyStaggeredGridState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Clip
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Found
import io.github.umutkocak.copyard.core.Lexicon
import io.github.umutkocak.copyard.core.Lock
import io.github.umutkocak.copyard.core.Overview
import io.github.umutkocak.copyard.core.Phone
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Scope
import io.github.umutkocak.copyard.core.Stack
import io.github.umutkocak.copyard.ui.FilledButton
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import io.github.umutkocak.copyard.ui.collectAsStateNow
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import java.util.Locale

/** What the keyboard shows. Everything has the same height, so that the app behind it stays where it is. */
enum class Mode { Letters, Menu, Clips, Search, Emoji, EmojiSearch, Stickers, Gifs, GifSearch, Faces, Translate, Edit, Resize, Theme }

/** A turned phone is low, and the field has to stay in sight. */
@Composable
internal fun isLow() = LocalConfiguration.current.screenHeightDp < 480

/** Where there is no room for a row of numbers, they are on the letters below it. */
@Composable
internal fun hasDigits() = Prefs.hasDigits && !isLow()

/** How many rows of letters the keys are high. */
@Composable
internal fun rows() = 3 + FOOT_ROW + if (hasDigits()) DIGITS_ROW else 0f

@Composable
fun KeyboardView(keyboard: ClipKeyboard) {
    val isLow = isLow()
    val isNarrow = !isLow && (Prefs.stand == Prefs.Stand.Left || Prefs.stand == Prefs.Stand.Right)
    val row = Prefs.rowHeight.dp * if (isLow) 0.78f else if (isNarrow) 0.86f else 1f
    val keys = row * rows()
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
    val grid = rememberLazyStaggeredGridState()
    val stack by Stack.state.collectAsStateNow()
    val locale = LocalConfiguration.current.locales[0]
    val layout = Layout.of(Prefs.layout, locale)
    val mode = keyboard.mode
    val height = BAR + keys
    val showsClips = mode == Mode.Clips || mode == Mode.Search

    LaunchedEffect(keyboard.opened) {
        words = ""
        scope = Scope.All
        one = null
        grid.scrollToItem(0)
    }
    LaunchedEffect(words, scope, keyboard.opened, showsClips) {
        // Nobody sees them behind the letters.
        if (!showsClips) return@LaunchedEffect
        overview = Clips.overview()
        found = Clips.find(words, scope, 80)
        Clips.changes.collectLatest {
            overview = Clips.overview()
            found = Clips.find(words, scope, 80)
        }
    }
    LaunchedEffect(keyboard.message) {
        if (keyboard.message != null) {
            delay(1_800)
            keyboard.message = null
        }
    }

    Box {
        Column(Modifier.fillMaxWidth()) {
            val inHand = stack
            val clip = one
            when {
                mode == Mode.Emoji -> EmojiPanel(keyboard, height, layout.language)
                mode == Mode.Stickers || mode == Mode.Gifs -> GifPanel(keyboard, height, isSticker = mode == Mode.Stickers)
                mode == Mode.Faces -> FacePanel(keyboard, height)
                mode == Mode.EmojiSearch -> {
                    var wanted by remember { mutableStateOf("") }
                    val search = remember { SearchWriter({ wanted }) { wanted = it } }
                    SearchBar(wanted, stringResource(R.string.emoji_search), { wanted = "" }) { keyboard.mode = Mode.Emoji }
                    EmojiRow(wanted, layout.language) { keyboard.type(it) }
                    Letters(search, keyboard, row * (3 + FOOT_ROW), layout, isSearch = true, onEnter = { keyboard.mode = Mode.Letters })
                }
                mode == Mode.GifSearch -> {
                    GifRow(keyboard)
                    Letters(keyboard.gifs, keyboard, row * (3 + FOOT_ROW), layout, isSearch = true, onEnter = { keyboard.mode = if (keyboard.gifs.isSticker) Mode.Stickers else Mode.Gifs })
                }
                mode == Mode.Menu -> MenuPanel(keyboard, keys)
                mode == Mode.Edit -> EditPanel(keyboard, keys)
                mode == Mode.Theme -> ThemePanel(keyboard, keys)
                mode == Mode.Translate -> TranslatePanel(keyboard, keys) { Letters(keyboard.interpreter, keyboard, keys, layout, isSearch = false, onEnter = keyboard::enterTranslation) }
                mode == Mode.Letters || mode == Mode.Resize -> {
                    val hearing = keyboard.hearing
                    when {
                        hearing != null -> HearingBar(keyboard, hearing)
                        inHand != null && !Lock.isClosed && !Phone.isBarred -> StackBar(keyboard, inHand)
                        else -> LettersBar(keyboard)
                    }
                    // Whoever speaks can do without the keys, and sees more of the text.
                    if (hearing == null || !keyboard.isFolded) Letters(keyboard, keyboard, keys, layout, isSearch = false)
                }
                Lock.isClosed -> {
                    TitleBar(stringResource(R.string.clips), { keyboard.mode = Mode.Letters })
                    Column(Modifier.fillMaxWidth().height(keys), Arrangement.spacedBy(12.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
                        Symbol(R.drawable.ic_lock, tint = palette.accentInk, size = 28.dp)
                        Words(stringResource(R.string.locked), style = Type.label)
                        FilledButton(stringResource(R.string.unlock), onClick = keyboard::unlock)
                    }
                }
                clip != null -> OneClip(keyboard, clip, height) { one = null }
                mode == Mode.Search -> {
                    SearchBar(words, stringResource(R.string.search_hint), { words = "" }) {
                        words = ""
                        keyboard.mode = Mode.Clips
                    }
                    ClipRow(found, words.isNotEmpty(), { one = it }) { keyboard.insert(it, isDone = true) }
                    val search = remember { SearchWriter({ words }) { words = it } }
                    Letters(search, keyboard, row * (3 + FOOT_ROW), layout, isSearch = true)
                }
                else -> {
                    if (inHand != null) StackBar(keyboard, inHand)
                    ClipPanel(keyboard, found, overview, scope, grid, if (inHand != null) height - BAR else height, { scope = it }) { one = it }
                }
            }
        }
        if (mode == Mode.Resize) ResizeFrame(Modifier.matchParentSize()) { keyboard.mode = Mode.Letters }
        Message(keyboard.message, Modifier.align(Alignment.TopCenter))
    }
}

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

private enum class Page { Letters, Signs, MoreSigns, Numbers }

/** Letters, numbers and signs. They go into the field of the app, or into the search. */
@Composable
private fun Letters(writer: Writer, keyboard: ClipKeyboard, height: Dp, layout: Layout, isSearch: Boolean, onEnter: (() -> Unit)? = null) {
    // Only the field of the app says what belongs into it.
    val field = if (isSearch || onEnter != null) Field.Text else keyboard.field
    val hasEmoji = onEnter == null && Prefs.hasEmojiKey && !Phone.isBarred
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
    val second = Prefs.secondLanguage?.takeIf { it != layout.language }
    val rows = remember(layout, page, field, isSearch, hasDigits) {
        when {
            isNumber && page == Page.Letters -> numberPad(field)
            page == Page.Signs -> signPad(layout.language, field, isSearch, hasEmoji)
            page == Page.MoreSigns -> moreSignPad(layout.language, field, isSearch, hasEmoji)
            page == Page.Numbers -> calculator()
            else -> letterPad(layout, field, hasDigits, isSearch, hasEmoji)
        }
    }
    Pad(
        rows,
        height,
        typist,
        caps,
        layout.locale,
        if (isNumber) "␣" else if (second == null) "" else "${layout.language} • $second".uppercase(Locale.ROOT),
        if (isSearch || onEnter != null) R.drawable.kb_done else keyboard.enterIcon,
        Modifier.padding(horizontal = 2.dp),
        hasPreview = field != Field.Secret,
        onGlide = if (Prefs.glides && !Phone.isBarred && onEnter == null && !isSearch && page == Page.Letters && field == Field.Text && Lexicon.knows(layout.language)) keyboard::glide else null,
    ) { act, isHeld ->
        when (act) {
            Act.Signs -> page = Page.Signs
            Act.MoreSigns -> page = Page.MoreSigns
            Act.Numbers -> page = Page.Numbers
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
