package io.github.umutkocak.copyard.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.umutkocak.copyard.R

/** A page that lies over the library: a way back, a title, and sheets below each other. */
@Composable
fun Screen(title: String, onBack: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    val palette = LocalPalette.current
    Column(Modifier.fillMaxSize().background(palette.ground).windowInsetsPadding(WindowInsets.statusBars)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            RoundButton(R.drawable.ic_arrow_left, stringResource(R.string.back), onClick = onBack)
            Words(title, style = Type.title)
        }
        Column(
            Modifier
                .fillMaxSize()
                // What is above the keyboard is all there is to see, so a field scrolls into that.
                .windowInsetsPadding(WindowInsets.ime)
                .verticalScroll(rememberScrollState())
                .windowInsetsPadding(WindowInsets.navigationBars)
                .padding(horizontal = 16.dp)
                .padding(top = 8.dp, bottom = 24.dp)
                .widthIn(max = 620.dp)
                .align(Alignment.CenterHorizontally),
            Arrangement.spacedBy(18.dp),
            content = content,
        )
    }
}

/** Lines that belong together. Each is a block of its own, and only the group has round corners. */
@Composable
fun Sheet(title: String? = null, note: String? = null, content: @Composable ColumnScope.() -> Unit) {
    val palette = LocalPalette.current
    Column {
        if (title != null) Words(title, Modifier.padding(start = 8.dp, bottom = 9.dp), Type.label, palette.ink2)
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(26.dp)), Arrangement.spacedBy(3.dp), content = content)
        if (note != null) Words(note, Modifier.padding(start = 8.dp, end = 8.dp, top = 9.dp), Type.small, palette.ink3)
    }
}

/** One block of a sheet, for what is more than a line. */
@Composable
fun Part(content: @Composable ColumnScope.() -> Unit) =
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(6.dp)).background(LocalPalette.current.sheet), content = content)
