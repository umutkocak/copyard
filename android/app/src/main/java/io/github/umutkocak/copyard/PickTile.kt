package io.github.umutkocak.copyard

import android.content.Intent

/** A tile in the quick settings that opens the clips over the app in front. */
class PickTile : ClearTile() {
    override fun intent() = Intent(this, PickActivity::class.java)
}
