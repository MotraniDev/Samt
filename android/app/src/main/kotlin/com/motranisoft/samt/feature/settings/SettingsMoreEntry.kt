package com.motranisoft.samt.feature.settings

import com.motranisoft.samt.R
import com.motranisoft.samt.feature.more.MoreEntry

val settingsMoreEntry = MoreEntry(
    route = "settings",
    title = R.string.settings_title,
    icon = R.drawable.ic_settings,
) { onBack -> SettingsScreen(onBack) }
