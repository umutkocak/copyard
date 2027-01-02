package io.github.umutkocak.copyard.core

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class GifsTest {
    private fun file(name: String, size: Int) = """{"url": "https://static.klipy.com/$name", "width": 400, "height": 200, "size": $size}"""

    /** The form is the one of the documentation of KLIPY. */
    private val answer = """{"result": true, "data": {"data": [
        {"id": 1, "slug": "hello-hi", "title": "Hello", "file": {
            "hd": {"gif": ${file("hd.gif", 9_000_000)}, "webp": ${file("hd.webp", 285_228)}},
            "md": {"gif": ${file("md.gif", 7_000_000)}, "webp": ${file("md.webp", 643_490)}},
            "sm": {"gif": ${file("sm.gif", 900_000)}, "webp": ${file("sm.webp", 90_000)}}
        }, "type": "gif"},
        {"type": "ad", "content": "<div></div>"},
        {"id": 2, "slug": "only-large", "title": "Large", "file": {"hd": {"gif": ${file("x.gif", 8_000_000)}}}}
    ], "current_page": 1, "has_next": true}}"""

    @Test
    fun theFittingFilesAreTaken() {
        val gifs = readGifs(JSONObject(answer))
        // Neither what is no GIF nor what has no small picture to show.
        assertEquals(listOf("hello-hi"), gifs.map { it.slug })
        val gif = gifs.single()
        assertEquals("https://static.klipy.com/sm.webp", gif.preview)
        assertEquals(2f, gif.shape)
        assertEquals("https://static.klipy.com/sm.gif", gif.files["image/gif"])
        assertEquals("https://static.klipy.com/md.webp", gif.files["image/webp"])
    }

    @Test
    fun nothingFoundIsNoProblem() {
        assertTrue(readGifs(JSONObject("""{"result": true, "data": {"data": []}}""")).isEmpty())
    }
}
