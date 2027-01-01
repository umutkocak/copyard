package io.github.umutkocak.copyard.core

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit

/** What only concerns the look and the habits on this phone. The rest is in the core. */
object Prefs {
    enum class Look { System, Light, Dark }

    enum class Size { Low, Normal, High }

    private lateinit var store: SharedPreferences

    /** When the clip was copied that was taken from the clipboard last. */
    var lastCopy: Long
        get() = store.getLong("last_copy", 0)
        set(value) = store.edit { putLong("last_copy", value) }

    /** The keyboard that was chosen before the one of Copyard. */
    var usualKeyboard: String?
        get() = store.getString("usual_keyboard", null)
        set(value) = store.edit { putString("usual_keyboard", value) }

    /** Copyard is the keyboard of this phone, and not only asked for a clip. */
    var stays: Boolean
        get() = store.getBoolean("stays", false)
        set(value) = store.edit { putBoolean("stays", value) }

    /** The emojis that were picked last, the newest first. */
    val recentEmojis: List<String> get() = store.getString("emojis", null).orEmpty().split(' ').filter(String::isNotEmpty)

    /** The tone of skin that was picked last, from 1 to 5. 0 is the yellow one. */
    var tone by mutableIntStateOf(0)
        private set

    /** Takes in what was copied elsewhere whenever Copyard opens. */
    var takesIn by mutableStateOf(true)
        private set

    /** A tap on a card copies it instead of opening it. */
    var tapCopies by mutableStateOf(false)
        private set

    var look by mutableStateOf(Look.System)
        private set

    /** The keyboard gives way to the one before it once a clip is in the field. */
    var goesBack by mutableStateOf(true)
        private set

    /** The clips are covered until the owner of the phone unlocks them. */
    var hasLock by mutableStateOf(false)
        private set

    /** With a stack, the keyboard goes to the next field after each part, as in a form. */
    var goesOn by mutableStateOf(true)
        private set

    /** The name of a layout of the keyboard. `null` follows the language of the phone. */
    var layout by mutableStateOf<String?>(null)
        private set

    var keySize by mutableStateOf(Size.Normal)
        private set

    /** The keyboard has a row of its own for the numbers. */
    var hasDigits by mutableStateOf(false)
        private set

    /** The phone answers each key with a short tremble. */
    var vibrates by mutableStateOf(true)
        private set

    /** Offers words and clips that fit what is being typed. */
    var offersWords by mutableStateOf(true)
        private set

    /** The user has seen how clips get here. */
    var isWelcomed by mutableStateOf(false)
        private set

    fun open(context: Context) {
        store = context.getSharedPreferences("copyard", Context.MODE_PRIVATE)
        takesIn = store.getBoolean("takes_in", true)
        tapCopies = store.getBoolean("tap_copies", false)
        goesBack = store.getBoolean("goes_back", true)
        hasLock = store.getBoolean("lock", false)
        goesOn = store.getBoolean("goes_on", true)
        layout = store.getString("layout", null)
        keySize = Size.entries.getOrElse(store.getInt("key_size", 1)) { Size.Normal }
        hasDigits = store.getBoolean("digits", false)
        vibrates = store.getBoolean("vibrates", true)
        offersWords = store.getBoolean("offers_words", true)
        tone = store.getInt("tone", 0)
        look = Look.entries.getOrElse(store.getInt("look", 0)) { Look.System }
        isWelcomed = store.getBoolean("welcomed", false)
    }

    fun changeTakesIn(on: Boolean) {
        takesIn = on
        store.edit { putBoolean("takes_in", on) }
    }

    fun changeTapCopies(on: Boolean) {
        tapCopies = on
        store.edit { putBoolean("tap_copies", on) }
    }

    fun changeGoesBack(on: Boolean) {
        goesBack = on
        store.edit { putBoolean("goes_back", on) }
    }

    fun changeLock(on: Boolean) {
        hasLock = on
        store.edit { putBoolean("lock", on) }
    }

    fun changeGoesOn(on: Boolean) {
        goesOn = on
        store.edit { putBoolean("goes_on", on) }
    }

    fun changeLayout(new: String?) {
        layout = new
        store.edit { putString("layout", new) }
    }

    fun changeKeySize(new: Size) {
        keySize = new
        store.edit { putInt("key_size", new.ordinal) }
    }

    fun changeDigits(on: Boolean) {
        hasDigits = on
        store.edit { putBoolean("digits", on) }
    }

    fun changeVibrates(on: Boolean) {
        vibrates = on
        store.edit { putBoolean("vibrates", on) }
    }

    fun changeOffersWords(on: Boolean) {
        offersWords = on
        store.edit { putBoolean("offers_words", on) }
    }

    fun changeTone(new: Int) {
        tone = new
        store.edit { putInt("tone", new) }
    }

    fun useEmoji(emoji: String) =
        store.edit { putString("emojis", (listOf(emoji) + (recentEmojis - emoji)).take(24).joinToString(" ")) }

    fun changeLook(new: Look) {
        look = new
        store.edit { putInt("look", new.ordinal) }
    }

    fun finishWelcome() {
        isWelcomed = true
        store.edit { putBoolean("welcomed", true) }
    }
}
