package io.github.umutkocak.copyard.keyboard

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.QuietButton
import io.github.umutkocak.copyard.ui.Symbol
import io.github.umutkocak.copyard.ui.Type
import io.github.umutkocak.copyard.ui.Words
import io.github.umutkocak.copyard.ui.isDarkNow
import io.github.umutkocak.copyard.ui.pressable

/** The looks at a glance, without leaving the app one writes in. */
@Composable
internal fun ThemePanel(keyboard: ClipKeyboard, height: Dp) {
    val palette = LocalPalette.current
    val context = LocalContext.current
    val names = remember { Themes.basic + Themes.colorNames + Themes.gradientNames + if (KeyboardPicture.isThere(context)) listOf(Themes.PICTURE) else emptyList() }
    Row(Modifier.fillMaxWidth().height(BAR).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        QuietButton(R.drawable.kb_back, stringResource(R.string.back), tint = palette.ink, size = 23.dp) { keyboard.mode = Mode.Letters }
        Words(stringResource(R.string.theme), Modifier.padding(start = 4.dp).weight(1f), Type.label, lines = 1)
        QuietButton(R.drawable.kb_settings, stringResource(R.string.settings), tint = palette.ink, size = 23.dp, onClick = keyboard::openSettings)
    }
    LazyVerticalGrid(GridCells.Fixed(4), Modifier.fillMaxWidth().height(height), contentPadding = PaddingValues(10.dp), horizontalArrangement = Arrangement.spacedBy(9.dp), verticalArrangement = Arrangement.spacedBy(9.dp)) {
        items(names) { name -> Sample(name, Prefs.theme == name) { Prefs.changeTheme(name) } }
    }
}

/** A small keyboard in the colors of a look. */
@Composable
internal fun Sample(name: String, isChosen: Boolean, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val context = LocalContext.current
    val isDark = isDarkNow()
    val look = remember(name, isDark) { Themes.look(name, isDark, context) }
    val picture = if (look.backdrop == Backdrop.Picture) KeyboardPicture.get(context) else null
    val frame = LocalPalette.current
    val shape = RoundedCornerShape(13.dp)
    Box(
        modifier.fillMaxWidth().aspectRatio(1.42f).pressable(label = name, onClick = onClick).clip(shape)
            .backdrop(look.palette.ground, look.backdrop, picture)
            .border(if (isChosen) 2.5.dp else 0.5.dp, if (isChosen) frame.accentInk else frame.line, shape),
        Alignment.Center,
    ) {
        Canvas(Modifier.fillMaxSize().padding(8.dp)) {
            val gap = 2.5.dp.toPx()
            val high = (size.height - 3 * gap) / 4
            val corner = CornerRadius(2.dp.toPx())
            fun line(row: Int, count: Int, left: Float) {
                val wide = (size.width - 2 * left - (count - 1) * gap) / count
                for (at in 0 until count) {
                    val isQuiet = row == 2 && (at == 0 || at == count - 1)
                    val color = if (isQuiet) look.palette.quietKey else if (Prefs.hasBorders) look.palette.key else look.palette.ink.copy(alpha = 0.28f)
                    drawRoundRect(color, Offset(left + at * (wide + gap), row * (high + gap)), Size(wide, high), corner)
                }
            }
            line(0, 8, 0f)
            line(1, 7, size.width / 18)
            line(2, 7, 0f)
            val top = 3 * (high + gap)
            val end = size.width * 0.17f
            val round = CornerRadius(high / 2)
            drawRoundRect(look.palette.quietKey, Offset(0f, top), Size(end, high), round)
            drawRoundRect(look.palette.key, Offset(end + gap, top), Size(size.width - 2 * (end + gap), high), corner)
            drawRoundRect(look.palette.accent, Offset(size.width - end, top), Size(end, high), round)
        }
        if (isChosen) Box(Modifier.size(22.dp).clip(CircleShape).backdrop(frame.accentInk, null, null), Alignment.Center) { Symbol(R.drawable.kb_done, tint = frame.ground, size = 16.dp) }
    }
}
