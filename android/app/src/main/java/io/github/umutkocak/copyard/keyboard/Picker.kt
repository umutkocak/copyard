package io.github.umutkocak.copyard.keyboard

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Gifs
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.QuietButton
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import io.github.umutkocak.copyard.ui.pressable
import kotlinx.coroutines.launch

private val TABS = 43.dp

/**
 * Emojis, stickers, GIFs and faces are pages of one panel. Each has its name, a search and its own parts on top, and
 * the way to the others below.
 */
@Composable
internal fun Picker(
    keyboard: ClipKeyboard,
    height: Dp,
    title: String,
    search: String?,
    onSearch: () -> Unit,
    parts: LazyListScope.() -> Unit,
    content: @Composable BoxScope.() -> Unit,
) {
    val palette = LocalPalette.current
    Column(Modifier.fillMaxWidth().height(height)) {
        Bar {
            BarButton(R.drawable.kb_back, stringResource(R.string.back), ground = palette.key) { keyboard.mode = Mode.Letters }
            Title(title, Modifier.padding(start = 7.dp).widthIn(max = 106.dp))
            if (search != null) {
                Row(
                    Modifier.padding(start = 12.dp).height(ROUND).pressable(onClick = onSearch).background(palette.key, CircleShape).padding(start = 9.dp, end = 14.dp),
                    Arrangement.spacedBy(8.dp),
                    Alignment.CenterVertically,
                ) {
                    Symbol(R.drawable.kb_search, tint = palette.ink2, size = 21.dp)
                    Words(search, style = Type.body.copy(letterSpacing = 0.sp), color = palette.ink2, lines = 1)
                }
            }
            LazyRow(Modifier.padding(start = 8.dp).weight(1f), contentPadding = PaddingValues(end = 6.dp), horizontalArrangement = Arrangement.spacedBy(2.dp), verticalAlignment = Alignment.CenterVertically, content = parts)
        }
        Box(Modifier.fillMaxWidth().weight(1f), content = content)
        Row(Modifier.fillMaxWidth().height(TABS).padding(horizontal = 4.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            Box(Modifier.size(52.dp, 38.dp).pressable { keyboard.mode = Mode.Letters }, Alignment.Center) { Words("ABC", style = Type.label.copy(fontSize = 15.sp, letterSpacing = 0.sp), color = palette.ink2) }

            @Composable
            fun Tab(mode: Mode, @DrawableRes icon: Int, label: Int, size: Dp = 23.dp) {
                val isHere = keyboard.mode == mode
                Box(Modifier.size(42.dp, 35.dp).pressable(label = stringResource(label)) { keyboard.mode = mode }.background(if (isHere) palette.accent else Color.Transparent, CircleShape), Alignment.Center) {
                    Symbol(icon, tint = if (isHere) palette.onAccent else palette.ink2, size = size, label = stringResource(label))
                }
            }
            Tab(Mode.Emoji, R.drawable.kb_emoji, R.string.emoji)
            if (Gifs.isPossible) {
                Tab(Mode.Stickers, R.drawable.kb_sticker, R.string.stickers)
                Tab(Mode.Gifs, R.drawable.kb_gif, R.string.gif, 36.dp)
            }
            val isHere = keyboard.mode == Mode.Faces
            Box(Modifier.size(42.dp, 35.dp).pressable(label = stringResource(R.string.faces)) { keyboard.mode = Mode.Faces }.background(if (isHere) palette.accent else Color.Transparent, CircleShape), Alignment.Center) {
                Words(":-)", Modifier.padding(bottom = 2.dp), Type.label.copy(fontSize = 16.sp, letterSpacing = 0.sp), if (isHere) palette.onAccent else palette.ink2)
            }
            Box(Modifier.size(48.dp, 38.dp).repeating(stringResource(R.string.erase)) { keyboard.erase() }, Alignment.Center) { Symbol(R.drawable.kb_backspace, tint = palette.ink2, size = 31.dp) }
        }
    }
}

/** A part of a page as an icon. */
@Composable
internal fun PartIcon(@DrawableRes icon: Int, label: String, isHere: Boolean, onClick: () -> Unit) {
    val palette = LocalPalette.current
    Box(Modifier.size(ROUND).pressable(label = label, onClick = onClick).background(if (isHere) palette.tonal else Color.Transparent, CircleShape), Alignment.Center) {
        Symbol(icon, tint = if (isHere) palette.ink else palette.ink2, size = 19.dp, label = label)
    }
}

/** A part of a page as a word. */
@Composable
internal fun PartWord(text: String, isHere: Boolean, onClick: () -> Unit) {
    val palette = LocalPalette.current
    Box(Modifier.height(ROUND).pressable(onClick = onClick).background(if (isHere) palette.tonal else Color.Transparent, CircleShape).padding(horizontal = 10.dp), Alignment.Center) {
        Words(text, style = Type.body.copy(letterSpacing = 0.sp), color = if (isHere) palette.ink else palette.ink2, lines = 1)
    }
}

/** What one looks for in a panel. The letters for it are below. */
@Composable
internal fun SearchBar(text: String, hint: String, onClear: () -> Unit, onBack: () -> Unit) {
    val palette = LocalPalette.current
    Bar {
        BarButton(R.drawable.kb_back, stringResource(R.string.back), ground = palette.key, onClick = onBack)
        Row(
            Modifier.padding(start = 6.dp, end = 8.dp).weight(1f).height(38.dp).background(palette.key, CircleShape).padding(start = 12.dp, end = 2.dp),
            Arrangement.spacedBy(9.dp),
            Alignment.CenterVertically,
        ) {
            Symbol(R.drawable.kb_search, tint = palette.ink2, size = 21.dp)
            Words(text.ifEmpty { hint }, Modifier.weight(1f), Type.body.copy(fontSize = 16.sp, letterSpacing = 0.sp), if (text.isEmpty()) palette.ink3 else palette.ink, 1)
            if (text.isNotEmpty()) QuietButton(R.drawable.ic_dismiss, stringResource(R.string.clear), size = 16.dp, area = 34.dp, onClick = onClear)
        }
    }
}

/** Faces made of signs, for those who write them that way. */
private val faces = listOf(
    R.string.faces_0 to ":-) :) ;-) ;) :-D :D :-P :P :-* :* <3 :-( :( :'( :-/ :-| :-O 8-) B-) O:-) }:-) xD ^_^ -_- o_O",
    R.string.faces_1 to "(◕‿◕) (｡◕‿◕｡) ヽ(・∀・)ﾉ \\(^o^)/ (^▽^) (◠‿◠) (✿◠‿◠) ٩(◕‿◕｡)۶ (ﾉ◕ヮ◕)ﾉ*:･ﾟ✧ ᕕ(ᐛ)ᕗ (⌐■_■) (•‿•) (*^▽^*) ʕ•ᴥ•ʔ",
    R.string.faces_2 to "(♥‿♥) (｡♥‿♥｡) (づ￣³￣)づ (っ◔◡◔)っ♥ (˘³˘)♥ (´∀｀)♡ (✿♥‿♥) ♡(˃͈દ˂͈༶) (♡°▽°♡) ❤(ɔˆз(ˆ⌣ˆc)",
    R.string.faces_3 to "(╥﹏╥) (ಥ﹏ಥ) (T_T) (;_;) (っ˘̩╭╮˘̩)っ (ノ_<。) (︶︹︺) (._.) (ಥ_ಥ) (´；ω；`)",
    R.string.faces_4 to "(╯°□°)╯︵┻━┻ ┬─┬ノ(º_ºノ) (ಠ_ಠ) (ಠ益ಠ) ヽ(`Д´)ﾉ (¬_¬) (｀皿´) (눈_눈) (╬ಠ益ಠ) (-_-)",
    R.string.faces_5 to "¯\\_(ツ)_/¯ (⊙_⊙) (°ロ°) w(°o°)w Σ(°△°) (・o・) (͡°͜ʖ͡°) (⊙﹏⊙) (°ー°〃) ლ(ಠ_ಠლ)",
).map { (title, all) -> title to all.split(' ') }

@Composable
internal fun FacePanel(keyboard: ClipKeyboard, height: Dp) {
    val scope = rememberCoroutineScope()
    val grid = rememberLazyGridState()
    val starts = faces.runningFold(0) { at, (_, all) -> at + all.size + 1 }
    Picker(keyboard, height, stringResource(R.string.faces), null, {}, {
        items(faces.size) { at ->
            val isHere = at == starts.indexOfLast { it <= grid.firstVisibleItemIndex + 1 }.coerceAtMost(faces.lastIndex)
            PartWord(stringResource(faces[at].first), isHere) { scope.launch { grid.scrollToItem(starts[at]) } }
        }
    }) {
        LazyVerticalGrid(GridCells.Fixed(12), Modifier.fillMaxWidth(), grid, PaddingValues(horizontal = 6.dp)) {
            faces.forEach { (title, all) ->
                item(title, { GridItemSpan(maxLineSpan) }, "title") { Heading(stringResource(title)) }
                // The short ones stand closer together.
                items(all, span = { face -> GridItemSpan(if (face.length <= 5) 3 else 4) }, contentType = { "face" }) { face ->
                    Box(Modifier.height(46.dp).pressable { keyboard.type(face) }, Alignment.Center) { Words(face, style = Type.body.copy(fontSize = if (face.length <= 5) 18.sp else if (face.length < 11) 15.sp else 12.sp, letterSpacing = 0.sp), lines = 1) }
                }
            }
        }
    }
}
