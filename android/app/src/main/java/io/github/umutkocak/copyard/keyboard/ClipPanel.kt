package io.github.umutkocak.copyard.keyboard

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridScope
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridState
import androidx.compose.foundation.lazy.staggeredgrid.LazyVerticalStaggeredGrid
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridItemSpan
import androidx.compose.foundation.lazy.staggeredgrid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Clip
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Face
import io.github.umutkocak.copyard.core.Found
import io.github.umutkocak.copyard.core.Overview
import io.github.umutkocak.copyard.core.Parts
import io.github.umutkocak.copyard.core.Scope
import io.github.umutkocak.copyard.core.Stack
import io.github.umutkocak.copyard.core.labelOf
import io.github.umutkocak.copyard.ui.Chip
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.PiecesRow
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import io.github.umutkocak.copyard.ui.iconOfTopic
import io.github.umutkocak.copyard.ui.nameOf
import io.github.umutkocak.copyard.ui.thumbnail
import kotlinx.coroutines.launch

private val GAP = 8.dp
private val CARD = RoundedCornerShape(9.dp)

/** The clips, in two columns under each other. A tap puts one into the field. */
@Composable
internal fun ClipPanel(
    keyboard: ClipKeyboard,
    found: Found,
    overview: Overview,
    scope: Scope,
    grid: LazyStaggeredGridState,
    height: Dp,
    onScope: (Scope) -> Unit,
    onHold: (Clip) -> Unit,
) {
    val palette = LocalPalette.current
    TitleBar(stringResource(R.string.clips), { keyboard.mode = Mode.Letters }) {
        if (keyboard.hasSelection) BarButton(R.drawable.ic_add, stringResource(R.string.save_selection), ground = palette.key, size = 20.dp, onClick = keyboard::saveSelection)
        BarButton(R.drawable.kb_search, stringResource(R.string.search), ground = palette.key, size = 21.dp) { keyboard.mode = Mode.Search }
    }
    val pinned = stringResource(R.string.pinned)
    val recent = stringResource(R.string.recent_clips)
    LazyVerticalStaggeredGrid(
        StaggeredGridCells.Fixed(2),
        Modifier.fillMaxWidth().height(height - BAR),
        grid,
        PaddingValues(start = 6.4.dp, end = 6.4.dp, bottom = 10.dp),
        verticalItemSpacing = GAP,
        horizontalArrangement = Arrangement.spacedBy(GAP),
    ) {
        if (overview.pinned > 0 || overview.folders.isNotEmpty() || overview.topics.isNotEmpty()) {
            item("scopes", span = StaggeredGridItemSpan.FullLine) { Scopes(overview, scope, onScope) }
        }
        if (found.clips.isEmpty()) {
            item("empty", span = StaggeredGridItemSpan.FullLine) {
                Box(Modifier.fillMaxWidth().height(96.dp), Alignment.Center) { Words(stringResource(R.string.empty_here), color = palette.ink3) }
            }
        }
        if (scope == Scope.All) {
            val (kept, others) = found.clips.partition { it.isPinned }
            group(pinned, kept, onHold) { keyboard.insert(it, isDone = true) }
            group(recent, others, onHold) { keyboard.insert(it, isDone = true) }
        } else {
            group(null, found.clips, onHold) { keyboard.insert(it, isDone = true) }
        }
    }
}

private fun LazyStaggeredGridScope.group(title: String?, clips: List<Clip>, onHold: (Clip) -> Unit, onPick: (Clip) -> Unit) {
    if (clips.isEmpty()) return
    if (title != null) item(title, span = StaggeredGridItemSpan.FullLine) { Heading(title) }
    items(clips, { it.id }, { it.face::class }) { clip -> PasteCard(clip, Modifier.fillMaxWidth(), lines = 5, onHold = { onHold(clip) }) { onPick(clip) } }
}

/** What a part of a panel is called. */
@Composable
internal fun Heading(text: String, modifier: Modifier = Modifier) =
    Words(text, modifier.padding(start = 4.dp, top = 2.dp), Type.label.copy(fontSize = 12.5.sp, lineHeight = 17.sp, letterSpacing = 0.3.sp), LocalPalette.current.ink2, 1)

/** The parts of the history. They scroll away with the clips. */
@Composable
private fun Scopes(overview: Overview, scope: Scope, onPick: (Scope) -> Unit) {
    val palette = LocalPalette.current
    LazyRow(horizontalArrangement = Arrangement.spacedBy(7.dp)) {
        item("all") { Chip(stringResource(R.string.all), scope == Scope.All, height = 32.dp) { onPick(Scope.All) } }
        if (overview.pinned > 0) item("pinned") { Chip(stringResource(R.string.pinned), scope == Scope.Pinned, icon = R.drawable.ic_pin, color = palette.pin, height = 32.dp) { onPick(Scope.Pinned) } }
        items(overview.folders, { "f${it.id}" }) { folder ->
            Chip(folder.name, scope == Scope.InFolder(folder.id), icon = R.drawable.ic_folder, color = palette.folder(folder.color), height = 32.dp) { onPick(Scope.InFolder(folder.id)) }
        }
        items(overview.topics, { "t${it.id}" }) { topic ->
            Chip(topic.name, scope == Scope.About(topic.id), icon = iconOfTopic(topic.id), height = 32.dp) { onPick(Scope.About(topic.id)) }
        }
    }
}

