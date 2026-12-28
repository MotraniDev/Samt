package com.motranisoft.samt.feature.help

import org.junit.Assert.assertTrue
import org.junit.Test

class HelpPageTest {
    @Test
    fun `the colours of the app come after the page's own`() {
        val page = "<style>body{}</style></head><body>\n<header><h1>Help</h1></header>"
        val colors = HelpColors(true, "#000000", "#111111", "#eeeeee", "#d9b25f")

        val themed = themedHelp(page, colors)

        assertTrue(themed.indexOf("color-scheme:dark") > themed.indexOf("body{}"))
        assertTrue(themed.indexOf("color-scheme:dark") < themed.indexOf("<header>"))
        assertTrue("--accent:#d9b25f" in themed)
    }
}
