package io.github.umutkocak.copyard.keyboard

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.net.Uri
import android.os.Build
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.ui.CopyardTheme
import io.github.umutkocak.copyard.ui.Dark
import io.github.umutkocak.copyard.ui.GoogleSans
import io.github.umutkocak.copyard.ui.Light
import io.github.umutkocak.copyard.ui.LocalLetters
import io.github.umutkocak.copyard.ui.Palette
import io.github.umutkocak.copyard.ui.isDarkNow
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlin.math.max
import kotlin.math.roundToInt

/** The keys most phones have, in the dark and in the light. */
internal val KeyDark = Dark.copy(
    ground = Color(0xFF18191E),
    sheet = Color(0xFF292C35),
    raised = Color(0xFF292C35),
    field = Color(0x1AE5E5F1),
    line = Color(0xFF45484F),
    ink = Color(0xFFE5E5F1),
    ink2 = Color(0xC4E5E5F1),
    ink3 = Color(0x8CE5E5F1),
    accent = Color(0xFFB4C5FF),
    onAccent = Color(0xFF1B2C5E),
    accentInk = Color(0xFFB4C5FF),
    key = Color(0xFF292C35),
    quietKey = Color(0xFF353A4D),
    quietInk = Color(0xFFB9BFD5),
    tonal = Color(0xFF314575),
    enter = Color(0xFF353A4D),
    onEnter = Color(0xFFB9BFD5),
)
internal val KeyLight = Light.copy(
    ground = Color(0xFFEEEDF4),
    sheet = Color(0xFFFFFFFF),
    raised = Color(0xFFFFFFFF),
    field = Color(0x121A1B21),
    line = Color(0xFFC9CAD3),
    ink = Color(0xFF1A1B21),
    ink2 = Color(0xC41A1B21),
    ink3 = Color(0x961A1B21),
    accent = Color(0xFF485D92),
    accentInk = Color(0xFF485D92),
    key = Color(0xFFFFFFFF),
    quietKey = Color(0xFFDDE2F9),
    quietInk = Color(0xFF414659),
    tonal = Color(0xFFD9E2FF),
    enter = Color(0xFFDDE2F9),
    onEnter = Color(0xFF414659),
)

/** What is behind the keys besides a color. */
internal sealed interface Backdrop {
    data class Colors(val from: Color, val to: Color) : Backdrop

    data object Picture : Backdrop
}

internal class Look(val palette: Palette, val backdrop: Backdrop? = null)

internal val LocalBackdrop = staticCompositionLocalOf<Backdrop?> { null }

/** The looks the keyboard can have, by the names in the preferences. */
internal object Themes {
    val basic = listOf(Prefs.usualTheme, "auto", "light", "dark", "black").distinct()

    /** One color each, as hue and how strong it is. They follow the light and the dark look. */
    private val colors = linkedMapOf(
        "blue" to (214f to 0.80f), "sky" to (198f to 0.75f), "teal" to (174f to 0.60f), "green" to (142f to 0.50f), "olive" to (76f to 0.45f),
        "yellow" to (45f to 0.85f), "orange" to (24f to 0.85f), "red" to (2f to 0.70f), "pink" to (334f to 0.70f), "purple" to (276f to 0.60f),
        "indigo" to (238f to 0.60f), "brown" to (22f to 0.28f), "gray" to (220f to 0.05f),
    )

    private val gradients = linkedMapOf(
        "dusk" to (Color(0xFF3A2E6E) to Color(0xFFB2517B)),
        "ocean" to (Color(0xFF0B3C5D) to Color(0xFF1F8A8C)),
        "forest" to (Color(0xFF12372A) to Color(0xFF5E8C4A)),
        "ember" to (Color(0xFF4A1420) to Color(0xFFC6592E)),
        "night" to (Color(0xFF0B1026) to Color(0xFF3B4A8C)),
        "peach" to (Color(0xFFFFD9C7) to Color(0xFFFFB3C1)),
        "morning" to (Color(0xFFCFE8FF) to Color(0xFFF9E3EE)),
        "mint" to (Color(0xFFD3F5E3) to Color(0xFFBFE3F2)),
        "lilac" to (Color(0xFFE5D9FF) to Color(0xFFFAD4E6)),
    )

    val colorNames get() = colors.keys.toList()
    val gradientNames get() = gradients.keys.toList()
    const val PICTURE = "picture"

