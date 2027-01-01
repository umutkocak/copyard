package io.github.umutkocak.copyard.keyboard

import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Intent
import android.graphics.Rect
import android.inputmethodservice.InputMethodService
import android.os.SystemClock
import android.text.InputType
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.View
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.view.inputmethod.InputMethodSubtype
import android.widget.Toast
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
import io.github.umutkocak.copyard.core.Board
import io.github.umutkocak.copyard.core.Clip
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Face
import io.github.umutkocak.copyard.core.Lock
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Presence
import io.github.umutkocak.copyard.core.Scope
import io.github.umutkocak.copyard.core.Shots
import io.github.umutkocak.copyard.core.Source
import io.github.umutkocak.copyard.core.Stack
import io.github.umutkocak.copyard.core.Way
import io.github.umutkocak.copyard.core.labelOf
import io.github.umutkocak.copyard.ui.CopyardTheme
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** What fits the word that is being typed: words of the spell checker, and a clip that begins like it. */
data class Hints(val typed: String = "", val words: List<String> = emptyList(), val clip: Clip? = null)

/**
 * The clips as a keyboard: a tap puts one into the field of any app. It types as well, so that one can stay
 * with it. Whoever only comes for a clip gets the usual keyboard back.
 *
 * Android shows the clipboard in the background only to the chosen keyboard. So as long as this is the
 * one, every copy is kept at once.
 */
class ClipKeyboard : InputMethodService(), LifecycleOwner, SavedStateRegistryOwner, Writer {
    private val states = LifecycleRegistry(this)
    private val saved = SavedStateRegistryController.create(this)
    private val board by lazy { getSystemService<ClipboardManager>() }
    private val onCopy = ClipboardManager.OnPrimaryClipChangedListener { take() }
    private val manager by lazy { getSystemService<InputMethodManager>() }
    private val speller by lazy { Speller(this) { word, words -> if (word == lastWord(hints.typed)) hints = hints.copy(words = words) } }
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

    var mode by mutableStateOf(Mode.Clips)

    var hints by mutableStateOf(Hints())
        private set

    /** The phone can write what one says. */
    var hasVoice by mutableStateOf(false)
        private set

    /** The room that the bars of Android take, in pixels. */
    var bars by mutableStateOf(Edges.NONE)
        private set

    private val panel = Rect()

    /** Where the cursor is, or both ends of what is selected. */
    private var cursor = -1 to -1

    /** When the last space was typed. A second one at once makes a full stop of it. */
    private var spaceAt = 0L

    /** The last space came with a word, so a comma takes its place. */
    private var hasOwnSpace = false
    private var looking: Job? = null

    var enterIcon by mutableIntStateOf(R.drawable.ic_enter)
        private set

    /** A short answer to what was just done, such as “Copied, now paste it”. */
    var message by mutableStateOf<String?>(null)

    override fun onCreate() {
        super.onCreate()
        saved.performRestore(null)
        states.currentState = Lifecycle.State.CREATED
        isVisit = !Prefs.stays
        board?.addPrimaryClipChangedListener(onCopy)
    }

