package io.github.umutkocak.copyard.core

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit

/** What only concerns the look and the habits on this phone. The rest is in the core. */
object Prefs {
    enum class Look { System, Light, Dark }

    private lateinit var store: SharedPreferences

    /** When the clip was copied that was taken from the clipboard last. */
    var lastCopy: Long
        get() = store.getLong("last_copy", 0)
        set(value) = store.edit { putLong("last_copy", value) }

    /** Takes in what was copied elsewhere whenever Copyard opens. */
    var takesIn by mutableStateOf(true)
        private set

    /** A tap on a card copies it instead of opening it. */
    var tapCopies by mutableStateOf(false)
        private set

    var look by mutableStateOf(Look.System)
        private set

    /** The user has seen how clips get here. */
    var isWelcomed by mutableStateOf(false)
        private set

    fun open(context: Context) {
        store = context.getSharedPreferences("copyard", Context.MODE_PRIVATE)
        takesIn = store.getBoolean("takes_in", true)
        tapCopies = store.getBoolean("tap_copies", false)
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

    fun changeLook(new: Look) {
        look = new
        store.edit { putInt("look", new.ordinal) }
    }

    fun finishWelcome() {
        isWelcomed = true
        store.edit { putBoolean("welcomed", true) }
    }
}