    fun look(name: String, isDark: Boolean, context: Context): Look {
        val (hue, strength) = colors[name] ?: (null to 0f)
        val gradient = gradients[name]
        return when {
            hue != null -> Look(if (isDark) darkOf(hue, strength) else lightOf(hue, strength))
            gradient != null -> Look(over(gradient.first, gradient.second), Backdrop.Colors(gradient.first, gradient.second))
            name == PICTURE -> Look(overPicture(), Backdrop.Picture)
            name == "light" -> Look(KeyLight)
            name == "dark" -> Look(KeyDark)
            name == "black" -> Look(KeyDark.copy(ground = Color.Black, sheet = Color(0xFF17191E), key = Color(0xFF1C1E25), quietKey = Color(0xFF2A2E3C), enter = Color(0xFF2A2E3C)))
            name == "dynamic" && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> Look(ofPhone(isDark, context))
            else -> Look(if (isDark) KeyDark else KeyLight)
        }
    }

    private fun darkOf(hue: Float, strength: Float): Palette {
        val accent = Color.hsl(hue, strength * 0.85f, 0.46f).forWhite()
        return KeyDark.copy(
            ground = Color.hsl(hue, strength * 0.42f, 0.11f),
            sheet = Color.hsl(hue, strength * 0.38f, 0.17f),
            raised = Color.hsl(hue, strength * 0.38f, 0.20f),
            line = Color.hsl(hue, strength * 0.25f, 0.32f),
            key = Color.hsl(hue, strength * 0.34f, 0.205f),
            quietKey = Color.hsl(hue, strength * 0.42f, 0.30f),
            quietInk = Color.hsl(hue, strength * 0.35f, 0.84f),
            accent = accent,
            onAccent = Color.White,
            accentInk = Color.hsl(hue, (strength * 1.1f).coerceAtMost(1f), 0.76f),
            tonal = Color.hsl(hue, strength * 0.60f, 0.30f),
            enter = accent,
            onEnter = Color.White,
        )
    }

    private fun lightOf(hue: Float, strength: Float): Palette {
        val accent = Color.hsl(hue, strength * 0.85f, 0.42f).forWhite()
        return KeyLight.copy(
            ground = Color.hsl(hue, strength * 0.62f, 0.905f),
            sheet = Color.hsl(hue, strength * 0.7f, 0.98f),
            raised = Color.hsl(hue, strength * 0.7f, 0.975f),
            line = Color.hsl(hue, strength * 0.35f, 0.76f),
            key = Color.hsl(hue, strength * 0.7f, 0.985f),
            quietKey = Color.hsl(hue, strength * 0.55f, 0.80f),
            quietInk = Color.hsl(hue, strength * 0.45f, 0.24f),
            accent = accent,
            accentInk = Color.hsl(hue, strength * 0.9f, 0.34f),
            tonal = Color.hsl(hue, strength * 0.65f, 0.82f),
            enter = accent,
            onEnter = Color.White,
        )
    }

    /** A yellow has to be darker than a blue, so that white can be read on it. */
    private fun Color.forWhite(): Color {
        var color = this
        while (color.light() > 0.20f) color = Color(color.red * 0.94f, color.green * 0.94f, color.blue * 0.94f)
        return color
    }

    private fun Color.light() = 0.2126f * line(red) + 0.7152f * line(green) + 0.0722f * line(blue)

    private fun line(part: Float) = if (part <= 0.04045f) part / 12.92f else Math.pow((part + 0.055) / 1.055, 2.4).toFloat()

    /** Keys one can see through, over a light or a dark run of colors. */
    private fun over(from: Color, to: Color): Palette {
        val middle = Color((from.red + to.red) / 2, (from.green + to.green) / 2, (from.blue + to.blue) / 2)
        return if (middle.light() < 0.3f) {
            glass(middle, quiet = Color.White.copy(alpha = 0.27f), ink = from)
        } else {
            val ink = Color(0xFF3A3F52)
            KeyLight.copy(
                ground = middle, line = Color(0x333A3F52), key = Color.White.copy(alpha = 0.66f), quietKey = Color.White.copy(alpha = 0.36f), quietInk = ink,
                accent = ink, accentInk = ink, tonal = Color.White.copy(alpha = 0.72f), enter = ink, onEnter = Color.White,
            )
        }
    }

    private fun overPicture() = glass(Color(0xFF2A2D35), quiet = Color.Black.copy(alpha = 0.34f), ink = Color(0xFF1B1E26))

    private fun glass(ground: Color, quiet: Color, ink: Color): Palette {
        val light = Color.White.copy(alpha = 0.92f)
        return KeyDark.copy(
            ground = ground, line = Color(0x40FFFFFF), key = Color.White.copy(alpha = 0.16f), quietKey = quiet, quietInk = Color.White,
            accent = light, onAccent = ink, accentInk = Color.White, tonal = Color.White.copy(alpha = 0.28f), enter = light, onEnter = ink,
        )
    }

