package io.github.umutkocak.copyard

import android.app.Application
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.res.Configuration
import android.os.UserManager
import androidx.core.content.ContextCompat
import androidx.core.content.getSystemService
import io.github.umutkocak.copyard.core.Board
import io.github.umutkocak.copyard.core.Clips
import io.github.umutkocak.copyard.core.Lock
import io.github.umutkocak.copyard.core.Phone
import io.github.umutkocak.copyard.core.Prefs
import io.github.umutkocak.copyard.core.Shots
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

class CopyardApp : Application() {
    override fun onCreate() {
        super.onCreate()
        val users = getSystemService<UserManager>()
        if (users?.isUserUnlocked != false) return begin()
        // Only the keyboard runs before the first unlock, for the password.
        Prefs.openEarly(this)
        val opened = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                unregisterReceiver(this)
                begin()
            }
        }
        ContextCompat.registerReceiver(this, opened, IntentFilter(Intent.ACTION_USER_UNLOCKED), ContextCompat.RECEIVER_NOT_EXPORTED)
        // It may have happened in between, and then nobody says so any more.
        if (users.isUserUnlocked) begin()
    }

    /** From here on, what the app has stored can be read. */
    private fun begin() {
        if (Phone.isOpened) return
        Prefs.open(this)
        Lock.start()
        Clips.open(this)
        Phone.isOpened = true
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
        if (Phone.isOpened) Clips.follow()
    }
}
