package io.github.umutkocak.copyard.ui

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import android.view.inputmethod.InputMethodManager
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.core.content.getSystemService
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Gifs
import io.github.umutkocak.copyard.core.Lexicon
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Translation
import io.github.umutkocak.copyard.keyboard.GetLanguages
import io.github.umutkocak.copyard.keyboard.KeyboardPicture
import io.github.umutkocak.copyard.keyboard.Layout
import io.github.umutkocak.copyard.keyboard.Sample
import io.github.umutkocak.copyard.keyboard.Themes
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/** How far the user is with the keyboard of Copyard. */
private enum class KeyboardState { Off, On, Chosen }

/** The pages behind the one with the list of them. */
private enum class Page { Letters, Habits, Look, Words, Own, Clips, Translation, Pictures, Glide }

private fun keyboardState(context: Context): KeyboardState {
    val methods = context.getSystemService<InputMethodManager>()?.enabledInputMethodList.orEmpty()
    val chosen = Settings.Secure.getString(context.contentResolver, Settings.Secure.DEFAULT_INPUT_METHOD).orEmpty()
    return when {
        chosen.startsWith("${context.packageName}/") -> KeyboardState.Chosen
        methods.any { it.packageName == context.packageName } -> KeyboardState.On
        else -> KeyboardState.Off
    }
}

/** The settings of the keyboard look like the keyboard. */
@Composable
fun KeyboardScreen(onBack: () -> Unit) = CopyardTheme(Themes.look(Prefs.usualTheme, isDarkNow(), LocalContext.current).palette) {
    CompositionLocalProvider(LocalLetters provides GoogleSans) { KeyboardPages(onBack) }
}

@Composable
private fun KeyboardPages(onBack: () -> Unit) {
    var page by rememberSaveable { mutableStateOf<Page?>(null) }
    BackHandler(page != null) { page = null }
    val back = { page = null }
    when (page) {
        null -> Overview(onBack) { page = it }
        Page.Letters -> Screen(stringResource(R.string.layout), back) { LettersPage() }
        Page.Habits -> Screen(stringResource(R.string.habits), back) { HabitsPage() }
        Page.Look -> Screen(stringResource(R.string.theme), back) { ThemePage() }
        Page.Words -> Screen(stringResource(R.string.offers_words), back) { WordsPage() }
        Page.Own -> Screen(stringResource(R.string.own_words), back) { OwnWordsPage() }
        Page.Clips -> Screen(stringResource(R.string.pasting), back) { ClipsPage() }
        Page.Translation -> Screen(stringResource(R.string.translation), back) { TranslationPage() }
        Page.Glide -> Screen(stringResource(R.string.glides), back) { GlidePage() }
        Page.Pictures -> Screen(stringResource(R.string.gifs), back) { PicturesPage() }
    }
}

