package io.github.silencerwon.tooktak.ui.theme

import kotlin.math.pow
import org.junit.Assert.assertTrue
import org.junit.Test

/** Text must stand out from what is behind it: 4.5 to 1 (design.md "색"). */
class PaletteTest {
    private fun channel(value: Long): Double {
        val c = value / 255.0
        return if (c <= 0.03928) c / 12.92 else ((c + 0.055) / 1.055).pow(2.4)
    }

    private fun luminance(rgb: Long): Double =
        0.2126 * channel(rgb shr 16 and 0xFF) + 0.7152 * channel(rgb shr 8 and 0xFF) + 0.0722 * channel(rgb and 0xFF)

    private fun contrast(a: Long, b: Long): Double {
        val (light, dark) = listOf(luminance(a), luminance(b)).sortedDescending()
        return (light + 0.05) / (dark + 0.05)
    }

    private fun check(name: String, text: Long, behind: Long) {
        val ratio = contrast(text, behind)
        assertTrue("$name: $ratio", ratio >= 4.5)
    }

    private fun check(mode: String, p: Palette) {
        for ((name, behind) in listOf("바탕" to p.ground, "면" to p.plane)) {
            check("$mode 글자/$name", p.text, behind)
            check("$mode 흐린 글자/$name", p.faint, behind)
            check("$mode 포인트 글자/$name", p.pointText, behind)
            check("$mode 지남/$name", p.late, behind)
        }
        check("$mode 지남의 옅은 바탕 위의 글자", p.onLateWash, p.lateWash)
    }

    @Test
    fun text_stands_out_in_the_light_mode() = check("밝은 모드", Palette.Light)

    @Test
    fun text_stands_out_in_the_dark_mode() = check("어두운 모드", Palette.Dark)

    @Test
    fun the_mark_on_the_point_colour_is_seen() {
        // The plus of the button and the tick of the circle are shapes, not text: 3 to 1.
        for (p in listOf(Palette.Light, Palette.Dark)) {
            assertTrue(contrast(p.onPoint, p.point) >= 3.0)
        }
    }
}
