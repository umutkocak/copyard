package io.github.umutkocak.copyard.keyboard

import java.util.Locale

/** The letters of a language, row by row, the way its keyboards have them. */
enum class Layout(val title: String, val language: String, vararg val rows: String) {
    TurkishQ("Türkçe Q", "tr", "qwertyuıopğü", "asdfghjklşi", "zxcvbnmöç"),
    TurkishF("Türkçe F", "tr", "fgğıodrnhpqw", "uieaütkmlyşx", "jövcçzsb"),
    English("English", "en", "qwertyuiop", "asdfghjkl", "zxcvbnm"),
    German("Deutsch", "de", "qwertzuiopü", "asdfghjklöä", "yxcvbnm"),
    Spanish("Español", "es", "qwertyuiop", "asdfghjklñ", "zxcvbnm"),
    French("Français", "fr", "azertyuiop", "qsdfghjklm", "wxcvbn'"),
    Portuguese("Português", "pt", "qwertyuiop", "asdfghjklç", "zxcvbnm"),
    ;

    val locale: Locale get() = Locale.forLanguageTag(language)

    companion object {
        /** The chosen one, or the one of the language of the phone. */
        fun of(name: String?, locale: Locale): Layout =
            entries.firstOrNull { it.name == name } ?: entries.firstOrNull { it.language == locale.language } ?: English
    }
}

/** What a field is for. Some want other keys than a text. */
enum class Field { Text, Mail, Link, Number, Phone, Secret }

internal enum class Act { Type, Shift, Erase, Space, Enter, Signs, MoreSigns, Numbers, Letters, Emoji }

/**
 * One key. `width` is compared with the other keys of its row, and `more` is what comes up when one holds it,
 * the most likely first. `hint` is the one of them that stands in the corner. Where there are many, they come in
 * two `lines`, and the one at `first` is taken by whoever does not choose.
 */
internal data class Key(
    val act: Act,
    val width: Float = 1f,
    val text: String = "",
    val hint: String = "",
    val more: List<String> = emptyList(),
    val isRound: Boolean = false,
    val lines: Int = 1,
    val first: Int = 0,
) {
    /** It stands back, because it is not one of the letters. */
    val isQuiet get() = act != Act.Type && act != Act.Space && act != Act.Emoji && act != Act.Numbers || text in QUIET
}

private const val DIGITS = "1234567890"
private val QUIET = setOf(",", ".", "<", ">")

/** The row of numbers is a little lower than the letters, and the one for the thumbs a little higher. */
internal const val DIGITS_ROW = 0.932f
internal const val FOOT_ROW = 1.074f

/** How high the rows are, compared with one of letters. */
internal fun shares(rows: List<List<Key>>): List<Float> = rows.indices.map { at ->
    if (rows.size == 5 && at == 0) DIGITS_ROW else if (rows.size > 3 && at == rows.lastIndex) FOOT_ROW else 1f
}

private val accents = mapOf(
    'a' to "àáâäãåæāăą", 'c' to "çćč", 'd' to "ďđ", 'e' to "éèêëēėęě", 'g' to "ğ", 'i' to "ıíìîïīį", 'l' to "łľĺ", 'n' to "ñńňņ",
    'o' to "óòôöõøœōő", 'r' to "řŕ", 's' to "ßśšş", 't' to "ťþ", 'u' to "úùûüūůűų", 'y' to "ýÿ", 'z' to "žźż",
)

/** Which accents a language needs most. They come before the others. */
private val first = mapOf(
    "tr" to mapOf('a' to "â", 'i' to "î", 'u' to "û"),
    "de" to mapOf('a' to "ä", 'o' to "ö", 'u' to "ü", 's' to "ß"),
    "es" to mapOf('a' to "á", 'e' to "é", 'i' to "í", 'o' to "ó", 'u' to "úü", 'n' to "ñ"),
    "fr" to mapOf('a' to "àâæ", 'c' to "ç", 'e' to "éèêë", 'i' to "îï", 'o' to "ôœ", 'u' to "ùûü"),
    "pt" to mapOf('a' to "ãáâà", 'c' to "ç", 'e' to "éê", 'i' to "í", 'o' to "õóô", 'u' to "ú"),
)

/** As many as fit next to each other above a key. */
private const val MOST = 8

