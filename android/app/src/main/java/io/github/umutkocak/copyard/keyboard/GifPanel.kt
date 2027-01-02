package io.github.umutkocak.copyard.keyboard

import android.graphics.drawable.Animatable
import android.graphics.drawable.Drawable
import android.widget.ImageView
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.staggeredgrid.LazyVerticalStaggeredGrid
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Gif
import io.github.umutkocak.copyard.core.Gifs
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.ui.FilledButton
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import io.github.umutkocak.copyard.ui.pressable
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** What is looked for among the GIFs, and what was found. */
@Stable
class GifSearch : Writer {
    var text by mutableStateOf("")
        private set
    var isSticker by mutableStateOf(false)
        private set

    /** What was sent last, instead of what is looked for. */
    var isRecent by mutableStateOf(false)
        private set

    /** `null` while nothing has come yet. */
    var found by mutableStateOf<List<Gif>?>(null)
        private set
    var hasFailed by mutableStateOf(false)
        private set

    /** The app takes it in two ways, so the user is asked. */
    var asked by mutableStateOf<Gif?>(null)
    private var page = 1
    private var work: Job? = null

    override val beginsSentence get() = false

    fun show(stickers: Boolean, words: String = text) {
        isSticker = stickers
        found = null
        change(words, 0)
    }

    fun showRecent() {
        work?.cancel()
        text = ""
        isRecent = true
        hasFailed = false
        found = Prefs.recentGifs(isSticker)
    }

    fun change(words: String, after: Long = 350) {
        text = words
        isRecent = false
        work?.cancel()
        if (!Prefs.allowsGifs) return
        work = Clips.scope.launch {
            delay(after)
            page = 1
            val answer = Gifs.find(text, isSticker, page)
            hasFailed = answer == null
            found = answer.orEmpty()
        }
    }

    /** The next page, when one has seen nearly all. */
    fun more() {
        if (work?.isActive == true || hasFailed || isRecent) return
        work = Clips.scope.launch {
            val answer = Gifs.find(text, isSticker, ++page).orEmpty()
            val known = found.orEmpty()
            found = known + answer.filter { new -> known.none { it.slug == new.slug } }
        }
    }

    fun forget() {
        work?.cancel()
        text = ""
        isRecent = false
        asked = null
        found = null
        Gifs.forget()
    }

    override fun type(text: String) = change(this.text + text)

    override fun space() = change("$text ")

    override fun erase() = change(text.dropLast(1))

    override fun around(): Around? = null

    override fun stand(from: Int, to: Int) = Unit
}

/** KLIPY wants to be named in the field of the search, in these words. */
private const val SEARCH = "Search KLIPY"

@Composable
internal fun GifPanel(keyboard: ClipKeyboard, height: Dp, isSticker: Boolean) {
    val palette = LocalPalette.current
    val gifs = keyboard.gifs
    val words = stringResource(R.string.gif_words).split(';')
    LaunchedEffect(isSticker) { if (gifs.found == null || gifs.isSticker != isSticker) gifs.show(isSticker) }
    Picker(keyboard, height, stringResource(if (isSticker) R.string.stickers else R.string.gif), SEARCH, { keyboard.mode = Mode.GifSearch }, {
        if (!Prefs.allowsGifs) return@Picker
        if (Prefs.recentGifs(isSticker).isNotEmpty()) item { PartIcon(R.drawable.kb_clock, stringResource(R.string.recents), gifs.isRecent, gifs::showRecent) }
        item { PartWord(stringResource(R.string.trending), !gifs.isRecent && gifs.text.isBlank()) { gifs.show(isSticker, "") } }
        items(words.size) { at -> PartWord(words[at], gifs.text == words[at]) { gifs.show(isSticker, words[at]) } }
    }) {
        val found = gifs.found.orEmpty()
        val asked = gifs.asked
        when {
            !Prefs.allowsGifs -> Column(Modifier.fillMaxSize().padding(horizontal = 28.dp), Arrangement.spacedBy(12.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
                Words(stringResource(R.string.gifs_notice), style = Type.small, color = palette.ink2)
                FilledButton(stringResource(R.string.show_gifs)) {
                    Prefs.changeAllowsGifs(true)
                    gifs.show(isSticker)
                }
            }
            asked != null -> Ways(keyboard, asked) { gifs.asked = null }
            found.isEmpty() -> Box(Modifier.fillMaxSize(), Alignment.Center) { State(gifs) }
            else -> LazyVerticalStaggeredGrid(
                if (isSticker) StaggeredGridCells.Fixed(4) else StaggeredGridCells.Fixed(2),
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 8.dp, end = 8.dp, top = 3.dp, bottom = 6.dp),
                verticalItemSpacing = if (isSticker) 5.dp else 8.dp,
                horizontalArrangement = Arrangement.spacedBy(if (isSticker) 5.dp else 8.dp),
            ) {
                itemsIndexed(found, { _, gif -> gif.slug }) { at, gif ->
                    if (at > found.size - 8) LaunchedEffect(found.size) { gifs.more() }
                    Moving(gif, Modifier.fillMaxWidth().aspectRatio(if (isSticker) 1f else gif.shape), isSticker) { keyboard.pick(gif) }
                }
            }
        }
    }
}

