package io.github.umutkocak.copyard.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder

class StickersTest {
    private fun three(value: Int) = ByteArray(3) { (value shr 8 * it).toByte() }

    private fun webp(vararg parts: Pair<String, ByteArray>): ByteArray {
        val out = ByteArrayOutputStream()
        for ((name, body) in parts) {
            out.write(name.toByteArray())
            out.write(ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putInt(body.size).array())
            out.write(body)
            if (body.size % 2 == 1) out.write(0)
        }
        return "RIFF".toByteArray() + ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putInt(out.size() + 4).array() + "WEBP".toByteArray() + out.toByteArray()
    }

    private fun head(wide: Int, high: Int) = "VP8X" to byteArrayOf(0x02, 0, 0, 0) + three(wide - 1) + three(high - 1)

    private fun frame(left: Int, top: Int, wide: Int, high: Int, millis: Int) =
        "ANMF" to three(left / 2) + three(top / 2) + three(wide - 1) + three(high - 1) + three(millis) + byteArrayOf(0) + byteArrayOf(1, 2, 3)

    private val loop = "ANIM" to ByteArray(6)

    @Test
    fun aMovingPictureStandsInTheMiddleOfASquare() {
        val parts = parts(framed(webp(head(400, 300), loop, "EXIF" to ByteArray(5), frame(0, 0, 400, 300, 100), frame(20, 40, 100, 80, 100)))!!)!!
        // What only says where a picture comes from is none of the business of a messenger.
        assertEquals(listOf("VP8X", "ANIM", "ANMF", "ANMF"), parts.map { it.first })
        val (first, second) = parts.filter { it.first == "ANMF" }.map { it.second }
        assertEquals(511, parts[0].second.three(4))
        assertEquals(511, parts[0].second.three(7))
        assertEquals(56 to 106, first.three(0) * 2 to first.three(3) * 2)
        assertEquals(76 to 146, second.three(0) * 2 to second.three(3) * 2)
        // The pictures themselves are the same.
        assertEquals(listOf<Byte>(1, 2, 3), second.takeLast(3))
        assertTrue(first.three(6) + 1 == 400 && first.three(9) + 1 == 300)
    }

    @Test
    fun aStickerIsNotLongerThanMessengersAllow() {
        val long = webp(head(200, 200), loop, *Array(30) { frame(0, 0, 200, 200, 1_000) })
        assertEquals(9, parts(framed(long)!!)!!.count { it.first == "ANMF" })
    }

    @Test
    fun whatIsTooLargeOrDoesNotMoveIsDoneInAnotherWay() {
        assertNull(framed(webp(head(600, 300), loop, frame(0, 0, 600, 300, 100))))
        assertNull(framed(webp("VP8 " to ByteArray(20))))
        assertNull(framed(ByteArray(40)))
        assertNotNull(framed(webp(head(512, 512), loop, frame(0, 0, 512, 512, 100))))
    }
}
