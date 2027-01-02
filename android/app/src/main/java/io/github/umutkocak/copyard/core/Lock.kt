package io.github.umutkocak.copyard.core

import android.app.Activity
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.app.KeyguardManager
import android.os.Build
import android.os.CancellationSignal
import android.os.SystemClock
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.getSystemService
import io.github.umutkocak.copyard.R

/** Nobody but the owner of the phone sees the clips, if they want that. The app and the keyboard share it. */
object Lock {
    /** After this time without anybody looking, the clips are covered again. */
    private const val PATIENCE = 3 * 60_000L

    var isClosed by mutableStateOf(false)
        private set

    private var seenAt = 0L

    fun start() {
        isClosed = Prefs.hasLock
    }

    /** Somebody begins to look at the clips. */
    fun look() {
        if (Prefs.hasLock && SystemClock.elapsedRealtime() - seenAt > PATIENCE) isClosed = true
    }

    /** Nobody looks any more. */
    fun leave() {
        if (!isClosed) seenAt = SystemClock.elapsedRealtime()
    }

    fun isPossible(activity: Activity) = activity.getSystemService<KeyguardManager>()?.isDeviceSecure == true

    /** Asks for the finger, the face, or what unlocks the phone. */
    fun ask(activity: Activity, onDone: (Boolean) -> Unit) {
        val prompt = BiometricPrompt.Builder(activity).setTitle(activity.getString(R.string.unlock))
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val ways = BiometricManager.Authenticators.BIOMETRIC_WEAK or BiometricManager.Authenticators.DEVICE_CREDENTIAL
            prompt.setAllowedAuthenticators(ways)
        } else {
            @Suppress("DEPRECATION")
            prompt.setDeviceCredentialAllowed(true)
        }
        val answer = object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                seenAt = SystemClock.elapsedRealtime()
                isClosed = false
                onDone(true)
            }

            override fun onAuthenticationError(code: Int, text: CharSequence) = onDone(false)
        }
        runCatching { prompt.build().authenticate(CancellationSignal(), activity.mainExecutor, answer) }
            .onFailure { onDone(false) }
    }

    fun change(on: Boolean) {
        Prefs.changeLock(on)
        isClosed = false
        seenAt = SystemClock.elapsedRealtime()
    }
}
