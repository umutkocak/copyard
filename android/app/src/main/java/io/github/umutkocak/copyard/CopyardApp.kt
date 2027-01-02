package io.github.umutkocak.copyard

import android.app.Application
import android.content.res.Configuration
import io.github.umutkocak.copyard.core.Board
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Lock
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Shots
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

class CopyardApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Prefs.open(this)
        Lock.start()
        Clips.open(this)
        Board.clearFiles(this)
        Shots.watch(this)
        Clips.scope.launch {
            // Many clips can come at once, and the widget is no reason to hurry.
            Clips.changes.collectLatest {
                delay(1_500)
                ClipsWidget.refresh(this@CopyardApp)
            }
        }
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        Clips.follow()
    }
}