@Composable
private fun Overview(onBack: () -> Unit, onOpen: (Page) -> Unit) {
    val palette = LocalPalette.current
    val context = LocalContext.current
    var state by remember { mutableStateOf(keyboardState(context)) }
    var trial by remember { mutableStateOf(TextFieldValue()) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { state = keyboardState(context) }
    val layout = Layout.of(Prefs.layout, LocalConfiguration.current.locales[0])

    @Composable
    fun Link(title: Int, icon: Int, page: Page, help: String? = null) = Line(stringResource(title), help = help, icon = icon, onClick = { onOpen(page) })

    Screen(stringResource(R.string.keyboard), onBack) {
        if (state != KeyboardState.Chosen) Words(stringResource(R.string.keyboard_text), Modifier.padding(horizontal = 8.dp), color = palette.ink2)
        Sheet(note = if (state == KeyboardState.Off) stringResource(R.string.keyboard_note) else null) {
            if (state != KeyboardState.Chosen) {
                Line(
                    stringResource(R.string.keyboard_on),
                    help = stringResource(R.string.keyboard_on_help),
                    icon = if (state == KeyboardState.Off) R.drawable.ic_keyboard else R.drawable.ic_check,
                    tint = if (state == KeyboardState.Off) palette.accentInk else palette.good,
                    onClick = { context.startActivity(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) },
                )
                Line(
                    stringResource(R.string.keyboard_choose),
                    help = stringResource(R.string.keyboard_choose_help),
                    icon = R.drawable.ic_globe,
                    tint = palette.accentInk,
                    onClick = { context.getSystemService<InputMethodManager>()?.showInputMethodPicker() },
                )
            }
            Part {
                Field(trial, stringResource(R.string.keyboard_try), Modifier.padding(16.dp), isLong = true) {
                    trial = it
                    state = keyboardState(context)
                }
            }
        }
        Sheet {
            Link(R.string.layout, R.drawable.kb_globe, Page.Letters, listOfNotNull(layout.title, Prefs.secondLanguage?.takeIf { it != layout.language }?.let(Translation::nameOf)).joinToString(" · "))
            Link(R.string.habits, R.drawable.kb_tune, Page.Habits)
            Link(R.string.theme, R.drawable.kb_theme, Page.Look)
        }
        Sheet {
            Link(R.string.offers_words, R.drawable.kb_spelling, Page.Words)
            Link(R.string.glides, R.drawable.kb_gesture, Page.Glide)
            Link(R.string.translation, R.drawable.kb_translate, Page.Translation)
            Link(R.string.gifs, R.drawable.kb_emoji, Page.Pictures)
        }
        Sheet(note = stringResource(R.string.typing_note)) {
            Link(R.string.pasting, R.drawable.kb_clipboard, Page.Clips)
            Link(R.string.own_words, R.drawable.kb_words, Page.Own)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Choice(modifier: Modifier = Modifier, content: @Composable () -> Unit) =
    FlowRow(modifier.padding(start = 20.dp, end = 20.dp, bottom = 18.dp), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) { content() }

@Composable
private fun LettersPage() {
    Sheet {
        Line(stringResource(R.string.look_system), icon = if (Prefs.layout == null) R.drawable.ic_check else null, onClick = { Prefs.changeLayout(null) })
        Layout.entries.forEach { layout ->
            Line(layout.title, icon = if (Prefs.layout == layout.name) R.drawable.ic_check else null, onClick = { Prefs.changeLayout(layout.name) })
        }
    }
    val main = Layout.of(Prefs.layout, LocalConfiguration.current.locales[0]).language
    val others = remember(main) { listOf("tr", "en", "de", "es", "fr", "pt").filter { it != main } }
    Sheet(stringResource(R.string.second_language), note = stringResource(R.string.second_language_help)) {
        Part {
            Choice(Modifier.padding(top = 18.dp)) {
                Chip(stringResource(R.string.none), Prefs.secondLanguage == null || Prefs.secondLanguage == main) { Prefs.changeSecondLanguage(null) }
                others.forEach { language -> Chip(Translation.nameOf(language), Prefs.secondLanguage == language) { Prefs.changeSecondLanguage(language) } }
            }
        }
    }
}

@Composable
private fun HabitsPage() {
    @Composable
    fun Toggle(title: Int, isOn: Boolean, onChange: (Boolean) -> Unit, help: Int? = null) = Line(stringResource(title), help = help?.let { stringResource(it) }) { Switch(isOn, onChange) }
    Sheet {
        Toggle(R.string.digits, Prefs.hasDigits, Prefs::changeDigits)
        Toggle(R.string.emoji_key, Prefs.hasEmojiKey, Prefs::changeHasEmojiKey)
        Toggle(R.string.auto_caps, Prefs.raisesLetters, Prefs::changeRaisesLetters)
        Toggle(R.string.double_space, Prefs.makesStops, Prefs::changeMakesStops)
    }
    Sheet {
        Toggle(R.string.vibrates, Prefs.vibrates, Prefs::changeVibrates)
        Toggle(R.string.sounds, Prefs.sounds, Prefs::changeSounds)
        Toggle(R.string.bubble, Prefs.hasBubble, Prefs::changeHasBubble)
    }
    Sheet {
        Measure(stringResource(R.string.key_size), Prefs.rowHeight, Prefs.ROWS, Prefs::changeRowHeight)
        Measure(stringResource(R.string.letter_size, Prefs.letterSize), Prefs.letterSize, 75..125, Prefs::changeLetterSize)
        Measure(stringResource(R.string.raise), Prefs.raise, Prefs.RAISES, Prefs::changeRaise)
        Measure(stringResource(R.string.hold_after, Prefs.holdAfter), Prefs.holdAfter, 150..700, Prefs::changeHoldAfter)
    }
}

/** What a finger can do without being lifted. */
@Composable
private fun GlidePage() = Sheet {
    Line(stringResource(R.string.glides), help = stringResource(R.string.glides_help)) { Switch(Prefs.glides, Prefs::changeGlides) }
    Line(stringResource(R.string.trail)) { Switch(Prefs.showsTrail, Prefs::changeShowsTrail) }
    Line(stringResource(R.string.swipe_erase), help = stringResource(R.string.swipe_erase_help)) { Switch(Prefs.swipesErase, Prefs::changeSwipesErase) }
    Line(stringResource(R.string.swipe_cursor), help = stringResource(R.string.swipe_cursor_help)) { Switch(Prefs.swipesCursor, Prefs::changeSwipesCursor) }
}

/** The looks of the keyboard: of Copyard, one color, a run of colors, or an own picture. */
@Composable
private fun ThemePage() {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var hasPicture by remember { mutableStateOf(KeyboardPicture.isThere(context)) }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null) scope.launch {
            if (KeyboardPicture.choose(context, uri)) {
                hasPicture = true
                // The same name would not be a change.
                Prefs.changeTheme(Prefs.usualTheme)
                Prefs.changeTheme(Themes.PICTURE)
            }
        }
    }

    @Composable
    fun Samples(title: Int, names: List<String>) = Sheet(stringResource(title)) {
        Part {
            Column(Modifier.padding(16.dp), Arrangement.spacedBy(12.dp)) {
                names.chunked(3).forEach { row ->
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        row.forEach { name -> Sample(name, Prefs.theme == name, Modifier.weight(1f)) { Prefs.changeTheme(name) } }
                        repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
                    }
                }
            }
        }
    }
    Samples(R.string.theme_basic, Themes.basic)
    Samples(R.string.kind_colors, Themes.colorNames)
    Samples(R.string.theme_gradients, Themes.gradientNames)
    Sheet(stringResource(R.string.theme_picture)) {
        if (hasPicture) {
            Part { Row(Modifier.padding(16.dp)) { Sample(Themes.PICTURE, Prefs.theme == Themes.PICTURE, Modifier.weight(1f)) { Prefs.changeTheme(Themes.PICTURE) }; Spacer(Modifier.weight(1f)) } }
            Measure(stringResource(R.string.theme_cover), Prefs.cover, 0..80, Prefs::changeCover)
        }
        Line(stringResource(R.string.theme_choose), icon = R.drawable.ic_image, onClick = { pick.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) })
    }
    Sheet {
        Line(stringResource(R.string.key_borders)) { Switch(Prefs.hasBorders, Prefs::changeHasBorders) }
    }
}

