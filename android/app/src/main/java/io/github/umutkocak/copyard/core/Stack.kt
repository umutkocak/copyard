package io.github.umutkocak.copyard.core

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/**
 * Several things to paste one after the other: clips that were chosen together, or the lines of one. It
 * only lives in memory, because what is in it stands in the history anyway.
 */
object Stack {
    /** Either a clip or a part of one. */
    data class Entry(val label: String, val clip: Long?, val text: String?)

    data class State(val entries: List<Entry>, val at: Int = 0) {
        val current get() = entries.getOrNull(at)
    }

    private val stack = MutableStateFlow<State?>(null)
    val state: StateFlow<State?> = stack

    fun startWithClips(clips: List<Clip>) = start(clips.map { Entry(labelOf(it), it.id, null) })

    fun startWithParts(parts: List<String>) = start(parts.filter { it.isNotBlank() }.map { Entry(it.trim(), null, it) })

    private fun start(entries: List<Entry>) {
        stack.value = if (entries.isEmpty()) null else State(entries)
    }

    /** Goes on to the next one. After the last one there is no stack any more. */
    fun next() = move(1)

    fun back() = move(-1)

    private fun move(by: Int) {
        val now = stack.value ?: return
        val at = (now.at + by).coerceAtLeast(0)
        stack.value = if (at >= now.entries.size) null else now.copy(at = at)
    }

    fun stop() {
        stack.value = null
    }

    suspend fun textOf(entry: Entry): String? = entry.text ?: entry.clip?.let { Clips.detail(it)?.text }
}

/** A clip in one line. */
fun labelOf(clip: Clip): String {
    val face = clip.face
    val text = clip.title ?: when (face) {
        is Face.Short -> face.text
        is Face.Text -> face.text
        is Face.Link -> listOfNotNull(face.context, face.title, face.badge).joinToString(" · ")
        is Face.Mail -> "${face.name}@${face.host}"
        is Face.Phone -> face.number
        is Face.Color -> face.value
        is Face.Code -> face.lines.firstOrNull { it.isNotBlank() }.orEmpty().trim()
        is Face.Diff -> face.lines.firstOrNull().orEmpty()
        is Face.Entries -> face.entries.joinToString { "${it.first}: ${it.second}" }
        is Face.Table -> face.rows.firstOrNull().orEmpty().joinToString("  ")
        is Face.Tasks -> face.tasks.joinToString { it.second }
        is Face.Files -> face.names.joinToString()
        is Face.Secret -> "••••••" + face.last.orEmpty()
        Face.Image -> ""
    }
    return text.lineSequence().firstOrNull { it.isNotBlank() }?.trim()?.take(80).orEmpty()
}
