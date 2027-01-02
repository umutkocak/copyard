package io.github.umutkocak.copyard

import android.content.Intent
import android.os.Bundle
import android.provider.Settings
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.lifecycleScope
import io.github.umutkocak.copyard.core.Board
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Lock
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Shots
import io.github.umutkocak.copyard.core.Presence
import io.github.umutkocak.copyard.ui.CopyardTheme
import io.github.umutkocak.copyard.ui.DevicesScreen
import io.github.umutkocak.copyard.ui.KeyboardScreen
import io.github.umutkocak.copyard.ui.Library
import io.github.umutkocak.copyard.ui.LibraryState
import io.github.umutkocak.copyard.ui.LicensesScreen
import io.github.umutkocak.copyard.ui.LocalPalette
import io.github.umutkocak.copyard.ui.LockScreen
import io.github.umutkocak.copyard.ui.SettingsScreen
import io.github.umutkocak.copyard.ui.Words
import io.github.umutkocak.copyard.ui.collectAsStateNow
import kotlinx.coroutines.launch

/** What is open. It outlives a turn of the phone. */
class MainState : ViewModel() {
    val library = LibraryState()
    var places by mutableStateOf(listOf(Place.Library))
    var ticket by mutableStateOf<String?>(null)
    val place get() = places.last()

    /** Counts up when the keyboard asks for its settings, which then begin with the list of the pages. */
    var keyboardOpened by mutableIntStateOf(0)

    fun go(to: Place) {
        places = places - to + to
    }

    fun back() {
        if (places.size > 1) places = places.dropLast(1)
    }
}

enum class Place { Library, Settings, Devices, Keyboard, Licenses }

class MainActivity : ComponentActivity() {
    private lateinit var state: MainState

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        state = ViewModelProvider(this)[MainState::class.java]
        if (savedInstanceState == null) read(intent)
        setContent {
            CopyardTheme {
                val palette = LocalPalette.current
                SideEffect {
                    val clear = android.graphics.Color.TRANSPARENT
                    val bars = if (palette.isDark) SystemBarStyle.dark(clear) else SystemBarStyle.light(clear, palette.ink.toArgb())
                    enableEdgeToEdge(bars, bars)
                }
                val problem by Clips.problem.collectAsStateNow()
                problem?.let {
                    Box(Modifier.fillMaxSize().padding(32.dp), Alignment.Center) { Words(it) }
                    return@CopyardTheme
                }
                // Neither the overview of apps nor a recording shows what is locked.
                LaunchedEffect(Prefs.hasLock) {
                    if (Prefs.hasLock) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE) else window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
                }
                if (Lock.isClosed) {
                    LaunchedEffect(Unit) { unlock() }
                    LockScreen(onUnlock = ::unlock)
                    return@CopyardTheme
                }
                BackHandler(state.places.size > 1) { state.back() }
                AnimatedContent(
                    state.place,
                    Modifier.background(palette.ground).windowInsetsPadding(WindowInsets.displayCutout.only(WindowInsetsSides.Horizontal)),
                    transitionSpec = {
                        val way = if (targetState.ordinal > initialState.ordinal) 1 else -1
                        (fadeIn() + slideInHorizontally { way * it / 8 }) togetherWith (fadeOut() + slideOutHorizontally { -way * it / 8 })
                    },
                    label = "place",
                ) { place ->
                    when (place) {
                        Place.Library -> Library(state.library, { state.go(Place.Devices) }, { state.go(Place.Settings) }, { state.go(Place.Keyboard) })
                        Place.Settings -> SettingsScreen({ state.go(Place.Devices) }, { state.go(Place.Keyboard) }, { state.go(Place.Licenses) }, state::back)
                        Place.Devices -> DevicesScreen(state.ticket, { state.ticket = null }, state::back)
                        Place.Keyboard -> key(state.keyboardOpened) { KeyboardScreen(state::back) }
                        Place.Licenses -> LicensesScreen(state::back)
                    }
                }
            }
        }
    }

    private fun unlock() = Lock.ask(this) {}

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        read(intent)
    }

    /** The camera app may have read the code of another device, or the keyboard opens its settings. */
    private fun read(intent: Intent) {
        if (intent.action == OPEN_KEYBOARD) {
            state.keyboardOpened++
            state.go(Place.Keyboard)
        }
        val link = intent.data?.takeIf { intent.action == Intent.ACTION_VIEW && it.scheme == "copyard" } ?: return
        state.ticket = link.toString()
        state.go(Place.Devices)
    }

    override fun onStart() {
        super.onStart()
        Lock.look()
        Presence.begin(this)
        // The one to go back to after a clip was put into a field.
        val keyboard = Settings.Secure.getString(contentResolver, Settings.Secure.DEFAULT_INPUT_METHOD)
        if (keyboard?.startsWith("$packageName/") == false) Prefs.usualKeyboard = keyboard
    }

    override fun onStop() {
        super.onStop()
        Lock.leave()
        Presence.end()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        // Android shows the clipboard only to a window that has the focus.
        if (!hasFocus) return
        lifecycleScope.launch {
            if (Prefs.takesIn) Board.take(this@MainActivity)
            Shots.take(this@MainActivity)
        }
    }

    companion object {
        const val OPEN_KEYBOARD = "io.github.umutkocak.copyard.KEYBOARD"
    }
}
