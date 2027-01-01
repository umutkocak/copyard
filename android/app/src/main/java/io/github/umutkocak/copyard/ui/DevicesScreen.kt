package io.github.umutkocak.copyard.ui

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Switch
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.QRCodeWriter
import com.google.zxing.BarcodeFormat
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Adding
import io.github.umutkocak.copyard.core.Asking
import io.github.umutkocak.copyard.core.Choices
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Device
import kotlinx.coroutines.launch

/** The other devices, and how a new one gets connected. `ticket` came from the camera app. */
@Composable
fun DevicesScreen(ticket: String?, onTicketUsed: () -> Unit, onBack: () -> Unit) {
    val scope = rememberCoroutineScope()
    val devices by Clips.devices.collectAsStateNow()
    val wasRemoved by Clips.wasRemoved.collectAsStateNow()
    var isAdding by remember { mutableStateOf(!devices.isOn) }
    var choices by remember { mutableStateOf<Choices?>(null) }
    var isLeaving by remember { mutableStateOf(false) }
    val haptics = LocalHapticFeedback.current

    LaunchedEffect(devices.isOn) { choices = Clips.choices() }
    DisposableEffect(isAdding) {
        if (isAdding) scope.launch { Clips.addDevice(true) }
        // Nobody can connect any more once the page is closed.
        onDispose { if (isAdding) Clips.scope.launch { Clips.addDevice(false) } }
    }
    // Any page and any app can open such a link, so the user has to say that it is their own device.
    ticket?.let {
        Panel(stringResource(R.string.link_title), onTicketUsed) {
            Words(stringResource(R.string.link_text), color = LocalPalette.current.ink2)
            Row(Modifier.fillMaxWidth().padding(top = 20.dp), Arrangement.spacedBy(10.dp)) {
                FilledButton(stringResource(R.string.cancel), Modifier.weight(1f), isMain = false, onClick = onTicketUsed)
                FilledButton(stringResource(R.string.connect), Modifier.weight(1f)) {
                    scope.launch {
                        isAdding = true
                        Clips.addDevice(true)
                        Clips.useTicket(ticket)
                        onTicketUsed()
                    }
                }
            }
        }
    }
    LaunchedEffect(devices.adding?.added) {
        if (devices.adding?.added != null) {
            haptics.performHapticFeedback(HapticFeedbackType.Confirm)
            isAdding = false
        }
    }
    BackHandler(isAdding && devices.isOn) { isAdding = false }

    Screen(stringResource(R.string.devices), { if (isAdding && devices.isOn) isAdding = false else onBack() }) {
        val palette = LocalPalette.current
        if (wasRemoved) {
            Sheet {
                Line(stringResource(R.string.was_removed), help = stringResource(R.string.was_removed_help), icon = R.drawable.ic_info, tint = palette.danger, onClick = Clips::seeRemoved)
            }
        }
        if (isAdding) {
            AddDevice(devices.adding, devices.problem)
        } else {
            Sheet(note = stringResource(R.string.devices_note)) {
                devices.devices.forEach { DeviceLine(it) }
                Line(stringResource(R.string.connect_device), icon = R.drawable.ic_add, tint = palette.accentInk, onClick = { isAdding = true })
            }
        }
        choices?.let { chosen ->
            Sheet(stringResource(R.string.connection)) {
                Line(stringResource(R.string.everywhere), help = stringResource(R.string.everywhere_help)) {
                    Switch(chosen.isAnywhere, { on -> scope.launch { choices = Clips.choose { put("anywhere", on) } } })
                }
                if (devices.isOn) {
                    Line(
                        stringResource(if (isLeaving) R.string.leave_sure else R.string.leave),
                        help = stringResource(R.string.leave_help),
                        onClick = {
                            if (isLeaving) scope.launch { Clips.leave() }
                            isLeaving = !isLeaving
                        },
                    ) { Symbol(if (isLeaving) R.drawable.ic_warning else R.drawable.ic_chevron_right, tint = if (isLeaving) palette.danger else palette.ink3) }
                }
            }
        }
    }
    devices.adding?.asking?.let { Question(it) }
}

@Composable
private fun DeviceLine(device: Device) {
    val palette = LocalPalette.current
    val scope = rememberCoroutineScope()
    var isSure by remember { mutableStateOf(false) }
    val state = when {
        isSure -> stringResource(R.string.remove_help)
        device.coming > 0 -> pluralStringResource(R.plurals.coming, device.coming, device.coming)
        device.isConnected -> stringResource(R.string.connected)
        device.seenAt != null -> stringResource(R.string.last_connected, ago(device.seenAt))
        else -> stringResource(R.string.not_connected)
    }
    Line(
        device.name,
        help = state,
        icon = if (device.isPhone) R.drawable.ic_smartphone else R.drawable.ic_desktop,
        tint = if (device.isConnected) palette.good else palette.ink2,
    ) {
        if (isSure) {
            Words(stringResource(R.string.remove), Modifier.pressable { scope.launch { Clips.removeDevice(device) } }.padding(8.dp), Type.label, palette.danger)
        }
        QuietButton(if (isSure) R.drawable.ic_undo else R.drawable.ic_dismiss, stringResource(if (isSure) R.string.cancel else R.string.remove), tint = palette.ink3) { isSure = !isSure }
    }
}

