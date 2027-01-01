package io.github.umutkocak.copyard.keyboard

import android.content.Context
import android.graphics.Paint
import android.icu.lang.UCharacter
import android.icu.lang.UProperty
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.QuietButton
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.pressable
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** One emoji of the list in `raw/emoji.txt`. */
private class Emoji(val text: String, val hasTones: Boolean)

/** The groups of Unicode, without what this phone cannot draw. */
private fun readEmojis(context: Context): List<List<Emoji>> {
    val paint = Paint()
    return context.resources.openRawResource(R.raw.emoji).bufferedReader().useLines { lines ->
        lines.map { line -> line.split(' ').map { Emoji(it.removeSuffix("+"), it.endsWith("+")) }.filter { paint.hasGlyph(it.text) } }.toList()
    }
}

/** The same emoji in one of the five tones of skin. 0 is the yellow one. */
private fun toned(emoji: String, tone: Int): String {
    if (tone == 0) return emoji
    val out = StringBuilder()
    var takesTone = false
    emoji.codePoints().forEach { code ->
        // The tone stands where the sign for “as a picture” would be.
        if (!(takesTone && code == 0xFE0F)) out.appendCodePoint(code)
        takesTone = UCharacter.hasBinaryProperty(code, UProperty.EMOJI_MODIFIER_BASE)
        if (takesTone) out.appendCodePoint(0x1F3FA + tone)
    }
    return out.toString()
}

private val icons = listOf(
    R.drawable.ic_emoji, R.drawable.ic_person, R.drawable.ic_cat, R.drawable.ic_food, R.drawable.ic_car,
    R.drawable.ic_ball, R.drawable.ic_lightbulb, R.drawable.ic_symbols, R.drawable.ic_flag,
)

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun EmojiPanel(height: Dp, onPick: (String) -> Unit) {
    val palette = LocalPalette.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val grid = rememberLazyGridState()
    val groups by produceState(emptyList<List<Emoji>>()) { value = withContext(Dispatchers.IO) { readEmojis(context) } }
    // They stay where they are while one picks, and are in the new order the next time.
    val recent = remember { Prefs.recentEmojis }
    /** Its tones are on offer. */
    var asked by remember { mutableStateOf<Emoji?>(null) }

    fun pick(text: String) {
        Prefs.useEmoji(text)
        onPick(text)
    }

    // Each group has a line of its own before it.
    val starts = remember(groups) { groups.runningFold(if (recent.isEmpty()) 0 else recent.size + 1) { at, group -> at + group.size + 1 } }
    val at by remember(starts) { derivedStateOf { grid.firstVisibleItemIndex.let { first -> starts.indexOfLast { it <= first + 1 } } } }

    Column(Modifier.fillMaxWidth().height(height)) {
        Row(Modifier.fillMaxWidth().height(BAR).padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            val emoji = asked
            if (emoji != null) {
                (0..5).forEach { tone ->
                    Box(
                        Modifier.weight(1f).height(40.dp).pressable {
                            Prefs.changeTone(tone)
                            pick(toned(emoji.text, tone))
                            asked = null
                        }.background(if (tone == Prefs.tone) palette.field else Color.Transparent, RoundedCornerShape(12.dp)),
                        Alignment.Center,
                    ) { Text(toned(emoji.text, tone), fontSize = 25.sp) }
                }
                QuietButton(R.drawable.ic_dismiss, stringResource(R.string.close)) { asked = null }
            } else {
                @Composable
                fun Tab(icon: Int, isHere: Boolean, item: Int) = Box(
                    Modifier.weight(1f).height(36.dp).padding(horizontal = 1.dp).clip(CircleShape).background(if (isHere) palette.accentInk.copy(alpha = 0.16f) else Color.Transparent)
                        .pressable { scope.launch { grid.scrollToItem(item) } },
                    Alignment.Center,
                ) { Symbol(icon, tint = if (isHere) palette.accentInk else palette.ink2) }
                if (recent.isNotEmpty()) Tab(R.drawable.ic_history, at < 0, 0)
                icons.forEachIndexed { group, icon -> Tab(icon, group == at.coerceAtMost(icons.lastIndex), starts.getOrElse(group) { 0 }) }
            }
        }
        LazyVerticalGrid(GridCells.Adaptive(42.dp), Modifier.fillMaxSize(), grid, PaddingValues(horizontal = 8.dp), horizontalArrangement = Arrangement.SpaceBetween) {
            @Composable
            fun Cell(emoji: Emoji, text: String) = Box(
                Modifier.size(42.dp).clip(RoundedCornerShape(12.dp)).combinedClickable(
                    onLongClick = if (emoji.hasTones) ({ asked = emoji }) else null,
                    onClick = { pick(text) },
                ),
                Alignment.Center,
            ) { Text(text, fontSize = 25.sp) }
            val line: (Int) -> Unit = { key -> item("line$key", { GridItemSpan(maxLineSpan) }, "line") { Spacer(Modifier.height(if (key == 0) 1.dp else 9.dp)) } }
            if (recent.isNotEmpty()) {
                item("line", { GridItemSpan(maxLineSpan) }, "line") { Spacer(Modifier.height(1.dp)) }
                items(recent, contentType = { "emoji" }) { Cell(Emoji(it, false), it) }
            }
            groups.forEachIndexed { group, emojis ->
                line(group)
                items(emojis, contentType = { "emoji" }) { Cell(it, if (it.hasTones) toned(it.text, Prefs.tone) else it.text) }
            }
        }
    }
}
