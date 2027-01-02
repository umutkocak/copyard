package io.github.umutkocak.copyard.keyboard

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.github.umutkocak.copyard.core.Prefs
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

/** Where the keys write: into the field of an app, or into the search. */
interface Writer {
    /** The next letter begins a sentence. */
    val beginsSentence: Boolean

    fun type(text: String)

    fun space()

    fun erase()

    /** What the cursor can move in, if it can. */
    fun around(): Around?

    /** Puts the cursor somewhere, or selects what is between two places. */
    fun stand(from: Int, to: Int)

    /** Changes the letters of a selected text to the next way of writing them. `false` if nothing is selected. */
    fun recase(locale: Locale): Boolean = false
}

/** Which letters are large. */
@Stable
internal class Caps {
    var isLocked by mutableStateOf(false)
        private set

    /** `null` follows the sentence, until the user wants something else for the next letter. */
    private var next by mutableStateOf<Boolean?>(null)
    private var pressedAt = 0L
    private var hasTyped = false

    fun isLarge(writer: Writer) = isLocked || (next ?: writer.beginsSentence)

    fun press(writer: Writer, now: Long) {
        val isLarge = isLarge(writer)
        val isSecond = now - pressedAt < 320
        hasTyped = false
        pressedAt = if (isLocked) 0 else now
        when {
            isLocked -> {
                isLocked = false
                next = false
            }
            isSecond -> isLocked = true
            else -> next = !isLarge
        }
    }

    /** With a letter in between, it was held like the key of a computer. */
    fun release() {
        if (hasTyped && !isLocked) next = null
    }

    fun typed(isHeld: Boolean) {
        hasTyped = true
        if (!isHeld) next = null
    }

    fun reset() {
        isLocked = false
        next = null
    }
}

/** What comes up over a key that is held, in one line or in two. */
internal data class Popup(val spot: Spot, val options: List<String>, val chosen: Int, val left: Float, val cell: Float, val columns: Int = options.size) {
    /** `up` says how many lines the finger has gone up since it was put down. */
    fun at(x: Float, up: Int): Popup {
        val line = (options.size - 1) / columns - up
        val column = ((x - left) / cell).toInt().coerceIn(0, columns - 1)
        return copy(chosen = (line.coerceAtLeast(0) * columns + column).coerceIn(options.indices))
    }
}

/** How many milliseconds one sees where a finger has glided. */
internal const val TRACE_LASTS = 900

/** Lengths in pixels of this screen. */
internal class Lengths(val cell: Float, val slip: Float, val swipe: Float, val step: Float, val word: Float, val glide: Float)

/** Where a finger that glides was, and when. The first one of a word has no line to the one before. */
internal class Trace(val x: Float, val y: Float, val at: Long, val isFirst: Boolean)

/**
 * Turns fingers into what they mean: a tap, a hold for the accents, a swipe over the space bar for the cursor,
 * and one to the left from the delete key for whole words.
 */
@Stable
internal class Fingers(private val scope: CoroutineScope, private val lengths: Lengths) {
    private class Finger(var spot: Spot, val x: Float, val y: Float) {
        val first = spot
        var wait: Job? = null

        /** It has done what it came for. What it does until it is lifted means nothing. */
        var isSpent = false
        var around: Around? = null
        var steps = 0
        var isSwipe = false
    }

    // What the keys are at the moment.
    lateinit var writer: Writer
    lateinit var caps: Caps
    lateinit var onAct: (Act, Boolean) -> Unit
    var onTap: (Boolean) -> Unit = {}

    /** Takes the way of a finger that went over the letters without being lifted. `null` when nobody reads it. */
    var onGlide: ((way: List<Float>, isOver: Boolean) -> Unit)? = null
    var holdAfter = 330L
    var locale: Locale = Locale.ROOT
    var spots: List<Spot> = emptyList()
    var width = 0f

    private val fingers = LinkedHashMap<Long, Finger>()

    /** The keys that are down, by their number. */
    val down = mutableStateListOf<Int>()
    var preview by mutableStateOf<Spot?>(null)
        private set
    var popup by mutableStateOf<Popup?>(null)
        private set
    private var held: Finger? = null

    /** The finger that glides, and its way so far, as x and y in turns. */
    private var glider: Finger? = null
    private var path = ArrayList<Float>()
    private var askedAt = 0L

    /** What of the way is still to be seen, the newest last. It goes out by itself, also when the finger is gone. */
    val trail = ArrayDeque<Trace>()
    var isTraced by mutableStateOf(false)
        private set

