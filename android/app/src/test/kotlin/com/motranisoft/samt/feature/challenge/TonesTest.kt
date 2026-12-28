package com.motranisoft.samt.feature.challenge

import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class TonesTest {
    private val tone = Tones.soft(frequency = 784.0, millis = 200)

    @Test
    fun `a tone lasts what was asked`() {
        assertEquals(4410, tone.size)
    }

    @Test
    fun `a tone starts and ends in silence, so it does not click`() {
        assertEquals(0, tone.first().toInt())
        assertEquals(0, tone.last().toInt())
    }

    @Test
    fun `a tone is soft but audible`() {
        val peak = tone.maxOf { abs(it.toInt()) }
        assertTrue("$peak", peak in 3_000..Short.MAX_VALUE / 2)
    }

    @Test
    fun `digits typed on an Arabic keyboard are read as 0-9`() {
        // U+0663 U+0663 are the Arabic-Indic digits for thirty-three.
        assertEquals("33", latinDigits("\u0663\u0663"))
        assertEquals("100", latinDigits("1 0,0"))
    }
}
