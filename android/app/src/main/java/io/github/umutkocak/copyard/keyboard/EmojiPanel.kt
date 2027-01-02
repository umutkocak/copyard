package io.github.umutkocak.copyard.keyboard

import android.content.Context
import android.graphics.Paint
import android.icu.lang.UCharacter
import android.icu.lang.UProperty
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyRow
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
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.Words
import io.github.umutkocak.copyard.ui.pressable
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.util.Locale

/** One emoji of the list in `raw/emoji.txt`, with the words for it. */
internal class Emoji(val text: String, val hasTones: Boolean, val words: List<String> = emptyList()) {
    /** As the user likes it. */
    val own get() = if (hasTones) toned(text, Prefs.tone) else text
}

/** The emojis of Unicode in their groups, without what this phone cannot draw. They are only there while somebody writes. */
internal object EmojiBook {
    private val names = mapOf(
        "tr" to R.raw.emoji_tr, "en" to R.raw.emoji_en, "de" to R.raw.emoji_de, "es" to R.raw.emoji_es,
        "fr" to R.raw.emoji_fr, "pt" to R.raw.emoji_pt, "zh" to R.raw.emoji_zh,
    )
    private var language = ""
    private var groups: List<List<Emoji>> = emptyList()

    /** The emoji that fits a word best: the one that is called like that, or else has it early among its words. */
    private var byWord: Map<String, Emoji> = emptyMap()
    private val one = Mutex()

    suspend fun groups(context: Context, language: String): List<List<Emoji>> = one.withLock {
        if (groups.isEmpty() || this.language != language) withContext(Dispatchers.IO) { read(context, language) }
        groups
    }

    private fun read(context: Context, wanted: String) {
        fun lines(file: Int) = context.resources.openRawResource(file).bufferedReader().readLines()
        val words = lines(names[wanted] ?: R.raw.emoji_en)
        val paint = Paint()
        var at = 0
        groups = lines(R.raw.emoji).map { line ->
            line.split(' ').map { Emoji(it.removeSuffix("+"), it.endsWith("+"), words.getOrElse(at++) { "" }.split('|')) }.filter { paint.hasGlyph(it.text) }
        }
        val best = HashMap<String, Pair<Int, Emoji>>()
        for (emoji in groups.flatten()) {
            // Unicode calls the organ a heart, but hardly anybody who writes the word means that.
            val later = if (emoji.text == "🫀") 9 else 0
            emoji.words.forEachIndexed { at, word -> if ((best[word]?.first ?: Int.MAX_VALUE) > at + later) best[word] = at + later to emoji }
        }
        byWord = best.mapValues { it.value.second }
        language = wanted
    }

    suspend fun suggest(context: Context, language: String, word: String): String? {
        if (word.length < 2) return null
        groups(context, language)
        return byWord[word.lowercase(Locale.forLanguageTag(language))]?.own
    }

    /** What has a word that begins like each of these. */
    suspend fun find(context: Context, language: String, text: String): List<Emoji> {
        val parts = text.lowercase(Locale.forLanguageTag(language)).split(' ').filter(String::isNotEmpty)
        val all = groups(context, language).flatten()
        if (parts.isEmpty()) return all.take(60)
        return withContext(Dispatchers.Default) {
            all.mapNotNull { emoji ->
                // The earlier a word stands, the more it says about the emoji.
                val places = parts.map { part -> emoji.words.indexOfFirst { word -> word.startsWith(part) || word.contains(" $part") } }
                if (places.any { it < 0 }) null else emoji to places.sum()
            }.sortedBy { it.second }.map { it.first }.take(80)
        }
    }

    fun forget() {
        groups = emptyList()
        byWord = emptyMap()
    }
}

/** The same emoji in one of the five tones of skin. 0 is the yellow one. */
internal fun toned(emoji: String, tone: Int): String {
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
    R.drawable.kb_smile to R.string.emoji_0, R.drawable.kb_people to R.string.emoji_1, R.drawable.kb_nature to R.string.emoji_2,
    R.drawable.kb_food to R.string.emoji_3, R.drawable.kb_travel to R.string.emoji_4, R.drawable.kb_sport to R.string.emoji_5,
    R.drawable.kb_objects to R.string.emoji_6, R.drawable.kb_signs to R.string.emoji_7, R.drawable.kb_flags to R.string.emoji_8,
)

