package io.github.umutkocak.copyard.ui

import androidx.annotation.DrawableRes
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
fun Symbol(@DrawableRes icon: Int, modifier: Modifier = Modifier, tint: Color = LocalPalette.current.ink2, size: Dp = 20.dp, label: String? = null) {
    Icon(painterResource(icon), label, modifier.size(size), tint)
}

@Composable
fun Words(
    text: String,
    modifier: Modifier = Modifier,
    style: TextStyle = Type.body,
    color: Color = LocalPalette.current.ink,
    lines: Int = Int.MAX_VALUE,
) {
    val letters = if (style.fontFamily === Inter) LocalLetters.current else style.fontFamily
    // The letters of the keyboard do not come as thick as those of a title, and there titles are only large.
    val weight = if (letters === GoogleSans && (style.fontWeight ?: FontWeight.Normal) > FontWeight.Medium) FontWeight.Normal else null
    Text(text, modifier, color, fontFamily = letters, fontWeight = weight, style = style, maxLines = lines, overflow = TextOverflow.Ellipsis)
}

/** A control gives way a little under the finger. */
fun Modifier.pressable(
    isEnabled: Boolean = true,
    label: String? = null,
    role: Role = Role.Button,
    onClick: () -> Unit,
): Modifier = composed {
    val touches = remember { MutableInteractionSource() }
    val isPressed by touches.collectIsPressedAsState()
    val scale by animateFloatAsState(if (isPressed) 0.965f else 1f, label = "press")
    graphicsLayer {
        scaleX = scale
        scaleY = scale
    }.clickable(touches, null, isEnabled, label, role, onClick)
}

/** A round button that floats over the ground, such as the ones at the top. */
@Composable
fun RoundButton(@DrawableRes icon: Int, label: String, modifier: Modifier = Modifier, tint: Color = LocalPalette.current.ink, onClick: () -> Unit) {
    val palette = LocalPalette.current
    Box(
        modifier
            .size(44.dp)
            .pressable(onClick = onClick)
            .background(palette.sheet, CircleShape)
            .border(0.5.dp, palette.line, CircleShape),
        Alignment.Center,
    ) {
        Symbol(icon, tint = tint, size = 21.dp, label = label)
    }
}

/** An icon without anything around it. Its touch area is larger than what one sees. */
@Composable
fun QuietButton(@DrawableRes icon: Int, label: String, modifier: Modifier = Modifier, tint: Color = LocalPalette.current.ink2, size: Dp = 20.dp, area: Dp = 44.dp, onClick: () -> Unit) {
    Box(
        modifier.size(area).clip(CircleShape).clickable(
            remember { MutableInteractionSource() },
            ripple(),
            role = Role.Button,
            onClick = onClick,
        ),
        Alignment.Center,
    ) {
        Symbol(icon, tint = tint, size = size, label = label)
    }
}

@Composable
fun FilledButton(
    text: String,
    modifier: Modifier = Modifier,
    @DrawableRes icon: Int? = null,
    isMain: Boolean = true,
    isEnabled: Boolean = true,
    color: Color? = null,
    onClick: () -> Unit,
) {
    val palette = LocalPalette.current
    val ink = if (isMain) palette.onAccent else color ?: palette.ink
    Row(
        modifier
            .defaultMinSize(minHeight = 48.dp)
            .pressable(isEnabled, onClick = onClick)
            .graphicsLayer { alpha = if (isEnabled) 1f else 0.45f }
            .background(if (isMain) color ?: palette.accent else palette.field, RoundedCornerShape(15.dp))
            .padding(horizontal = 18.dp),
        Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        Alignment.CenterVertically,
    ) {
        if (icon != null) Symbol(icon, tint = ink)
        Words(text, style = Type.label, color = ink, lines = 1)
    }
}

/** A part of the history one can choose: a wash of its color, stronger when it is chosen. */
@Composable
fun Chip(
    text: String,
    isChosen: Boolean,
    modifier: Modifier = Modifier,
    @DrawableRes icon: Int? = null,
    color: Color? = null,
    height: Dp = 38.dp,
    onClick: () -> Unit,
) {
    val palette = LocalPalette.current
    val tone = color ?: palette.accentInk
    val ground = when {
        isChosen -> tone.copy(alpha = if (palette.isDark) 0.30f else 0.20f)
        color != null -> tone.copy(alpha = if (palette.isDark) 0.13f else 0.09f)
        else -> palette.sheet.copy(alpha = 0.65f)
    }
    Row(
        modifier
            .height(height)
            .semantics { selected = isChosen }
            .pressable(role = Role.Tab, onClick = onClick)
            .background(ground.compositeOver(palette.ground), CircleShape)
            .border(if (isChosen) 1.dp else 0.5.dp, if (isChosen) tone.copy(alpha = 0.55f) else tone.copy(alpha = 0.22f), CircleShape)
            .padding(start = if (icon != null) 11.dp else 14.dp, end = 14.dp),
        Arrangement.spacedBy(6.dp),
        Alignment.CenterVertically,
    ) {
        if (icon != null) Symbol(icon, tint = if (color != null || isChosen) tone else palette.ink2, size = 17.dp)
        Words(text, style = Type.label, lines = 1)
    }
}

/** A few words with a wash of color, such as the number of a pull request. */
@Composable
fun Badge(text: String, color: Color, modifier: Modifier = Modifier, style: TextStyle = Type.small) {
    Words(
        text,
        modifier.background(color.copy(alpha = 0.14f), RoundedCornerShape(6.dp)).padding(horizontal = 6.dp, vertical = 2.dp),
        style,
        color,
        lines = 1,
    )
}

/** One line of a list of settings. */
@Composable
fun Line(
    title: String,
    modifier: Modifier = Modifier,
    help: String? = null,
    @DrawableRes icon: Int? = null,
    tint: Color? = null,
    onClick: (() -> Unit)? = null,
    control: @Composable RowScope.() -> Unit = {},
) {
    val palette = LocalPalette.current
    Row(
        modifier
            .clip(RoundedCornerShape(6.dp))
            .background(palette.sheet)
            .then(if (onClick != null) Modifier.clickable(role = Role.Button, onClick = onClick) else Modifier)
            .defaultMinSize(minHeight = 70.dp)
            .padding(horizontal = 20.dp, vertical = 12.dp),
        Arrangement.spacedBy(20.dp),
        Alignment.CenterVertically,
    ) {
        if (icon != null) Symbol(icon, tint = tint ?: palette.ink2, size = 24.dp)
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Words(title, style = Type.body.copy(fontSize = 16.sp, lineHeight = 21.sp))
            if (help != null) Words(help, style = Type.small.copy(fontSize = 13.sp, lineHeight = 17.5.sp), color = palette.ink3)
        }
        control()
    }
}

/** The square at the start of a line. */
@Composable
fun Tile(@DrawableRes icon: Int, tint: Color, modifier: Modifier = Modifier, size: Dp = 36.dp) {
    Box(modifier.size(size).background(tint.copy(alpha = 0.12f), RoundedCornerShape(size / 3.6f)), Alignment.Center) {
        Symbol(icon, tint = tint, size = size * 0.53f)
    }
}
