package io.github.umutkocak.copyard.keyboard

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Translation
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.text.BreakIterator

/**
 * One writes in one language, and the field gets another one at once. What is written stays here until it is
 * finished, and the translation stands in the field as if it were still being typed.
 */
@Stable
class Interpreter(private val keyboard: ClipKeyboard) : Writer {
    var from by mutableStateOf("tr")
        private set
    var to by mutableStateOf("en")
        private set
    var text by mutableStateOf("")
        private set
    private var work: Job? = null

    /** The words whose translation stands in the field. */
    private var shown = ""

    override val beginsSentence get() = text.isBlank() || text.trimEnd().last() in ".!?\n"

    /** `words` is what there is to translate already, such as a clip or what is selected. */
    fun begin(language: String, words: String) {
        from = Prefs.translatesFrom ?: language
        to = Prefs.translatesTo ?: if (from == "en") (if (language == "en") "es" else language) else "en"
        change(words)
    }

    fun change(from: String, to: String) {
        // Who chooses the same language twice means to turn them round.
        val (old, older) = this.from to this.to
        this.from = if (from == to && from == old) older else from
        this.to = if (from == to && to == older) old else to
        Prefs.changeTranslates(this.from, this.to)
        change(text)
    }

    fun turnRound() = change(to, from)

    val missing get() = listOf(from, to).filter { !Translation.isThere(keyboard, it) }

    fun change(words: String) {
        text = words
        work?.cancel()
        work = Clips.scope.launch {
            delay(140)
            translate()
        }
    }

    private suspend fun translate() {
        val (words, languages) = text to (from to to)
        if (missing.isNotEmpty()) return
        val result = if (words.isBlank()) "" else Translation.translate(keyboard, from, to, words) ?: return
        if (words != text || languages != from to to) return
        keyboard.compose(result)
        shown = if (result.isEmpty()) "" else words
    }

    /** The app has taken the text out of the field, as a messenger does with what is sent, or it is another field. */
    fun forget() {
        work?.cancel()
        text = ""
        shown = ""
    }

    val isShown get() = shown.isNotEmpty()

    /** The translation is part of the text of the field from now on. */
    fun finish(onDone: () -> Unit = {}) {
        work?.cancel()
        work = Clips.scope.launch {
            if (text.isNotBlank() && text != shown) translate()
            keyboard.settle()
            text = ""
            shown = ""
            onDone()
        }
    }

    override fun type(text: String) = change(this.text + text)

    override fun space() = change("$text ")

    override fun erase() {
        if (text.isEmpty()) return
        val signs = BreakIterator.getCharacterInstance()
        signs.setText(text)
        change(text.substring(0, signs.preceding(text.length)))
    }

    override fun around(): Around? = null

    override fun stand(from: Int, to: Int) = Unit
}
