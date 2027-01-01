package io.github.umutkocak.copyard.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Folder
import kotlinx.coroutines.launch

@Composable
fun Panel(title: String, onClose: () -> Unit, content: @Composable () -> Unit) {
    val palette = LocalPalette.current
    Dialog(onClose) {
        Column(Modifier.background(palette.raised, RoundedCornerShape(26.dp)).padding(22.dp)) {
            Words(title, Modifier.padding(bottom = 14.dp), Type.title)
            content()
        }
    }
}

/** A field with one line of text. */
@Composable
fun Field(value: TextFieldValue, hint: String, modifier: Modifier = Modifier, isLong: Boolean = false, onDone: () -> Unit = {}, onChange: (TextFieldValue) -> Unit) {
    val palette = LocalPalette.current
    BasicTextField(
        value,
        onChange,
        modifier.fillMaxWidth().background(palette.field, RoundedCornerShape(14.dp)).border(0.5.dp, palette.line, RoundedCornerShape(14.dp)).padding(horizontal = 14.dp, vertical = 13.dp),
        textStyle = Type.body.copy(color = palette.ink),
        singleLine = !isLong,
        cursorBrush = SolidColor(palette.accentInk),
        keyboardOptions = KeyboardOptions(KeyboardCapitalization.Sentences, imeAction = if (isLong) ImeAction.Default else ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { onDone() }),
        decorationBox = { field ->
            Box {
                if (value.text.isEmpty()) Words(hint, color = palette.ink3)
                field()
            }
        },
    )
}

@Composable
fun NameDialog(title: String, hint: String, button: String, start: String, onClose: () -> Unit, onDone: (String) -> Unit) {
    var name by remember { mutableStateOf(TextFieldValue(start, TextRange(start.length))) }
    val focus = remember { FocusRequester() }
    fun done() {
        if (name.text.isNotBlank()) onDone(name.text.trim())
    }
    Panel(title, onClose) {
        Field(name, hint, Modifier.focusRequester(focus), onDone = ::done) { name = it }
        Row(Modifier.fillMaxWidth().padding(top = 18.dp), Arrangement.spacedBy(10.dp)) {
            FilledButton(stringResource(R.string.cancel), Modifier.weight(1f), isMain = false, onClick = onClose)
            FilledButton(button, Modifier.weight(1f), isEnabled = name.text.isNotBlank(), onClick = ::done)
        }
    }
    LaunchedEffect(Unit) { focus.requestFocus() }
}

/** The name and the color of a folder, and the way to delete it. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun FolderDialog(folder: Folder, onClose: () -> Unit) {
    val palette = LocalPalette.current
    val scope = rememberCoroutineScope()
    var name by remember { mutableStateOf(TextFieldValue(folder.name, TextRange(folder.name.length))) }
    var color by remember { mutableIntStateOf(folder.color) }
    var isSure by remember { mutableStateOf(false) }
    Panel(stringResource(R.string.folder), onClose) {
        Field(name, stringResource(R.string.folder_name)) { name = it }
        FlowRow(Modifier.padding(vertical = 16.dp), Arrangement.spacedBy(10.dp), Arrangement.spacedBy(10.dp)) {
            repeat(Palette.FOLDERS) { at ->
                Box(
                    Modifier.size(40.dp).pressable { color = at }.background(palette.folder(at), CircleShape),
                    Alignment.Center,
                ) { if (at == color) Symbol(R.drawable.ic_check, tint = Color.White) }
            }
        }
        if (isSure) Words(stringResource(R.string.delete_folder_help), Modifier.padding(bottom = 12.dp), Type.small, palette.ink3)
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp)) {
            FilledButton(stringResource(R.string.delete), Modifier.weight(1f), isMain = isSure, color = palette.danger) {
                if (isSure) {
                    Clips.scope.launch { Clips.deleteFolder(folder.id) }
                    onClose()
                } else {
                    isSure = true
                }
            }
            FilledButton(stringResource(R.string.done), Modifier.weight(1f), isMain = !isSure, isEnabled = name.text.isNotBlank()) {
                scope.launch {
                    Clips.changeFolder(folder.id, name.text.trim(), color)
                    onClose()
                }
            }
        }
    }
}

/** What the button with the plus offers. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AddSheet(onClose: () -> Unit, onPaste: () -> Unit, onNote: (String) -> Unit, onFolder: () -> Unit) {
    val palette = LocalPalette.current
    var note by remember { mutableStateOf(TextFieldValue()) }
    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(true), containerColor = palette.ground, contentColor = palette.ink, shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)) {
        Column(Modifier.imePadding().navigationBarsPadding().padding(horizontal = 20.dp).padding(bottom = 16.dp), Arrangement.spacedBy(12.dp)) {
            Column(Modifier.background(palette.sheet, RoundedCornerShape(18.dp))) {
                Line(stringResource(R.string.paste), help = stringResource(R.string.paste_help), icon = R.drawable.ic_paste, tint = palette.accentInk, onClick = onPaste)
                Line(stringResource(R.string.new_folder), icon = R.drawable.ic_folder_add, tint = palette.folder(2), onClick = onFolder)
            }
            Field(note, stringResource(R.string.write_note), Modifier.heightIn(min = 120.dp, max = 260.dp), isLong = true) { note = it }
            FilledButton(stringResource(R.string.save), Modifier.fillMaxWidth(), isEnabled = note.text.isNotBlank()) { onNote(note.text) }
        }
    }
}
