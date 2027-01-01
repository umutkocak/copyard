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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.ui.CopyardTheme
import io.github.umutkocak.copyard.ui.Dark
import io.github.umutkocak.copyard.ui.Light
import io.github.umutkocak.copyard.ui.Palette
import io.github.umutkocak.copyard.ui.isDarkNow
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlin.math.max
import kotlin.math.roundToInt

/** What is behind the keys besides a color. */
internal sealed interface Backdrop {
    data class Colors(val from: Color, val to: Color) : Backdrop

    data object Picture : Backdrop
}

internal class Look(val palette: Palette, val backdrop: Backdrop? = null)

internal val LocalBackdrop = staticCompositionLocalOf<Backdrop?> { null }

/** The looks the keyboard can have, by the names in the preferences. */
internal object Themes {
    val basic = listOf("auto", "light", "dark", "black") + if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) listOf("dynamic") else emptyList()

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
            name == "light" -> Look(Light)
            name == "dark" -> Look(Dark)
            name == "black" -> Look(Dark.copy(ground = Color.Black, sheet = Color(0xFF17191E), key = Color(0xFF1C1F26), quietKey = Color(0xFF2B303D)))
            name == "dynamic" && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> Look(ofPhone(isDark, context))
            else -> Look(if (isDark) Dark else Light)
        }
    }

    private fun darkOf(hue: Float, strength: Float) = Dark.copy(
        ground = Color.hsl(hue, strength * 0.42f, 0.11f),
        sheet = Color.hsl(hue, strength * 0.38f, 0.17f),
        raised = Color.hsl(hue, strength * 0.38f, 0.20f),
        key = Color.hsl(hue, strength * 0.34f, 0.205f),
        quietKey = Color.hsl(hue, strength * 0.42f, 0.30f),
        accent = Color.hsl(hue, strength * 0.85f, 0.46f).forWhite(),
        accentInk = Color.hsl(hue, (strength * 1.1f).coerceAtMost(1f), 0.76f),
    )

    private fun lightOf(hue: Float, strength: Float) = Light.copy(
        ground = Color.hsl(hue, strength * 0.62f, 0.905f),
        sheet = Color.hsl(hue, strength * 0.7f, 0.98f),
        raised = Color.hsl(hue, strength * 0.7f, 0.975f),
        key = Color.hsl(hue, strength * 0.7f, 0.985f),
        quietKey = Color.hsl(hue, strength * 0.55f, 0.80f),
        accent = Color.hsl(hue, strength * 0.85f, 0.42f).forWhite(),
        accentInk = Color.hsl(hue, strength * 0.9f, 0.34f),
    )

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
            Dark.copy(ground = middle, key = Color.White.copy(alpha = 0.15f), quietKey = Color.White.copy(alpha = 0.27f), accent = Color.White.copy(alpha = 0.92f), onAccent = from, accentInk = Color.White)
        } else {
            Light.copy(ground = middle, key = Color.White.copy(alpha = 0.66f), quietKey = Color.White.copy(alpha = 0.36f), accent = Color(0xFF3A3F52), accentInk = Color(0xFF3A3F52))
        }
    }

    private fun overPicture() = Dark.copy(
        ground = Color(0xFF2A2D35), key = Color.White.copy(alpha = 0.17f), quietKey = Color.Black.copy(alpha = 0.34f), accent = Color.White.copy(alpha = 0.92f), onAccent = Color(0xFF1B1E26), accentInk = Color.White,
    )

    /** The colors Android takes from the wallpaper. */
    @androidx.annotation.RequiresApi(Build.VERSION_CODES.S)
    private fun ofPhone(isDark: Boolean, context: Context): Palette {
        val scheme = if (isDark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        return (if (isDark) Dark else Light).copy(
            ground = if (isDark) scheme.surfaceContainerLow else scheme.surfaceContainer,
            sheet = scheme.surfaceContainerHigh,
            raised = scheme.surfaceContainerHigh,
            key = if (isDark) scheme.surfaceContainerHighest else scheme.surfaceContainerLowest,
            quietKey = scheme.secondaryContainer,
            accent = scheme.primary,
            onAccent = scheme.onPrimary,
            accentInk = scheme.primary,
        )
    }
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
    val look = remember(name, isDark) { Themes.look(name, isDark, context) }
    CopyardTheme(look.palette) { CompositionLocalProvider(LocalBackdrop provides look.backdrop, content = content) }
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