    fun shown(text: String): String = if (caps.isLarge(writer)) large(text, locale) else text

    private fun after(millis: Long, what: () -> Unit) = scope.launch {
        delay(millis)
        what()
    }

    fun press(id: Long, x: Float, y: Float, now: Long) {
        if (glider != null) return
        // Whoever is fast has the next finger down before the last one is up.
        fingers.values.filter { it.spot.key.act == Act.Type && !it.isSpent && it !== held }.forEach(::write)
        val spot = spots.nearest(x, y) ?: return
        val finger = Finger(spot, x, y)
        fingers[id] = finger
        down += spot.index
        onTap(false)
        when (spot.key.act) {
            Act.Type -> hold(finger)
            Act.Erase -> {
                writer.erase()
                finger.wait = scope.launch {
                    delay(380)
                    repeat(Int.MAX_VALUE) { count ->
                        writer.erase()
                        delay(if (count < 16) 52 else 26)
                    }
                }
            }
            Act.Space -> finger.wait = after(520) {
                finger.isSpent = true
                onTap(true)
                onAct(Act.Space, true)
            }
            Act.Shift -> if (!writer.recase(locale)) caps.press(writer, now)
            // The keys change at once, so that one can already aim at the next.
            Act.Signs, Act.MoreSigns, Act.Numbers, Act.Letters -> {
                finger.isSpent = true
                onAct(spot.key.act, false)
            }
            Act.Enter, Act.Emoji -> {}
        }
    }

    private fun hold(finger: Finger) {
        preview = finger.spot
        finger.wait?.cancel()
        val key = finger.spot.key
        finger.wait = if (key.more.isEmpty()) null else after(holdAfter) { open(finger) }
    }

    private fun open(finger: Finger) {
        val spot = finger.spot
        val options = spot.key.more.map(::shown)
        if (spot.key.lines > 1) {
            val columns = (options.size + spot.key.lines - 1) / spot.key.lines
            val cell = minOf(lengths.cell * 0.85f, width / columns)
            val left = (spot.middle - cell * (spot.key.first % columns + 0.5f)).coerceIn(0f, width - cell * columns)
            show(finger, Popup(spot, options, spot.key.first, left, cell, columns))
            return
        }
        val cell = minOf(lengths.cell, width / options.size)
        // The first one is right above the finger. The others go to where there is room.
        val right = spot.middle - cell / 2
        val fits = right + cell * options.size <= width
        val left = if (fits) right else spot.middle + cell / 2 - cell * options.size
        show(finger, Popup(spot, if (fits) options else options.reversed(), if (fits) 0 else options.lastIndex, left.coerceIn(0f, width - cell * options.size), cell))
    }

    private fun show(finger: Finger, what: Popup) {
        held = finger
        popup = what
        preview = null
        onTap(true)
    }

    fun move(id: Long, x: Float, y: Float, now: Long) {
        val finger = fingers[id] ?: return
        if (finger === held) {
            if (abs(x - finger.x) > lengths.slip || abs(y - finger.y) > lengths.slip) popup = popup?.at(x, ((finger.y - y) / lengths.cell).roundToInt().coerceAtLeast(0))
            return
        }
        if (finger === glider) {
            follow(x, y, now)
            return
        }
        if (finger.isSpent) return
        val dx = x - finger.x
        when (finger.spot.key.act) {
            // A finger that slides to the next key means that one, but not for a hair's breadth.
            Act.Type -> {
                val isLetter = finger.spot.key.text.singleOrNull()?.isLetter() == true
                if (onGlide != null && isLetter && fingers.size == 1 && finger.first.distance(x, y) > lengths.glide * lengths.glide) {
                    begin(finger, now)
                    follow(x, y, now)
                    return
                }
                val other = spots.nearest(x, y) ?: return
                if (other.index != finger.spot.index && other.key.act == Act.Type && finger.spot.distance(x, y) > lengths.slip * lengths.slip) {
                    down -= finger.spot.index
                    down += other.index
                    finger.spot = other
                    hold(finger)
                }
            }
            Act.Space -> if (Prefs.swipesCursor) swipe(finger, if (abs(dx) > lengths.swipe || finger.isSwipe) (dx / lengths.step).toInt() else 0) { around, steps ->
                around.step(steps).let { writer.stand(it, it) }
            }
            Act.Erase -> if (Prefs.swipesErase) swipe(finger, if (dx < -lengths.swipe || finger.isSwipe) (-dx / lengths.word).toInt().coerceAtLeast(0) else 0) { around, words ->
                writer.stand(around.back(words), around.step(0))
            }
            else -> {}
        }
    }

