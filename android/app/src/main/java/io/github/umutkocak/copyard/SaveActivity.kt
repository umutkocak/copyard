package io.github.umutkocak.copyard

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.core.content.IntentCompat
import androidx.lifecycle.lifecycleScope
import io.github.umutkocak.copyard.core.Board
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Folder
import io.github.umutkocak.copyard.core.Presence
import io.github.umutkocak.copyard.core.Source
import io.github.umutkocak.copyard.ui.Chip
import io.github.umutkocak.copyard.ui.CopyardTheme
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Saves what another app shares, a text that is selected there, or what was copied last. */
class SaveActivity : ComponentActivity() {
    private var clips by mutableStateOf<List<Long>?>(null)
    private var isWaiting = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent { CopyardTheme { Saved(clips, ::finish) } }
        if (savedInstanceState == null) save(intent) else finish()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        clips = null
        save(intent)
    }

    private fun save(intent: Intent) {
        // The clipboard can only be read once this window has the focus.
        isWaiting = intent.action == TAKE
        if (isWaiting) return
        val source = Source.of(this)
        lifecycleScope.launch {
            val saved = when (intent.action) {
                Intent.ACTION_PROCESS_TEXT -> listOfNotNull(intent.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT)?.let { add(it.toString(), null, source) })
                Intent.ACTION_SEND_MULTIPLE ->
                    IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri::class.java).orEmpty().mapNotNull { picture(it, source) }
                else -> {
                    val picture = IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java)?.takeIf { intent.type?.startsWith("image/") == true }
                    val text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString()
                    listOfNotNull(picture?.let { picture(it, source) } ?: text?.let { add(it, intent.getStringExtra(Intent.EXTRA_HTML_TEXT), source) })
                }
            }
            show(saved)
        }
    }

    private suspend fun add(text: String, html: String?, source: Source?) =
        if (text.isBlank()) null else Clips.add(text, html, source, isOnPurpose = true)

    private suspend fun picture(uri: Uri, source: Source?) = Board.read(this, uri)?.let { Clips.addPicture(it, source) }

    private fun show(saved: List<Long>) {
        clips = saved
        // The computer may be waiting for it.
        if (saved.isNotEmpty()) Presence.visit(this)
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!hasFocus || !isWaiting) return
        isWaiting = false
        lifecycleScope.launch {
            val isSaved = Board.take(this@SaveActivity, isAsked = true) == Board.Taken.Saved
            show(if (isSaved) Clips.find("", io.github.umutkocak.copyard.core.Scope.All, 1).clips.map { it.id } else emptyList())
        }
    }

    companion object {
        const val TAKE = "io.github.umutkocak.copyard.TAKE"
    }
}

/** Says that it worked, and offers the folders for a moment. */
@Composable
private fun Saved(clips: List<Long>?, onDone: () -> Unit) {
    val palette = LocalPalette.current
    var isShown by remember { mutableStateOf(false) }
    var folders by remember { mutableStateOf(emptyList<Folder>()) }
    var chosen by remember { mutableStateOf<Long?>(null) }
    LaunchedEffect(clips) {
        if (clips == null) return@LaunchedEffect
        folders = if (clips.isEmpty()) emptyList() else Clips.overview().folders
        isShown = true
        delay(if (folders.isEmpty()) 1_500 else 3_200)
        isShown = false
        delay(260)
        onDone()
    }
    LaunchedEffect(chosen) {
        if (chosen == null) return@LaunchedEffect
        delay(650)
        isShown = false
        delay(260)
        onDone()
    }
    Box(
        Modifier.fillMaxSize().clickable(remember { MutableInteractionSource() }, null, onClick = onDone),
        Alignment.BottomCenter,
    ) {
        AnimatedVisibility(isShown, enter = fadeIn() + slideInVertically { it / 2 }, exit = fadeOut() + slideOutVertically { it / 2 }) {
            Column(
                Modifier
                    .navigationBarsPadding()
                    .padding(14.dp)
                    .widthIn(max = 480.dp)
                    .fillMaxWidth()
                    .shadow(18.dp, RoundedCornerShape(24.dp))
                    .background(palette.raised, RoundedCornerShape(24.dp))
                    .border(0.5.dp, palette.line, RoundedCornerShape(24.dp))
                    .padding(vertical = 16.dp),
            ) {
                val isSaved = !clips.isNullOrEmpty()
                Row(Modifier.padding(horizontal = 18.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
                    Symbol(if (isSaved) R.drawable.ic_check else R.drawable.ic_info, tint = if (isSaved) palette.good else palette.ink2)
                    Words(stringResource(if (isSaved) R.string.saved else R.string.nothing_to_paste), style = Type.head)
                }
                if (folders.isNotEmpty()) {
                    LazyRow(Modifier.padding(top = 12.dp), contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(folders, { it.id }) { folder ->
                            Chip(folder.name, chosen == folder.id, icon = R.drawable.ic_folder, color = palette.folder(folder.color)) {
                                chosen = folder.id
                                Clips.scope.launch { Clips.file(clips.orEmpty(), folder.id) }
                            }
                        }
                    }
                }
            }
        }
    }
}
