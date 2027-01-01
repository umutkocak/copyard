package io.github.umutkocak.copyard.ui

import android.text.format.DateUtils
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.rememberTransformableState
import androidx.compose.foundation.gestures.transformable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Clip
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Detail
import io.github.umutkocak.copyard.core.Face
import io.github.umutkocak.copyard.core.Overview
import io.github.umutkocak.copyard.core.Parts
import io.github.umutkocak.copyard.core.Stack
import kotlinx.coroutines.launch

/** One clip with all of its text. What is written here is saved when the sheet closes. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun DetailSheet(
    id: Long,
    overview: Overview,
    onClose: () -> Unit,
    onCopy: (Clip, Boolean) -> Unit,
    onCopyText: (String) -> Unit,
    onNewFolder: () -> Unit,
    onDelete: () -> Unit,
) {
    val palette = LocalPalette.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var detail by remember(id) { mutableStateOf<Detail?>(null) }
    var title by remember(id) { mutableStateOf("") }
    var text by remember(id) { mutableStateOf("") }
    var isShown by remember(id) { mutableStateOf(false) }
    var isLarge by remember { mutableStateOf(false) }
    var isFiling by remember { mutableStateOf(false) }
    var parts by remember(id) { mutableStateOf(Parts()) }
    var showsWays by remember { mutableStateOf(false) }
    var translates by remember { mutableStateOf(false) }

    suspend fun read(isFirst: Boolean) {
        val new = Clips.detail(id)
        if (new == null) {
            if (!isFirst) onClose()
            return
        }
        // Whatever is being typed stays, even if another device changes the clip meanwhile.
        if (isFirst || title == detail?.clip?.title.orEmpty()) title = new.clip.title.orEmpty()
        if (isFirst || text == detail?.text) text = new.text
        if (new.text != detail?.text) parts = Clips.parts(id)
        detail = new
    }
    LaunchedEffect(id) {
        read(true)
        Clips.changes.collect { read(false) }
    }
    val last by rememberUpdatedState(Triple(detail, title, text))
    DisposableEffect(id) {
        onDispose {
            val (old, newTitle, newText) = last
            if (old != null) {
                Clips.scope.launch {
                    if (newTitle.trim() != old.clip.title.orEmpty()) Clips.title(id, newTitle)
                    if (old.isWhole && newText != old.text && newText.isNotBlank()) Clips.text(id, newText)
                }
            }
        }
    }

    ModalBottomSheet(onClose, sheetState = sheet, containerColor = palette.ground, contentColor = palette.ink, shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)) {
        val shown = detail ?: return@ModalBottomSheet
        val clip = shown.clip
        val isHidden = clip.isSecret && !isShown
        Column(Modifier.fillMaxWidth().imePadding().navigationBarsPadding().padding(horizontal = 20.dp).padding(bottom = 16.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                BasicTextField(
                    title,
                    { title = it },
                    Modifier.weight(1f).padding(vertical = 4.dp),
                    textStyle = Type.title.copy(color = palette.ink, fontSize = 20.sp),
                    singleLine = true,
                    cursorBrush = SolidColor(palette.accentInk),
                    decorationBox = { field ->
                        Box {
                            if (title.isEmpty()) Words(stringResource(R.string.add_title), style = Type.title.copy(fontSize = 20.sp), color = palette.ink3, lines = 1)
                            field()
                        }
                    },
                )
                QuietButton(if (clip.isPinned) R.drawable.ic_pin_filled else R.drawable.ic_pin, stringResource(if (clip.isPinned) R.string.unpin else R.string.pin), tint = if (clip.isPinned) palette.pin else palette.ink2) {
                    scope.launch { Clips.pin(listOf(id), !clip.isPinned) }
                }
                QuietButton(R.drawable.ic_delete, stringResource(R.string.delete), tint = palette.ink2, onClick = onDelete)
            }
            Box(
                Modifier
                    .weight(1f, fill = false)
                    .padding(top = 8.dp)
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(palette.sheet),
            ) {
                when {
                    clip.face is Face.Image -> wholePicture(id)?.let { picture ->
                        Image(
                            picture,
                            stringResource(R.string.picture),
                            Modifier.fillMaxWidth().heightIn(max = 460.dp).pressable { isLarge = true },
                            contentScale = ContentScale.Fit,
                        )
                    }
                    isHidden -> Column(Modifier.fillMaxWidth().padding(28.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        Words("•".repeat(12), style = Type.title)
                        Words(stringResource(R.string.secret_help), Modifier.padding(vertical = 10.dp), Type.small, palette.ink3)
                        FilledButton(stringResource(R.string.show), icon = R.drawable.ic_eye, isMain = false) { isShown = true }
                    }
                    else -> BasicTextField(
                        text,
                        { if (shown.isWhole) text = it },
                        Modifier.fillMaxWidth().heightIn(min = 90.dp).verticalScroll(rememberScrollState()).padding(16.dp),
                        readOnly = !shown.isWhole,
                        textStyle = Type.body.copy(
                            color = palette.ink,
                            fontSize = if (clip.kind == "code") 13.sp else 16.sp,
                            lineHeight = if (clip.kind == "code") 19.sp else 24.sp,
                            fontFamily = if (clip.kind == "code") FontFamily.Monospace else Inter,
                        ),
                        cursorBrush = SolidColor(palette.accentInk),
                    )
                }
            }
            if (parts.pieces.isNotEmpty()) {
                PiecesRow(parts.pieces, Modifier.padding(top = 12.dp)) { onCopyText(it.text) }
            }
            FlowRow(Modifier.padding(top = 12.dp), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) {
                val folder = overview.folder(clip.group)
                Box {
                    Chip(folder?.name ?: stringResource(R.string.no_folder), folder != null, icon = R.drawable.ic_folder, color = folder?.let { palette.folder(it.color) }) { isFiling = true }
                    DropdownMenu(isFiling, { isFiling = false }, containerColor = palette.raised) {
                        FolderItems(overview.folders, clip.group, onNewFolder = {
                            isFiling = false
                            onNewFolder()
                        }) {
                            isFiling = false
                            scope.launch { Clips.file(listOf(id), it) }
                        }
                    }
                }
                linkOf(clip.face, shown.text)?.let { uri ->
                    val (label, icon) = when (clip.face) {
                        is Face.Phone -> R.string.call to R.drawable.ic_call
                        is Face.Mail -> R.string.write to R.drawable.ic_mail
                        else -> R.string.open_link to R.drawable.ic_arrow_up_right
                    }
                    Chip(stringResource(label), false, icon = icon) { open(context, uri) }
                }
                if (text.any(Char::isLetter) && detail?.clip?.isSecret == false) Chip(stringResource(R.string.translate), false, icon = R.drawable.ic_translate) { translates = true }
                if (parts.ways.isNotEmpty()) Chip(stringResource(R.string.copy_as), false, icon = R.drawable.ic_sparkle) { showsWays = true }
                parts.splits.firstOrNull()?.takeIf { it.parts.size > 1 }?.let { split ->
                    Chip(nameOf(split), false, icon = R.drawable.ic_stack) {
                        Stack.startWithParts(split.parts)
                        onClose()
                    }
                }
            }
            Words(facts(shown, overview), Modifier.padding(top = 12.dp, start = 2.dp), Type.small, palette.ink3)
            Row(Modifier.fillMaxWidth().padding(top = 16.dp), Arrangement.spacedBy(10.dp)) {
                FilledButton(stringResource(R.string.share), Modifier.weight(1f), R.drawable.ic_share, isMain = false) { scope.launch { share(context, clip) } }
                FilledButton(stringResource(R.string.copy), Modifier.weight(1.5f), R.drawable.ic_copy) {
                    // What was just typed has to be in the store before it can be copied.
                    scope.launch {
                        if (shown.isWhole && text != shown.text && text.isNotBlank()) Clips.text(id, text)
                        onCopy(clip, false)
                        sheet.hide()
                        onClose()
                    }
                }
            }
        }
    }
    if (isLarge) LargePicture(id) { isLarge = false }
    if (translates) {
        TranslationSheet(text, { translates = false }) { translated ->
            translates = false
            onCopyText(translated)
        }
    }
    if (showsWays) {
        WaysSheet(id, parts, { showsWays = false }) { changed ->
            showsWays = false
            changed?.let(onCopyText)
        }
    }
}

/** The app, the device and the time, in one line. */
@Composable
private fun facts(detail: Detail, overview: Overview): String {
    val context = LocalContext.current
    val clip = detail.clip
    val time = DateUtils.formatDateTime(context, clip.copiedAt, DateUtils.FORMAT_SHOW_DATE or DateUtils.FORMAT_SHOW_TIME or DateUtils.FORMAT_ABBREV_ALL)
    val size by produceState<String?>(null, clip.id) {
        value = clip.image?.let { "${it.first} × ${it.second}" }
    }
    return listOfNotNull(overview.apps[clip.app], clip.device, time, size).joinToString("  ·  ")
}

/** The picture on the whole screen, where two fingers make it larger. */
@Composable
private fun LargePicture(id: Long, onClose: () -> Unit) {
    Dialog(onClose, DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        var scale by remember { mutableFloatStateOf(1f) }
        var offset by remember { mutableStateOf(Offset.Zero) }
        val fingers = rememberTransformableState { zoom, pan, _ ->
            scale = (scale * zoom).coerceIn(1f, 6f)
            offset = if (scale == 1f) Offset.Zero else offset + pan * scale
        }
        Box(Modifier.fillMaxSize().background(Color.Black).pressable { if (scale == 1f) onClose() else scale = 1f.also { offset = Offset.Zero } }.transformable(fingers), Alignment.Center) {
            wholePicture(id)?.let {
                Image(
                    it,
                    stringResource(R.string.picture),
                    Modifier.fillMaxSize().graphicsLayer {
                        scaleX = scale
                        scaleY = scale
                        translationX = offset.x
                        translationY = offset.y
                    },
                    contentScale = ContentScale.Fit,
                )
            }
        }
    }
}

