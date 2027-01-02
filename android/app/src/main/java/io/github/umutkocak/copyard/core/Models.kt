package io.github.umutkocak.copyard.core

import androidx.compose.runtime.Immutable
import org.json.JSONArray
import org.json.JSONObject

/** What a card shows of a clip. The core decides which one it is, see `face.rs`. */
@Immutable
sealed interface Face {
    data class Short(val text: String) : Face
    data class Text(val text: String) : Face
    data class Secret(val isCard: Boolean, val last: String?) : Face
    data class Link(
        val service: String?,
        val context: String?,
        val title: String,
        val badge: String?,
        val host: String,
    ) : Face
    data class Mail(val name: String, val host: String) : Face
    data class Phone(val number: String) : Face
    data class Color(val value: String, val argb: Int, val opacity: Int, val isLight: Boolean) : Face
    data class Code(val language: String?, val lines: List<String>) : Face
    data class Diff(val lines: List<String>, val added: Int, val removed: Int) : Face
    data class Entries(val entries: List<Pair<String, String>>) : Face
    data class Table(val rows: List<List<String>>) : Face
    data class Tasks(val tasks: List<Pair<Boolean, String>>, val done: Int, val all: Int) : Face
    data object Image : Face
    data class Files(val names: List<String>, val more: Int) : Face
}

@Immutable
data class Clip(
    val id: Long,
    val kind: String,
    val face: Face,
    val title: String?,
    val isNoted: Boolean,
    val isPinned: Boolean,
    val isSecret: Boolean,
    val usedAt: Long,
    val copiedAt: Long,
    val group: Long?,
    val app: Long?,
    /** The other device it was copied on. */
    val device: String?,
    val image: Pair<Int, Int>?,
    val chars: Int,
)

@Immutable
data class Detail(val clip: Clip, val text: String, val isWhole: Boolean, val hasHtml: Boolean, val note: String?, val url: String?)

/** A part of a text that is useful on its own. `kind` is the one in `pieces.rs`. */
@Immutable
data class Piece(val kind: String, val name: String, val text: String)

/** One way to take a text apart: `cell`, `value`, `line` or `part`. */
@Immutable
data class Split(val part: String, val parts: List<String>)

/** One way to change a text, such as to capital letters. */
@Immutable
data class Way(val way: Int, val name: String, val section: String)

@Immutable
data class Parts(val pieces: List<Piece> = emptyList(), val splits: List<Split> = emptyList(), val ways: List<Way> = emptyList())

@Immutable
data class Folder(val id: Long, val name: String, val color: Int, val count: Int, val depth: Int)

/** A group that makes itself. */
@Immutable
data class Topic(val id: Int, val name: String, val count: Int)

@Immutable
data class Overview(
    val folders: List<Folder> = emptyList(),
    val topics: List<Topic> = emptyList(),
    val all: Int = 0,
    val pinned: Int = 0,
    val apps: Map<Long, String> = emptyMap(),
) {
    fun folder(id: Long?): Folder? = folders.firstOrNull { it.id == id }
}

/** The part of the history a list shows. */
@Immutable
sealed interface Scope {
    data object All : Scope
    data object Pinned : Scope
    data class InFolder(val id: Long) : Scope
    data class About(val topic: Int) : Scope

    fun toJson(): Any = when (this) {
        All -> "all"
        Pinned -> "pinned"
        is InFolder -> JSONObject().put("group", id)
        is About -> JSONObject().put("topic", topic)
    }
}

@Immutable
data class Found(val clips: List<Clip> = emptyList(), val total: Int = 0, val close: String? = null)

@Immutable
data class Device(
    val key: String,
    val name: String,
    val system: String,
    val isConnected: Boolean = false,
    val seenAt: Long? = null,
    val coming: Int = 0,
) {
    val isPhone get() = system == "android" || system == "ios"
}

@Immutable
data class Asking(val name: String, val code: String, val isConfirmed: Boolean)

@Immutable
data class Adding(
    val ticket: String,
    val nearby: List<Device>,
    val asking: Asking?,
    val added: String?,
    val failed: String?,
)

@Immutable
data class Devices(
    val isOn: Boolean = false,
    val devices: List<Device> = emptyList(),
    val adding: Adding? = null,
    val problem: String? = null,
) {
    val connected get() = devices.count { it.isConnected }
}

@Immutable
data class Choices(
    val name: String,
    val isAnywhere: Boolean,
    val skipsSecrets: Boolean,
    val maxClips: Int,
)

// Reading the answers of the core.

internal fun JSONObject.text(name: String): String? = if (isNull(name)) null else getString(name)

private fun JSONObject.number(name: String): Long? = if (isNull(name)) null else getLong(name)

private fun <T> JSONArray?.map(read: (Int) -> T): List<T> =
    if (this == null) emptyList() else List(length(), read)

private fun JSONArray.strings(): List<String> = map { getString(it) }