private fun accentsOf(letter: Char, language: String): List<String> =
    (first[language]?.get(letter).orEmpty() + accents[letter].orEmpty()).toList().distinct().map(Char::toString)

private val signs = mapOf(
    "1" to "¹½⅓¼", "2" to "²⅔", "3" to "³¾", "4" to "⁴", "5" to "⁵", "0" to "⁰∅",
    "-" to "–—·", "+" to "±", "(" to "[{<", ")" to "]}>", "/" to "\\|", "*" to "•†★", "\"" to "“”„«»", "'" to "’‘‚‹›",
    "!" to "¡", "?" to "¿", "%" to "‰", "=" to "≠≈≤≥", "&" to "§", "_" to "~", "#" to "№",
)

/** What comes up over the full stop. The comma is under the finger. */
private const val STOPS = "&%+\"-:'@;/()#!,?"

private fun sign(text: String) = Key(Act.Type, text = text, more = signs[text].orEmpty().map(Char::toString))

private fun row(text: String) = text.map { sign(it.toString()) }

private fun currencies(language: String): Key {
    val own = when (language) {
        "tr" -> "₺"
        "de", "fr", "es" -> "€"
        else -> "$"
    }
    return Key(Act.Type, text = own, more = "₺€$£¥₹₽".map(Char::toString) - own)
}

/** The lowest row. `way` is the key on its left, which changes what the others are. */
private fun foot(way: Act, field: Field, widest: Float, language: String, isSearch: Boolean, hasEmoji: Boolean = true): List<Key> {
    val one = widest / 10
    if (isSearch) return listOf(Key(way, 1.5f * one, isRound = true), Key(Act.Space, 6.5f * one), Key(Act.Enter, 2 * one, isRound = true))
    val dot = if (field == Field.Link || field == Field.Mail) {
        val ends = listOf(".com", ".org", ".net") + if (language == "en") emptyList() else listOf(if (language == "pt") ".com.br" else if (language == "tr") ".com.tr" else ".$language")
        Key(Act.Type, one, ".", more = ends)
    } else {
        Key(Act.Type, one, ".", more = STOPS.map(Char::toString), lines = 2, first = STOPS.indexOf(','))
    }
    val comma = when (field) {
        Field.Mail -> Key(Act.Type, one, "@")
        Field.Link -> Key(Act.Type, one, "/", more = listOf(":", "?", "&", "=", "#", "-", "_"))
        else -> Key(Act.Type, one, ",")
    }
    // Among the signs, nobody looks for an emoji, but for the large numbers.
    val own = if (way == Act.Letters) Act.Numbers else Act.Emoji
    return listOf(Key(way, 1.5f * one, isRound = true), comma) + (if (hasEmoji) listOf(Key(own, one), Key(Act.Space, 4 * one)) else listOf(Key(Act.Space, 5 * one))) + listOf(dot, Key(Act.Enter, 1.5f * one, isRound = true))
}

internal fun letterPad(layout: Layout, field: Field, hasDigits: Boolean, isSearch: Boolean, hasEmoji: Boolean = true): List<List<Key>> {
    val widest = layout.rows.maxOf { it.length }.toFloat()
    val shown = layout.rows.joinToString("")
    // With twelve letters in a row, Shift gives some of its room to those beside it.
    val last = layout.rows.last().length
    val side = if (widest > 11) 1.338f else ((widest - last) / 2).coerceAtLeast(1.25f)
    val one = if (widest > 11) (widest - 2 * side) / last else 1f
    return buildList {
        if (hasDigits) add(DIGITS.map { sign(it.toString()).copy(width = widest / 10) })
        layout.rows.forEachIndexed { at, letters ->
            val keys = letters.mapIndexed { place, letter ->
                val digit = if (at == 0 && !hasDigits) DIGITS.getOrNull(place)?.toString().orEmpty() else ""
                val more = accentsOf(letter, layout.language).filter { it !in shown }
                Key(Act.Type, if (at == layout.rows.lastIndex) one else 1f, letter.toString(), hint = digit, more = (listOf(digit).filter(String::isNotEmpty) + more).take(MOST))
            }
            add(if (at == layout.rows.lastIndex) listOf(Key(Act.Shift, side)) + keys + Key(Act.Erase, side) else keys)
        }
        add(foot(Act.Signs, field, widest, layout.language, isSearch, hasEmoji))
    }
}

