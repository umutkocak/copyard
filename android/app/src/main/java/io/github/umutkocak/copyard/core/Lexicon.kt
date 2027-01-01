package io.github.umutkocak.copyard.core

import android.content.Context
import io.github.umutkocak.copyard.BuildConfig
import io.github.umutkocak.copyard.R
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** What may be meant. `words` has the likeliest first, and `fix` is there when `typed` is surely a slip. */
data class Guess(val typed: String = "", val words: List<String> = emptyList(), val fix: String? = null)

/** The way of a finger over the letters, all in pixels. */
class Glide(val letters: String, val places: List<Float>, val path: List<Float>, val width: Float, val isLarge: Boolean)

/**
 * Finishes words and guesses the next ones. It knows a language from a list that is in the app, and the user
 * from what they typed before. Both stay on the phone. See `words.rs`.
 */
object Lexicon {
    private val lists = mapOf(
        "tr" to R.raw.words_tr, "en" to R.raw.words_en, "de" to R.raw.words_de,
        "es" to R.raw.words_es, "fr" to R.raw.words_fr, "pt" to R.raw.words_pt,
    )

    /** Whether there is a list for a language. */
    fun knows(language: String) = language in lists

    /** The first of the `languages` is the main one. */
    suspend fun guess(context: Context, languages: List<String>, text: String): Guess {
        val answer = ask(context, "guess", languages) { put("text", text) } ?: return Guess()
        if (!answer.has("words")) return Guess()
        return Guess(answer.optString("typed"), answer.words(), if (answer.isNull("fix")) null else answer.getString("fix"))
    }

    /** What a finger has written in one go. `places` and `path` have x and y of each letter and of the finger. */
    suspend fun glide(context: Context, languages: List<String>, text: String, glide: Glide): List<String> = ask(context, "glide", languages) {
        put("text", text).put("letters", glide.letters).put("width", glide.width.toDouble()).put("large", glide.isLarge)
        put("places", JSONArray(glide.places.map(Float::toDouble))).put("path", JSONArray(glide.path.map(Float::toDouble)))
    }?.words().orEmpty()

    /** `text` ends with a word that is finished. */
    suspend fun learn(context: Context, languages: List<String>, text: String) {
        ask(context, "learn", languages) { put("text", text) }
    }

    /** The words only this user has, the most used first. */
    suspend fun own(context: Context, languages: List<String>): List<String> = ask(context, "own_words", languages)?.words().orEmpty()

    /** Without a word, all of them in every language. */
    suspend fun forget(context: Context, languages: List<String>, word: String? = null) {
        ask(context, "unlearn", languages) { if (word != null) put("word", word) }
    }

    /** Nobody types any more. What was learned goes to the disk, and the lists leave the memory. */
    suspend fun rest() {
        Clips.ask("rest")
    }

    private fun JSONObject.words(): List<String> = optJSONArray("words")?.let { words -> (0 until words.length()).map(words::getString) }.orEmpty()

    private fun fileOf(context: Context, language: String) =
        context.noBackupFilesDir.resolve("words/$language-${BuildConfig.VERSION_CODE}-${BuildConfig.BUILT}")

    private suspend fun ask(context: Context, what: String, languages: List<String>, fill: JSONObject.() -> Unit = {}): JSONObject? {
        val known = languages.filter(::knows)
        if (known.isEmpty()) return null
        val request: JSONObject.() -> Unit = {
            put("languages", JSONArray(known)).put("files", JSONArray(known.map { fileOf(context, it).path }))
            fill()
        }
        val answer = Clips.ask(what, request)
        if (!answer.optBoolean("missing")) return answer
        known.forEach { language -> if (!fileOf(context, language).exists()) unpack(context, lists.getValue(language), fileOf(context, language), language) }
        return Clips.ask(what, request)
    }

    /** The native part reads files, and what is in an app is none. */
    private suspend fun unpack(context: Context, list: Int, file: File, language: String) = withContext(Dispatchers.IO) {
        val folder = file.parentFile ?: return@withContext
        folder.mkdirs()
        folder.listFiles()?.filter { it.name.startsWith("$language-") }?.forEach { it.delete() }
        val part = folder.resolve("${file.name}.part")
        context.resources.openRawResource(list).use { from -> part.outputStream().use(from::copyTo) }
        part.renameTo(file)
    }
}
