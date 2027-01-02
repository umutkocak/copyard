package io.github.umutkocak.copyard.core

import android.content.Context
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import androidx.core.content.getSystemService
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.util.Locale
import java.util.TimeZone

/** The clips of this phone. The app and the keyboard share it, because they are one process. */
object Clips {
    /** Lives as long as the process. */
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    private val changed = MutableSharedFlow<Unit>(extraBufferCapacity = 1)
    private val others = MutableStateFlow(Devices())
    private val removed = MutableStateFlow(false)
    private val trouble = MutableStateFlow<String?>(null)

    /** Clips or folders are different now. */
    val changes: SharedFlow<Unit> = changed
    val devices: StateFlow<Devices> = others

    /** Another device took this one away, and the user has not seen that yet. */
    val wasRemoved: StateFlow<Boolean> = removed

    /** Why the clips cannot be opened at all. */
    val problem: StateFlow<String?> = trouble

    /** Before the phone is unlocked for the first time, there is nobody to ask. */
    private var isOpen = false

    fun open(context: Context) {
        val app = context.applicationContext
        val answer = Native.open(app, app.filesDir.resolve("clips").path, nameOf(app)) { what ->
            when (what) {
                "devices" -> scope.launch { readDevices() }
                "removed" -> {
                    removed.value = true
                    scope.launch { readDevices() }
                }
                else -> changed.tryEmit(Unit)
            }
        }
        trouble.value = answer.takeIf { it.isNotEmpty() }
        isOpen = true
        follow()
        scope.launch { readDevices() }
    }

    /** The language and the time zone can change while the process lives. */
    fun follow() {
        Native.setOffset(TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 60_000)
        val language = Locale.getDefault().toLanguageTag()
        scope.launch { ask("language") { put("code", language) } }
    }

    fun seeRemoved() {
        removed.value = false
    }

    internal suspend fun ask(what: String, fill: JSONObject.() -> Unit = {}): JSONObject = withContext(Dispatchers.IO) {
        if (!isOpen) return@withContext JSONObject()
        val answer = Native.call(JSONObject().put("do", what).apply(fill).toString())
        if (answer == "null") JSONObject() else JSONObject(answer)
    }

    private fun ids(clips: Collection<Long>) = JSONArray().apply { clips.forEach(::put) }

    suspend fun overview(): Overview = ask("overview").let { if (it.has("error")) Overview() else readOverview(it) }

    /** `kind` is its number in the core, see [Kinds]. */
    suspend fun find(text: String, scope: Scope, limit: Int, kind: Int? = null): Found = ask("list") {
        put("text", text).put("scope", scope.toJson()).put("limit", limit)
        kind?.let { put("kinds", JSONArray().put(it)) }
    }.let(::readFound)

    suspend fun parts(id: Long): Parts = readParts(ask("parts") { put("id", id) })

    /** The text of a clip, changed. `null` if that does not work with this text. */
    suspend fun changed(id: Long, way: Way): String? =
        ask("changed") { put("id", id).put("way", way.way) }.takeIf { it.has("text") }?.getString("text")

    suspend fun detail(id: Long): Detail? = ask("detail") { put("id", id) }.takeIf { it.has("card") }?.let {
        Detail(
            readClip(it.getJSONObject("card")),
            it.getString("text"),
            it.getBoolean("whole"),
            it.getBoolean("html"),
            it.text("note"),
            it.text("url"),
        )
    }

    /** Returns the number of the clip, or `null` if it was not kept. */
    suspend fun add(text: String, html: String?, source: Source?, isOnPurpose: Boolean): Long? {
        val answer = ask("add") {
            put("text", text)
            html?.let { put("html", it) }
            source?.let { put("app", JSONArray().put(it.key).put(it.name)) }
            put("on_purpose", isOnPurpose)
        }
        source?.let { remember(it) }
        return if (answer.has("id")) answer.getLong("id") else null
    }

    suspend fun addPicture(png: ByteArray, source: Source?): Long? = withContext(Dispatchers.IO) {
        val id = Native.addPicture(png, source?.key.orEmpty(), source?.name.orEmpty())
        source?.let { remember(it) }
        id.takeIf { it != 0L }
    }