/** What was found, in a row over the letters one searches with. */
@Composable
internal fun ClipRow(found: Found, isSearch: Boolean, onHold: (Clip) -> Unit, onPick: (Clip) -> Unit) {
    Box(Modifier.fillMaxWidth().height(84.dp), Alignment.Center) {
        if (found.clips.isEmpty()) {
            Words(stringResource(if (isSearch) R.string.nothing_found else R.string.empty_here), color = LocalPalette.current.ink3)
        } else {
            LazyRow(Modifier.fillMaxWidth().fillMaxHeight(), contentPadding = PaddingValues(horizontal = 6.4.dp, vertical = 3.dp), horizontalArrangement = Arrangement.spacedBy(GAP)) {
                items(found.clips, { it.id }, { it.face::class }) { clip -> PasteCard(clip, Modifier.width(152.dp).fillMaxHeight(), lines = 3, onHold = { onHold(clip) }) { onPick(clip) } }
            }
        }
    }
}

/** One clip, as plain as it goes into the field. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun PasteCard(clip: Clip, modifier: Modifier, lines: Int, onHold: () -> Unit, onPick: () -> Unit) {
    val palette = LocalPalette.current
    val face = clip.face
    val label = labelOf(clip).ifEmpty { stringResource(R.string.picture) }
    Box(modifier.clip(CARD).background(palette.key).semantics { contentDescription = label }.combinedClickable(onLongClick = onHold, onClick = onPick)) {
        if (face is Face.Image) {
            val picture = thumbnail(clip.id)
            // Something very long shows its upper part.
            val shape = clip.image?.let { (wide, high) -> wide.toFloat() / high.coerceAtLeast(1) }?.coerceIn(0.9f, 2.6f) ?: 1.4f
            Box(Modifier.fillMaxWidth().aspectRatio(shape), Alignment.Center) {
                if (picture == null) Symbol(R.drawable.ic_image, size = 22.dp) else Image(picture, null, Modifier.matchParentSize(), Alignment.TopCenter, ContentScale.Crop)
            }
        } else {
            Row(Modifier.padding(horizontal = 12.dp, vertical = if (lines > 3) 11.dp else 8.dp), Arrangement.spacedBy(9.dp), Alignment.CenterVertically) {
                if (face is Face.Color) Box(Modifier.size(20.dp).background(Color(face.argb), CircleShape))
                Words(textOf(clip), style = Type.body.copy(fontSize = 14.5.sp, lineHeight = 20.5.sp, letterSpacing = 0.sp), lines = lines)
            }
        }
        if (clip.isPinned) Symbol(R.drawable.ic_pin_filled, Modifier.align(Alignment.BottomEnd).padding(6.dp), palette.pin, 13.dp)
    }
}

/** More than the one line of `labelOf`. */
private fun textOf(clip: Clip): String = clip.title ?: when (val face = clip.face) {
    is Face.Short -> face.text
    is Face.Text -> face.text
    is Face.Link -> listOf(labelOf(clip), face.host).distinct().joinToString("\n")
    is Face.Code -> face.lines.joinToString("\n")
    is Face.Diff -> face.lines.joinToString("\n")
    is Face.Entries -> face.entries.joinToString("\n") { "${it.first}: ${it.second}" }
    is Face.Table -> face.rows.joinToString("\n") { it.joinToString("  ") }
    is Face.Tasks -> face.tasks.joinToString("\n") { (isDone, text) -> (if (isDone) "☑ " else "☐ ") + text }
    is Face.Files -> face.names.joinToString("\n")
    else -> labelOf(clip)
}

/** What one can do with a clip besides putting it in as it is. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun OneClip(keyboard: ClipKeyboard, clip: Clip, height: Dp, onClose: () -> Unit) {
    val palette = LocalPalette.current
    val parts by produceState(Parts(), clip.id) { value = Clips.parts(clip.id) }
    TitleBar(labelOf(clip).ifEmpty { stringResource(R.string.picture) }, onClose)
    Column(Modifier.fillMaxWidth().height(height - BAR).verticalScroll(rememberScrollState()).padding(horizontal = 12.dp), Arrangement.spacedBy(8.dp)) {
        if (parts.pieces.isNotEmpty()) PiecesRow(parts.pieces) { keyboard.insert(it.text, clip.id) }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Chip(stringResource(R.string.stack_next), true, icon = R.drawable.ic_paste, height = 36.dp) { keyboard.insert(clip, isDone = true) }
            Chip(stringResource(if (clip.isPinned) R.string.unpin else R.string.pin), false, icon = R.drawable.ic_pin, color = palette.pin, height = 36.dp) {
                Clips.scope.launch { Clips.pin(listOf(clip.id), !clip.isPinned) }
                onClose()
            }
            Chip(stringResource(R.string.delete), false, icon = R.drawable.ic_delete, color = palette.danger, height = 36.dp) {
                keyboard.delete(clip)
                onClose()
            }
            parts.splits.filter { split -> split.parts.count(String::isNotBlank) > 1 }.forEach { split ->
                Chip(nameOf(split), false, icon = R.drawable.ic_stack, height = 36.dp) {
                    Stack.startWithParts(split.parts)
                    onClose()
                }
            }
            if (clip.face !is Face.Image) Chip(stringResource(R.string.translate), false, icon = R.drawable.ic_translate, height = 36.dp) { keyboard.translate(clip) }
            parts.ways.forEach { way -> Chip(way.name, false, height = 36.dp) { keyboard.insert(clip, way) } }
        }
    }
}
