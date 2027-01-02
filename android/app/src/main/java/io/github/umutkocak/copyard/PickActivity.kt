package io.github.umutkocak.copyard

import android.content.Intent
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.lifecycleScope
import io.github.umutkocak.copyard.core.Board
import io.github.umutkocak.copyard.core.Clip
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Face
import io.github.umutkocak.copyard.core.Found
import io.github.umutkocak.copyard.core.Lock
import io.github.umutkocak.copyard.core.Overview
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Presence
import io.github.umutkocak.copyard.core.Scope
import io.github.umutkocak.copyard.ui.CardSize
import io.github.umutkocak.copyard.ui.ClipCard
import io.github.umutkocak.copyard.ui.CopyardTheme
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.LockScreen
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

/**
 * The clips over the app that is open, for everybody who keeps their usual keyboard. A tap copies one. When it
 * was opened from the menu of a selected text, the clip takes the place of that text.
 */
class PickActivity : ComponentActivity() {
    private val replaces get() = intent.action == Intent.ACTION_PROCESS_TEXT && !intent.getBooleanExtra(Intent.EXTRA_PROCESS_TEXT_READONLY, false)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        Lock.look()
        setContent {
            CopyardTheme { PickSheet(replaces, { Lock.ask(this) { isOpen -> if (!isOpen) finish() } }, ::finish, ::pick) }
        }
    }

    override fun onStart() {
        super.onStart()
        Presence.begin(this)
    }

    override fun onStop() {
        super.onStop()
        Lock.leave()
        Presence.end()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus && Prefs.takesIn) lifecycleScope.launch { Board.take(this@PickActivity) }
    }

    private fun pick(clip: Clip) {
        lifecycleScope.launch {
            val text = if (replaces && clip.face !is Face.Image) Clips.detail(clip.id)?.text else null
            if (text != null) {
                setResult(RESULT_OK, Intent().putExtra(Intent.EXTRA_PROCESS_TEXT, text))
                Clips.used(clip.id)
            } else if (Board.put(this@PickActivity, clip)) {
                Toast.makeText(this@PickActivity, R.string.copied_paste_it, Toast.LENGTH_SHORT).show()
            }
            finish()
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PickSheet(replaces: Boolean, onUnlock: () -> Unit, onClose: () -> Unit, onPick: (Clip) -> Unit) {
    val palette = LocalPalette.current
    var words by remember { mutableStateOf("") }
    var found by remember { mutableStateOf(Found()) }
    var overview by remember { mutableStateOf(Overview()) }
    suspend fun read() {
        overview = Clips.overview()
        found = Clips.find(words, Scope.All, 60)
    }
    LaunchedEffect(words) { read() }
    LaunchedEffect(Unit) { Clips.changes.collectLatest { read() } }
    ModalBottomSheet(onClose, sheetState = rememberModalBottomSheetState(), containerColor = palette.ground, contentColor = palette.ink, shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)) {
        if (Lock.isClosed) {
            LockScreen(Modifier.height(320.dp), onUnlock)
            return@ModalBottomSheet
        }
        Column(Modifier.fillMaxWidth()) {
            Words(stringResource(if (replaces) R.string.pick_replace else R.string.pick_copy), Modifier.padding(horizontal = 20.dp), Type.head)
            Row(
                Modifier.padding(horizontal = 16.dp, vertical = 12.dp).fillMaxWidth().height(46.dp).background(palette.raised, CircleShape).border(0.5.dp, palette.line, CircleShape).padding(horizontal = 16.dp),
                Arrangement.spacedBy(10.dp),
                Alignment.CenterVertically,
            ) {
                Symbol(R.drawable.ic_search)
                BasicTextField(words, { words = it }, Modifier.weight(1f), textStyle = Type.body.copy(color = palette.ink), singleLine = true, cursorBrush = SolidColor(palette.accentInk), decorationBox = { field ->
                    Box(contentAlignment = Alignment.CenterStart) {
                        if (words.isEmpty()) Words(stringResource(R.string.search_hint), color = palette.ink3, lines = 1)
                        field()
                    }
                })
            }
            LazyVerticalGrid(
                GridCells.Adaptive(150.dp),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 40.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                items(found.clips, { it.id }, contentType = { it.face::class }) { clip ->
                    ClipCard(clip, overview.folder(clip.group), Modifier.fillMaxWidth().height(112.dp), CardSize.Small) { onPick(clip) }
                }
            }
        }
    }
}
