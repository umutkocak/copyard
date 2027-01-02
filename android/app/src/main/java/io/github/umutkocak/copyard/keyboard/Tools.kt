package io.github.umutkocak.copyard.keyboard

import android.content.Intent
import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Gifs as GifSource
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Prefs.Stand

/**
 * What the keyboard can do besides typing. The first ones stand in the bar over the letters and the others in the
 * menu, until the user puts them in another order. `size` is the one in the bar, and `opens` says that there is more
 * behind it.
 */
internal enum class Tool(@DrawableRes val icon: Int, @StringRes val title: Int, val size: Dp, val opens: Boolean = false) {
    Clips(R.drawable.kb_clipboard, R.string.clips, 21.6.dp, true),
    Gifs(R.drawable.kb_gif, R.string.gif, 36.dp, true),
    Translate(R.drawable.kb_translate, R.string.translate, 21.4.dp, true),
    Settings(R.drawable.kb_settings, R.string.settings, 22.dp, true),
    Stickers(R.drawable.kb_sticker, R.string.sticker, 23.dp, true),
    Emojis(R.drawable.kb_emoji, R.string.emoji, 23.dp, true),
    Theme(R.drawable.kb_theme, R.string.theme, 23.dp, true),
    Edit(R.drawable.kb_edit, R.string.edit_text, 23.dp, true),
    Resize(R.drawable.kb_resize, R.string.resize, 23.dp),
    OneHand(R.drawable.kb_one_hand, R.string.one_hand, 23.dp),
    Float(R.drawable.kb_float, R.string.floating, 23.dp),
    Share(R.drawable.kb_share, R.string.share_app, 23.dp),
    Undo(R.drawable.kb_undo, R.string.undo, 23.dp),
    Digits(R.drawable.kb_digits, R.string.digits, 23.dp),
    ;

    /** It can be on or off, and is on. */
    val isOn
        get() = when (this) {
            OneHand -> Prefs.stand == Stand.Left || Prefs.stand == Stand.Right
            Float -> Prefs.stand == Stand.Floating
            Digits -> Prefs.hasDigits
            else -> false
        }

    companion object {
        /** So many are in the bar. */
        const val IN_BAR = 4

        /** All of them in the order of the user. What is new comes last. */
        fun sorted(names: List<String>): List<Tool> =
            (names.mapNotNull { name -> entries.firstOrNull { it.name == name } } + entries).distinct().filter { it != Gifs && it != Stickers || GifSource.isPossible }

        /** Both change their places. */
        fun swapped(tools: List<Tool>, one: Tool, other: Tool): List<Tool> =
            tools.map { if (it == one) other else if (it == other) one else it }
    }
}

internal fun ClipKeyboard.use(tool: Tool) {
    when (tool) {
        Tool.Clips -> mode = Mode.Clips
        Tool.Gifs -> mode = Mode.Gifs
        Tool.Translate -> beginTranslation()
        Tool.Settings -> openSettings()
        Tool.Stickers -> mode = Mode.Stickers
        Tool.Emojis -> mode = Mode.Emoji
        Tool.Theme -> mode = Mode.Theme
        Tool.Edit -> mode = Mode.Edit
        Tool.Resize -> mode = Mode.Resize
        Tool.OneHand -> {
            Prefs.changeStand(if (tool.isOn) Stand.Full else Stand.Right)
            mode = Mode.Letters
        }
        Tool.Float -> {
            Prefs.changeStand(if (tool.isOn) Stand.Full else Stand.Floating)
            mode = Mode.Letters
        }
        Tool.Share -> {
            val text = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, "https://github.com/umutkocak/copyard")
            startActivity(Intent.createChooser(text, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
        Tool.Undo -> {
            mode = Mode.Letters
            stepBack()
        }
        Tool.Digits -> {
            Prefs.changeDigits(!Prefs.hasDigits)
            mode = Mode.Letters
        }
    }
}
