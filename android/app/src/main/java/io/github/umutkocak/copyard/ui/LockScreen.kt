package io.github.umutkocak.copyard.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.umutkocak.copyard.R

@Composable
fun LockScreen(modifier: Modifier = Modifier, onUnlock: () -> Unit) {
    val palette = LocalPalette.current
    Column(modifier.fillMaxSize().background(palette.ground).padding(32.dp), Arrangement.spacedBy(14.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
        Symbol(R.drawable.ic_lock, tint = palette.accentInk, size = 34.dp)
        Words(stringResource(R.string.locked), style = Type.head)
        FilledButton(stringResource(R.string.unlock), onClick = onUnlock)
    }
}
