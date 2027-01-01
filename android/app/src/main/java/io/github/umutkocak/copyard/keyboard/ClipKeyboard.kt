package io.github.umutkocak.copyard.keyboard

import android.content.ClipDescription
import android.content.ClipboardManager
import android.inputmethodservice.InputMethodService
import android.text.InputType
import android.view.KeyEvent
import android.view.View
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.Toast
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.platform.ViewCompositionStrategy
import androidx.core.content.getSystemService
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
import io.github.umutkocak.copyard.R
import io.github.umutkocak.copyard.core.Board
import io.github.umutkocak.copyard.core.Clip
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Face
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Presence
import io.github.umutkocak.copyard.core.Source
import io.github.umutkocak.copyard.ui.CopyardTheme
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * The clips as a keyboard: a tap puts one into the field of any app. It can type as well, so that nobody
 * has to change the keyboard for a word or two.
 *
 * Android shows the clipboard in the background only to the chosen keyboard. So as long as this is the
 * one, every copy is kept at once.
 */
class ClipKeyboard : InputMethodService(), LifecycleOwner, SavedStateRegistryOwner {
    private val states = LifecycleRegistry(this)
    private val saved = SavedStateRegistryController.create(this)
    private val board by lazy { getSystemService<ClipboardManager>() }
    private val onCopy = ClipboardManager.OnPrimaryClipChangedListener { take() }
    private var isShown = false

    override val lifecycle: Lifecycle get() = states
    override val savedStateRegistry: SavedStateRegistry get() = saved.savedStateRegistry

    /** Counts up each time the keyboard opens, so that it begins with the newest clips. */
    var opened by mutableIntStateOf(0)
        private set

    /** Some text is selected in the field. */
    var hasSelection by mutableStateOf(false)
        private set

    /** The next letter begins a sentence. */
    var beginsSentence by mutableStateOf(false)
        private set

    var enterIcon by mutableIntStateOf(R.drawable.ic_enter)
        private set

    /** A short answer to what was just done, such as “Copied, now paste it”. */
    var message by mutableStateOf<String?>(null)

    override fun onCreate() {
        super.onCreate()
        saved.performRestore(null)
        states.currentState = Lifecycle.State.CREATED
        board?.addPrimaryClipChangedListener(onCopy)
    }

    override fun onDestroy() {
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

    /** A turned phone is low, and then the field has to stay in sight. */
    override fun onEvaluateFullscreenMode() = false

    override fun onStartInputView(info: EditorInfo, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        hasSelection = info.initialSelStart != info.initialSelEnd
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
        opened++
        Presence.begin(this)
        take()
    }

    override fun onWindowHidden() {
        super.onWindowHidden()
        if (!isShown) return
        isShown = false
        states.currentState = Lifecycle.State.CREATED
        Presence.end()
    }

    override fun onUpdateSelection(oldStart: Int, oldEnd: Int, newStart: Int, newEnd: Int, composingStart: Int, composingEnd: Int) {
        super.onUpdateSelection(oldStart, oldEnd, newStart, newEnd, composingStart, composingEnd)
        hasSelection = newStart != newEnd
        lookAtSentence()
    }

    private fun lookAtSentence() {
        val type = currentInputEditorInfo?.inputType ?: 0
        beginsSentence = type and InputType.TYPE_MASK_CLASS == InputType.TYPE_CLASS_TEXT && (currentInputConnection?.getCursorCapsMode(type) ?: 0) != 0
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
            if (clip.face is Face.Image) {
                insertPicture(clip)
            } else {
                val text = Clips.detail(clip.id)?.text ?: return@launch
                currentInputConnection?.commitText(text, 1)
                Clips.used(clip.id)
            }
            if (isDone && Prefs.goesBack) {
                // The app takes the text first. Without another keyboard, this one stays.
                delay(120)
                goBack()
            }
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
            if (Prefs.goesBack) Toast.makeText(this, R.string.copied_paste_it, Toast.LENGTH_SHORT).show()
        }
    }

    fun type(text: String) {
        currentInputConnection?.commitText(text, 1)
    }

    fun erase() = sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL)

    fun enter() {
        val options = currentInputEditorInfo?.imeOptions ?: 0
        val isPlain = options and EditorInfo.IME_FLAG_NO_ENTER_ACTION != 0
        val action = options and EditorInfo.IME_MASK_ACTION
        if (isPlain || action == EditorInfo.IME_ACTION_NONE || action == EditorInfo.IME_ACTION_UNSPECIFIED) {
            currentInputConnection?.commitText("\n", 1)
        } else {
            currentInputConnection?.performEditorAction(action)
        }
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
        if (!goBack()) getSystemService<InputMethodManager>()?.showInputMethodPicker()
    }

    /** Android does not always know which keyboard came before. Returns `false` when there is no other one. */
    private fun goBack(): Boolean {
        if (switchToPreviousInputMethod()) return true
        val others = getSystemService<InputMethodManager>()?.enabledInputMethodList.orEmpty().filter { method ->
            // Voice input is a keyboard for Android, too.
            method.packageName != packageName && (0 until method.subtypeCount).any { method.getSubtypeAt(it).mode == "keyboard" }
        }
        val usual = others.firstOrNull { it.id == Prefs.usualKeyboard } ?: others.firstOrNull() ?: return false
        return runCatching { switchInputMethod(usual.id) }.isSuccess
    }
}