    private suspend fun remember(source: Source) = withContext(Dispatchers.IO) {
        source.icon()?.let { Native.setIcon(source.key, source.name, it) }
    }

    suspend fun used(id: Long) = ask("used") { put("id", id) }

    suspend fun pin(clips: Collection<Long>, on: Boolean) = ask("pin") { put("ids", ids(clips)).put("on", on) }

    suspend fun file(clips: Collection<Long>, folder: Long?) =
        ask("file") { put("ids", ids(clips)).put("group", folder ?: JSONObject.NULL) }

    suspend fun title(id: Long, text: String) = ask("title") { put("id", id).put("text", text) }

    suspend fun note(id: Long, text: String) = ask("note") { put("id", id).put("text", text) }

    suspend fun text(id: Long, text: String) = ask("text") { put("id", id).put("text", text) }

    suspend fun delete(clips: Collection<Long>) = ask("delete") { put("ids", ids(clips)) }

    suspend fun restore(clips: Collection<Long>) = ask("restore") { put("ids", ids(clips)) }

    suspend fun addFolder(name: String): Long? =
        ask("add_group") { put("name", name) }.let { if (it.has("id")) it.getLong("id") else null }

    suspend fun changeFolder(id: Long, name: String, color: Int) =
        ask("change_group") { put("id", id).put("name", name).put("color", color) }

    suspend fun deleteFolder(id: Long) = ask("delete_group") { put("id", id) }

    suspend fun choices(): Choices = readChoices(ask("settings"))

    suspend fun choose(change: JSONObject.() -> Unit): Choices =
        readChoices(ask("change_settings") { put("settings", JSONObject().apply(change)) })

    suspend fun bytes(what: Int, id: Long): ByteArray? =
        withContext(Dispatchers.IO) { Native.bytes(what, id).takeIf { it.isNotEmpty() } }

    // The other devices.

    private suspend fun readDevices() {
        others.value = readDevices(ask("devices"))
    }

    suspend fun addDevice(on: Boolean) {
        others.value = readDevices(ask("add_device") { put("on", on) })
    }

    suspend fun useTicket(ticket: String) = ask("use_ticket") { put("ticket", ticket) }

    suspend fun pick(device: Device) = ask("pick_device") { put("key", device.key) }

    suspend fun confirm(isSame: Boolean) = ask("confirm_device") { put("same", isSame) }

    suspend fun removeDevice(device: Device) = ask("remove_device") { put("key", device.key) }

    suspend fun leave() {
        ask("leave_devices")
        readDevices()
    }

    internal suspend fun connect(on: Boolean) = ask("connect") { put("on", on) }

    private fun nameOf(context: Context): String =
        Settings.Global.getString(context.contentResolver, Settings.Global.DEVICE_NAME)?.takeIf { it.isNotBlank() }
            ?: Build.MODEL
}

/**
 * The phone only talks to the other devices while somebody looks at the clips, and for a moment after
 * something was saved. A connection that is always there would cost battery for nothing.
 */
object Presence {
    private val handler = Handler(Looper.getMainLooper())
    private val leave = Runnable { set(false) }
    private var count = 0
    private var isConnected = false
    private var lock: WifiManager.MulticastLock? = null

    fun begin(context: Context) {
        handler.removeCallbacks(leave)
        count++
        if (lock == null) {
            val wifi = context.applicationContext.getSystemService<WifiManager>()
            lock = wifi?.createMulticastLock("copyard")?.apply { setReferenceCounted(false) }
        }
        set(true)
    }

    fun end(after: Long = 45_000) {
        count--
        if (count <= 0) {
            count = 0
            handler.removeCallbacks(leave)
            handler.postDelayed(leave, after)
        }
    }

    /** Something was saved while the app is closed. The other devices get it now. */
    fun visit(context: Context) {
        begin(context)
        end(after = 25_000)
    }

    private fun set(on: Boolean) {
        // Asking again makes the core look for devices that were away.
        if (on || isConnected) Clips.scope.launch { Clips.connect(on) }
        if (on != isConnected) {
            isConnected = on
            // Without this, the phone does not hear what other devices say to everyone.
            runCatching { if (on) lock?.acquire() else lock?.release() }
        }
    }
}
