package io.github.umutkocak.copyard.core

import android.app.KeyguardManager
import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.getSystemService

/**
 * Whether the phone is locked. The keyboard is also there for the password that unlocks it, and whoever holds the phone
 * then does not have to be its owner. So until it is unlocked there are only letters, and nothing of the user.
 */
object Phone {
    /** After a restart, Android keeps what the app has stored closed until the phone is unlocked for the first time. */
    var isOpened by mutableStateOf(false)
        internal set

    private var isLocked by mutableStateOf(false)

    /** Nothing of the user may be seen. */
    val isBarred get() = !isOpened || isLocked

    fun look(context: Context) {
        isLocked = context.getSystemService<KeyguardManager>()?.isDeviceLocked == true
    }
}
