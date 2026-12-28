package com.motranisoft.samt.feature.contact

import com.motranisoft.samt.R
import com.motranisoft.samt.feature.more.MoreEntry

val contactMoreEntry = MoreEntry(
    route = "contact",
    title = R.string.contact_title,
    icon = R.drawable.ic_contact,
) { onBack -> ContactScreen(onBack) }