private val CELL = 41.5.dp

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun EmojiPanel(keyboard: ClipKeyboard, height: Dp, language: String) {
    val palette = LocalPalette.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val grid = rememberLazyGridState()
    val groups by produceState(emptyList<List<Emoji>>()) { value = EmojiBook.groups(context, language) }
    // They stay where they are while one picks, and are in the new order the next time.
    val recent = remember { Prefs.recentEmojis }
    /** Its tones are on offer. */
    var asked by remember { mutableStateOf<Emoji?>(null) }

    fun pick(text: String) {
        Prefs.useEmoji(text)
        keyboard.type(text)
    }

    // Each group has a line of its own before it.
    val starts = remember(groups) { groups.runningFold(if (recent.isEmpty()) 0 else recent.size + 1) { at, group -> at + group.size + 1 } }
    val at by remember(starts) { derivedStateOf { grid.firstVisibleItemIndex.let { first -> starts.indexOfLast { it <= first + 1 } } } }

    Picker(keyboard, height, stringResource(R.string.emoji), stringResource(R.string.search), { keyboard.mode = Mode.EmojiSearch }, {
        if (recent.isNotEmpty()) item { PartIcon(R.drawable.kb_clock, stringResource(R.string.recents), at < 0) { scope.launch { grid.scrollToItem(0) } } }
        items(icons.size) { group ->
            val (icon, name) = icons[group]
            PartIcon(icon, stringResource(name), group == at.coerceAtMost(icons.lastIndex)) { scope.launch { grid.scrollToItem(starts.getOrElse(group) { 0 }) } }
        }
    }) {
        LazyVerticalGrid(GridCells.Adaptive(CELL), Modifier.fillMaxSize(), grid, PaddingValues(horizontal = 4.dp), horizontalArrangement = Arrangement.SpaceBetween) {
            @Composable
            fun Cell(emoji: Emoji, text: String) = Box(
                Modifier.size(CELL, 44.dp).clip(RoundedCornerShape(12.dp)).combinedClickable(
                    onLongClick = if (emoji.hasTones) ({ asked = emoji }) else null,
                    onClick = { pick(text) },
                ),
                Alignment.Center,
            ) { Text(text, fontSize = 28.sp) }
            if (recent.isNotEmpty()) {
                item("recent", { GridItemSpan(maxLineSpan) }, "title") { Heading(stringResource(R.string.recents)) }
                items(recent, contentType = { "emoji" }) { Cell(Emoji(it, false), it) }
            }
            groups.forEachIndexed { group, emojis ->
                item("title$group", { GridItemSpan(maxLineSpan) }, "title") { Heading(stringResource(icons[group].second)) }
                items(emojis, contentType = { "emoji" }) { Cell(it, it.own) }
            }
        }
        val emoji = asked
        if (emoji != null) {
            // A tap beside them closes the tones.
            Box(Modifier.fillMaxSize().background(palette.ground.copy(alpha = 0.6f)).clickable(remember { MutableInteractionSource() }, null) { asked = null }, Alignment.Center) {
                Row(Modifier.shadow(6.dp, CircleShape).background(palette.key.compositeOver(palette.ground), CircleShape).padding(horizontal = 8.dp, vertical = 4.dp)) {
                    for (tone in 0..5) Box(
                        Modifier.size(50.dp).pressable {
                            Prefs.changeTone(tone)
                            pick(toned(emoji.text, tone))
                            asked = null
                        }.background(if (tone == Prefs.tone) palette.tonal else Color.Transparent, CircleShape),
                        Alignment.Center,
                    ) { Text(toned(emoji.text, tone), fontSize = 28.sp) }
                }
            }
        }
    }
}

/** The emojis with a name like what one types, in a row over the letters. */
@Composable
internal fun EmojiRow(text: String, language: String, onPick: (String) -> Unit) {
    val context = LocalContext.current
    val palette = LocalPalette.current
    val found by produceState<List<Emoji>?>(null, text) { value = EmojiBook.find(context, language, text) }
    Box(Modifier.fillMaxWidth().height(58.dp), Alignment.Center) {
        if (found?.isEmpty() == true) Words(stringResource(R.string.nothing_found), color = palette.ink3)
        LazyRow(Modifier.fillMaxSize(), contentPadding = PaddingValues(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            items(found.orEmpty().size) { at ->
                val emoji = found.orEmpty()[at]
                Box(Modifier.size(48.dp).pressable(label = emoji.words.firstOrNull()) {
                    Prefs.useEmoji(emoji.own)
                    onPick(emoji.own)
                }, Alignment.Center) { Text(emoji.own, fontSize = 29.sp) }
            }
        }
    }
}
