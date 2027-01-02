package io.github.umutkocak.copyard

import android.os.Bundle
import androidx.activity.ComponentActivity
import io.github.umutkocak.copyard.core.Lock

/** A keyboard cannot ask for a finger. It opens this, which goes away with the answer. */
class LockActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) Lock.ask(this) { finish() }
    }
}
