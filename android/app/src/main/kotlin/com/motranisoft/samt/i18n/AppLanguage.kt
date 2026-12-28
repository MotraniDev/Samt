package com.motranisoft.samt.i18n

import android.content.Context
import android.content.res.Configuration
import androidx.appcompat.app.AppCompatDelegate
import androidx.core.os.LocaleListCompat
import java.util.Locale

/**
 * The languages of the app. Arabic is always `ar-DZ`, whose digits are 0-9.
 * [endonym] is the language's own name, never translated.
 */
enum class AppLanguage(val code: String, val tag: String, val endonym: String) {
    Arabic("ar", "ar-DZ", "العربية"),
    French("fr", "fr", "Français"),
    English("en", "en", "English");

    companion object {
        /** From `settings.json`, which the desktop apps may have set to `es`. */
        fun fromSetting(value: String): AppLanguage = when (value.take(2).lowercase(Locale.ROOT)) {
            "fr" -> French
            "en", "es" -> English
            else -> Arabic
        }

        /** The language the app is shown in, or null when none was chosen. */
        fun applied(): AppLanguage? =
            AppCompatDelegate.getApplicationLocales()[0]?.let { fromSetting(it.language) }

        /** Whether [apply] is needed: no locale yet, another language, or Arabic of another region. */
        fun needsApply(language: AppLanguage): Boolean =
            AppCompatDelegate.getApplicationLocales().toLanguageTags() != language.tag

        /** Recreates the activity in this language. */
        fun apply(language: AppLanguage) {
            AppCompatDelegate.setApplicationLocales(LocaleListCompat.forLanguageTags(language.tag))
        }
    }
}

/**
 * A context whose strings are in [language]. Before Android 13 only activities follow the
 * app's language, so notifications and services must read their strings through this.
 */
fun Context.localized(language: AppLanguage): Context {
    val configuration = Configuration(resources.configuration)
    configuration.setLocale(Locale.forLanguageTag(language.tag))
    return createConfigurationContext(configuration)
}
