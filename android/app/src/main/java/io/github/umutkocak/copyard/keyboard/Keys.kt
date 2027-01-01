package io.github.umutkocak.copyard.keyboard

import java.util.Locale

/** The letters of a language, row by row, the way its keyboards have them. */
internal fun letters(locale: Locale): List<String> = when (locale.language) {
    "tr" -> listOf("qwertyuıopğü", "asdfghjklşi", "zxcvbnmöç")
    "de" -> listOf("qwertzuiopü", "asdfghjklöä", "yxcvbnmß")
    "fr" -> listOf("azertyuiop", "qsdfghjklm", "wxcvbnéèà")
    "es" -> listOf("qwertyuiop", "asdfghjklñ", "zxcvbnmáé")
    "pt" -> listOf("qwertyuiop", "asdfghjklç", "zxcvbnmãé")
    else -> listOf("qwertyuiop", "asdfghjkl", "zxcvbnm")
}

internal val numbers = listOf("1234567890", "@#₺$€&-+()", "*\"':;!?/%")
