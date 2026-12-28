package com.motranisoft.samt.feature.backup

import com.motranisoft.samt.R
import com.motranisoft.samt.feature.more.MoreEntry

val backupMoreEntry = MoreEntry(
    route = "backup",
    title = R.string.backup_title,
    icon = R.drawable.ic_backup,
) { onBack -> BackupScreen(onBack) }
