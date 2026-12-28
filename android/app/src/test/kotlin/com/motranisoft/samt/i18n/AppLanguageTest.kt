package com.motranisoft.samt.i18n

import org.junit.Assert.assertEquals
import org.junit.Test

class AppLanguageTest {
    @Test
    fun `settings languages map to the three of the app`() {
        assertEquals(AppLanguage.Arabic, AppLanguage.fromSetting("ar"))
        assertEquals(AppLanguage.French, AppLanguage.fromSetting("fr"))
        assertEquals(AppLanguage.English, AppLanguage.fromSetting("en"))
        // Spanish is a desktop language only.
        assertEquals(AppLanguage.English, AppLanguage.fromSetting("es"))
        assertEquals(AppLanguage.Arabic, AppLanguage.fromSetting(""))
    }

    @Test
    fun `signed numbers keep the sign for the isolate`() {
        assertEquals("+3", 3.signed())
        assertEquals("-2", (-2).signed())
        assertEquals("0", 0.signed())
        assertEquals("31.5569", 31.5569.latin())
        assertEquals("18", 18.0.latin(1))
    }
}
