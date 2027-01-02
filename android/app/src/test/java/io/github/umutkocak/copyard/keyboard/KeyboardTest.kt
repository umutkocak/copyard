package io.github.umutkocak.copyard.keyboard

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Locale

class KeyboardTest {
    private fun pads(): List<List<List<Key>>> = buildList {
        for (layout in Layout.entries) {
            for (field in Field.entries) {
                for (isSearch in listOf(false, true)) {
                    add(letterPad(layout, field, hasDigits = false, isSearch))
                    add(letterPad(layout, field, hasDigits = true, isSearch))
                    add(signPad(layout.language, field, isSearch))
                    add(moreSignPad(layout.language, field, isSearch))
                }
            }
        }
        add(numberPad(Field.Number))
        add(numberPad(Field.Phone))
        add(calculator())
    }

    @Test
    fun everyLayoutHasAllLettersOnce() {
        for (layout in Layout.entries) {
            val letters = layout.rows.joinToString("")
            assertEquals(layout.name, letters.length, letters.toSet().size)
            assertTrue(layout.name, ('a'..'z').all { it in letters })
            val missing = mapOf("tr" to "çğıöşü", "de" to "äöü", "es" to "ñ", "pt" to "ç")[layout.language].orEmpty().filter { it !in letters }
            assertEquals(layout.name, "", missing)
        }
    }

    @Test
    fun aGermanKeyboardWritesItsSharpS() {
        val keys = letterPad(Layout.German, Field.Text, hasDigits = false, isSearch = false).flatten()
        assertEquals("ß", keys.first { it.text == "s" }.more.first())
        assertEquals("ẞ", large("ß", Locale.GERMAN))
    }

    @Test
    fun largeLettersFollowTheLanguage() {
        assertEquals("İ", large("i", Layout.TurkishQ.locale))
        assertEquals("I", large("ı", Layout.TurkishQ.locale))
        assertEquals("I", large("i", Layout.English.locale))
        assertEquals(".com", large(".com", Layout.English.locale))
    }

    @Test
    fun aHeldLetterOffersNothingTwice() {
        for (key in pads().flatten().flatten()) {
            assertEquals(key.text, key.more.size, key.more.toSet().size)
            assertFalse(key.text, key.text in key.more)
            assertTrue(key.text, key.more.size <= 8 * key.lines)
            assertTrue(key.text, key.more.isEmpty() || key.first in key.more.indices)
        }
    }

    @Test
    fun everyPointBelongsToAKey() {
        for (rows in pads()) {
            val spots = place(rows, 1080f, 600f)
            assertEquals(rows.sumOf { it.size }, spots.size)
            assertTrue(spots.all { it.left >= -0.5f && it.right <= 1080.5f && it.right > it.left })
            // The widest row reaches from one side to the other.
            assertEquals(1080f, rows.indices.maxOf { at -> rows[at].map { key -> spots.first { it.key === key } }.let { row -> row.last().right - row.first().left } }, 1f)
            // The rows lie on each other without a gap.
            assertEquals(600f, spots.last().bottom, 0.5f)
            for (spot in spots) assertEquals(spot.index, spots.nearest(spot.middle, (spot.top + spot.bottom) / 2)?.index)
        }
    }

    @Test
    fun besideAShortRowTheNextKeyIsMeant() {
        val spots = place(letterPad(Layout.English, Field.Text, hasDigits = false, isSearch = false), 1000f, 400f)
        assertEquals("a", spots.nearest(3f, 150f)?.key?.text)
        assertEquals("a", spots.nearest(3f, 190f)?.key?.text)
        assertEquals("q", spots.nearest(-5f, -20f)?.key?.text)
        assertEquals("l", spots.nearest(997f, 150f)?.key?.text)
    }

    @Test
    fun aFingerChoosesAmongTwoLines() {
        val stop = letterPad(Layout.TurkishQ, Field.Text, hasDigits = true, isSearch = false).last().first { it.text == "." }
        assertEquals(",", stop.more[stop.first])
        val popup = Popup(Spot(0, stop, 0f, 0f, 1f, 1f), stop.more, stop.first, left = 100f, cell = 10f, columns = 8)
        assertEquals("?", stop.more[popup.at(178f, up = 0).chosen])
        assertEquals("'", stop.more[popup.at(165f, up = 1).chosen])
        assertEquals("&", stop.more[popup.at(0f, up = 5).chosen])
    }

    @Test
    fun theToolsKeepTheOrderOfTheUser() {
        val mine = Tool.sorted(listOf("Theme", "Clips", "WasThereOnce"))
        assertEquals(listOf(Tool.Theme, Tool.Clips), mine.take(2))
        assertEquals(Tool.sorted(emptyList()).toSet(), mine.toSet())
        val swapped = Tool.swapped(mine, Tool.Theme, Tool.Undo)
        assertEquals(Tool.Undo, swapped.first())
        assertEquals(mine.size, swapped.toSet().size)
    }

    @Test
    fun theCursorGoesSignBySign() {
        val around = Around("one two", " three", 107)
        assertEquals(106, around.step(-1))
        assertEquals(109, around.step(2))
        assertEquals(100, around.step(-50))
        assertEquals(113, around.step(50))
    }

    @Test
    fun theCursorNeverStandsInsideOfAnEmoji() {
        assertEquals(1, Around("a😀", "", 3).step(-1))
    }

    @Test
    fun shiftChangesWhatIsSelected() {
        val turkish = Locale.forLanguageTag("tr")
        assertEquals("İyi Akşamlar Istakoz", recased("iyi akşamlar ıstakoz", turkish))
        assertEquals("İYİ AKŞAMLAR ISTAKOZ", recased("İyi Akşamlar Istakoz", turkish))
        assertEquals("iyi akşamlar ıstakoz", recased("İYİ AKŞAMLAR ISTAKOZ", turkish))
        assertEquals("iyi akşamlar", recased("iYi akşamlar", turkish))
        assertEquals("Don't (Stop)", recased("don't (stop)", Locale.ENGLISH))
        assertEquals("A", recased("a", Locale.ENGLISH))
        assertEquals("a", recased("A", Locale.ENGLISH))
        assertEquals("12 + 3", recased("12 + 3", Locale.ENGLISH))
    }

    @Test
    fun wordsAreErasedWhole() {
        val around = Around("Dear Ms. Smith, hello", "", 21)
        assertEquals(21, around.back(0))
        assertEquals(16, around.back(1))
        assertEquals(9, around.back(2))
        assertEquals(5, around.back(3))
        assertEquals(0, around.back(9))
    }

    @Test
    fun whatIsBeingTypedIsFound() {
        assertEquals("çalış", lastWord("bugün çalış"))
        assertEquals("don't", lastWord("I don't"))
        assertEquals("", lastWord("done "))
    }
}
