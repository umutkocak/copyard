package io.github.umutkocak.copyard.keyboard

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognitionSupport
import android.speech.RecognitionSupportCallback
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import androidx.annotation.RequiresApi
import androidx.core.content.ContextCompat

/**
 * Hears what somebody says and hands it on as text, until nobody speaks any more. The speech recognition of
 * the phone does the work, and the one that needs no internet comes first.
 */
internal class Ear(private val context: Context, private val to: Listener) : RecognitionListener {
    interface Listener {
        /** What was said so far. It can still change until `isSure`. */
        fun hear(text: String, isSure: Boolean)

        /** How loud it is, from 0 to 1. */
        fun feel(level: Float)

        /** `problem` is one of the errors of `SpeechRecognizer`, or `null` when somebody has just finished. */
        fun end(problem: Int?)
    }

    private var recognizer: SpeechRecognizer? = null
    private var language = ""
    private var isLocal = false

    /** Somebody has said something since it began to listen. */
    private var hasHeard = false
    private var isOver = true

    fun start(language: String) {
        stop()
        this.language = language
        isOver = false
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && SpeechRecognizer.isOnDeviceRecognitionAvailable(context)) askLocal() else listen(SpeechRecognizer.createSpeechRecognizer(context))
    }

    /** The phone may recognize speech by itself, but not in this language. */
    @RequiresApi(Build.VERSION_CODES.TIRAMISU)
    private fun askLocal() {
        val local = SpeechRecognizer.createOnDeviceSpeechRecognizer(context)
        recognizer = local
        var isAnswered = false
        fun go(hasLanguage: Boolean) {
            if (isAnswered || recognizer !== local) return
            isAnswered = true
            isLocal = hasLanguage
            if (hasLanguage) {
                listen(local)
            } else {
                local.destroy()
                listen(SpeechRecognizer.createSpeechRecognizer(context))
            }
        }
        local.checkRecognitionSupport(request(), context.mainExecutor, object : RecognitionSupportCallback {
            override fun onSupportResult(support: RecognitionSupport) =
                go(support.installedOnDeviceLanguages.any { it.substringBefore('-').equals(language.substringBefore('-'), ignoreCase = true) })

            override fun onError(error: Int) = go(false)
        })
    }

    private fun listen(with: SpeechRecognizer) {
        recognizer = with
        with.setRecognitionListener(this)
        hasHeard = false
        with.startListening(request())
    }

    private fun request() = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
        putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
        putExtra(RecognizerIntent.EXTRA_LANGUAGE, language)
        putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
        putExtra(RecognizerIntent.EXTRA_CALLING_PACKAGE, context.packageName)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            putExtra(RecognizerIntent.EXTRA_ENABLE_FORMATTING, RecognizerIntent.FORMATTING_OPTIMIZE_QUALITY)
            // One sentence after the other, without a pause in between in which nobody listens.
            putExtra(RecognizerIntent.EXTRA_SEGMENTED_SESSION, RecognizerIntent.EXTRA_SPEECH_INPUT_COMPLETE_SILENCE_LENGTH_MILLIS)
            putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_COMPLETE_SILENCE_LENGTH_MILLIS, 3_500)
        }
    }

    /** Nobody wants to hear more. What was said last does not come any more. */
    fun stop() {
        isOver = true
        recognizer?.destroy()
        recognizer = null
    }

    private fun finish(problem: Int?) {
        if (isOver) return
        stop()
        to.end(problem)
    }

    private fun best(results: Bundle?) = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty().trim()

    private fun sure(results: Bundle?) {
        val text = best(results)
        if (text.isEmpty()) return
        hasHeard = true
        to.hear(text, isSure = true)
    }

    override fun onPartialResults(results: Bundle?) {
        val text = best(results)
        if (!isOver && text.isNotEmpty()) to.hear(text, isSure = false)
    }

    override fun onSegmentResults(results: Bundle) {
        if (!isOver) sure(results)
    }

    override fun onEndOfSegmentedSession() = finish(null)

    override fun onResults(results: Bundle?) {
        if (isOver) return
        sure(results)
        // Recognition that only knows one sentence at a time begins again, as long as somebody speaks.
        val again = recognizer
        if (hasHeard && again != null) listen(again) else finish(null)
    }

    override fun onError(error: Int) {
        if (isOver) return
        val isQuiet = error == SpeechRecognizer.ERROR_NO_MATCH || error == SpeechRecognizer.ERROR_SPEECH_TIMEOUT
        val lacksLanguage = error == SpeechRecognizer.ERROR_LANGUAGE_UNAVAILABLE || error == SpeechRecognizer.ERROR_LANGUAGE_NOT_SUPPORTED
        if (isLocal && lacksLanguage) {
            isLocal = false
            recognizer?.destroy()
            listen(SpeechRecognizer.createSpeechRecognizer(context))
        } else {
            finish(error.takeIf { !isQuiet })
        }
    }

    /** About -2 to 10 in practice, although nothing promises that. */
    override fun onRmsChanged(rmsdB: Float) = to.feel(((rmsdB + 2) / 12).coerceIn(0f, 1f))

    override fun onReadyForSpeech(params: Bundle?) = Unit

    override fun onBeginningOfSpeech() = Unit

    override fun onBufferReceived(buffer: ByteArray?) = Unit

    override fun onEndOfSpeech() = Unit

    override fun onEvent(eventType: Int, params: Bundle?) = Unit

    companion object {
        fun isPossible(context: Context) = SpeechRecognizer.isRecognitionAvailable(context)

        fun isAllowed(context: Context) = ContextCompat.checkSelfPermission(context, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
    }
}