internal fun signPad(language: String, field: Field, isSearch: Boolean, hasEmoji: Boolean = true): List<List<Key>> = listOf(
    row(DIGITS),
    row("@#") + currencies(language) + row("_&-+()/"),
    listOf(Key(Act.MoreSigns, 1.5f)) + row("*\"':;!?") + Key(Act.Erase, 1.5f),
    foot(Act.Letters, field, 10f, language, isSearch, hasEmoji),
)

internal fun moreSignPad(language: String, field: Field, isSearch: Boolean, hasEmoji: Boolean = true): List<List<Key>> = listOf(
    row("~`|•√π÷×§∆"),
    row("£€$¢^°={}\\"),
    listOf(Key(Act.Signs, 1.5f)) + row("%©®™✓[]") + Key(Act.Erase, 1.5f),
    foot(Act.Letters, field, 10f, language, isSearch, hasEmoji).map {
        when (it.text) {
            "," -> Key(Act.Type, it.width, "<", more = listOf("≤", "«", "‹"))
            "." -> Key(Act.Type, it.width, ">", more = listOf("≥", "»", "›"))
            else -> it
        }
    },
)

/** Large numbers in a text, with the signs one calculates with. */
internal fun calculator(): List<List<Key>> {
    fun key(text: String, width: Float = 1.5f) = Key(Act.Type, width, text)
    fun line(left: String, digits: String, right: Key) = listOf(key(left, 1f)) + digits.map { key(it.toString()) } + right
    return listOf(
        line("+", "123", key("%", 1f)),
        line("-", "456", key("/", 1f)),
        line("*", "789", Key(Act.Erase)),
        listOf(Key(Act.Letters, 1f, isRound = true), key(","), key("0"), key("."), Key(Act.Enter, 1f, isRound = true)),
    )
}

/** Large keys for a field that only takes a number. */
internal fun numberPad(field: Field): List<List<Key>> {
    val isPhone = field == Field.Phone
    val minus = Key(Act.Type, text = "-", more = (if (isPhone) "()/." else "+/*()=").map(Char::toString))
    return listOf(
        "123".map { Key(Act.Type, text = it.toString()) } + minus,
        "456".map { Key(Act.Type, text = it.toString()) } + Key(Act.Space),
        "789".map { Key(Act.Type, text = it.toString()) } + Key(Act.Erase),
        if (isPhone) {
            listOf(Key(Act.Type, text = "*", more = listOf(",", ";")), Key(Act.Type, text = "0", hint = "+", more = listOf("+")), Key(Act.Type, text = "#"), Key(Act.Enter))
        } else {
            listOf(Key(Act.Type, text = ",", more = listOf(":", "/")), Key(Act.Type, text = "0"), Key(Act.Type, text = "."), Key(Act.Enter))
        },
    )
}

/** Where a key is. The places of all keys touch each other, so that no finger falls between them. */
internal class Spot(val index: Int, val key: Key, val left: Float, val top: Float, val right: Float, val bottom: Float) {
    val middle get() = (left + right) / 2

    /** How far outside of it a point is. */
    fun distance(x: Float, y: Float): Float {
        val dx = maxOf(left - x, 0f, x - right)
        val dy = maxOf(top - y, 0f, y - bottom)
        return dx * dx + dy * dy
    }
}

internal fun place(rows: List<List<Key>>, width: Float, height: Float): List<Spot> {
    val unit = width / rows.maxOf { row -> row.sumOf { it.width.toDouble() } }.toFloat()
    val shares = shares(rows)
    val high = height / shares.sum()
    var index = 0
    var top = 0f
    return rows.flatMapIndexed { at, row ->
        val (from, to) = top to top + shares[at] * high
        top = to
        var left = (width - unit * row.sumOf { it.width.toDouble() }.toFloat()) / 2
        row.map { key ->
            val right = left + key.width * unit
            Spot(index++, key, left, from, right, to).also { left = right }
        }
    }
}

/** The key that is meant. Beside a short row, that is the one at its end, and not one of the next row. */
internal fun List<Spot>.nearest(x: Float, y: Float): Spot? = minByOrNull { (if (y >= it.top && y < it.bottom) 0f else 1e9f) + it.distance(x, y) }
