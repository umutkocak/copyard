package io.github.umutkocak.copyard.keyboard

import android.content.Context
import android.view.textservice.SentenceSuggestionsInfo
import android.view.textservice.SpellCheckerSession
import android.view.textservice.SuggestionsInfo
import android.view.textservice.TextInfo
import android.view.textservice.TextServicesManager
import androidx.core.content.getSystemService
import java.text.Normalizer
import java.util.Locale

/**
 * A spell checker guesses wildly at a name it does not know. Only what goes on with the letters that were
 * typed, or differs from them in a letter or two, is worth a look.
 */
internal fun isLike(typed: String, word: String): Boolean {
    val (from, to) = listOf(typed, word).map { text -> Normalizer.normalize(text.lowercase(Locale.ROOT), Normalizer.Form.NFD).filter(Char::isLetterOrDigit).replace('ı', 'i') }
    if (from.isEmpty() || to.isEmpty()) return false
    return to.startsWith(from) || distance(from, to) <= if (from.length < 6) 1 else 2
}

/** How many letters have to be changed, added or left out. Two that changed places count as one. */
private fun distance(from: String, to: String): Int {
    var older = IntArray(to.length + 1)
    var last = IntArray(to.length + 1) { it }
    for (i in 1..from.length) {
        val now = IntArray(to.length + 1)
        now[0] = i
        for (j in 1..to.length) {
            now[j] = minOf(last[j] + 1, now[j - 1] + 1, last[j - 1] + if (from[i - 1] == to[j - 1]) 0 else 1)
            if (i > 1 && j > 1 && from[i - 1] == to[j - 2] && from[i - 2] == to[j - 1]) now[j] = minOf(now[j], older[j - 2] + 1)
        }
        older = last
        last = now
    }
    return last[to.length]
}

/** Asks the spell checker of the phone for words. Without one, or without the language, there are none. */
internal class Speller(private val context: Context, private val onWords: (String, List<String>) -> Unit) : SpellCheckerSession.SpellCheckerSessionListener {
    private var session: SpellCheckerSession? = null
    private var locale: Locale? = null
    private var asked = ""

    fun ask(word: String, language: Locale) {
        if (locale != language) {
            close()
            locale = language
            session = runCatching { context.getSystemService<TextServicesManager>()?.newSpellCheckerSession(null, language, this, false) }.getOrNull()
        }
        asked = word
        session?.getSentenceSuggestions(arrayOf(TextInfo(word)), 4)
    }

    fun close() {
        session?.close()
        session = null
        locale = null
    }

    override fun onGetSentenceSuggestions(results: Array<out SentenceSuggestionsInfo?>?) {
        val words = results.orEmpty().filterNotNull().flatMap { sentence ->
            (0 until sentence.suggestionsCount).flatMap { at ->
                val info = sentence.getSuggestionsInfoAt(at)
                (0 until info.suggestionsCount).map(info::getSuggestionAt)
            }
        }
        onWords(asked, words.filter { it != asked && isLike(asked, it) }.distinct().take(3))
    }

    @Deprecated("Android asks for it, but only calls the one above.")
    override fun onGetSuggestions(results: Array<out SuggestionsInfo?>?) = Unit
}