    private fun begin(finger: Finger, now: Long) {
        finger.wait?.cancel()
        glider = finger
        preview = null
        down.clear()
        path = arrayListOf(finger.x, finger.y)
        askedAt = now
        trail += Trace(finger.x, finger.y, now, isFirst = true)
        isTraced = true
    }

    private fun follow(x: Float, y: Float, now: Long) {
        // Screens say more often where a finger is than anybody can see or read.
        if (abs(x - path[path.size - 2]) + abs(y - path[path.size - 1]) < lengths.slip / 4) return
        path += x
        path += y
        trail += Trace(x, y, now, isFirst = false)
        // One sees what the word becomes while the finger is still on its way.
        if (now - askedAt > 140) {
            askedAt = now
            onGlide?.invoke(path.toList(), false)
        }
    }

    /** Takes away what has gone out by now. `false` when there is nothing left that could. */
    fun fade(now: Long): Boolean {
        while (trail.isNotEmpty() && now - trail.first().at > TRACE_LASTS) trail.removeFirst()
        isTraced = trail.isNotEmpty() || glider != null
        return isTraced
    }

    private fun swipe(finger: Finger, steps: Int, act: (Around, Int) -> Unit) {
        if (steps == finger.steps) return
        if (!finger.isSwipe) {
            finger.wait?.cancel()
            finger.around = writer.around()
            finger.isSwipe = true
        }
        finger.steps = steps
        finger.around?.let {
            act(it, steps)
            onTap(false)
        }
    }

    /** `isLost` says that Android took the finger away, so it means nothing. */
    fun lift(id: Long, x: Float, y: Float, isLost: Boolean) {
        val finger = fingers.remove(id) ?: return
        finger.wait?.cancel()
        down -= finger.spot.index
        val act = finger.spot.key.act
        if (finger === glider) {
            glider = null
            down.clear()
            path += x
            path += y
            if (!isLost) onGlide?.invoke(path, true)
            caps.typed(isHeld = false)
        } else if (finger === held) {
            val choice = popup
            held = null
            popup = null
            if (!isLost && choice != null) put(choice.options[choice.chosen])
        } else if (act == Act.Shift) {
            caps.release()
        } else if (!isLost && !finger.isSpent) {
            when (act) {
                Act.Type -> write(finger)
                Act.Space -> if (!finger.isSwipe) writer.space()
                Act.Erase -> if (finger.isSwipe && finger.steps > 0 && finger.around != null) writer.erase()
                else -> if (finger.spot.distance(x, y) < lengths.slip * lengths.slip) onAct(act, false)
            }
        }
        val seen = preview
        if (seen != null) after(70) { if (preview === seen && fingers.values.none { it.spot === seen }) preview = null }
    }

    private fun write(finger: Finger) {
        finger.isSpent = true
        finger.wait?.cancel()
        put(shown(finger.spot.key.text))
    }

    private fun put(text: String) {
        writer.type(text)
        caps.typed(isHeld = fingers.values.any { it.spot.key.act == Act.Shift })
    }

    /** What a screen reader presses. */
    fun tap(key: Key, now: Long) = when (key.act) {
        Act.Type -> put(shown(key.text))
        Act.Space -> writer.space()
        Act.Erase -> writer.erase()
        Act.Shift -> if (writer.recase(locale)) Unit else caps.press(writer, now)
        else -> onAct(key.act, false)
    }
}

/** Large in the way of a language: in Turkish, an i keeps its dot. Only single letters, so not `.com`. */
internal fun large(text: String, locale: Locale): String = when {
    text.length != 1 -> text
    text == "ß" -> "ẞ"
    else -> text.uppercase(locale)
}

/** The ways to write a text, one after the other: all small, each word with a large letter, all large. */
internal fun recased(text: String, locale: Locale): String {
    val small = text.lowercase(locale)
    val large = text.uppercase(locale)
    val titled = buildString {
        small.forEachIndexed { at, letter ->
            val isFirst = at == 0 || !(small[at - 1].isLetterOrDigit() || small[at - 1] in "'’")
            append(if (isFirst) large(letter.toString(), locale) else letter)
        }
    }
    return when (text) {
        large -> small
        titled -> large
        small -> titled
        else -> small
    }
}
