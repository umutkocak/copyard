package io.github.umutkocak.copyard.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Lexicon
import io.github.umutkocak.copyard.core.Translation
import io.github.umutkocak.copyard.keyboard.GetLanguages
import kotlinx.coroutines.launch

/** A clip in another language, made on this phone. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TranslationSheet(text: String, onClose: () -> Unit, onCopy: (String) -> Unit) {
    val palette = LocalPalette.current
    val context = LocalContext.current
    val own = LocalConfiguration.current.locales[0].language
    var from by remember { mutableStateOf<String?>(null) }
    var to by remember { mutableStateOf(own) }
    var result by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(text) {
        val found = Translation.languageOf(context, text)
        to = if (own in Translation.languages(context) && found != own) own else "en"
        from = found ?: if (to == "en") "tr" else "en"
    }
    val missing = remember(from, to, Translation.version) { listOfNotNull(from, to).filter { !Translation.isThere(context, it) } }
    LaunchedEffect(from, to, missing) {
        result = null
        val source = from
        if (source != null && missing.isEmpty()) result = Translation.translate(context, source, to, text)
    }
    // The models are large, so they leave the memory with the sheet.
    DisposableEffect(Unit) { onDispose { Clips.scope.launch { Lexicon.rest() } } }

    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(true), containerColor = palette.ground, contentColor = palette.ink, shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)) {
        Column(Modifier.navigationBarsPadding().padding(horizontal = 20.dp).padding(bottom = 20.dp), Arrangement.spacedBy(14.dp)) {
            Words(stringResource(R.string.translation), style = Type.title)
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                Language(from ?: "en", Modifier.weight(1f)) { from = it }
                Symbol(R.drawable.ic_arrow_right, tint = palette.ink3)
                Language(to, Modifier.weight(1f)) { to = it }
            }
            if (missing.isNotEmpty() || Translation.loading != null) {
                GetLanguages(missing)
            } else {
                SelectionContainer(Modifier.fillMaxWidth().heightIn(min = 96.dp, max = 420.dp).background(palette.sheet, RoundedCornerShape(18.dp)).verticalScroll(rememberScrollState()).padding(16.dp)) {
                    Words(result ?: stringResource(R.string.loading), color = if (result == null) palette.ink3 else palette.ink)
                }
                FilledButton(stringResource(R.string.copy), Modifier.fillMaxWidth(), R.drawable.ic_copy, isEnabled = result != null) { result?.let(onCopy) }
            }
        }
    }
}

@Composable
private fun Language(language: String, modifier: Modifier, onPick: (String) -> Unit) {
    val palette = LocalPalette.current
    val context = LocalContext.current
    var isOpen by remember { mutableStateOf(false) }
    Row(
        modifier.pressable { isOpen = true }.background(palette.sheet, RoundedCornerShape(16.dp)).padding(horizontal = 16.dp, vertical = 13.dp),
        Arrangement.SpaceBetween,
        Alignment.CenterVertically,
    ) {
        Words(Translation.nameOf(language), style = Type.label, lines = 1)
        Symbol(R.drawable.ic_chevron_down, size = 16.dp)
        DropdownMenu(isOpen, { isOpen = false }, Modifier.heightIn(max = 420.dp)) {
            Translation.languages(context).forEach { other ->
                DropdownMenuItem(
                    { Words(Translation.nameOf(other)) },
                    {
                        isOpen = false
                        onPick(other)
                    },
                    trailingIcon = { if (Translation.isThere(context, other)) Symbol(R.drawable.ic_check, Modifier.size(16.dp)) },
                )
            }
        }
    }
}