    /** The colors Android takes from the wallpaper, each as light as in [KeyDark] and [KeyLight]. */
    @androidx.annotation.RequiresApi(Build.VERSION_CODES.S)
    private fun ofPhone(isDark: Boolean, context: Context): Palette {
        val scheme = if (isDark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        // Android has no such color, but the one above and the one below.
        val quiet = if (isDark) lerp(Color(context.getColor(android.R.color.system_accent2_800)), Color(context.getColor(android.R.color.system_accent2_700)), 0.5f) else scheme.secondaryContainer
        val quietInk = if (isDark) scheme.secondary else Color(context.getColor(android.R.color.system_accent2_700))
        return (if (isDark) KeyDark else KeyLight).copy(
            ground = if (isDark) scheme.surfaceContainerLow else scheme.surfaceContainer,
            sheet = scheme.surfaceContainerHigh,
            raised = scheme.surfaceContainerHigh,
            key = if (isDark) scheme.surfaceContainerHigh else scheme.surfaceContainerLowest,
            quietKey = quiet,
            quietInk = quietInk,
            line = scheme.outlineVariant,
            ink = scheme.onSurface,
            accent = scheme.primary,
            onAccent = scheme.onPrimary,
            accentInk = scheme.primary,
            tonal = scheme.primaryContainer,
            enter = quiet,
            onEnter = quietInk,
        )
    }

    /** Says whether the colors of the phone are still the same. */
    fun colorOfPhone(context: Context) = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) context.getColor(android.R.color.system_accent1_200) else 0
}

/** The own picture behind the keys. It is made small when it is chosen, and stays in the memory while it is used. */
internal object KeyboardPicture {
    private const val WIDE = 1_200
    private fun file(context: Context) = context.filesDir.resolve("keyboard.jpg")
    private var picture by mutableStateOf<ImageBitmap?>(null)

    fun isThere(context: Context) = file(context).exists()

    fun get(context: Context): ImageBitmap? = picture ?: runCatching { BitmapFactory.decodeFile(file(context).path)?.asImageBitmap() }.getOrNull().also { picture = it }

    suspend fun choose(context: Context, uri: Uri): Boolean = withContext(Dispatchers.IO) {
        runCatching {
            val bitmap = ImageDecoder.decodeBitmap(ImageDecoder.createSource(context.contentResolver, uri)) { decoder, info, _ ->
                decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                val share = WIDE / info.size.width.toFloat()
                if (share < 1) decoder.setTargetSize(WIDE, (info.size.height * share).roundToInt().coerceAtLeast(1))
            }
            file(context).outputStream().use { bitmap.compress(Bitmap.CompressFormat.JPEG, 86, it) }
            picture = bitmap.asImageBitmap()
        }.isSuccess
    }

    fun forget() {
        picture = null
    }
}

@Composable
internal fun KeyboardTheme(content: @Composable () -> Unit) {
    val context = LocalContext.current
    val isDark = isDarkNow()
    val name = Prefs.theme
    val look = remember(name, isDark, Themes.colorOfPhone(context)) { Themes.look(name, isDark, context) }
    CopyardTheme(look.palette) { CompositionLocalProvider(LocalBackdrop provides look.backdrop, LocalLetters provides GoogleSans, content = content) }
}

/** The ground of the keyboard: a color, a run of colors, or the picture, which fills it from the middle. */
internal fun Modifier.backdrop(ground: Color, backdrop: Backdrop?, picture: ImageBitmap?) = drawBehind {
    drawRect(ground)
    when (backdrop) {
        is Backdrop.Colors -> drawRect(Brush.linearGradient(listOf(backdrop.from, backdrop.to), Offset.Zero, Offset(size.width, size.height)))
        Backdrop.Picture -> if (picture != null) {
            val scale = max(size.width / picture.width, size.height / picture.height)
            val part = IntSize((size.width / scale).roundToInt().coerceAtMost(picture.width), (size.height / scale).roundToInt().coerceAtMost(picture.height))
            val from = IntOffset((picture.width - part.width) / 2, (picture.height - part.height) / 2)
            drawImage(picture, from, part, IntOffset.Zero, IntSize(size.width.roundToInt(), size.height.roundToInt()))
            drawRect(Color.Black.copy(alpha = Prefs.cover / 100f))
        }
        null -> {}
    }
}
