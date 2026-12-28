package com.motranisoft.samt.feature.more

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import com.motranisoft.samt.feature.alerts.alertsMoreEntry
import com.motranisoft.samt.feature.backup.backupMoreEntry
import com.motranisoft.samt.feature.calendar.calendarMoreEntry
import com.motranisoft.samt.feature.contact.contactMoreEntry
import com.motranisoft.samt.feature.help.helpMoreEntry
import com.motranisoft.samt.feature.qibla.qiblaMoreEntry
import com.motranisoft.samt.feature.settings.settingsMoreEntry
import com.motranisoft.samt.feature.tasbih.tasbihMoreEntry
import com.motranisoft.samt.feature.timetable.timetableMoreEntry

/**
 * A page of the More tab. A feature declares its entry in its own package and adds one
 * line to [moreEntries]; the menu and the navigation follow.
 */
class MoreEntry(
    /** The page is `more/<route>`. */
    val route: String,
    @StringRes val title: Int,
    @DrawableRes val icon: Int,
    val content: @Composable (onBack: () -> Unit) -> Unit,
)

val moreEntries: List<MoreEntry> = listOf(
    tasbihMoreEntry,
    alertsMoreEntry,
    calendarMoreEntry,
    qiblaMoreEntry,
    timetableMoreEntry,
    settingsMoreEntry,
    backupMoreEntry,
    helpMoreEntry,
    contactMoreEntry,
)
