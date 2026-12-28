package com.motranisoft.samt.feature.help

import com.motranisoft.samt.R
import com.motranisoft.samt.feature.more.MoreEntry

val helpMoreEntry = MoreEntry(
    route = "help",
    title = R.string.help_title,
    icon = R.drawable.ic_help,
) { onBack -> HelpScreen(onBack) }
