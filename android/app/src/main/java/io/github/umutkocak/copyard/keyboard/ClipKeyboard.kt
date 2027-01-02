package io.github.umutkocak.copyard.keyboard

import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Intent
import android.graphics.Rect
import android.net.Uri
import android.inputmethodservice.InputMethodService
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.speech.SpeechRecognizer
import android.text.InputType
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.View
import android.view.WindowManager
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InlineSuggestionsRequest
import android.view.inputmethod.InlineSuggestionsResponse
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager
import android.view.inputmethod.InputMethodSubtype
import android.widget.Toast
import androidx.annotation.RequiresApi
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.platform.ViewCompositionStrategy
import androidx.core.content.getSystemService
import androidx.core.graphics.Insets as Edges
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.inputmethod.EditorInfoCompat
import androidx.core.view.inputmethod.InputConnectionCompat
import androidx.core.view.inputmethod.InputContentInfoCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.savedstate.SavedStateRegistry
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner
import io.github.umutkocak.copyard.LockActivity
import io.github.umutkocak.copyard.MainActivity
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.SpeakActivity
import io.github.umutkocak.copyard.core.Board
import io.github.umutkocak.copyard.core.Clip
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Face
import io.github.umutkocak.copyard.core.Gif
import io.github.umutkocak.copyard.core.Gifs
import io.github.umutkocak.copyard.core.Glide
import io.github.umutkocak.copyard.core.Guess
import io.github.umutkocak.copyard.core.Lexicon
import io.github.umutkocak.copyard.core.Lock
import io.github.umutkocak.copyard.core.Phone
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Presence
import io.github.umutkocak.copyard.core.Scope
import io.github.umutkocak.copyard.core.Shots
import io.github.umutkocak.copyard.core.Source
import io.github.umutkocak.copyard.core.Stack
import io.github.umutkocak.copyard.core.Translation
import io.github.umutkocak.copyard.core.Way
import io.github.umutkocak.copyard.ui.Palette
import java.util.Locale
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

/** What fits the word before the cursor, or the next one. */
data class Hints(val guess: Guess = Guess(), val emoji: String? = null)

/** Somebody speaks. `level` is how loud, and `hasWords` says that something was understood. */
data class Hearing(val level: Float = 0f, val hasWords: Boolean = false)

/**
 * The clips as a keyboard: a tap puts one into the field of any app. It types as well, so that one can stay
 * with it. Whoever only comes for a clip gets the usual keyboard back.
 *
 * Android shows the clipboard in the background only to the chosen keyboard. So as long as this is the
 * one, every copy is kept at once.
 */
class ClipKeyboard : InputMethodService(), LifecycleOwner, SavedStateRegistryOwner, Writer, Ear.Listener {
    private val states = LifecycleRegistry(this)
    private val saved = SavedStateRegistryController.create(this)
    private val board by lazy { getSystemService<ClipboardManager>() }
    private val onCopy = ClipboardManager.OnPrimaryClipChangedListener { take() }
    private val manager by lazy { getSystemService<InputMethodManager>() }
    private var isShown = false

    /** The user came from another keyboard for a clip, and goes back there. Whoever types with this one stays. */
    private var isVisit = false

    override val lifecycle: Lifecycle get() = states
    override val savedStateRegistry: SavedStateRegistry get() = saved.savedStateRegistry

    /** Counts up each time the keyboard opens, so that it begins with the newest clips. */
    var opened by mutableIntStateOf(0)
        private set

    /** Some text is selected in the field. */
    var hasSelection by mutableStateOf(false)
        private set

    override var beginsSentence by mutableStateOf(false)
        private set

    var field by mutableStateOf(Field.Text)
        private set

    private var wanted by mutableStateOf(Mode.Letters)
    var mode
        // Everything else has something of the user in it.
        get() = if (Phone.isBarred) Mode.Letters else wanted
        set(value) {
            wanted = value
        }

    var hints by mutableStateOf(Hints())
        private set

    /** What was copied last, for as long as one does not go on with something else. */
    var copied by mutableStateOf<Clip?>(null)
        private set

    /** Takes back what was done last. It is only on offer for a moment. */
    var undo by mutableStateOf<(() -> Unit)?>(null)
        private set
    private var forgetting: Job? = null

    /** Somebody goes back and forth in what was written. */
    var stepsBack by mutableStateOf(false)
        private set

    /** The clip that was offered last, and when it was copied. It is not offered again. */
    private var offered = 0L to 0L

    /** What was selected last, to tell a text that was cut from one that was copied. */
    private var selected = ""

    /** The field takes pictures. */
    var takesPictures by mutableStateOf(false)
        private set

    /** The keys are out of the way while somebody speaks. */
    var isFolded by mutableStateOf(false)

    /** What one hears, while somebody speaks. */
    var hearing by mutableStateOf<Hearing?>(null)
        private set
    private val ear by lazy { Ear(this, this) }

    /** Somebody wanted to speak, and was asked for the microphone first. */
    private var wantsToSpeak = false

    /** The phone can write what one says. */
    var hasVoice by mutableStateOf(false)
        private set

    /** The room that the bars of Android take, in pixels. */
    var bars by mutableStateOf(Edges.NONE)
        private set

    val interpreter by lazy { Interpreter(this) }
    val gifs by lazy { GifSearch() }

