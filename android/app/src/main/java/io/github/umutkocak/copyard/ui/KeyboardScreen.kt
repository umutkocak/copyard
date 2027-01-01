package io.github.umutkocak.copyard.ui

import android.content.Context
import android.content.Intent
import android.provider.Settings
import android.view.inputmethod.InputMethodManager
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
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
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.keyboard.Layout
import kotlin.math.roundToInt

/** How far the user is with the keyboard of Copyard. */
private enum class KeyboardState { Off, On, Chosen }

private fun keyboardState(context: Context): KeyboardState {
    val methods = context.getSystemService<InputMethodManager>()?.enabledInputMethodList.orEmpty()
    val chosen = Settings.Secure.getString(context.contentResolver, Settings.Secure.DEFAULT_INPUT_METHOD).orEmpty()
    return when {
        chosen.startsWith("${context.packageName}/") -> KeyboardState.Chosen
        methods.any { it.packageName == context.packageName } -> KeyboardState.On
        else -> KeyboardState.Off
    }
}

@Composable
private fun Measure(name: String, value: Int, range: IntRange, onChange: (Int) -> Unit) {
    Line(name)
    Slider(value.toFloat(), { onChange(it.roundToInt()) }, Modifier.padding(horizontal = 16.dp).semantics { contentDescription = name }, valueRange = range.first.toFloat()..range.last.toFloat())
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun KeyboardScreen(onBack: () -> Unit) {
    val palette = LocalPalette.current
    val context = LocalContext.current
    var state by remember { mutableStateOf(keyboardState(context)) }
    var trial by remember { mutableStateOf(TextFieldValue()) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { state = keyboardState(context) }

    @Composable
    fun Choice(content: @Composable () -> Unit) =
        FlowRow(Modifier.padding(start = 14.dp, end = 14.dp, bottom = 14.dp), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) { content() }

    Screen(stringResource(R.string.keyboard), onBack) {
        Words(stringResource(R.string.keyboard_text), Modifier.padding(horizontal = 6.dp), color = palette.ink2)
        Sheet(note = stringResource(R.string.keyboard_note)) {
            Line(
                stringResource(R.string.keyboard_on),
                help = stringResource(R.string.keyboard_on_help),
                icon = if (state == KeyboardState.Off) R.drawable.ic_keyboard else R.drawable.ic_check,
                tint = if (state == KeyboardState.Off) palette.accentInk else palette.good,
                onClick = { context.startActivity(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) },
            ) { Symbol(R.drawable.ic_chevron_right, tint = palette.ink3) }
            Line(
                stringResource(R.string.keyboard_choose),
                help = stringResource(R.string.keyboard_choose_help),
                icon = if (state == KeyboardState.Chosen) R.drawable.ic_check else R.drawable.ic_globe,
                tint = if (state == KeyboardState.Chosen) palette.good else palette.accentInk,
                onClick = { context.getSystemService<InputMethodManager>()?.showInputMethodPicker() },
            ) { Symbol(R.drawable.ic_chevron_right, tint = palette.ink3) }
        }
        Sheet(stringResource(R.string.keyboard_try)) {
            Field(trial, stringResource(R.string.keyboard_try_hint), Modifier.padding(12.dp), isLong = true) {
                trial = it
                state = keyboardState(context)
            }
        }
        Sheet(stringResource(R.string.pasting)) {
            Line(stringResource(R.string.goes_back), help = stringResource(R.string.goes_back_help)) { Switch(Prefs.goesBack, Prefs::changeGoesBack) }
            Line(stringResource(R.string.goes_on), help = stringResource(R.string.goes_on_help)) { Switch(Prefs.goesOn, Prefs::changeGoesOn) }
        }
        Sheet(stringResource(R.string.typing), note = stringResource(R.string.typing_note)) {
            Line(stringResource(R.string.layout))
            Choice {
                Chip(stringResource(R.string.look_system), Prefs.layout == null) { Prefs.changeLayout(null) }
                Layout.entries.forEach { layout -> Chip(layout.title, Prefs.layout == layout.name) { Prefs.changeLayout(layout.name) } }
            }
            Measure(stringResource(R.string.key_size), Prefs.rowHeight, Prefs.ROWS, Prefs::changeRowHeight)
            Measure(stringResource(R.string.raise), Prefs.raise, Prefs.RAISES, Prefs::changeRaise)
            Line(stringResource(R.string.digits)) { Switch(Prefs.hasDigits, Prefs::changeDigits) }
            Line(stringResource(R.string.offers_words), help = stringResource(R.string.offers_words_help)) { Switch(Prefs.offersWords, Prefs::changeOffersWords) }
            Line(stringResource(R.string.vibrates)) { Switch(Prefs.vibrates, Prefs::changeVibrates) }
        }
    }
}