/** The same picture can go as a sticker or as a GIF. */
@Composable
private fun Ways(keyboard: ClipKeyboard, gif: Gif, onClose: () -> Unit) {
    val palette = LocalPalette.current
    Row(Modifier.fillMaxSize().padding(start = 12.dp, end = 12.dp, top = 4.dp, bottom = 8.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
        Box(Modifier.weight(1f).fillMaxHeight(), Alignment.Center) { Moving(gif, Modifier.aspectRatio(gif.shape), isWhole = true, onClick = onClose) }
        Column(Modifier.weight(1.1f), Arrangement.spacedBy(9.dp)) {
            @Composable
            fun Way(text: Int, icon: Int, isFirst: Boolean, size: Dp, onClick: () -> Unit) = Row(
                Modifier.fillMaxWidth().height(46.dp).pressable {
                    onClose()
                    onClick()
                }.background(if (isFirst) palette.tonal else palette.key, CircleShape).padding(start = 12.dp, end = 14.dp),
                Arrangement.spacedBy(8.dp),
                Alignment.CenterVertically,
            ) {
                Box(Modifier.width(26.dp), Alignment.Center) { Symbol(icon, Modifier.requiredSize(size), palette.ink, size) }
                Words(stringResource(text), style = Type.body.copy(fontSize = 14.sp, lineHeight = 17.sp, letterSpacing = 0.sp), lines = 2)
            }
            Way(R.string.send_sticker, R.drawable.kb_sticker, true, 23.dp) { keyboard.sendSticker(gif) }
            Way(R.string.send_gif, R.drawable.kb_gif, false, 34.dp) { keyboard.send(gif) }
            Way(R.string.cancel, R.drawable.kb_close, false, 20.dp) {}
        }
    }
}

/** While one types, a row of what was found stays in sight. */
@Composable
internal fun GifRow(keyboard: ClipKeyboard) {
    val gifs = keyboard.gifs
    val back = { keyboard.mode = if (gifs.isSticker) Mode.Stickers else Mode.Gifs }
    SearchBar(gifs.text, SEARCH, { gifs.change("") }, back)
    val found = gifs.found.orEmpty()
    Box(Modifier.fillMaxWidth().height(88.dp), Alignment.Center) {
        if (found.isEmpty()) {
            State(gifs)
        } else {
            LazyRow(Modifier.fillMaxSize(), contentPadding = PaddingValues(horizontal = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                itemsIndexed(found, { _, gif -> gif.slug }) { _, gif ->
                    Moving(gif, Modifier.fillMaxHeight().width(88.dp * if (gifs.isSticker) 1f else gif.shape), gifs.isSticker) {
                        // To be asked, one needs the room of the panel.
                        back()
                        keyboard.pick(gif)
                    }
                }
            }
        }
    }
}

@Composable
private fun State(gifs: GifSearch) {
    val text = when {
        gifs.hasFailed -> R.string.needs_internet
        gifs.found == null -> R.string.loading
        else -> R.string.nothing_found
    }
    Words(stringResource(text), color = LocalPalette.current.ink3)
}

/** `isWhole` shows all of it, even if that leaves room beside it. */
@Composable
private fun Moving(gif: Gif, modifier: Modifier, isWhole: Boolean, onClick: () -> Unit) {
    val palette = LocalPalette.current
    val picture by produceState<Drawable?>(null, gif.preview) { value = Gifs.picture(gif.preview) }
    Box(modifier.pressable(label = gif.title, onClick = onClick).clip(RoundedCornerShape(6.dp)).background(if (isWhole && picture != null) Color.Transparent else palette.key)) {
        val moving = picture ?: return@Box
        AndroidView(
            { ImageView(it).apply { scaleType = if (isWhole) ImageView.ScaleType.FIT_CENTER else ImageView.ScaleType.CENTER_CROP } },
            Modifier.fillMaxSize(),
            onRelease = { (it.drawable as? Animatable)?.stop() },
        ) { view ->
            if (view.drawable !== moving) view.setImageDrawable(moving)
            (moving as? Animatable)?.start()
        }
    }
}
