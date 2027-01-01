package io.github.umutkocak.copyard.core

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import io.github.umutkocak.copyard.R

/** The kinds one can filter by, with their numbers in `model.rs`. */
enum class Kinds(val number: Int, @StringRes val label: Int, @DrawableRes val icon: Int) {
    Texts(0, R.string.kind_texts, R.drawable.ic_text),
    Links(1, R.string.kind_links, R.drawable.ic_link),
    Pictures(6, R.string.kind_pictures, R.drawable.ic_image),
    Codes(5, R.string.code, R.drawable.ic_code),
    Colors(4, R.string.kind_colors, R.drawable.ic_palette),
}
