package io.github.umutkocak.copyard.keyboard

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Translation
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.QuietButton
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import io.github.umutkocak.copyard.ui.pressable

private val INPUT = 50.dp

/** Two languages, what one writes, and the letters for it. The field of the app gets the translation. */
@Composable
internal fun TranslatePanel(keyboard: ClipKeyboard, keys: Dp, letters: @Composable () -> Unit) {
    val palette = LocalPalette.current
    val interpreter = keyboard.interpreter
    /** Which side gets another language: `true` is the one that is written. */
    var picks by remember { mutableStateOf<Boolean?>(null) }
    Row(Modifier.fillMaxWidth().height(BAR).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        QuietButton(R.drawable.ic_arrow_left, stringResource(R.string.back), Modifier.padding(2.dp).background(palette.quietKey, CircleShape), palette.ink, area = 38.dp) {
            if (picks != null) picks = null else keyboard.endTranslation()
        }
        Side(interpreter.from, picks == true, Modifier.weight(1f)) { picks = if (picks == true) null else true }
        QuietButton(R.drawable.ic_swap, stringResource(R.string.turn_round), tint = palette.ink, area = 40.dp, onClick = interpreter::turnRound)
        Side(interpreter.to, picks == false, Modifier.weight(1f)) { picks = if (picks == false) null else false }
    }
    val side = picks
    if (side != null) {
        Languages(if (side) interpreter.from else interpreter.to, INPUT + keys) {
            if (side) interpreter.change(it, interpreter.to) else interpreter.change(interpreter.from, it)
            picks = null
        }
        return
    }
    Box(Modifier.fillMaxWidth().height(INPUT).padding(horizontal = 8.dp, vertical = 4.dp)) {
        // The list of what is there is read again when something has changed.
        key(Translation.version) {
            val missing = remember(interpreter.from, interpreter.to) { interpreter.missing }
            LaunchedEffect(missing) { if (missing.isEmpty()) interpreter.change(interpreter.text) }
            if (missing.isNotEmpty() || Translation.loading != null) GetLanguages(missing) else Input(interpreter)
        }
    }
    letters()
}

@Composable
private fun Side(language: String, isOpen: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val palette = LocalPalette.current
    Row(
        modifier.padding(horizontal = 4.dp).height(38.dp).pressable(onClick = onClick)
            .background(if (isOpen) palette.accentInk.copy(alpha = 0.24f).compositeOver(palette.ground) else palette.key, CircleShape).padding(horizontal = 12.dp),
        Arrangement.spacedBy(4.dp, Alignment.CenterHorizontally),
        Alignment.CenterVertically,
    ) {
        Words(Translation.nameOf(language), Modifier.weight(1f, fill = false), Type.label, lines = 1)
        Symbol(R.drawable.ic_chevron_down, size = 15.dp)
    }
}

@Composable
private fun Input(interpreter: Interpreter) {
    val palette = LocalPalette.current
    val scroll = rememberScrollState()
    LaunchedEffect(interpreter.text, scroll.maxValue) { scroll.scrollTo(scroll.maxValue) }
    Row(Modifier.fillMaxWidth().height(42.dp).background(palette.key, CircleShape).padding(start = 16.dp, end = 2.dp), verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.weight(1f).horizontalScroll(scroll), verticalAlignment = Alignment.CenterVertically) {
            Words(interpreter.text.replace('\n', ' '), style = Type.body, lines = 1)
            Box(Modifier.padding(horizontal = 1.dp).width(2.dp).height(21.dp).background(palette.accentInk))
            if (interpreter.text.isEmpty()) Words(stringResource(R.string.translate_hint), style = Type.body, color = palette.ink3, lines = 1)
        }
        if (interpreter.text.isNotEmpty()) QuietButton(R.drawable.ic_dismiss, stringResource(R.string.clear), size = 16.dp, area = 38.dp) { interpreter.change("") }
    }
}

/** What a language takes, and how much of it is there. It is only loaded after a tap. */
@Composable
internal fun GetLanguages(languages: List<String>) {
    val palette = LocalPalette.current
    val context = LocalContext.current
    val loading = Translation.loading
    Row(Modifier.fillMaxWidth().height(42.dp).background(palette.key, CircleShape).padding(start = 16.dp, end = 3.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
        if (loading != null) {
            Column(Modifier.weight(1f), Arrangement.spacedBy(5.dp)) {
                Words(loading.languages.joinToString { Translation.nameOf(it) } + "  ${(loading.share * 100).toInt()}%", style = Type.small, lines = 1)
                LinearProgressIndicator({ loading.share }, Modifier.fillMaxWidth().height(4.dp), palette.accentInk, palette.field)
            }
            QuietButton(R.drawable.ic_dismiss, stringResource(R.string.cancel), size = 16.dp, area = 38.dp, onClick = Translation::stop)
        } else {
            val size = remember(languages) { (Translation.sizeOf(context, languages) + 500_000) / 1_000_000 }
            val names = languages.joinToString { Translation.nameOf(it) }
            Words(if (Translation.hasFailed) stringResource(R.string.load_failed) else "$names · $size MB", Modifier.weight(1f), Type.label, lines = 1)
            Row(
                Modifier.height(36.dp).pressable { Translation.get(context, languages) }.background(palette.accent, CircleShape).padding(horizontal = 14.dp),
                Arrangement.spacedBy(6.dp),
                Alignment.CenterVertically,
            ) {
                Symbol(R.drawable.ic_download, tint = androidx.compose.ui.graphics.Color.White, size = 17.dp)
                Words(stringResource(R.string.load), style = Type.label, color = androidx.compose.ui.graphics.Color.White, lines = 1)
            }
        }
    }
}

@Composable
private fun Languages(chosen: String, height: Dp, onPick: (String) -> Unit) {
    val palette = LocalPalette.current
    val context = LocalContext.current
    val languages = remember(Translation.version) { Translation.languages(context).map { it to Translation.isThere(context, it) }.sortedBy { !it.second } }
    LazyVerticalGrid(
        GridCells.Fixed(2),
        Modifier.fillMaxWidth().height(height),
        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        items(languages, { it.first }) { (language, isThere) ->
            val isOn = language == chosen
            Row(
                Modifier.fillMaxWidth().height(46.dp).pressable { onPick(language) }
                    .background(if (isOn) palette.accentInk.copy(alpha = 0.24f).compositeOver(palette.ground) else palette.key, CircleShape).padding(horizontal = 18.dp),
                Arrangement.spacedBy(8.dp),
                Alignment.CenterVertically,
            ) {
                Words(Translation.nameOf(language), Modifier.weight(1f), Type.label, lines = 1)
                if (isThere) Symbol(R.drawable.ic_check, tint = palette.accentInk, size = 17.dp) else Symbol(R.drawable.ic_download, tint = palette.ink3, size = 17.dp)
            }
        }
    }
}
