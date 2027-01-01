package io.github.umutkocak.copyard

import android.app.Application
import android.content.res.Configuration
import io.github.umutkocak.copyard.core.Board
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Prefs

class CopyardApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Prefs.open(this)
        Clips.open(this)
        Board.clearFiles(this)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        Clips.follow()
    }
}
