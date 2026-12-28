package com.motranisoft.samt.feature.calendar

import com.motranisoft.samt.R
import com.motranisoft.samt.feature.more.MoreEntry

val calendarMoreEntry = MoreEntry(
    route = "calendar",
    title = R.string.calendar_title,
    icon = R.drawable.ic_calendar,
) { onBack -> CalendarScreen(onBack) }