@Composable
private fun Measure(name: String, value: Int, range: IntRange, onChange: (Int) -> Unit) = Part {
    Line(name)
    Slider(
        value.toFloat(),
        { onChange(it.roundToInt()) },
        Modifier.padding(start = 20.dp, end = 20.dp, bottom = 10.dp).semantics { contentDescription = name },
        valueRange = range.first.toFloat()..range.last.toFloat(),
    )
}

@Composable
private fun WordsPage() = Sheet(note = stringResource(R.string.words_note)) {
    Line(stringResource(R.string.offers_words), help = stringResource(R.string.offers_words_help)) { Switch(Prefs.offersWords, Prefs::changeOffersWords) }
    Line(stringResource(R.string.offers_emojis)) { Switch(Prefs.offersEmojis, Prefs::changeOffersEmojis) }
    Line(stringResource(R.string.corrects), help = stringResource(R.string.corrects_help)) { Switch(Prefs.corrects, Prefs::changeCorrects) }
    Line(stringResource(R.string.learns), help = stringResource(R.string.learns_help)) { Switch(Prefs.learns, Prefs::changeLearns) }
}

/** What the keyboard has learned of the user, and the way to take it back. */
@Composable
private fun OwnWordsPage() {
    val palette = LocalPalette.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val languages = listOfNotNull(Layout.of(Prefs.layout, LocalConfiguration.current.locales[0]).language, Prefs.secondLanguage).distinct()
    var words by remember { mutableStateOf(emptyList<String>()) }
    var isSure by remember { mutableStateOf(false) }
    LaunchedEffect(languages) { words = Lexicon.own(context, languages) }
    Words(stringResource(R.string.own_words_text), Modifier.padding(horizontal = 8.dp), color = palette.ink2)
    if (words.isNotEmpty()) {
        Sheet {
            words.take(200).forEach { word ->
                Line(word) {
                    QuietButton(R.drawable.ic_dismiss, stringResource(R.string.delete), tint = palette.ink3) {
                        words = words - word
                        scope.launch { Lexicon.forget(context, languages, word) }
                    }
                }
            }
        }
    }
    Sheet {
        Line(stringResource(if (isSure) R.string.forget_sure else R.string.forget_all), icon = R.drawable.ic_delete, tint = palette.danger, onClick = {
            if (isSure) {
                words = emptyList()
                scope.launch { Lexicon.forget(context, languages) }
            }
            isSure = !isSure
        })
    }
}

