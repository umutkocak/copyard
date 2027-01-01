package io.github.umutkocak.copyard.ui

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import android.view.inputmethod.InputMethodManager
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Switch
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.core.content.getSystemService
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import io.github.umutkocak.copyard.BuildConfig
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Choices
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Prefs
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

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
fun KeyboardScreen(onBack: () -> Unit) {
    val palette = LocalPalette.current
    val context = LocalContext.current
    var state by remember { mutableStateOf(keyboardState(context)) }
    var trial by remember { mutableStateOf(TextFieldValue()) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { state = keyboardState(context) }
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
                onClick = {
                    context.getSystemService<InputMethodManager>()?.showInputMethodPicker()
                },
            ) { Symbol(R.drawable.ic_chevron_right, tint = palette.ink3) }
        }
        Sheet {
            Line(stringResource(R.string.goes_back), help = stringResource(R.string.goes_back_help)) { Switch(Prefs.goesBack, Prefs::changeGoesBack) }
        }
        Sheet(stringResource(R.string.keyboard_try)) {
            Field(trial, stringResource(R.string.keyboard_try_hint), Modifier.padding(12.dp), isLong = true) {
                trial = it
                state = keyboardState(context)
            }
        }
    }
}

@Composable
fun SettingsScreen(onDevices: () -> Unit, onKeyboard: () -> Unit, onLicenses: () -> Unit, onBack: () -> Unit) {
    val palette = LocalPalette.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val devices by Clips.devices.collectAsStateNow()
    var choices by remember { mutableStateOf<Choices?>(null) }
    LaunchedEffect(Unit) { choices = Clips.choices() }

    Screen(stringResource(R.string.settings), onBack) {
        Sheet {
            val state = when {
                devices.connected > 0 -> pluralStringResource(R.plurals.connected_devices, devices.connected, devices.connected)
                devices.isOn -> stringResource(R.string.not_connected)
                else -> stringResource(R.string.way_devices_help)
            }
            Line(stringResource(R.string.devices), help = state, icon = R.drawable.ic_devices, tint = palette.accentInk, onClick = onDevices) { Symbol(R.drawable.ic_chevron_right, tint = palette.ink3) }
            Line(stringResource(R.string.keyboard), help = stringResource(R.string.way_keyboard_help), icon = R.drawable.ic_keyboard, tint = palette.folder(7), onClick = onKeyboard) { Symbol(R.drawable.ic_chevron_right, tint = palette.ink3) }
        }
        Sheet(stringResource(R.string.saving), note = stringResource(R.string.saving_note)) {
            Line(stringResource(R.string.take_in), help = stringResource(R.string.take_in_help)) { Switch(Prefs.takesIn, Prefs::changeTakesIn) }
            choices?.let { chosen ->
                Line(stringResource(R.string.skip_secrets), help = stringResource(R.string.skip_secrets_help)) {
                    Switch(chosen.skipsSecrets, { on -> scope.launch { choices = Clips.choose { put("skip_secrets", on) } } })
                }
                Line(stringResource(R.string.how_many))
                Row(Modifier.padding(start = 14.dp, end = 14.dp, bottom = 14.dp), Arrangement.spacedBy(8.dp)) {
                    for (number in listOf(1_000, 5_000, 20_000, 0)) {
                        Chip(if (number == 0) stringResource(R.string.no_limit) else "%,d".format(number), chosen.maxClips == number, Modifier.weight(1f, fill = false)) {
                            scope.launch { choices = Clips.choose { put("max_clips", number) } }
                        }
                    }
                }
            }
        }
        Sheet(stringResource(R.string.look)) {
            Row(Modifier.padding(14.dp), Arrangement.spacedBy(8.dp)) {
                val names = listOf(R.string.look_system, R.string.look_light, R.string.look_dark)
                Prefs.Look.entries.forEach { look -> Chip(stringResource(names[look.ordinal]), Prefs.look == look) { Prefs.changeLook(look) } }
            }
            Line(stringResource(R.string.tap_copies), help = stringResource(R.string.tap_copies_help)) { Switch(Prefs.tapCopies, Prefs::changeTapCopies) }
        }
        choices?.let { chosen ->
            var name by remember(chosen.name) { mutableStateOf(TextFieldValue(chosen.name, TextRange(chosen.name.length))) }
            Sheet(stringResource(R.string.this_device), note = stringResource(R.string.this_device_help)) {
                Field(name, chosen.name, Modifier.padding(12.dp), onDone = { scope.launch { choices = Clips.choose { put("name", name.text.trim()) } } }) { name = it }
            }
        }
        Sheet(note = stringResource(R.string.about_text, BuildConfig.VERSION_NAME)) {
            Line(stringResource(R.string.website), icon = R.drawable.ic_globe, onClick = { open(context, Uri.parse("https://umutkocak.github.io/copyard/")) })
            Line(stringResource(R.string.source_code), help = "Apache-2.0", icon = R.drawable.ic_code, onClick = { open(context, Uri.parse("https://github.com/umutkocak/copyard")) })
            Line(stringResource(R.string.licenses), icon = R.drawable.ic_document, onClick = onLicenses)
        }
    }
}

/** What others made that is in the app, with their licences. The release writes the file. */
@Composable
fun LicensesScreen(onBack: () -> Unit) {
    val context = LocalContext.current
    val parts by produceState(emptyList<String>()) {
        value = withContext(Dispatchers.IO) {
            val text = runCatching { context.assets.open("licenses.txt").bufferedReader().readText() }
            text.getOrDefault("Inter, Nunito: SIL Open Font License 1.1\n\nFluent UI System Icons: MIT\n\niroh: MIT, Apache-2.0").split("\n\n")
        }
    }
    val palette = LocalPalette.current
    Column(Modifier.fillMaxSize().background(palette.ground).windowInsetsPadding(WindowInsets.systemBars)) {
        Row(Modifier.padding(horizontal = 16.dp, vertical = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            RoundButton(R.drawable.ic_arrow_left, stringResource(R.string.back), onClick = onBack)
            Words(stringResource(R.string.licenses), style = Type.title)
        }
        // Thousands of lines, so only those are drawn that one sees.
        LazyColumn(contentPadding = PaddingValues(20.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            items(parts) { Words(it, style = Type.small, color = palette.ink2) }
        }
    }
}
