package com.motranisoft.samt.feature.more

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import com.motranisoft.samt.feature.alerts.alertsMoreEntry
import com.motranisoft.samt.feature.calendar.calendarMoreEntry
import com.motranisoft.samt.feature.qibla.qiblaMoreEntry
import com.motranisoft.samt.feature.settings.settingsMoreEntry
import com.motranisoft.samt.feature.tasbih.tasbihMoreEntry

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

// KNOWN GAP: monthly timetable, backup, help and contact have no entry until they are built.
val moreEntries: List<MoreEntry> = listOf(
    tasbihMoreEntry,
    alertsMoreEntry,
    calendarMoreEntry,
    qiblaMoreEntry,
    settingsMoreEntry,
)