@Composable
private fun AddDevice(adding: Adding?, problem: String?) {
    val palette = LocalPalette.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    var showsOwn by remember { mutableStateOf(false) }
    var code by remember { mutableStateOf(TextFieldValue()) }
    var maySee by remember { mutableStateOf(ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { maySee = it }
    var isTrying by remember { mutableStateOf(false) }
    LaunchedEffect(adding?.failed) { if (adding?.failed != null) isTrying = false }

    Sheet(note = stringResource(R.string.add_help)) {
        Part {
            Box(Modifier.fillMaxWidth().padding(14.dp).aspectRatio(1f).clip(RoundedCornerShape(16.dp)).background(if (showsOwn) Color.White else palette.field), Alignment.Center) {
                when {
                    problem != null -> Words(problem, Modifier.padding(24.dp), color = palette.ink2)
                    showsOwn -> adding?.ticket?.let { Code(it) }
                    !maySee -> Column(Modifier.padding(24.dp), Arrangement.spacedBy(14.dp), Alignment.CenterHorizontally) {
                        Symbol(R.drawable.ic_qr_code, tint = palette.accentInk, size = 44.dp)
                        Words(stringResource(R.string.camera_help), style = Type.body.copy(textAlign = TextAlign.Center), color = palette.ink2)
                        FilledButton(stringResource(R.string.scan), icon = R.drawable.ic_camera) { ask.launch(Manifest.permission.CAMERA) }
                    }
                    isTrying -> Words(stringResource(R.string.connecting), color = palette.ink2)
                    else -> Scanner { text ->
                        if (!isTrying && text.startsWith("copyard://")) {
                            isTrying = true
                            haptics.performHapticFeedback(HapticFeedbackType.Confirm)
                            scope.launch { Clips.useTicket(text) }
                        }
                    }
                }
            }
            adding?.failed?.let { failed ->
                val text = when (failed) {
                    "no_ticket" -> R.string.failed_code
                    "unreachable" -> R.string.failed_unreachable
                    else -> R.string.failed_refused
                }
                Words(stringResource(text), Modifier.padding(horizontal = 16.dp).padding(bottom = 12.dp), Type.small.copy(fontSize = 13.sp), palette.danger)
            }
        }
        Line(stringResource(if (showsOwn) R.string.scan else R.string.show_code), icon = if (showsOwn) R.drawable.ic_camera else R.drawable.ic_qr_code, tint = palette.accentInk, onClick = { showsOwn = !showsOwn })
    }
    if (!adding?.nearby.isNullOrEmpty()) {
        Sheet(stringResource(R.string.nearby)) {
            adding.nearby.forEach { device ->
                Line(device.name, icon = if (device.isPhone) R.drawable.ic_smartphone else R.drawable.ic_desktop, tint = palette.pin, onClick = { scope.launch { Clips.pick(device) } }) {
                    Words(stringResource(R.string.connect), style = Type.label, color = palette.accentInk)
                }
            }
        }
    }
    Sheet(stringResource(R.string.have_code)) {
        Part {
            Row(Modifier.padding(16.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
                Field(code, "copyard://…", Modifier.weight(1f)) { code = it }
                FilledButton(stringResource(R.string.connect), isEnabled = code.text.isNotBlank()) {
                    val ticket = code.text
                    code = TextFieldValue()
                    scope.launch { Clips.useTicket(ticket) }
                }
            }
        }
    }
}

/** The number both devices have to show. */
@Composable
private fun Question(asking: Asking) {
    val palette = LocalPalette.current
    val scope = rememberCoroutineScope()
    Panel(stringResource(R.string.connect_with, asking.name), { scope.launch { Clips.confirm(false) } }) {
        Words(
            asking.code.chunked(3).joinToString(" "),
            Modifier.fillMaxWidth().padding(vertical = 10.dp),
            Type.title.copy(fontSize = 42.sp, lineHeight = 52.sp, textAlign = TextAlign.Center),
        )
        Words(stringResource(if (asking.isConfirmed) R.string.same_there else R.string.same_question), Modifier.fillMaxWidth(), Type.body.copy(textAlign = TextAlign.Center), palette.ink2)
        Row(Modifier.fillMaxWidth().padding(top = 20.dp), Arrangement.spacedBy(10.dp)) {
            FilledButton(stringResource(R.string.cancel), Modifier.weight(1f), isMain = false) { scope.launch { Clips.confirm(false) } }
            FilledButton(stringResource(R.string.same), Modifier.weight(1f), isEnabled = !asking.isConfirmed) { scope.launch { Clips.confirm(true) } }
        }
    }
}

/** The code of this phone, for another one. Black on white, because not every camera reads it the other way. */
@Composable
private fun Code(ticket: String) {
    if (ticket.isEmpty()) return
    val squares = remember(ticket) {
        QRCodeWriter().encode(ticket, BarcodeFormat.QR_CODE, 0, 0, mapOf(EncodeHintType.MARGIN to 0))
    }
    Canvas(Modifier.fillMaxSize().padding(26.dp)) {
        val side = (size.minDimension / squares.width).toInt().toFloat()
        val edge = (size.minDimension - side * squares.width) / 2
        for (y in 0 until squares.height) for (x in 0 until squares.width) {
            if (squares.get(x, y)) drawRect(Color.Black, Offset(edge + x * side, edge + y * side), Size(side, side))
        }
    }
}
