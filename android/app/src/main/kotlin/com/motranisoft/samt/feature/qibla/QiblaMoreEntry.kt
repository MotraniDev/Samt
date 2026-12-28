package com.motranisoft.samt.feature.qibla

import com.motranisoft.samt.R
import com.motranisoft.samt.feature.more.MoreEntry

val qiblaMoreEntry = MoreEntry(
    route = "qibla",
    title = R.string.qibla_title,
    icon = R.drawable.ic_qibla,
) { onBack -> QiblaScreen(onBack) }