    /** What other apps offer for this field, such as a password. They draw it themselves. */
    var fills by mutableStateOf(emptyList<View>())
        private set
    private var answers = 0

    /** The colors the keyboard has at the moment. */
    var palette: Palette = KeyDark
    private val panel = Rect()
    private var needsSpace = false
    private var needsLarge = false

    /** Where the cursor is, or both ends of what is selected. */
    private var cursor = -1 to -1

    /** When the last space was typed. A second one at once makes a full stop of it. */
    private var spaceAt = 0L

    /** The last space came with a word, so a comma takes its place. */
    private var hasOwnSpace = false
    private var looking: Job? = null
    private var watching: Job? = null

    /** What was typed and what was made of it, until the next key. */
    private var lastFix: Pair<String, String>? = null

    /** The word that was written in one go, until something else happens. It is erased as a whole. */
    private var glided: String? = null
    private var gliding: Job? = null

    /** The word the user wanted to keep as it is. */
    private var refused: String? = null

    var enterIcon by mutableIntStateOf(R.drawable.kb_enter)
        private set

    /** A short answer to what was just done, such as “Copied, now paste it”. */
    var message by mutableStateOf<String?>(null)

    override fun onCreate() {
        super.onCreate()
        // Beside the camera of a turned phone there would be a strip of the app otherwise.
        window?.window?.let { window ->
            val params = window.attributes
            params.layoutInDisplayCutoutMode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
            } else {
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            }
            window.attributes = params
        }
        saved.performRestore(null)
        states.currentState = Lifecycle.State.CREATED
        isVisit = Prefs.opensClips && !Prefs.stays
        board?.addPrimaryClipChangedListener(onCopy)
    }

    override fun onDestroy() {
        // Android only ends it in good order when another keyboard is chosen.
        Prefs.stays = false
        ear.stop()
        board?.removePrimaryClipChangedListener(onCopy)
        states.currentState = Lifecycle.State.DESTROYED
        super.onDestroy()
    }

    override fun onCreateInputView(): View {
        // Compose asks the outermost view for these.
        window?.window?.decorView?.let {
            it.setViewTreeLifecycleOwner(this)
            it.setViewTreeSavedStateRegistryOwner(this)
        }
        return ComposeView(this).apply {
            setViewCompositionStrategy(ViewCompositionStrategy.DisposeOnLifecycleDestroyed(this@ClipKeyboard))
            setContent { KeyboardTheme { KeyboardView(this@ClipKeyboard) } }
        }
    }

    /**
     * Android tells the window of a keyboard too early what room the bars take, and Compose believes the first
     * answer. This is called with every change, so it sees the right one.
     */
    override fun onComputeInsets(outInsets: Insets) {
        super.onComputeInsets(outInsets)
        val view = window?.window?.decorView ?: return
        val insets = ViewCompat.getRootWindowInsets(view) ?: return
        // Android can draw a bar of its own under a keyboard, to close it and to choose another one. It counts
        // as a caption.
        bars = insets.getInsets(WindowInsetsCompat.Type.navigationBars() or WindowInsetsCompat.Type.captionBar() or WindowInsetsCompat.Type.displayCutout())
        if (Prefs.stand != Prefs.Stand.Floating) return
        // The app keeps the whole screen, and gets every touch that is not on the keyboard.
        outInsets.contentTopInsets = view.height
        outInsets.visibleTopInsets = view.height
        outInsets.touchableInsets = Insets.TOUCHABLE_INSETS_REGION
        outInsets.touchableRegion.set(panel)
    }

    /** The signs in that bar have to stand out from our colors. */
    fun tellLook(isDark: Boolean) {
        val window = window?.window ?: return
        WindowCompat.getInsetsController(window, window.decorView).isAppearanceLightNavigationBars = !isDark
    }

    /** Where the floating keyboard is now. Android only asks for it again with a new layout. */
    fun seePanel(bounds: androidx.compose.ui.geometry.Rect) {
        val now = Rect(bounds.left.toInt(), bounds.top.toInt(), bounds.right.toInt(), bounds.bottom.toInt())
        if (now == panel) return
        panel.set(now)
        window?.window?.decorView?.let { view -> view.post { view.requestLayout() } }
    }

    @RequiresApi(Build.VERSION_CODES.R)
    override fun onCreateInlineSuggestionsRequest(uiExtras: Bundle): InlineSuggestionsRequest? =
        runCatching { Autofill.request(this, palette) }.getOrNull()

    @RequiresApi(Build.VERSION_CODES.R)
    override fun onInlineSuggestionsResponse(response: InlineSuggestionsResponse): Boolean {
        fills = emptyList()
        if (response.inlineSuggestions.isEmpty()) return false
        // The answer can belong to a field that somebody has left by now.
        val asked = ++answers
        Autofill.show(this, response) { view -> if (asked == answers) fills = fills + view }
        return true
    }

    /** A turned phone is low, and then the field has to stay in sight. */
    override fun onEvaluateFullscreenMode() = false

    override fun onStartInput(info: EditorInfo?, restarting: Boolean) {
        super.onStartInput(info, restarting)
        seeWhetherLocked()
        if (!restarting) fills = emptyList()
        if (restarting) forgetSent() else if (mode == Mode.Translate) interpreter.forget()
    }

    override fun onStartInputView(info: EditorInfo, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        cursor = info.initialSelStart to info.initialSelEnd
        hasSelection = info.initialSelStart != info.initialSelEnd
        field = fieldOf(info.inputType)
        hints = Hints()
        hasOwnSpace = false
        selected = ""
        takesPictures = takes("image/gif") || takes("image/png")
        enterIcon = when (info.imeOptions and (EditorInfo.IME_MASK_ACTION or EditorInfo.IME_FLAG_NO_ENTER_ACTION)) {
            EditorInfo.IME_ACTION_SEARCH -> R.drawable.kb_search
            EditorInfo.IME_ACTION_SEND -> R.drawable.kb_send
            EditorInfo.IME_ACTION_GO, EditorInfo.IME_ACTION_NEXT -> R.drawable.kb_next
            EditorInfo.IME_ACTION_DONE -> R.drawable.kb_done
            else -> R.drawable.kb_enter
        }
        lookAtSentence()
    }

    /** What was on offer goes before anybody else can see it. */
    private fun seeWhetherLocked() {
        Phone.look(this)
        if (!Phone.isBarred) return
        goOnWriting()
        hints = Hints()
        fills = emptyList()
        wanted = Mode.Letters
    }

    override fun onWindowShown() {
        super.onWindowShown()
        seeWhetherLocked()
        if (isShown) return
        isShown = true
        states.currentState = Lifecycle.State.RESUMED
        message = null
        mode = if (Prefs.opensClips) Mode.Clips else Mode.Letters
        opened++
        // There are no clips before the first unlock, and no other devices.
        if (!Phone.isOpened) return
        hasVoice = Ear.isPossible(this) || voice() != null
        Clips.scope.launch { if (Shots.take(this@ClipKeyboard)) offerNewest() }
        Lock.look()
        Presence.begin(this)
        take()
        // What another device sends while one writes here is on offer like an own copy.
        watching = Clips.scope.launch {
            offerNewest()
            Clips.changes.collectLatest {
                delay(200)
                offerNewest()
            }
        }
        if (wantsToSpeak && Ear.isAllowed(this)) speak()
        wantsToSpeak = false
    }

    override fun onWindowHidden() {
        super.onWindowHidden()
        if (!isShown) return
        isShown = false
        states.currentState = Lifecycle.State.CREATED
        looking?.cancel()
        watching?.cancel()
        goOnWriting()
        if (mode == Mode.Translate) interpreter.finish()
        hush()
        gifs.forget()
        KeyboardPicture.forget()
        EmojiBook.forget()
        Clips.scope.launch { Lexicon.rest() }
        Lock.leave()
        Presence.end()
    }

    override fun onUpdateSelection(oldStart: Int, oldEnd: Int, newStart: Int, newEnd: Int, composingStart: Int, composingEnd: Int) {
        super.onUpdateSelection(oldStart, oldEnd, newStart, newEnd, composingStart, composingEnd)
        cursor = newStart to newEnd
        hasSelection = newStart != newEnd
        if (newEnd == 0) forgetSent()
        if (hasSelection && newEnd - newStart < MOST_TO_KEEP) selected = currentInputConnection?.getSelectedText(0)?.toString().orEmpty()
        lookAtSentence()
        lookForHints()
    }

    /** A messenger empties the field once something is sent, and then what was translated is done with. */
    private fun forgetSent() {
        if (mode != Mode.Translate || !interpreter.isShown) return
        val connection = currentInputConnection ?: return
        if (connection.getTextBeforeCursor(1, 0)?.isEmpty() == true && connection.getTextAfterCursor(1, 0)?.isEmpty() == true) interpreter.forget()
    }

    private fun lookAtSentence() {
        val type = currentInputEditorInfo?.inputType ?: 0
        // Some apps ask for large letters without saying that the field is one for text. In one for numbers, the same
        // bits mean a sign and a point.
        val kind = type and InputType.TYPE_MASK_CLASS
        val isText = kind == InputType.TYPE_CLASS_TEXT || kind == 0
        beginsSentence = Prefs.raisesLetters && isText && (currentInputConnection?.getCursorCapsMode(type) ?: 0) != 0
    }

    private val language get() = Layout.of(Prefs.layout, resources.configuration.locales[0]).language

    /** What one types in, the language of the letters first. */
    private val languages get() = listOfNotNull(language, Prefs.secondLanguage?.takeIf { it != language })

    /** In some fields words make no sense, or are nobody's business. */
    private val isForWords get() = field == Field.Text && (currentInputEditorInfo?.inputType ?: 0) and InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS == 0

    /** Looks for what could be meant by the text before the cursor. */
    private fun lookForHints() {
        looking?.cancel()
        // The other words for the same way of the finger stay on offer.
        if (glided != null && currentInputConnection?.getTextBeforeCursor(glided!!.length, 0)?.toString() == glided) return
        glided = null
        if (Phone.isBarred || !Prefs.offersWords || hearing != null || mode != Mode.Letters || field == Field.Secret || field == Field.Number || field == Field.Phone) {
            hints = Hints()
            return
        }
        looking = Clips.scope.launch {
            // Several things happen with each key, and one look is enough for all.
            delay(12)
            val connection = currentInputConnection
            val before = if (hasSelection) "" else connection?.getTextBeforeCursor(90, 0)?.toString().orEmpty()
            val isInside = connection?.getTextAfterCursor(1, 0)?.firstOrNull()?.isLetter() == true
            if (before.isBlank() || isInside) {
                hints = Hints()
                return@launch
            }
            var guess = if (isForWords) Lexicon.guess(this@ClipKeyboard, languages, before) else Guess()
            if (guess.typed.isEmpty() && beginsSentence) {
                // In a field for names, each word begins like a sentence.
                val locale = Locale.forLanguageTag(language)
                guess = guess.copy(words = guess.words.map { word -> large(word.take(1), locale) + word.drop(1) })
            }
            hints = Hints(guess)
            if (Prefs.offersEmojis && isForWords) {
                // The list of the emojis takes a moment the first time, and the words should not wait for it.
                val emoji = EmojiBook.suggest(this@ClipKeyboard, language, guess.typed)
                if (emoji != null && guess == hints.guess) hints = hints.copy(emoji = emoji)
            }
        }
    }

    /** A word before the cursor is finished, so it can be put right and learned. */
    private fun finishWord(connection: InputConnection) {
        lastFix = null
        if (!isForWords) return
        val before = connection.getTextBeforeCursor(90, 0)?.toString().orEmpty()
        val typed = lastWord(before)
        if (typed.isEmpty()) return
        val guess = hints.guess
        val fix = guess.fix
        var text = before
        if (Prefs.corrects && fix != null && guess.typed == typed && typed != refused) {
            connection.deleteSurroundingText(typed.length, 0)
            connection.commitText(fix, 1)
            lastFix = typed to fix
            text = before.dropLast(typed.length) + fix
        }
        learn(text)
    }

    private fun learn(text: String) {
        val isPrivate = (currentInputEditorInfo?.imeOptions ?: 0) and EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING != 0
        // Where every word is large, nobody shows how they write it otherwise.
        val isTitled = (currentInputEditorInfo?.inputType ?: 0) and (InputType.TYPE_TEXT_FLAG_CAP_WORDS or InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS) != 0
        if (Phone.isBarred || !Prefs.learns || isPrivate || isTitled || !isForWords) return
        Clips.scope.launch { Lexicon.learn(this@ClipKeyboard, languages, text) }
    }

    private fun source() = Source.of(this, currentInputEditorInfo?.packageName)

    private fun take() {
        if (!Phone.isOpened) return
        Clips.scope.launch {
            val before = Clips.find("", Scope.All, 1).clips.firstOrNull()
            val isNew = Board.take(this@ClipKeyboard, source()) == Board.Taken.Saved
            if (!isNew) return@launch
            // The app is closed, so the other devices only hear of it if somebody tells them.
            if (isShown && !Phone.isBarred) Board.last?.let { offerCopy(it, before) } else Presence.visit(this@ClipKeyboard)
        }
    }

    // What the bar offers after something was done.

    /** It was copied while the keyboard is open, so it may be a mistake, and can be taken back. */
    private suspend fun offerCopy(id: Long, before: Clip?) {
        val detail = Clips.detail(id) ?: return
        offered = id to detail.clip.copiedAt
        copied = detail.clip
        // The app needs a moment to take out what was cut.
        delay(150)
        val wasCut = detail.text == selected && !hasSelection && currentInputConnection?.getTextBeforeCursor(selected.length, 0)?.toString() != selected
        offerUndo {
            copied = null
            if (wasCut) currentInputConnection?.commitText(detail.text, 1)
            Clips.scope.launch {
                // What was there before stays, even if it was copied once more now.
                if (before == null || id > before.id) Clips.delete(listOf(id))
                if (before != null && before.id != id) Board.put(this@ClipKeyboard, before)
            }
        }
    }

    /** A clip that is only a moment old is most likely the one the user opens the keyboard for. */
    private suspend fun offerNewest() {
        if (Phone.isBarred) return
        val clip = Clips.find("", Scope.All, 4).clips.maxByOrNull { it.copiedAt } ?: return
        if (clip.id to clip.copiedAt == offered || System.currentTimeMillis() - clip.copiedAt > NEW_FOR || Lock.isClosed || field == Field.Secret) return
        offered = clip.id to clip.copiedAt
        copied = clip
    }

    private fun offerUndo(how: () -> Unit) {
        forgetting?.cancel()
        stepsBack = false
        undo = {
            undo = null
            how()
        }
        forgetting = Clips.scope.launch {
            delay(UNDO_FOR)
            undo = null
        }
    }

    /** Whoever goes on writing wants the words back. */
    private fun goOnWriting() {
        copied = null
        undo = null
        stepsBack = false
    }

    fun insertCopied() {
        val clip = copied ?: return
        goOnWriting()
        insert(clip, isDone = false)
    }

    /** Takes back what was written last, in the app itself. */
    fun stepBack() {
        goOnWriting()
        stepsBack = true
        press(KeyEvent.KEYCODE_Z, KeyEvent.META_CTRL_ON)
    }

    fun stepOn() = press(KeyEvent.KEYCODE_Z, KeyEvent.META_CTRL_ON or KeyEvent.META_SHIFT_ON)

    fun delete(clip: Clip) {
        Clips.scope.launch { Clips.delete(listOf(clip.id)) }
        offerUndo { Clips.scope.launch { Clips.restore(listOf(clip.id)) } }
    }

    // What the keys do.

    /**
     * Puts a clip into the field. `isDone` says that nothing else is wanted from this keyboard, so the usual
     * one comes back, as if the clips were a part of it.
     */
    fun insert(clip: Clip, isDone: Boolean) {
        Clips.scope.launch {
            if (!put(clip)) return@launch
            if (isDone) finish()
        }
    }

    /** Only a part of a clip. */
    fun insert(text: String, clip: Long) {
        Clips.scope.launch {
            write(text)
            Clips.used(clip)
            finish()
        }
    }

    /** A clip that is changed on its way, such as to capital letters. */
    fun insert(clip: Clip, way: Way) {
        Clips.scope.launch {
            write(Clips.changed(clip.id, way) ?: return@launch)
            Clips.used(clip.id)
            finish()
        }
    }

    private suspend fun put(clip: Clip): Boolean {
        if (clip.face is Face.Image) {
            insertPicture(clip)
        } else {
            write(Clips.detail(clip.id)?.text ?: return false)
            Clips.used(clip.id)
        }
        return true
    }

    private fun write(text: String) {
        hush()
        currentInputConnection?.commitText(text, 1)
        hasOwnSpace = false
        if (text.length < MOST_TO_KEEP) offerUndo {
            val connection = currentInputConnection
            if (connection?.getTextBeforeCursor(text.length, 0)?.toString() == text) connection.deleteSurroundingText(text.length, 0)
        }
    }

    /** With another keyboard to go back to, this one leaves. A stack keeps it until the last part. */
    private suspend fun finish() {
        if (!isVisit || !Prefs.goesBack || Stack.state.value != null) return
        // The app takes the text first. Without another keyboard, this one stays.
        delay(120)
        goBack()
    }

    /** The next one of the stack, and on to the next field if this is a form. */
    fun pasteNext() {
        val entry = Stack.state.value?.current ?: return
        Clips.scope.launch {
            val clip = entry.clip?.let { Clips.detail(it)?.clip }
            if (clip?.face is Face.Image) insertPicture(clip) else Stack.textOf(entry)?.let(::write)
            Stack.next()
            if (Stack.state.value == null) {
                message = getString(R.string.all_pasted)
                finish()
            } else if (Prefs.goesOn) {
                delay(80)
                goOn()
            }
        }
    }

    /** To the next field of a form. What would send a message or begin a search stays untouched. */
    private fun goOn() {
        val info = currentInputEditorInfo ?: return
        val isLong = info.inputType and (InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_IME_MULTI_LINE) != 0 && field == Field.Text
        when (info.imeOptions and EditorInfo.IME_MASK_ACTION) {
            EditorInfo.IME_ACTION_NEXT -> currentInputConnection?.performEditorAction(EditorInfo.IME_ACTION_NEXT)
            // Many forms do not say that there is a next one, but all know the key for it.
            EditorInfo.IME_ACTION_DONE, EditorInfo.IME_ACTION_NONE, EditorInfo.IME_ACTION_UNSPECIFIED -> if (!isLong) sendDownUpKeyEvents(KeyEvent.KEYCODE_TAB)
        }
    }

    /** Most messengers take a picture from a keyboard. For the others it goes to the clipboard. */
    private suspend fun insertPicture(clip: Clip) {
        if (takes("image/png") && commit(Board.fileOf(this, clip) ?: return, "image/png")) {
            Clips.used(clip.id)
        } else if (Board.put(this, clip)) {
            tellToPaste()
        }
    }

    /** A tap on a GIF or a sticker. Where both can be sent, the user says what a GIF should be. */
    fun pick(gif: Gif) {
        when {
            gifs.isSticker && stickerKind != null -> sendSticker(gif)
            !gifs.isSticker && stickerKind != null && gif.stickers.isNotEmpty() && takes("image/gif") -> gifs.asked = gif
            else -> send(gif)
        }
    }

    /** What the app calls a sticker, if it knows any. That of WhatsApp has a name of its own. */
    private val stickerKind get() = listOf("image/webp.wasticker", "image/webp").firstOrNull { it in contentKinds }

    fun sendSticker(gif: Gif) {
        val kind = stickerKind ?: return send(gif)
        Clips.scope.launch {
            val file = Gifs.sticker(this@ClipKeyboard, gif)
            if (file != null && commit(file, kind)) Prefs.useGif(gif, gifs.isSticker) else send(gif)
        }
    }

    fun send(gif: Gif) {
        Prefs.useGif(gif, gifs.isSticker)
        Clips.scope.launch {
            val kind = gif.files.keys.firstOrNull(::takes)
            if (kind != null && commit(Gifs.file(this@ClipKeyboard, gif, kind) ?: return@launch, kind)) return@launch
            val (any) = gif.files.keys.toList().ifEmpty { return@launch }
            val uri = Gifs.file(this@ClipKeyboard, gif, any)
            if (uri == null) message = getString(R.string.needs_internet) else if (Board.putFile(this@ClipKeyboard, uri, any)) tellToPaste()
        }
    }

    private val contentKinds get() = currentInputEditorInfo?.let(EditorInfoCompat::getContentMimeTypes).orEmpty()

    private fun takes(kind: String) = contentKinds.any { ClipDescription.compareMimeTypes(kind, it) }

    private fun commit(uri: Uri, kind: String): Boolean {
        val (info, connection) = currentInputEditorInfo to currentInputConnection
        if (info == null || connection == null) return false
        val content = InputContentInfoCompat(uri, ClipDescription("Copyard", arrayOf(kind)), null)
        return InputConnectionCompat.commitContent(connection, info, content, InputConnectionCompat.INPUT_CONTENT_GRANT_READ_URI_PERMISSION, null)
    }

    private fun tellToPaste() {
        message = getString(R.string.copied_paste_it)
        // This keyboard may be gone in a moment.
        if (isVisit && Prefs.goesBack) Toast.makeText(this, R.string.copied_paste_it, Toast.LENGTH_SHORT).show()
    }

    override fun type(text: String) {
        hush()
        goOnWriting()
        val connection = currentInputConnection ?: return
        if (text.length == 1 && !text[0].isLetterOrDigit() && text != "'") finishWord(connection) else lastFix = null
        // After a word in one go, the next one begins by itself.
        val afterGlide = glided != null && text.length == 1 && text[0].isLetter()
        glided = null
        if (afterGlide) connection.commitText(" ", 1)
        if (hasOwnSpace && text.length == 1 && text in ".,!?;:)…") {
            connection.beginBatchEdit()
            connection.deleteSurroundingText(1, 0)
            connection.commitText(text, 1)
            connection.endBatchEdit()
        } else {
            connection.commitText(text, 1)
        }
        hasOwnSpace = false
        spaceAt = 0
        if (isVisit) {
            isVisit = false
            Prefs.stays = true
        }
    }

    override fun space() {
        hush()
        goOnWriting()
        val connection = currentInputConnection ?: return
        finishWord(connection)
        glided = null
        val now = SystemClock.uptimeMillis()
        val isSecond = Prefs.makesStops && now - spaceAt < 600 && field == Field.Text
        val before = if (isSecond) connection.getTextBeforeCursor(2, 0) else null
        if (before?.length == 2 && before[1] == ' ' && (before[0].isLetterOrDigit() || before[0] in ")\"”'’%")) {
            connection.beginBatchEdit()
            connection.deleteSurroundingText(1, 0)
            connection.commitText(". ", 1)
            connection.endBatchEdit()
            spaceAt = 0
        } else {
            connection.commitText(" ", 1)
            spaceAt = now
        }
        hasOwnSpace = false
    }

    override fun erase() {
        hush()
        goOnWriting()
        hasOwnSpace = false
        spaceAt = 0
        val whole = glided
        glided = null
        if (whole != null && !hasSelection && currentInputConnection?.getTextBeforeCursor(whole.length, 0)?.toString() == whole) {
            currentInputConnection?.deleteSurroundingText(whole.length, 0)
            return
        }
        val (typed, fix) = lastFix ?: (null to null)
        lastFix = null
        if (typed != null && fix != null && currentInputConnection?.getTextBeforeCursor(fix.length + 1, 0)?.toString() == "$fix ") {
            // The first thing after a correction that is not wanted is to erase it.
            currentInputConnection?.deleteSurroundingText(fix.length + 1, 0)
            currentInputConnection?.commitText(typed, 1)
            refused = typed
            return
        }
        // A whole piece of text is gone with one touch, so there is a way back.
        val gone = if (hasSelection) currentInputConnection?.getSelectedText(0)?.toString().orEmpty() else ""
        sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL)
        if (gone.length in 2 until MOST_TO_KEEP) offerUndo { currentInputConnection?.commitText(gone, 1) }
    }

    override fun around(): Around? {
        val (from, to) = cursor
        val connection = currentInputConnection
        if (from < 0 || from != to || connection == null) return null
        return Around(connection.getTextBeforeCursor(1_000, 0)?.toString().orEmpty(), connection.getTextAfterCursor(1_000, 0)?.toString().orEmpty(), from)
    }

    override fun stand(from: Int, to: Int) {
        currentInputConnection?.setSelection(from, to)
    }

    override fun recase(locale: Locale): Boolean {
        val connection = currentInputConnection ?: return false
        if (!hasSelection) return false
        val text = connection.getSelectedText(0)?.toString().orEmpty()
        if (text.isEmpty()) return false
        val from = minOf(cursor.first, cursor.second)
        val other = recased(text, locale)
        // Without letters, Shift is for what comes instead.
        if (other == text) return false
        connection.beginBatchEdit()
        connection.commitText(other, 1)
        // It stays selected, for the next way.
        if (from >= 0) connection.setSelection(from, from + other.length)
        connection.endBatchEdit()
        return true
    }

    /** What is selected gets translated, and otherwise what one writes from now on. */
    fun beginTranslation() {
        hush()
        hints = Hints()
        interpreter.begin(language, currentInputConnection?.getSelectedText(0)?.toString().orEmpty().take(MOST_TO_TRANSLATE))
        mode = Mode.Translate
    }

    /** A clip in the language of the phone, or in the one chosen last if it is that already. */
    fun translate(clip: Clip) {
        Clips.scope.launch {
            val text = Clips.detail(clip.id)?.text?.take(MOST_TO_TRANSLATE) ?: return@launch
            interpreter.begin(language, "")
            val own = resources.configuration.locales[0].language
            val from = Translation.languageOf(this@ClipKeyboard, text) ?: interpreter.from
            interpreter.change(from, if (from != own) own else if (interpreter.to != own) interpreter.to else "en")
            interpreter.change(text)
            mode = Mode.Translate
        }
    }

    fun endTranslation() {
        interpreter.finish()
        mode = Mode.Letters
    }

    /** Takes the translation as it is. Once more, and it is the key of the field. */
    fun enterTranslation() = if (interpreter.text.isBlank()) enter() else interpreter.finish()

    /** Puts a text into the field that can still change. */
    fun compose(text: String) {
        currentInputConnection?.setComposingText(text, 1)
    }

    fun settle() {
        currentInputConnection?.finishComposingText()
    }

    /** A key that only a computer has, such as Ctrl with Z. */
    fun press(key: Int, meta: Int = 0) {
        val now = SystemClock.uptimeMillis()
        val flags = KeyEvent.FLAG_SOFT_KEYBOARD or KeyEvent.FLAG_KEEP_TOUCH_MODE
        for (action in listOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) {
            currentInputConnection?.sendKeyEvent(KeyEvent(now, now, action, key, 0, meta, KeyCharacterMap.VIRTUAL_KEYBOARD, 0, flags))
        }
    }

    /** Moves the cursor, or the end of what is selected. At the end of a text, the arrows would leave the field. */
    fun go(key: Int, selects: Boolean) {
        val connection = currentInputConnection ?: return
        val hasRoom = when (key) {
            KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_DPAD_UP -> !connection.getTextBeforeCursor(1, 0).isNullOrEmpty() || hasSelection
            KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_DPAD_DOWN -> !connection.getTextAfterCursor(1, 0).isNullOrEmpty() || hasSelection
            else -> true
        }
        if (hasRoom) press(key, if (selects) KeyEvent.META_SHIFT_ON else 0)
    }

    /** What the menu of a selected text has, such as `android.R.id.copy`. */
    fun ask(what: Int) {
        currentInputConnection?.performContextMenuAction(what)
    }

    fun openSettings() =
        startActivity(Intent(this, MainActivity::class.java).setAction(MainActivity.OPEN_KEYBOARD).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))

    /**
     * A finger goes over the letters in one go. In the end the likeliest word is written, and the others are on
     * offer. Before that, they only show what it would be.
     */
    fun glide(glide: Glide, isOver: Boolean) {
        hush()
        if (!isOver && gliding?.isActive == true) return
        gliding?.cancel()
        gliding = Clips.scope.launch {
            val connection = currentInputConnection ?: return@launch
            val before = connection.getTextBeforeCursor(90, 0)?.toString().orEmpty()
            // A word that is written like this stands alone.
            val needsSpace = before.isNotEmpty() && !before.last().isWhitespace() && before.last() !in "([{\"'“‘/-"
            val words = Lexicon.glide(this@ClipKeyboard, languages, if (needsSpace) "$before " else before, glide)
            val word = words.firstOrNull() ?: return@launch
            looking?.cancel()
            if (!isOver) {
                hints = Hints(Guess(words = words.take(1)))
                return@launch
            }
            if (glided != null) learn(before)
            connection.commitText((if (needsSpace) " " else "") + word, 1)
            glided = word
            hasOwnSpace = false
            hints = Hints(Guess(word, words.drop(1)))
        }
    }

    /** Takes a word in place of the one that was begun, or puts it in as the next one. */
    fun complete(word: String) {
        val guess = hints.guess
        if (word == guess.typed) {
            // The user insists, so it is a word.
            refused = word
            currentInputConnection?.getTextBeforeCursor(90, 0)?.let { learn(it.toString()) }
        }
        replace(guess.typed, word)
        currentInputConnection?.getTextBeforeCursor(90, 0)?.let { learn(it.toString()) }
    }

    /** A word nobody wants to see again. If it is one of the language, it only loses what was learned about it. */
    fun forget(word: String) {
        Clips.scope.launch {
            Lexicon.forget(this@ClipKeyboard, languages, word)
            hints = hints.copy(guess = hints.guess.copy(words = hints.guess.words - word))
            message = getString(R.string.forgotten)
        }
    }

    /** An emoji goes with the word it was offered for. */
    fun add(emoji: String) {
        val connection = currentInputConnection ?: return
        finishWord(connection)
        val needsSpace = connection.getTextBeforeCursor(1, 0)?.lastOrNull()?.isWhitespace() == false
        connection.commitText((if (needsSpace) " " else "") + emoji + " ", 1)
        hasOwnSpace = true
        Prefs.useEmoji(emoji)
    }

    private fun replace(typed: String, text: String) {
        val connection = currentInputConnection ?: return
        // The cursor may be somewhere else by now.
        if (connection.getTextBeforeCursor(typed.length, 0)?.toString() != typed) return
        connection.beginBatchEdit()
        connection.deleteSurroundingText(typed.length, 0)
        connection.commitText("$text ", 1)
        connection.endBatchEdit()
        hasOwnSpace = true
        hints = Hints()
    }

    fun enter() {
        hush()
        val options = currentInputEditorInfo?.imeOptions ?: 0
        val isPlain = options and EditorInfo.IME_FLAG_NO_ENTER_ACTION != 0
        val action = options and EditorInfo.IME_MASK_ACTION
        if (isPlain || action == EditorInfo.IME_ACTION_NONE || action == EditorInfo.IME_ACTION_UNSPECIFIED) {
            currentInputConnection?.commitText("\n", 1)
        } else {
            currentInputConnection?.performEditorAction(action)
        }
        hasOwnSpace = false
    }

    fun saveSelection() {
        val text = currentInputConnection?.getSelectedText(0)?.toString().orEmpty()
        if (text.isBlank()) return
        Clips.scope.launch {
            if (Clips.add(text, null, source(), isOnPurpose = true) != null) message = getString(R.string.saved)
        }
    }

    /** Back to the keyboard that was used before, or the list of all. */
    fun leave() {
        if (!goBack()) chooseKeyboard()
    }

    fun chooseKeyboard() {
        manager?.showInputMethodPicker()
    }

    /** For Android, speaking is a keyboard of its own, which goes back here when it is done. */
    private fun voice(): Pair<String, InputMethodSubtype>? = manager?.enabledInputMethodList.orEmpty().firstNotNullOfOrNull { method ->
        manager?.getEnabledInputMethodSubtypeList(method, true)?.firstOrNull { it.mode == "voice" }?.let { method.id to it }
    }

    fun speak() {
        when {
            hearing != null -> hush()
            !Ear.isPossible(this) -> voice()?.let { (method, way) -> runCatching { switchInputMethod(method, way) } }
            !Ear.isAllowed(this) -> {
                wantsToSpeak = true
                startActivity(Intent(this, SpeakActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NO_ANIMATION))
            }
            else -> {
                hints = Hints()
                mode = Mode.Letters
                hearing = Hearing()
                val phone = resources.configuration.locales[0]
                val language = Layout.of(Prefs.layout, phone).language
                // The phone knows which English or Portuguese it is.
                ear.start(if (phone.language == language) phone.toLanguageTag() else language)
            }
        }
    }

    /** Stops listening. What was heard so far stays in the field. */
    fun hush() {
        if (hearing == null) return
        hearing = null
        isFolded = false
        ear.stop()
        currentInputConnection?.finishComposingText()
    }

    override fun hear(text: String, isSure: Boolean) {
        val connection = currentInputConnection ?: return
        if (hearing?.hasWords != true) {
            // The first words go on with what is there, with a space or a large letter if they need one.
            val before = connection.getTextBeforeCursor(1, 0)
            needsSpace = !before.isNullOrEmpty() && !before.last().isWhitespace()
            needsLarge = beginsSentence
        }
        val locale = Layout.of(Prefs.layout, resources.configuration.locales[0]).locale
        val words = (if (needsSpace) " " else "") + if (needsLarge) text.replaceFirstChar { it.toString().uppercase(locale) } else text
        if (isSure) {
            connection.commitText(words, 1)
            needsSpace = true
            needsLarge = words.last() in ".!?"
        } else {
            connection.setComposingText(words, 1)
        }
        hearing = (hearing ?: Hearing()).copy(hasWords = true)
    }

    override fun feel(level: Float) {
        hearing = hearing?.copy(level = level)
    }

    override fun end(problem: Int?) {
        hush()
        message = when (problem) {
            null -> return
            SpeechRecognizer.ERROR_NETWORK, SpeechRecognizer.ERROR_NETWORK_TIMEOUT, SpeechRecognizer.ERROR_SERVER, SpeechRecognizer.ERROR_SERVER_DISCONNECTED -> getString(R.string.needs_internet)
            else -> getString(R.string.not_understood)
        }
    }

    /** A keyboard cannot ask for the finger, but an activity can. */
    fun unlock() = startActivity(Intent(this, LockActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NO_ANIMATION))

    /** Android does not always know which keyboard came before. Returns `false` when there is no other one. */
    private fun goBack(): Boolean {
        if (switchToPreviousInputMethod()) return true
        val others = manager?.enabledInputMethodList.orEmpty().filter { method ->
            // Voice input is a keyboard for Android, too.
            method.packageName != packageName && (0 until method.subtypeCount).any { method.getSubtypeAt(it).mode == "keyboard" }
        }
        val usual = others.firstOrNull { it.id == Prefs.usualKeyboard } ?: others.firstOrNull() ?: return false
        return runCatching { switchInputMethod(usual.id) }.isSuccess
    }
}

/** How long a copy is new enough to be offered, and how long something can be taken back. In milliseconds. */
private const val NEW_FOR = 3 * 60_000L
private const val UNDO_FOR = 7_000L

/** More than that is not worth being kept for a way back. */
private const val MOST_TO_KEEP = 20_000

/** More than that would keep the phone busy for too long. */
private const val MOST_TO_TRANSLATE = 3_000

private fun fieldOf(type: Int): Field {
    val kind = type and InputType.TYPE_MASK_VARIATION
    return when (type and InputType.TYPE_MASK_CLASS) {
        InputType.TYPE_CLASS_NUMBER, InputType.TYPE_CLASS_DATETIME -> Field.Number
        InputType.TYPE_CLASS_PHONE -> Field.Phone
        InputType.TYPE_CLASS_TEXT -> when (kind) {
            InputType.TYPE_TEXT_VARIATION_PASSWORD, InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD, InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD -> Field.Secret
            InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS, InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS -> Field.Mail
            InputType.TYPE_TEXT_VARIATION_URI -> Field.Link
            else -> Field.Text
        }
        else -> Field.Text
    }
}
