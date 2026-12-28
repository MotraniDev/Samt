package com.motranisoft.samt.feature.settings

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.motranisoft.samt.BuildConfig
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.core.HijriDate
import com.motranisoft.samt.core.Settings
import com.motranisoft.samt.core.SettingsState
import com.motranisoft.samt.core.prayerDay
import com.motranisoft.samt.feature.location.LocationChooser
import com.motranisoft.samt.i18n.AppLanguage
import com.motranisoft.samt.i18n.hijriText
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.i18n.methodNameRes
import com.motranisoft.samt.i18n.prayerNameRes
import com.motranisoft.samt.i18n.signed
import com.motranisoft.samt.ui.ChoiceRow
import com.motranisoft.samt.ui.InlineError
import com.motranisoft.samt.ui.LoadingView
import com.motranisoft.samt.ui.Page
import com.motranisoft.samt.ui.PageHeader
import com.motranisoft.samt.ui.SectionCard
import com.motranisoft.samt.ui.Stepper
import com.motranisoft.samt.ui.rememberSaver
import org.json.JSONObject

private enum class SettingsPage { Main, Places, Method }

/** The steppers stop here; a desktop file may hold more and keeps it. */
private const val MAX_ADJUSTMENT = 60

@Composable
fun SettingsScreen(onBack: () -> Unit) {
    val state by LocalAppGraph.current.settings.state.collectAsStateWithLifecycle()
    val settings = (state as? SettingsState.Ready)?.settings ?: return LoadingView()
    var page by rememberSaveable { mutableStateOf(SettingsPage.Main) }
    BackHandler(enabled = page != SettingsPage.Main) { page = SettingsPage.Main }

    when (page) {
        SettingsPage.Main -> MainSettings(settings, onBack) { page = it }
        SettingsPage.Places -> Page {
            PageHeader(stringResource(R.string.location_title)) { page = SettingsPage.Main }
            Text(stringResource(R.string.location_hint), color = MaterialTheme.colorScheme.onSurfaceVariant)
            LocationChooser(settings)
        }
        SettingsPage.Method -> MethodSettings(settings) { page = SettingsPage.Main }
    }
}

@Composable
private fun MethodSettings(settings: Settings, onBack: () -> Unit) {
    val repository = LocalAppGraph.current.settings
    val saver = rememberSaver()
    Page {
        PageHeader(stringResource(R.string.settings_method), onBack)
        if (saver.failed) InlineError(stringResource(R.string.error_save))
        SectionCard {
            MethodList(settings.method) { id ->
                saver.run { repository.update { put("method", id) } }
            }
        }
    }
}

@Composable
private fun MainSettings(settings: Settings, onBack: () -> Unit, onOpen: (SettingsPage) -> Unit) {
    val repository = LocalAppGraph.current.settings
    val core = LocalAppGraph.current.core
    val saver = rememberSaver()
    var showAdjustments by rememberSaveable { mutableStateOf(false) }
    fun update(build: JSONObject.() -> Unit) = saver.run { repository.update(build) }

    Page {
        PageHeader(stringResource(R.string.settings_title), onBack)
        if (saver.failed || saver.invalidField != null) InlineError(stringResource(R.string.error_save))

        SectionCard(stringResource(R.string.location_title)) {
            LinkRow(settings.activeLocation.name) { onOpen(SettingsPage.Places) }
        }

        SectionCard(stringResource(R.string.settings_calculation)) {
            LinkRow(stringResource(methodNameRes(settings.method)), stringResource(R.string.settings_method)) {
                onOpen(SettingsPage.Method)
            }
            Caption(stringResource(R.string.settings_asr))
            AsrChoice(settings.asrMadhab) { update { put("asrMadhab", it) } }
            LinkRow(
                stringResource(R.string.settings_adjustments),
                stringResource(R.string.settings_adjustments_hint),
                if (showAdjustments) Icons.Filled.KeyboardArrowUp else Icons.Filled.KeyboardArrowDown,
            ) { showAdjustments = !showAdjustments }
            if (showAdjustments) {
                listOf("Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha").forEach { event ->
                    val minutes = settings.adjustments[event] ?: 0
                    Stepper(
                        label = stringResource(prayerNameRes(event)),
                        value = minutes.signed(),
                        canDecrease = minutes > -MAX_ADJUSTMENT,
                        canIncrease = minutes < MAX_ADJUSTMENT,
                    ) { step -> update { put("adjustments", JSONObject().put(event, minutes + step)) } }
                }
            }
        }

        SectionCard(stringResource(R.string.settings_hijri)) {
            val offset = settings.hijriDayOffset
            Stepper(
                label = stringResource(R.string.settings_hijri_offset),
                value = offset.signed(),
                canDecrease = offset > -3,
                canIncrease = offset < 3,
            ) { step -> update { put("hijriDayOffset", offset + step) } }
            var today by remember { mutableStateOf<HijriDate?>(null) }
            LaunchedEffect(offset) {
                today = runCatching { core.prayerDay(System.currentTimeMillis()).hijri }.getOrNull()
            }
            today?.let { Caption(stringResource(R.string.settings_hijri_today, hijriText(it))) }
        }

        SectionCard(stringResource(R.string.settings_appearance)) {
            listOf(
                "system" to R.string.settings_theme_system,
                "light" to R.string.settings_theme_light,
                "dark" to R.string.settings_theme_dark,
            ).forEach { (id, name) ->
                // A desktop package ("ramadan", "algeria") shows as dark.
                val selected = settings.theme == id ||
                    (id == "dark" && settings.theme !in listOf("system", "light"))
                ChoiceRow(stringResource(name), selected, { update { put("theme", id) } })
            }
        }

        SectionCard(stringResource(R.string.settings_language)) {
            val shown = AppLanguage.fromSetting(settings.language)
            AppLanguage.entries.forEach { language ->
                ChoiceRow(
                    title = language.endonym,
                    selected = language == shown,
                    onClick = {
                        saver.run {
                            repository.update { put("language", language.code) }
                            AppLanguage.apply(language)
                        }
                    },
                )
            }
        }

        SectionCard(stringResource(R.string.settings_about)) {
            Caption("${stringResource(R.string.app_name)} — ${stringResource(R.string.settings_publisher)}")
            Caption(stringResource(R.string.settings_version, BuildConfig.VERSION_NAME))
            Text(
                stringResource(R.string.settings_not_official),
                style = MaterialTheme.typography.bodyLarge,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
            )
            Caption(stringResource(R.string.settings_offline))
            Caption(stringResource(R.string.settings_fonts))
            Caption(stringResource(R.string.settings_timezones))
        }
    }
}

@Composable
private fun Caption(text: String) {
    Text(
        text,
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
    )
}

/** A row that opens something. The arrow points forward, which is left in Arabic. */
@Composable
private fun LinkRow(
    title: String,
    subtitle: String? = null,
    icon: ImageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
    onClick: () -> Unit,
) {
    ListItem(
        headlineContent = { Text(title, style = MaterialTheme.typography.bodyLarge) },
        supportingContent = subtitle?.let { { Text(it) } },
        trailingContent = { Icon(icon, contentDescription = null) },
        colors = ListItemDefaults.colors(containerColor = Color.Transparent),
        modifier = Modifier.clickable(onClick = onClick),
    )
}
