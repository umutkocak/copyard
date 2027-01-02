package io.github.umutkocak.copyard.core

import android.content.Context
import android.content.SharedPreferences
import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import io.github.umutkocak.copyard.BuildConfig
import org.json.JSONArray

/** What only concerns the look and the habits on this phone. The rest is in the core. */
object Prefs {
    enum class Look { System, Light, Dark }

    /** Where the keyboard stands. */
    enum class Stand { Full, Left, Right, Floating }

    const val ROW = 47
    val ROWS = 38..62
    val RAISES = 0..140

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

    /** Every screenshot becomes a clip. */
    var takesShots by mutableStateOf(false)
        private set

    /** When the last screenshot was made that is a clip, in seconds, and its number among the pictures. */
    var lastShot: Pair<Long, Long>
        get() = store.getLong("shot_time", 0) to store.getLong("shot_id", 0)
        set(value) = store.edit { putLong("shot_time", value.first).putLong("shot_id", value.second) }

    /** Takes in what was copied elsewhere whenever Copyard opens. */
    var takesIn by mutableStateOf(true)
        private set

    /** A tap on a card copies it instead of opening it. */
    var tapCopies by mutableStateOf(false)
        private set

    /** The clips stand below each other, each in one row, instead of on cards. */
    var showsRows by mutableStateOf(false)
        private set

    var look by mutableStateOf(Look.System)
        private set

    /** The keyboard begins with the clips instead of the letters, for those who type with another one. */
    var opensClips by mutableStateOf(false)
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

    /** How high a row of keys is, in dp. */
    var rowHeight by mutableIntStateOf(ROW)
        private set

    /** How far the keyboard is above the lower edge, in dp, for those whose thumb does not reach down there. */
    var raise by mutableIntStateOf(0)
        private set

    var stand by mutableStateOf(Stand.Full)
        private set

    /** Where the floating keyboard is, as parts of the room there is: 0 is left and on top. */
    var floatsAt by mutableStateOf(0.5f to 0.8f)
        private set

    /** The keyboard has a row of its own for the numbers. */
    var hasDigits by mutableStateOf(true)
        private set

    /** The phone answers each key with a short tremble. */
    var vibrates by mutableStateOf(true)
        private set

    /** The keyboard remembers the words the user types, to guess them better. */
    var learns by mutableStateOf(true)
        private set

    /** A word that is surely wrong is put right with the space after it. */
    var corrects by mutableStateOf(false)
        private set

    /** The languages that were chosen last for a translation. `null` follows the keyboard. */
    var translatesFrom: String?
        get() = store.getString("translate_from", null)
        private set(value) = store.edit { putString("translate_from", value) }
    var translatesTo: String?
        get() = store.getString("translate_to", null)
        private set(value) = store.edit { putString("translate_to", value) }

    /** The user has agreed that KLIPY hears what they search for. */
    var allowsGifs by mutableStateOf(false)
        private set

    /** A key for KLIPY of the user, for those who do not want to share the one of Copyard. */
    var gifKey by mutableStateOf("")
        private set

    /** The GIFs or the stickers that were sent last, the newest first. */
    fun recentGifs(areStickers: Boolean): List<Gif> = runCatching {
        JSONArray(store.getString(if (areStickers) "recent_stickers" else "recent_gifs", "[]")).let { list -> (0 until list.length()).map { Gif.of(list.getJSONObject(it)) } }
    }.getOrDefault(emptyList())

    /** The order of the tools in the bar and the menu of the keyboard, by their names. */
    var tools by mutableStateOf(emptyList<String>())
        private set

    /** A finger can go over the letters of a word without being lifted. */
    var glides by mutableStateOf(true)
        private set

    /** The way of a finger that glides can be seen. */
    var showsTrail by mutableStateOf(true)
        private set

    /** A swipe from the delete key takes away whole words. */
    var swipesErase by mutableStateOf(true)
        private set

    /** A swipe over the space bar moves the cursor. */
    var swipesCursor by mutableStateOf(true)
        private set

    /** There is a key for the emojis beside the space bar. */
    var hasEmojiKey by mutableStateOf(true)
        private set

    /** How large the letters on the keys are, in percent. */
    var letterSize by mutableIntStateOf(100)
        private set

    /** Each key makes a sound. */
    var sounds by mutableStateOf(false)
        private set

    /** The letter is shown above the finger. */
    var hasBubble by mutableStateOf(true)
        private set

    /** A sentence begins with a large letter by itself. */
    var raisesLetters by mutableStateOf(true)
        private set

    /** Two spaces make a full stop. */
    var makesStops by mutableStateOf(true)
        private set

    /** The keys have a ground of their own. Without it, there are only letters. */
    var hasBorders by mutableStateOf(true)
        private set

    /** An emoji that fits the word is on offer with the words. */
    var offersEmojis by mutableStateOf(true)
        private set

