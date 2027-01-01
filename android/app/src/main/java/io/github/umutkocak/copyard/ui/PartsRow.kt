package io.github.umutkocak.copyard.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Parts
import io.github.umutkocak.copyard.core.Piece
import io.github.umutkocak.copyard.core.Split
import io.github.umutkocak.copyard.core.Way
import kotlinx.coroutines.launch

internal fun iconOfPiece(kind: String): Int = when (kind) {
    "code" -> R.drawable.ic_key
    "iban" -> R.drawable.ic_bank
    "phone" -> R.drawable.ic_call
    "email" -> R.drawable.ic_mail
    "link" -> R.drawable.ic_link
    "reference" -> R.drawable.ic_number
    "amount" -> R.drawable.ic_money
    "date" -> R.drawable.ic_calendar
    "time" -> R.drawable.ic_clock
    "color" -> R.drawable.ic_palette
    "path" -> R.drawable.ic_folder
    else -> R.drawable.ic_text
}

/** The parts of a text one may want on their own. A tap copies one. */
@Composable
fun PiecesRow(pieces: List<Piece>, modifier: Modifier = Modifier, onPick: (Piece) -> Unit) {
    val palette = LocalPalette.current
    LazyRow(modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        items(pieces) { piece ->
            Chip(piece.text.take(36), false, icon = iconOfPiece(piece.kind), color = palette.pin) { onPick(piece) }
        }
    }
}

@Composable
internal fun nameOf(split: Split): String {
    val count = split.parts.count { it.isNotBlank() }
    val name = when (split.part) {
        "cell" -> R.plurals.stack_cells
        "value" -> R.plurals.stack_values
        "line" -> R.plurals.stack_lines
        else -> R.plurals.stack_parts
    }
    return pluralStringResource(name, count, count)
}

/** Every way to copy a text that suits it, such as in capital letters or as tidy JSON. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun WaysSheet(clip: Long, parts: Parts, onClose: () -> Unit, onCopied: (String?) -> Unit) {
    val palette = LocalPalette.current
    val scope = rememberCoroutineScope()
    fun copy(way: Way) = scope.launch { onCopied(Clips.changed(clip, way)) }
    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(true), containerColor = palette.ground, contentColor = palette.ink, shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)) {
        Column(Modifier.navigationBarsPadding().heightIn(max = 560.dp).verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 20.dp), Arrangement.spacedBy(8.dp)) {
            Words(stringResource(R.string.copy_as), style = Type.title)
            parts.ways.groupBy { it.section }.forEach { (section, ways) ->
                Words(section, Modifier.padding(top = 10.dp), Type.label, palette.ink3)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    ways.forEach { way -> Chip(way.name, false) { copy(way) } }
                }
            }
        }
    }
}
