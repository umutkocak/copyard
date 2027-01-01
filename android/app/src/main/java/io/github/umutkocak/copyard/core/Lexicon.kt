package io.github.umutkocak.copyard.core

import android.content.Context
import io.github.umutkocak.copyard.BuildConfig
import io.github.umutkocak.copyard.R
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File

/** What may be meant. `words` has the likeliest first, and `fix` is there when `typed` is surely a slip. */
data class Guess(val typed: String = "", val words: List<String> = emptyList(), val fix: String? = null)

/**
 * Finishes words and guesses the next ones. It knows a language from a list that is in the app, and the user
 * from what they typed before. Both stay on the phone. See `words.rs`.
 */
object Lexicon {
    private val lists = mapOf(
        "tr" to R.raw.words_tr, "en" to R.raw.words_en, "de" to R.raw.words_de,
        "es" to R.raw.words_es, "fr" to R.raw.words_fr, "pt" to R.raw.words_pt,
    )

    suspend fun guess(context: Context, language: String, text: String): Guess {
        val answer = ask(context, "guess", language) { put("text", text) } ?: return Guess()
        val words = answer.optJSONArray("words") ?: return Guess()
        return Guess(answer.optString("typed"), (0 until words.length()).map(words::getString), if (answer.isNull("fix")) null else answer.getString("fix"))
    }

    /** `text` ends with a word that is finished. */
    suspend fun learn(context: Context, language: String, text: String) {
        ask(context, "learn", language) { put("text", text) }
    }

    /** The words only this user has, the most used first. */
    suspend fun own(context: Context, language: String): List<String> {
        val words = ask(context, "own_words", language)?.optJSONArray("words") ?: return emptyList()
        return (0 until words.length()).map(words::getString)
    }

    /** Without a word, all of them in every language. */
    suspend fun forget(context: Context, language: String, word: String? = null) {
        ask(context, "unlearn", language) { if (word != null) put("word", word) }
    }

    /** Nobody types any more. What was learned goes to the disk, and the lists leave the memory. */
    suspend fun rest() {
        Clips.ask("rest")
    }

    private suspend fun ask(context: Context, what: String, language: String, fill: JSONObject.() -> Unit = {}): JSONObject? {
        val list = lists[language] ?: return null
        val file = context.noBackupFilesDir.resolve("words/$language-${BuildConfig.VERSION_CODE}-${BuildConfig.BUILT}")
        val request: JSONObject.() -> Unit = {
            put("language", language).put("file", file.path)
            fill()
        }
        val answer = Clips.ask(what, request)
        if (!answer.optBoolean("missing")) return answer
        unpack(context, list, file, language)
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
