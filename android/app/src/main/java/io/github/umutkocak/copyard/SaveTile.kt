package io.github.umutkocak.copyard

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.Intent
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService

/** A tile that opens one of the clear windows, which lie over the app in front. */
abstract class ClearTile : TileService() {
    abstract fun intent(): Intent

    override fun onStartListening() {
        qsTile?.apply {
            state = Tile.STATE_INACTIVE
            updateTile()
        }
    }

    @SuppressLint("StartActivityAndCollapseDeprecated")
    override fun onClick() {
        val intent = intent().addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startActivityAndCollapse(PendingIntent.getActivity(this, 0, intent, PendingIntent.FLAG_IMMUTABLE))
        } else {
            @Suppress("DEPRECATION")
            startActivityAndCollapse(intent)
        }
    }
}

/** Saves what was copied last. Only a window in front may read the clipboard, so one opens for a moment. */
class SaveTile : ClearTile() {
    override fun intent(): Intent = Intent(this, SaveActivity::class.java).setAction(SaveActivity.TAKE)
}