/** Everybody has the same key for KLIPY, unless they enter one of their own. */
@Composable
private fun PicturesPage() {
    val context = LocalContext.current
    var key by remember { mutableStateOf(TextFieldValue(Prefs.gifKey)) }
    Sheet(note = stringResource(R.string.gif_key_help)) {
        if (Gifs.isPossible) Line(stringResource(R.string.show_gifs), help = stringResource(R.string.gifs_notice)) { Switch(Prefs.allowsGifs, Prefs::changeAllowsGifs) }
        Part {
            Line(stringResource(R.string.gif_key))
            Field(key, "klipy.com", Modifier.padding(start = 16.dp, end = 16.dp, bottom = 16.dp)) {
                key = it
                Prefs.changeGifKey(it.text)
            }
        }
        if (!Gifs.isPossible) Line(stringResource(R.string.gif_key_get), icon = R.drawable.ic_open, onClick = { runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://partner.klipy.com"))) } })
    }
}

@Composable
private fun ClipsPage() = Sheet {
    Part {
        Line(stringResource(R.string.opens_with))
        Choice {
            Chip(stringResource(R.string.letters), !Prefs.opensClips) { Prefs.changeOpensClips(false) }
            Chip(stringResource(R.string.clips), Prefs.opensClips) { Prefs.changeOpensClips(true) }
        }
    }
    if (Prefs.opensClips) {
        Line(stringResource(R.string.goes_back), help = stringResource(R.string.goes_back_help)) { Switch(Prefs.goesBack, Prefs::changeGoesBack) }
    }
    Line(stringResource(R.string.goes_on), help = stringResource(R.string.goes_on_help)) { Switch(Prefs.goesOn, Prefs::changeGoesOn) }
}

/** The languages that are on the phone first, because they take room there. */
@Composable
private fun TranslationPage() {
    val palette = LocalPalette.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val languages = remember(Translation.version) { Translation.languages(context).filter { it != "en" }.map { it to Translation.isThere(context, it) }.sortedBy { !it.second } }
    Words(stringResource(R.string.translation_text), Modifier.padding(horizontal = 8.dp), color = palette.ink2)
    if (Translation.loading != null) GetLanguages(emptyList())
    Sheet {
        languages.forEach { (language, isThere) ->
            val size = (Translation.sizeOf(context, listOf(language)) + 500_000) / 1_000_000
            Line(Translation.nameOf(language), help = if (isThere) null else "$size MB", icon = if (isThere) R.drawable.ic_check else null, tint = palette.good) {
                if (isThere) {
                    QuietButton(R.drawable.ic_delete, stringResource(R.string.delete), tint = palette.ink3) { scope.launch { Translation.remove(context, language) } }
                } else {
                    QuietButton(R.drawable.ic_download, stringResource(R.string.load), tint = palette.accentInk) { Translation.get(context, listOf(language)) }
                }
            }
        }
    }
}