    override fun onDestroy() {
        // Android only ends it in good order when another keyboard is chosen.
        Prefs.stays = false
        speller.close()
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
            setContent { CopyardTheme { KeyboardView(this@ClipKeyboard) } }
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

    /** A turned phone is low, and then the field has to stay in sight. */
    override fun onEvaluateFullscreenMode() = false

    override fun onStartInputView(info: EditorInfo, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        cursor = info.initialSelStart to info.initialSelEnd
        hasSelection = info.initialSelStart != info.initialSelEnd
        field = fieldOf(info.inputType)
        hints = Hints()
        hasOwnSpace = false
        enterIcon = when (info.imeOptions and (EditorInfo.IME_MASK_ACTION or EditorInfo.IME_FLAG_NO_ENTER_ACTION)) {
            EditorInfo.IME_ACTION_SEARCH -> R.drawable.ic_search
            EditorInfo.IME_ACTION_GO, EditorInfo.IME_ACTION_NEXT, EditorInfo.IME_ACTION_SEND -> R.drawable.ic_arrow_right
            EditorInfo.IME_ACTION_DONE -> R.drawable.ic_check
            else -> R.drawable.ic_enter
        }
        lookAtSentence()
    }

    override fun onWindowShown() {
        super.onWindowShown()
        if (isShown) return
        isShown = true
        states.currentState = Lifecycle.State.RESUMED
        message = null
        mode = if (isVisit || mode == Mode.Clips || mode == Mode.Search) Mode.Clips else Mode.Letters
        hasVoice = voice() != null
        opened++
        Clips.scope.launch { Shots.take(this@ClipKeyboard) }
        Lock.look()
        Presence.begin(this)
        take()
    }

    override fun onWindowHidden() {
        super.onWindowHidden()
        if (!isShown) return
        isShown = false
        states.currentState = Lifecycle.State.CREATED
        looking?.cancel()
        speller.close()
        Lock.leave()
        Presence.end()
    }

    override fun onUpdateSelection(oldStart: Int, oldEnd: Int, newStart: Int, newEnd: Int, composingStart: Int, composingEnd: Int) {
        super.onUpdateSelection(oldStart, oldEnd, newStart, newEnd, composingStart, composingEnd)
        cursor = newStart to newEnd
        hasSelection = newStart != newEnd
        lookAtSentence()
        lookForHints()
    }

    private fun lookAtSentence() {
        val type = currentInputEditorInfo?.inputType ?: 0
        beginsSentence = type and InputType.TYPE_MASK_CLASS == InputType.TYPE_CLASS_TEXT && (currentInputConnection?.getCursorCapsMode(type) ?: 0) != 0
    }

    /** Looks for what could be meant, once the fingers rest for a moment. */
    private fun lookForHints() {
        looking?.cancel()
        if (!Prefs.offersWords || mode != Mode.Letters || field == Field.Secret || field == Field.Number || field == Field.Phone) return
        looking = Clips.scope.launch {
            delay(90)
            val before = if (hasSelection) "" else currentInputConnection?.getTextBeforeCursor(64, 0)?.toString().orEmpty()
            val typed = lastToken(before)
            if (typed != hints.typed) hints = if (typed.isEmpty()) Hints() else hints.copy(typed = typed, clip = null)
            if (typed.isEmpty()) return@launch
            val word = lastWord(typed)
            val wantsWords = (currentInputEditorInfo?.inputType ?: 0) and InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS == 0
            if (word.length > 1 && wantsWords) speller.ask(word, Layout.of(Prefs.layout, resources.configuration.locales[0]).locale) else hints = hints.copy(words = emptyList())
            if (typed.length < 3 || Lock.isClosed) return@launch
            val clip = Clips.find(typed, Scope.All, 12).clips.firstOrNull {
                val label = labelOf(it)
                !it.isSecret && label.length > typed.length && label.startsWith(typed, ignoreCase = true)
            }
            if (typed == hints.typed) hints = hints.copy(clip = clip)
        }
    }

    private fun source() = Source.of(this, currentInputEditorInfo?.packageName)

    private fun take() {
        Clips.scope.launch {
            val isNew = Board.take(this@ClipKeyboard, source()) == Board.Taken.Saved
            // The app is closed, so the other devices only hear of it if somebody tells them.
            if (isNew && !isShown) Presence.visit(this@ClipKeyboard)
        }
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
        currentInputConnection?.commitText(text, 1)
        hasOwnSpace = false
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
        val (info, connection) = currentInputEditorInfo to currentInputConnection
        val takesIt = info != null && EditorInfoCompat.getContentMimeTypes(info).any { ClipDescription.compareMimeTypes("image/png", it) }
        if (takesIt && connection != null) {
            val uri = Board.fileOf(this, clip) ?: return
            val content = InputContentInfoCompat(uri, ClipDescription("Copyard", arrayOf("image/png")), null)
            if (InputConnectionCompat.commitContent(connection, info, content, InputConnectionCompat.INPUT_CONTENT_GRANT_READ_URI_PERMISSION, null)) {
                Clips.used(clip.id)
                return
            }
        }
        if (Board.put(this, clip)) {
            message = getString(R.string.copied_paste_it)
            // This keyboard may be gone in a moment.
            if (isVisit && Prefs.goesBack) Toast.makeText(this, R.string.copied_paste_it, Toast.LENGTH_SHORT).show()
        }
    }

    override fun type(text: String) {
        val connection = currentInputConnection ?: return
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
        val connection = currentInputConnection ?: return
        val now = SystemClock.uptimeMillis()
        val isSecond = now - spaceAt < 600 && field == Field.Text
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
        hasOwnSpace = false
        spaceAt = 0
        sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL)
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

    /** Takes a word in place of the one that was begun. */
    fun complete(word: String) = replace(lastWord(hints.typed), word, hasSpace = true)

    fun complete(clip: Clip) {
        val typed = hints.typed
        Clips.scope.launch {
            replace(typed, Clips.detail(clip.id)?.text ?: return@launch, hasSpace = false)
            Clips.used(clip.id)
        }
    }

    private fun replace(typed: String, text: String, hasSpace: Boolean) {
        val connection = currentInputConnection ?: return
        // The cursor may be somewhere else by now.
        if (connection.getTextBeforeCursor(typed.length, 0)?.toString() != typed) return
        connection.beginBatchEdit()
        connection.deleteSurroundingText(typed.length, 0)
        connection.commitText(if (hasSpace) "$text " else text, 1)
        connection.endBatchEdit()
        hasOwnSpace = hasSpace
        hints = Hints()
    }

    fun enter() {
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
        val (method, way) = voice() ?: return
        runCatching { switchInputMethod(method, way) }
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
