package com.motranisoft.samt.feature.timetable

import com.motranisoft.samt.R
import com.motranisoft.samt.feature.more.MoreEntry

val timetableMoreEntry = MoreEntry(
    route = "timetable",
    title = R.string.timetable_title,
    icon = R.drawable.ic_timetable,
) { onBack -> TimetableScreen(onBack) }
