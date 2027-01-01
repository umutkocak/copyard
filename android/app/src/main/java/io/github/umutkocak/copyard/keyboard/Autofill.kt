package io.github.umutkocak.copyard.keyboard

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.drawable.Icon
import android.os.Build
import android.util.Size
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.InlineSuggestionsRequest
import android.view.inputmethod.InlineSuggestionsResponse
import android.widget.inline.InlinePresentationSpec
import androidx.annotation.RequiresApi
import androidx.autofill.inline.UiVersions
import androidx.autofill.inline.common.ImageViewStyle
import androidx.autofill.inline.common.TextViewStyle
import androidx.autofill.inline.common.ViewStyle
import androidx.autofill.inline.v1.InlineSuggestionUi
import androidx.compose.ui.graphics.toArgb
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.ui.Palette
import kotlin.math.roundToInt

/**
 * What a password manager or Android itself has for a field, such as a user name or the code out of a message. It
 * stands over the letters. The keyboard only makes room for it: who made it draws it, and nobody else can read it.
 */
internal object Autofill {
    private const val MOST = 6

    /** In dp. */
    const val HEIGHT = 36

    /** How the suggestions should look, and how large they may be. */
    @RequiresApi(Build.VERSION_CODES.R)
    @SuppressLint("RestrictedApi")
    fun request(context: Context, palette: Palette): InlineSuggestionsRequest {
        fun px(dp: Int) = (dp * context.resources.displayMetrics.density).roundToInt()
        val ground = Icon.createWithResource(context, R.drawable.autofill_ground).setTint(palette.key.copy(alpha = 1f).toArgb())
        val text = TextViewStyle.Builder().setTextColor(palette.ink.toArgb()).setTextSize(14f).build()
        val small = TextViewStyle.Builder().setTextColor(palette.ink2.toArgb()).setTextSize(12f).build()
        val image = ImageViewStyle.Builder().setMaxWidth(px(20)).setMaxHeight(px(20)).build()
        val style = InlineSuggestionUi.newStyleBuilder()
            .setSingleIconChipStyle(ViewStyle.Builder().setBackground(ground).setPadding(px(8), 0, px(8), 0).build())
            .setChipStyle(ViewStyle.Builder().setBackground(ground).setPadding(px(12), 0, px(12), 0).build())
            .setTitleStyle(text).setSubtitleStyle(small).setStartIconStyle(image).setEndIconStyle(image)
            .build()
        val styles = UiVersions.newStylesBuilder().addStyle(style).build()
        val spec = InlinePresentationSpec.Builder(Size(px(40), px(HEIGHT)), Size(px(280), px(HEIGHT))).setStyle(styles).build()
        return InlineSuggestionsRequest.Builder(listOf(spec)).setMaxSuggestionCount(MOST).build()
    }

    /** Turns the answer into views, one after the other. `onView` gets each as soon as it is there. */
    @RequiresApi(Build.VERSION_CODES.R)
    fun show(context: Context, response: InlineSuggestionsResponse, onView: (View) -> Unit) {
        val height = (HEIGHT * context.resources.displayMetrics.density).roundToInt()
        response.inlineSuggestions.take(MOST).forEach { suggestion ->
            suggestion.inflate(context, Size(ViewGroup.LayoutParams.WRAP_CONTENT, height), context.mainExecutor) { view -> if (view != null) onView(view) }
        }
    }
}
