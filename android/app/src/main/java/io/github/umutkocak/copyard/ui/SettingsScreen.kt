package io.github.umutkocak.copyard.ui

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.LocalActivity
import androidx.annotation.DrawableRes
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import io.github.umutkocak.copyard.BuildConfig
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Choices
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Lock
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Shots
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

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
            ShotsLine()
            choices?.let { chosen ->
                Line(stringResource(R.string.skip_secrets), help = stringResource(R.string.skip_secrets_help)) {
                    Switch(chosen.skipsSecrets, { on -> scope.launch { choices = Clips.choose { put("skip_secrets", on) } } })
                }
                val activity = LocalActivity.current
                if (activity != null && (Prefs.hasLock || Lock.isPossible(activity))) {
                    Line(stringResource(R.string.lock), help = stringResource(R.string.lock_help)) {
                        // Whoever turns it on or off has to be the owner.
                        Switch(Prefs.hasLock, { on -> Lock.ask(activity) { if (it) Lock.change(on) } })
                    }
                }
                Part {
                    Line(stringResource(R.string.how_many))
                    Row(Modifier.padding(start = 20.dp, end = 20.dp, bottom = 18.dp), Arrangement.spacedBy(8.dp)) {
                        for (number in listOf(1_000, 5_000, 20_000, 0)) {
                            Chip(if (number == 0) stringResource(R.string.no_limit) else "%,d".format(number), chosen.maxClips == number, Modifier.weight(1f, fill = false)) {
                                scope.launch { choices = Clips.choose { put("max_clips", number) } }
                            }
                        }
                    }
                }
            }
        }
        Sheet(stringResource(R.string.look)) {
            Part { Looks(Modifier.padding(20.dp)) }
            Line(stringResource(R.string.tap_copies), help = stringResource(R.string.tap_copies_help)) { Switch(Prefs.tapCopies, Prefs::changeTapCopies) }
        }
        choices?.let { chosen ->
            var name by remember(chosen.name) { mutableStateOf(TextFieldValue(chosen.name, TextRange(chosen.name.length))) }
            Sheet(stringResource(R.string.this_device), note = stringResource(R.string.this_device_help)) {
                Part { Field(name, chosen.name, Modifier.padding(16.dp), onDone = { scope.launch { choices = Clips.choose { put("name", name.text.trim()) } } }) { name = it } }
            }
        }
        Sheet(note = stringResource(R.string.about_text, BuildConfig.VERSION_NAME)) {
            Line(stringResource(R.string.website), icon = R.drawable.ic_globe, onClick = { open(context, Uri.parse("https://umutkocak.github.io/copyard/")) })
            Line(stringResource(R.string.source_code), help = "Apache-2.0", icon = R.drawable.ic_code, onClick = { open(context, Uri.parse("https://github.com/umutkocak/copyard")) })
            Line(stringResource(R.string.licenses), icon = R.drawable.ic_document, onClick = onLicenses)
        }
    }
}

@Composable
fun Looks(modifier: Modifier) = Row(modifier, Arrangement.spacedBy(8.dp)) {
    val names = listOf(R.string.look_system, R.string.look_light, R.string.look_dark)
    Prefs.Look.entries.forEach { look -> Chip(stringResource(names[look.ordinal]), Prefs.look == look) { Prefs.changeLook(look) } }
}

/** Screenshots as clips. Android has to allow it first. */
@Composable
fun ShotsLine(@DrawableRes icon: Int? = null, tint: Color? = null) {
    val context = LocalContext.current
    var isRefused by remember { mutableStateOf(false) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
        isRefused = !Shots.isAllowed(context)
        if (!isRefused) Shots.change(context, true)
    }
    // The permission can be taken away in the settings of Android.
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
        if (Prefs.takesShots && !Shots.isAllowed(context)) Shots.change(context, false)
        if (isRefused && Shots.isAllowed(context)) {
            isRefused = false
            Shots.change(context, true)
        }
    }
    Line(
        stringResource(R.string.shots),
        help = stringResource(if (isRefused) R.string.shots_refused else R.string.shots_help),
        icon = icon,
        tint = tint,
        onClick = if (!isRefused) null else ({
            context.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null)))
        }),
    ) {
        Switch(Prefs.takesShots, { on ->
            when {
                !on -> Shots.change(context, false)
                Shots.isAllowed(context) -> Shots.change(context, true)
                else -> ask.launch(Shots.permissions)
            }
        })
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
