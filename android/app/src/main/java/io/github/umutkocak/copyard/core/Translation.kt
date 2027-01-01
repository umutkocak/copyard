package io.github.umutkocak.copyard.core

import android.content.Context
import android.view.textclassifier.TextClassificationManager
import android.view.textclassifier.TextLanguage
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.getSystemService
import io.github.umutkocak.copyard.R
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FilterInputStream
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.Locale
import java.util.zip.GZIPInputStream
import kotlin.coroutines.coroutineContext

/**
 * Translates on the phone, with the models Firefox uses for pages. Only getting them needs the internet, once
 * for each language. `raw/translation.json` says where they are, and `tools/translation/make.py` writes it.
 *
 * Every model has English on one side. So from Turkish to German, a text goes through two of them.
 */
object Translation {
    private class Part(val name: String, val url: String, val size: Long, val sha256: String)

    /** What is on its way: the languages, and how much of it is there, from 0 to 1. */
    data class Loading(val languages: Set<String>, val share: Float)

    var loading by mutableStateOf<Loading?>(null)
        private set

    /** The last try to get a language did not work. */
    var hasFailed by mutableStateOf(false)
        private set

    /** Counts up when a language comes or goes, so that everything that shows them looks again. */
    var version by mutableIntStateOf(0)
        private set
    private var job: Job? = null
    private var list: Map<String, List<Part>>? = null

    private fun parts(context: Context): Map<String, List<Part>> = list ?: run {
        val json = JSONObject(context.resources.openRawResource(R.raw.translation).bufferedReader().readText())
        json.keys().asSequence().associateWith { pair ->
            json.getJSONArray(pair).let { files ->
                (0 until files.length()).map(files::getJSONObject).map { Part(it.getString("name"), it.getString("url"), it.getLong("size"), it.getString("sha256")) }
            }
        }.also { list = it }
    }

    /** English, and every language there are models for, by their names in the language of the phone. */
    fun languages(context: Context): List<String> =
        (parts(context).keys.map { it.substringBefore('-') } + "en").distinct().sortedBy { nameOf(it).lowercase() }

    fun nameOf(language: String): String =
        Locale.forLanguageTag(language).getDisplayLanguage(Locale.getDefault()).replaceFirstChar { it.titlecase(Locale.getDefault()) }

    private fun folder(context: Context) = context.noBackupFilesDir.resolve("translation")

    /** The models a text goes through, one after the other. */
    private fun steps(from: String, to: String): List<String> = when {
        from == to -> emptyList()
        from == "en" || to == "en" -> listOf("$from-$to")
        else -> listOf("$from-en", "en-$to")
    }

    /** Both directions of a language come together, because an answer needs the other one. */
    private fun pairs(language: String) = if (language == "en") emptyList() else listOf("$language-en", "en-$language")

    /** What Android takes a text for, if there are models for it. */
    suspend fun languageOf(context: Context, text: String): String? = withContext(Dispatchers.Default) {
        val found = runCatching {
            context.getSystemService<TextClassificationManager>()?.textClassifier?.detectLanguage(TextLanguage.Request.Builder(text.take(600)).build())
        }.getOrNull()
        if (found != null && found.localeHypothesisCount > 0) found.getLocale(0).language.takeIf { it in languages(context) } else null
    }

    fun isThere(context: Context, language: String): Boolean = pairs(language).all { folder(context).resolve(it).isDirectory }

    /** How much there is to get, in bytes. */
    fun sizeOf(context: Context, languages: Collection<String>): Long =
        languages.filter { !isThere(context, it) }.flatMap(::pairs).sumOf { pair -> parts(context)[pair].orEmpty().sumOf(Part::size) }

    suspend fun translate(context: Context, from: String, to: String, text: String): String? {
        val folders = steps(from, to).map { folder(context).resolve(it).path }
        val answer = Clips.ask("translate") { put("folders", JSONArray(folders)).put("text", text) }
        return if (answer.has("text")) answer.getString("text") else null
    }

    fun get(context: Context, languages: Collection<String>) {
        if (job?.isActive == true) return
        val app = context.applicationContext
        val missing = languages.filter { !isThere(app, it) }.toSet()
        hasFailed = false
        loading = Loading(missing, 0f)
        job = Clips.scope.launch {
            val all = sizeOf(app, missing).coerceAtLeast(1)
            var done = 0L
            try {
                for (pair in missing.flatMap(::pairs)) {
                    load(folder(app), pair, parts(app)[pair].orEmpty()) { more ->
                        done += more
                        val share = done / all.toFloat()
                        // The bar moves by pixels, not by packets.
                        if (share - (loading?.share ?: 0f) > 0.005f) loading = Loading(missing, share)
                    }
                }
            } catch (stopped: CancellationException) {
                throw stopped
            } catch (_: Exception) {
                hasFailed = true
            } finally {
                loading = null
                version++
            }
        }
    }

    fun stop() {
        job?.cancel()
    }

    suspend fun remove(context: Context, language: String) {
        Clips.ask("rest")
        withContext(Dispatchers.IO) { pairs(language).forEach { folder(context).resolve(it).deleteRecursively() } }
        version++
    }

    /** All files of a pair, or none: the folder only gets its name when everything in it is right. */
    private suspend fun load(folder: File, pair: String, parts: List<Part>, onMore: (Int) -> Unit) = withContext(Dispatchers.IO) {
        val whole = folder.resolve(pair)
        if (whole.isDirectory) return@withContext
        val half = folder.resolve("$pair.part").apply {
            deleteRecursively()
            mkdirs()
        }
        for (part in parts) {
            val connection = URL(part.url).openConnection() as HttpURLConnection
            connection.connectTimeout = 15_000
            connection.readTimeout = 20_000
            try {
                check(connection.responseCode == HttpURLConnection.HTTP_OK)
                val hash = MessageDigest.getInstance("SHA-256")
                val counted = Counted(connection.inputStream) { bytes, from, count ->
                    hash.update(bytes, from, count)
                    onMore(count)
                }
                half.resolve(part.name).outputStream().use { out ->
                    val plain = GZIPInputStream(counted, 1 shl 16)
                    val buffer = ByteArray(1 shl 16)
                    while (true) {
                        coroutineContext.ensureActive()
                        val count = plain.read(buffer)
                        if (count < 0) break
                        out.write(buffer, 0, count)
                    }
                }
                // What comes after the packed part belongs to the hash as well.
                counted.copyTo(java.io.ByteArrayOutputStream())
                check(hash.digest().joinToString("") { "%02x".format(it) } == part.sha256)
            } finally {
                connection.disconnect()
            }
        }
        check(half.renameTo(whole))
    }

    /** Tells of everything that goes through it. */
    private class Counted(from: InputStream, private val onRead: (ByteArray, Int, Int) -> Unit) : FilterInputStream(from) {
        override fun read(): Int {
            val one = ByteArray(1)
            return if (read(one, 0, 1) < 0) -1 else one[0].toInt() and 0xFF
        }

        override fun read(bytes: ByteArray, from: Int, length: Int): Int {
            val count = super.read(bytes, from, length)
            if (count > 0) onRead(bytes, from, count)
            return count
        }
    }
}
