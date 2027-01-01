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
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Gif
import io.github.umutkocak.copyard.core.Gifs
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.ui.Chip
import io.github.umutkocak.copyard.ui.FilledButton
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.QuietButton
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import io.github.umutkocak.copyard.ui.pressable
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** What is looked for among the GIFs, and what was found. */
@Stable
class GifSearch(private val keyboard: ClipKeyboard) : Writer {
    var text by mutableStateOf("")
        private set
    var isSticker by mutableStateOf(false)
        private set

    /** `null` while nothing has come yet. */
    var found by mutableStateOf<List<Gif>?>(null)
        private set
    var hasFailed by mutableStateOf(false)
        private set
    private var page = 1
    private var work: Job? = null

    override val beginsSentence get() = false

    fun show(stickers: Boolean) {
        isSticker = stickers
        found = null
        look(0)
    }

    fun change(words: String) {
        text = words
        look(350)
    }

    private fun look(after: Long) {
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
        if (work?.isActive == true || hasFailed) return
        work = Clips.scope.launch {
            val answer = Gifs.find(text, isSticker, ++page).orEmpty()
            val known = found.orEmpty()
            found = known + answer.filter { new -> known.none { it.slug == new.slug } }
        }
    }

    fun forget() {
        work?.cancel()
        text = ""
        found = null
        Gifs.forget()
    }

    override fun type(text: String) = change(this.text + text)

    override fun space() = change("$text ")

    override fun erase() = change(text.dropLast(1))

    override fun around(): Around? = null

    override fun stand(from: Int, to: Int) = Unit
}

@Composable
internal fun GifPanel(keyboard: ClipKeyboard, height: Dp) {
    val palette = LocalPalette.current
    val gifs = keyboard.gifs
    if (!Prefs.allowsGifs) {
        Column(Modifier.fillMaxWidth().height(height).padding(horizontal = 28.dp), Arrangement.spacedBy(14.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
            Symbol(R.drawable.ic_gif, tint = palette.accentInk, size = 32.dp)
            Words(stringResource(R.string.gifs_notice), style = Type.small, color = palette.ink2)
            FilledButton(stringResource(R.string.show_gifs)) {
                Prefs.changeAllowsGifs(true)
                gifs.show(stickers = false)
            }
        }
        return
    }
    LaunchedEffect(Unit) { if (gifs.found == null) gifs.show(gifs.isSticker) }
    Column(Modifier.fillMaxWidth().height(height)) {
        SearchLine(keyboard, isTyping = false)
        Row(Modifier.padding(horizontal = 10.dp, vertical = 4.dp), Arrangement.spacedBy(7.dp)) {
            Chip("GIF", !gifs.isSticker, icon = R.drawable.ic_gif, height = 32.dp) { gifs.show(stickers = false) }
            Chip(stringResource(R.string.stickers), gifs.isSticker, icon = R.drawable.ic_sticker, height = 32.dp) { gifs.show(stickers = true) }
        }
        val found = gifs.found.orEmpty()
        if (found.isEmpty()) {
            Box(Modifier.fillMaxSize(), Alignment.Center) { State(gifs) }
        } else {
            LazyVerticalStaggeredGrid(StaggeredGridCells.Adaptive(108.dp), Modifier.fillMaxSize(), contentPadding = PaddingValues(8.dp), verticalItemSpacing = 6.dp, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                itemsIndexed(found, { _, gif -> gif.slug }) { at, gif ->
                    if (at > found.size - 8) LaunchedEffect(found.size) { gifs.more() }
                    Moving(gif, Modifier.fillMaxWidth().aspectRatio(gif.shape)) { keyboard.insert(gif) }
                }
            }
        }
    }
}

/** While one types, a row of what was found stays in sight. */
@Composable
internal fun GifRow(keyboard: ClipKeyboard) {
    val gifs = keyboard.gifs
    SearchLine(keyboard, isTyping = true)
    val found = gifs.found.orEmpty()
    Box(Modifier.fillMaxWidth().height(88.dp), Alignment.Center) {
        if (found.isEmpty()) {
            State(gifs)
        } else {
            LazyRow(Modifier.fillMaxSize(), contentPadding = PaddingValues(horizontal = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                itemsIndexed(found, { _, gif -> gif.slug }) { _, gif -> Moving(gif, Modifier.fillMaxHeight().width(88.dp * gif.shape)) { keyboard.insert(gif) } }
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

/** KLIPY wants to be named in the field of the search. */
@Composable
private fun SearchLine(keyboard: ClipKeyboard, isTyping: Boolean) {
    val palette = LocalPalette.current
    val gifs = keyboard.gifs
    Row(Modifier.fillMaxWidth().height(BAR).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        QuietButton(R.drawable.kb_back, stringResource(R.string.back), Modifier.padding(2.dp).background(palette.quietKey, CircleShape), palette.ink, size = 23.dp, area = 38.dp) {
            keyboard.mode = if (isTyping) Mode.Gifs else Mode.Letters
        }
        Row(
            Modifier.weight(1f).padding(horizontal = 6.dp).height(40.dp).pressable { keyboard.mode = Mode.GifSearch }.background(palette.key, CircleShape).padding(start = 14.dp, end = 2.dp),
            Arrangement.spacedBy(8.dp),
            Alignment.CenterVertically,
        ) {
            Symbol(R.drawable.ic_search, size = 17.dp)
            Words(gifs.text.ifEmpty { "Search KLIPY" }, Modifier.weight(1f), color = if (gifs.text.isEmpty()) palette.ink3 else palette.ink, lines = 1)
            if (gifs.text.isNotEmpty()) QuietButton(R.drawable.ic_dismiss, stringResource(R.string.clear), size = 16.dp, area = 36.dp) { gifs.change("") }
        }
    }
}

@Composable
private fun Moving(gif: Gif, modifier: Modifier, onClick: () -> Unit) {
    val palette = LocalPalette.current
    val picture by produceState<Drawable?>(null, gif.preview) { value = Gifs.picture(gif.preview) }
    Box(modifier.pressable(label = gif.title, onClick = onClick).clip(RoundedCornerShape(10.dp)).background(palette.key)) {
        val moving = picture ?: return@Box
        AndroidView(
            { ImageView(it).apply { scaleType = ImageView.ScaleType.CENTER_CROP } },
            Modifier.fillMaxSize(),
            onRelease = { (it.drawable as? Animatable)?.stop() },
        ) { view ->
            if (view.drawable !== moving) view.setImageDrawable(moving)
            (moving as? Animatable)?.start()
        }
    }
}