internal fun readClip(json: JSONObject) = Clip(
    id = json.getLong("id"),
    kind = json.getString("kind"),
    face = readFace(json.getJSONObject("face")),
    title = json.text("title"),
    isNoted = json.getBoolean("noted"),
    isPinned = json.getBoolean("pinned"),
    isSecret = json.getBoolean("secret"),
    usedAt = json.getLong("used_at"),
    copiedAt = json.getLong("copied_at"),
    group = json.number("group"),
    app = json.number("app"),
    device = json.text("device"),
    image = json.optJSONArray("image")?.let { it.getInt(0) to it.getInt(1) },
    chars = json.getInt("chars"),
)

private fun readFace(json: JSONObject): Face = when (json.getString("face")) {
    "short" -> Face.Short(json.getString("text"))
    "secret" -> Face.Secret(json.getBoolean("card"), json.text("last"))
    "link" -> Face.Link(
        json.text("service"),
        json.text("context"),
        json.getString("title"),
        json.text("badge"),
        json.getString("host"),
    )
    "mail" -> Face.Mail(json.getString("name"), json.getString("host"))
    "phone" -> Face.Phone(json.getString("number"))
    "color" -> {
        // #RRGGBBAA, while Android wants the opacity first.
        val css = json.getString("css").drop(1).toLong(16)
        val argb = (css shr 8) or ((css and 0xFF) shl 24)
        Face.Color(json.getString("value"), argb.toInt(), json.getInt("opacity"), json.getBoolean("is_light"))
    }
    "code" -> Face.Code(json.text("language"), json.getJSONArray("lines").strings())
    "diff" -> Face.Diff(json.getJSONArray("lines").strings(), json.getInt("added"), json.getInt("removed"))
    "entries" -> Face.Entries(
        json.getJSONArray("entries").let { all -> all.map { at -> all.getJSONArray(at).let { it.getString(0) to it.getString(1) } } },
    )
    "table" -> Face.Table(json.getJSONArray("rows").let { rows -> rows.map { rows.getJSONArray(it).strings() } })
    "tasks" -> Face.Tasks(
        json.getJSONArray("tasks").let { all -> all.map { at -> all.getJSONArray(at).let { it.getBoolean(0) to it.getString(1) } } },
        json.getInt("done"),
        json.getInt("all"),
    )
    "image" -> Face.Image
    "files" -> Face.Files(json.getJSONArray("names").strings(), json.getInt("more"))
    else -> Face.Text(json.optString("text"))
}

internal fun readParts(json: JSONObject): Parts {
    val (pieces, splits, ways) = listOf("pieces", "splits", "ways").map(json::optJSONArray)
    return Parts(
        pieces.map { at -> pieces!!.getJSONObject(at).let { Piece(it.getString("kind"), it.getString("name"), it.getString("text")) } },
        splits.map { at -> splits!!.getJSONObject(at).let { Split(it.getString("part"), it.getJSONArray("parts").strings()) } },
        ways.map { at -> ways!!.getJSONObject(at).let { Way(it.getInt("way"), it.getString("name"), it.getString("section")) } },
    )
}

internal fun readFound(json: JSONObject): Found {
    val clips = json.optJSONArray("clips")
    return Found(clips.map { readClip(clips!!.getJSONObject(it)) }, json.optInt("total"), json.text("close"))
}

internal fun readOverview(json: JSONObject): Overview {
    val (groups, topics, apps) = listOf("groups", "topics", "apps").map(json::getJSONArray)
    return Overview(
        folders = groups.map { at ->
            val group = groups.getJSONObject(at)
            Folder(group.getLong("id"), group.getString("name"), group.getInt("color"), group.getInt("count"), group.getInt("depth"))
        },
        topics = topics.map { at ->
            val topic = topics.getJSONObject(at)
            Topic(topic.getInt("id"), topic.getString("name"), topic.getInt("count"))
        },
        all = json.getInt("all"),
        pinned = json.getInt("pinned"),
        apps = apps.map { at -> apps.getJSONObject(at).let { it.getLong("id") to it.getString("name") } }.toMap(),
    )
}

internal fun readDevices(json: JSONObject): Devices {
    fun device(json: JSONObject) = Device(
        json.getString("key"),
        json.getString("name"),
        json.getString("system"),
        json.optBoolean("connected"),
        json.number("seen_at"),
        json.optInt("coming"),
    )
    val devices = json.getJSONArray("devices")
    val adding = json.optJSONObject("adding")?.let { adding ->
        val nearby = adding.getJSONArray("nearby")
        Adding(
            ticket = adding.getString("ticket"),
            nearby = nearby.map { device(nearby.getJSONObject(it)) },
            asking = adding.optJSONObject("asking")?.let {
                Asking(it.getString("name"), it.getString("code"), it.getBoolean("confirmed"))
            },
            added = adding.text("added"),
            failed = adding.text("failed"),
        )
    }
    return Devices(json.getBoolean("on"), devices.map { device(devices.getJSONObject(it)) }, adding, json.text("problem"))
}

internal fun readChoices(json: JSONObject) = Choices(
    name = json.getString("name"),
    isAnywhere = json.getBoolean("anywhere"),
    skipsSecrets = json.getBoolean("skip_secrets"),
    maxClips = json.getInt("max_clips"),
)
