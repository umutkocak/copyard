package io.github.umutkocak.copyard.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.unit.sp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Prefs

/** The colors of Copyard, the same as on the computer: the blue of denim and the yellow of its seams. */
@Immutable
data class Palette(
    val isDark: Boolean,
    val ground: Color,
    val sheet: Color,
    val raised: Color,
    val field: Color,
    val line: Color,
    val ink: Color,
    val ink2: Color,
    val ink3: Color,
    val accent: Color,
    val accentInk: Color,
    val pin: Color,
    val danger: Color,
    val good: Color,
    val key: Color,
    val quietKey: Color,
    val onAccent: Color = Color.White,
    /** What stands on a quiet key. */
    val quietInk: Color = ink,
    /** The ground of what is chosen, or wants to be seen first. */
    val tonal: Color = accentInk.copy(alpha = if (isDark) 0.30f else 0.20f),
    /** The key that ends a line or sends it. */
    val enter: Color = quietKey,
    val onEnter: Color = quietInk,
) {
    /** The colors a folder can have, by their number in the core. */
    fun folder(color: Int): Color {
        val tones = if (isDark) DARK_FOLDERS else LIGHT_FOLDERS
        return tones.getOrElse(color) { tones[0] }
    }

    companion object {
        private val LIGHT_FOLDERS = listOf(
            0xFF7C868D, 0xFFE0484D, 0xFFE8762D, 0xFFD39A12, 0xFF2C9E63, 0xFF119AA0, 0xFF3673F5, 0xFF8455F0, 0xFFDB4C94,
        ).map(::Color)
        private val DARK_FOLDERS = listOf(
            0xFF9AA5AC, 0xFFF0656A, 0xFFF28B47, 0xFFE5B23C, 0xFF46BB80, 0xFF34B8BD, 0xFF5C93FF, 0xFFA17BFA, 0xFFEF6FAE,
        ).map(::Color)

        val FOLDERS = LIGHT_FOLDERS.size
    }
}

internal val Light = Palette(
    isDark = false,
    ground = Color(0xFFF1F4FA),
    sheet = Color(0xFFFFFFFF),
    raised = Color(0xFFFCFDFF),
    field = Color(0x1015191B),
    line = Color(0x1815191B),
    ink = Color(0xFF15191B),
    ink2 = Color(0xC415191B),
    ink3 = Color(0x9E15191B),
    accent = Color(0xFF2B5FD4),
    accentInk = Color(0xFF2B5FD4),
    pin = Color(0xFFE8930C),
    danger = Color(0xFFC9343A),
    good = Color(0xFF23804F),
    key = Color(0xFFFFFFFF),
    quietKey = Color(0xFFD5DDEF),
)

internal val Dark = Palette(
    isDark = true,
    ground = Color(0xFF14171D),
    sheet = Color(0xFF1F232B),
    raised = Color(0xFF272C35),
    field = Color(0x16FFFFFF),
    line = Color(0x17FFFFFF),
    ink = Color(0xFFF1F4F6),
    ink2 = Color(0xC4F1F4F6),
    ink3 = Color(0x99F1F4F6),
    accent = Color(0xFF2F66DE),
    accentInk = Color(0xFF82B0FF),
    pin = Color(0xFFFFC04D),
    danger = Color(0xFFFF7B80),
    good = Color(0xFF5CCB93),
    key = Color(0xFF292D37),
    quietKey = Color(0xFF383F52),
)

val LocalPalette = staticCompositionLocalOf { Light }

val Inter = FontFamily(
    Font(R.font.inter_regular, FontWeight.Normal),
    Font(R.font.inter_medium, FontWeight.Medium),
    Font(R.font.inter_semibold, FontWeight.SemiBold),
    Font(R.font.inter_bold, FontWeight.Bold),
)

/** What most phones have on their keys. */
val GoogleSans = FontFamily(Font(R.font.google_sans_regular, FontWeight.Normal), Font(R.font.google_sans_medium, FontWeight.Medium))

/** The letters of everything that is not set in a special one. */
val LocalLetters = staticCompositionLocalOf<FontFamily> { Inter }

/** Only has the letters of the name. */
val Wordmark = FontFamily(Font(R.font.nunito_wordmark, FontWeight.ExtraBold))

private fun style(size: Int, line: Int, weight: FontWeight = FontWeight.Normal, spacing: Float = 0f) = TextStyle(
    fontFamily = Inter,
    fontSize = size.sp,
    lineHeight = line.sp,
    fontWeight = weight,
    letterSpacing = spacing.sp,
    lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
)

object Type {
    val title = style(22, 28, FontWeight.SemiBold, -0.4f)
    val head = style(17, 23, FontWeight.SemiBold, -0.25f)
    val body = style(15, 21, spacing = -0.1f)
    val label = style(14, 19, FontWeight.Medium, -0.05f)
    val small = style(12, 16)
}

@Composable
fun isDarkNow(): Boolean = when (Prefs.look) {
    Prefs.Look.System -> isSystemInDarkTheme()
    Prefs.Look.Light -> false
    Prefs.Look.Dark -> true
}

/** The keyboard can have a `palette` of its own. */
@Composable
fun CopyardTheme(palette: Palette = if (isDarkNow()) Dark else Light, content: @Composable () -> Unit) {
    val isDark = palette.isDark
    // What Material draws by itself, such as switches, menus and sheets, gets the same colors.
    val scheme = (if (isDark) darkColorScheme() else lightColorScheme()).copy(
        primary = palette.accentInk,
        onPrimary = if (isDark) Color(0xFF0E1B38) else Color.White,
        primaryContainer = palette.accent,
        onPrimaryContainer = Color.White,
        secondaryContainer = palette.field,
        background = palette.ground,
        onBackground = palette.ink,
        surface = palette.ground,
        onSurface = palette.ink,
        onSurfaceVariant = palette.ink2,
        surfaceContainer = palette.raised,
        surfaceContainerLow = palette.ground,
        surfaceContainerHigh = palette.raised,
        surfaceContainerHighest = palette.field,
        outline = palette.ink3,
        outlineVariant = palette.line,
        error = palette.danger,
    )
    MaterialTheme(
        colorScheme = scheme,
        typography = Typography(
            titleLarge = Type.title,
            titleMedium = Type.head,
            bodyLarge = Type.body,
            bodyMedium = Type.body,
            labelLarge = Type.label,
            bodySmall = Type.small,
        ),
    ) {
        CompositionLocalProvider(
            LocalPalette provides palette,
            LocalContentColor provides palette.ink,
            LocalTextSelectionColors provides TextSelectionColors(palette.accentInk, palette.accentInk.copy(alpha = 0.3f)),
            content = content,
        )
    }
}
