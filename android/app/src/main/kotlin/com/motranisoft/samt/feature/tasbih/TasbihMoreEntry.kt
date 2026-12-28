package com.motranisoft.samt.feature.tasbih

import com.motranisoft.samt.R
import com.motranisoft.samt.feature.more.MoreEntry

val tasbihMoreEntry = MoreEntry(
    route = "tasbih",
    title = R.string.tasbih_title,
    icon = R.drawable.ic_tasbih,
) { onBack -> TasbihScreen(onBack) }
