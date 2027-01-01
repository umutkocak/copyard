package io.github.umutkocak.copyard.keyboard

import java.text.BreakIterator

/** The text around the cursor, as it was when the finger came down. `at` is the place of the cursor in the field. */
class Around(before: String, after: String, private val at: Int) {
    private val text = before + after
    private val middle = before.length

    /** Where a cursor can stand: between two signs one sees, never inside of an emoji. */
    private val stops: List<Int> = buildList {
        val signs = BreakIterator.getCharacterInstance()
        signs.setText(text)
        var stop = signs.first()
        while (stop != BreakIterator.DONE) {
            add(stop)
            stop = signs.next()
        }
    }
    private val here = stops.indexOfLast { it <= middle }.coerceAtLeast(0)

    /** The place some signs further to the right, or to the left. */
    fun step(signs: Int): Int = at - middle + stops[(here + signs).coerceIn(stops.indices)]

    /** Where the last words before the cursor begin. */
    fun back(words: Int): Int {
        var place = middle
        repeat(words) {
            while (place > 0 && !text[place - 1].isPartOfWord()) place--
            while (place > 0 && text[place - 1].isPartOfWord()) place--
        }
        return at - middle + place
    }
}

private fun Char.isPartOfWord() = !isWhitespace() && this !in ".,;:!?()[]{}\"/\\"

/** What somebody writes at the end of a text, as long as it can still become something longer. */
internal fun lastWord(before: String): String = before.takeLastWhile { it.isLetter() || it == '\'' || it == '’' }.trimStart('\'', '’')

/** The same, but with everything that belongs to an address. */
internal fun lastToken(before: String): String = before.takeLastWhile { !it.isWhitespace() }