    /** How long a key has to be held for the signs behind it, in milliseconds. */
    var holdAfter by mutableIntStateOf(330)
        private set

    /** A language whose words are known, too, besides the one of the letters. */
    var secondLanguage by mutableStateOf<String?>(null)
        private set

    /** The colors of the phone, where it has some. */
    val usualTheme = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) "dynamic" else "auto"

    /** The colors of the keyboard, by the name in `Themes.kt`. */
    var theme by mutableStateOf(usualTheme)
        private set

    /** How much of a picture behind the keys is covered, from 0 to 100. */
    var cover by mutableIntStateOf(35)
        private set

    /** Offers words and clips that fit what is being typed. */
    var offersWords by mutableStateOf(true)
        private set

    /** The user has seen how clips get here. */
    var isWelcomed by mutableStateOf(false)
        private set

    /**
     * How the keys look and feel. There is a copy of these in the place that can be read before the phone is unlocked for
     * the first time. None of them says anything about what somebody types or copies.
     */
    private val early = setOf(
        "layout", "row", "lift", "side", "float_x", "float_y", "number_row", "vibrates", "sounds", "swipe_erase", "swipe_cursor",
        "letter_size", "bubble", "auto_caps", "key_borders", "hold_after", "colors",
    )
    private lateinit var earlyStore: SharedPreferences
    private val copier = SharedPreferences.OnSharedPreferenceChangeListener { from, key -> if (key in early) copyEarly(from, setOf(key!!)) }

    private fun copyEarly(from: SharedPreferences, keys: Set<String>) = earlyStore.edit {
        val all = from.all
        for (key in keys) when (val value = all[key]) {
            is Boolean -> putBoolean(key, value)
            is Int -> putInt(key, value)
            is Float -> putFloat(key, value)
            is String -> putString(key, value)
            else -> remove(key)
        }
    }

    private fun earlyStore(context: Context) = context.createDeviceProtectedStorageContext().getSharedPreferences("keys", Context.MODE_PRIVATE)

    /** Before the first unlock. */
    fun openEarly(context: Context) {
        read(earlyStore(context))
        // The picture cannot be read yet.
        if (theme == "picture") theme = usualTheme
    }

    fun open(context: Context) {
        read(context.getSharedPreferences("copyard", Context.MODE_PRIVATE))
        // A trial build hands its key over, so that it is still there after the next update.
        if (gifKey.isEmpty() && BuildConfig.GIF_KEY.isNotEmpty()) changeGifKey(BuildConfig.GIF_KEY)
        earlyStore = earlyStore(context)
        copyEarly(store, early)
        store.registerOnSharedPreferenceChangeListener(copier)
    }

    private fun read(from: SharedPreferences) {
        store = from
        takesShots = store.getBoolean("takes_shots", false)
        takesIn = store.getBoolean("takes_in", true)
        tapCopies = store.getBoolean("tap_copies", false)
        showsRows = store.getBoolean("rows", false)
        opensClips = store.getBoolean("opens_clips", false)
        goesBack = store.getBoolean("goes_back", true)
        hasLock = store.getBoolean("lock", false)
        goesOn = store.getBoolean("goes_on", true)
        layout = store.getString("layout", null)
        rowHeight = store.getInt("row", ROW).coerceIn(ROWS)
        raise = store.getInt("lift", 0).coerceIn(RAISES)
        stand = Stand.entries.getOrElse(store.getInt("side", 0)) { Stand.Full }
        floatsAt = store.getFloat("float_x", 0.5f) to store.getFloat("float_y", 0.8f)
        hasDigits = store.getBoolean("number_row", true)
        vibrates = store.getBoolean("vibrates", true)
        learns = store.getBoolean("learns", true)
        corrects = store.getBoolean("corrects", false)
        allowsGifs = store.getBoolean("gifs", false)
        gifKey = store.getString("gif_key", null).orEmpty()
        tools = store.getString("tools", null).orEmpty().split(' ').filter(String::isNotEmpty)
        glides = store.getBoolean("glides", true)
        sounds = store.getBoolean("sounds", false)
        showsTrail = store.getBoolean("trail", true)
        swipesErase = store.getBoolean("swipe_erase", true)
        swipesCursor = store.getBoolean("swipe_cursor", true)
        hasEmojiKey = store.getBoolean("emoji_key", true)
        letterSize = store.getInt("letter_size", 100)
        hasBubble = store.getBoolean("bubble", true)
        raisesLetters = store.getBoolean("auto_caps", true)
        makesStops = store.getBoolean("double_space", true)
        hasBorders = store.getBoolean("key_borders", true)
        offersEmojis = store.getBoolean("offers_emojis", true)
        holdAfter = store.getInt("hold_after", 330)
        secondLanguage = store.getString("second_language", null)
        theme = store.getString("colors", null) ?: usualTheme
        cover = store.getInt("cover", 35)
        offersWords = store.getBoolean("offers_words", true)
        tone = store.getInt("tone", 0)
        look = Look.entries.getOrElse(store.getInt("look", 0)) { Look.System }
        isWelcomed = store.getBoolean("welcomed", false)
    }

    fun changeTakesIn(on: Boolean) {
        takesIn = on
        store.edit { putBoolean("takes_in", on) }
    }

    fun changeTakesShots(on: Boolean) {
        takesShots = on
        store.edit { putBoolean("takes_shots", on) }
    }

    fun changeShowsRows(on: Boolean) {
        showsRows = on
        store.edit { putBoolean("rows", on) }
    }

    fun changeTapCopies(on: Boolean) {
        tapCopies = on
        store.edit { putBoolean("tap_copies", on) }
    }

    fun changeOpensClips(on: Boolean) {
        opensClips = on
        store.edit { putBoolean("opens_clips", on) }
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

    fun changeRowHeight(new: Int) {
        rowHeight = new.coerceIn(ROWS)
        store.edit { putInt("row", rowHeight) }
    }

    fun changeRaise(new: Int) {
        raise = new.coerceIn(RAISES)
        store.edit { putInt("lift", raise) }
    }

    fun changeStand(new: Stand) {
        stand = new
        store.edit { putInt("side", new.ordinal) }
    }

    fun changeFloatsAt(x: Float, y: Float) {
        floatsAt = x.coerceIn(0f, 1f) to y.coerceIn(0f, 1f)
        store.edit { putFloat("float_x", floatsAt.first).putFloat("float_y", floatsAt.second) }
    }

    fun changeDigits(on: Boolean) {
        hasDigits = on
        store.edit { putBoolean("number_row", on) }
    }

    fun changeVibrates(on: Boolean) {
        vibrates = on
        store.edit { putBoolean("vibrates", on) }
    }

    fun changeLearns(on: Boolean) {
        learns = on
        store.edit { putBoolean("learns", on) }
    }

    fun changeCorrects(on: Boolean) {
        corrects = on
        store.edit { putBoolean("corrects", on) }
    }

    fun changeTranslates(from: String, to: String) {
        translatesFrom = from
        translatesTo = to
    }

    fun changeAllowsGifs(on: Boolean) {
        allowsGifs = on
        store.edit { putBoolean("gifs", on) }
    }

    fun changeGifKey(new: String) {
        gifKey = new.filter(Char::isLetterOrDigit)
        store.edit { putString("gif_key", gifKey) }
    }

    fun useGif(gif: Gif, isSticker: Boolean) {
        val all = listOf(gif) + recentGifs(isSticker).filter { it.slug != gif.slug }
        store.edit { putString(if (isSticker) "recent_stickers" else "recent_gifs", JSONArray(all.take(30).map(Gif::toJson)).toString()) }
    }

    fun changeTools(new: List<String>) {
        tools = new
        store.edit { putString("tools", new.joinToString(" ")) }
    }

    fun changeGlides(on: Boolean) {
        glides = on
        store.edit { putBoolean("glides", on) }
    }

    fun changeShowsTrail(on: Boolean) {
        showsTrail = on
        store.edit { putBoolean("trail", on) }
    }

    fun changeSwipesErase(on: Boolean) {
        swipesErase = on
        store.edit { putBoolean("swipe_erase", on) }
    }

    fun changeSwipesCursor(on: Boolean) {
        swipesCursor = on
        store.edit { putBoolean("swipe_cursor", on) }
    }

    fun changeHasEmojiKey(on: Boolean) {
        hasEmojiKey = on
        store.edit { putBoolean("emoji_key", on) }
    }

    fun changeLetterSize(new: Int) {
        letterSize = new
        store.edit { putInt("letter_size", new) }
    }

    fun changeSounds(on: Boolean) {
        sounds = on
        store.edit { putBoolean("sounds", on) }
    }

    fun changeHasBubble(on: Boolean) {
        hasBubble = on
        store.edit { putBoolean("bubble", on) }
    }

    fun changeRaisesLetters(on: Boolean) {
        raisesLetters = on
        store.edit { putBoolean("auto_caps", on) }
    }

    fun changeMakesStops(on: Boolean) {
        makesStops = on
        store.edit { putBoolean("double_space", on) }
    }

    fun changeHasBorders(on: Boolean) {
        hasBorders = on
        store.edit { putBoolean("key_borders", on) }
    }

    fun changeOffersEmojis(on: Boolean) {
        offersEmojis = on
        store.edit { putBoolean("offers_emojis", on) }
    }

    fun changeHoldAfter(new: Int) {
        holdAfter = new
        store.edit { putInt("hold_after", new) }
    }

    fun changeSecondLanguage(new: String?) {
        secondLanguage = new
        store.edit { putString("second_language", new) }
    }

    fun changeTheme(new: String) {
        theme = new
        store.edit { putString("colors", new) }
    }

    fun changeCover(new: Int) {
        cover = new
        store.edit { putInt("cover", new) }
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
