package com.motranisoft.samt.feature.alerts

import com.motranisoft.samt.R
import com.motranisoft.samt.feature.more.MoreEntry

val alertsMoreEntry = MoreEntry("alerts", R.string.alerts_title, R.drawable.ic_alerts) { onBack ->
    AlertsScreen(onBack)
}
