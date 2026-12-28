package com.motranisoft.samt.feature.more

import androidx.compose.foundation.clickable
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import com.motranisoft.samt.R
import com.motranisoft.samt.ui.Page
import com.motranisoft.samt.ui.PageHeader
import com.motranisoft.samt.ui.SectionCard

@Composable
fun MoreScreen(onOpen: (MoreEntry) -> Unit) {
    Page {
        PageHeader(stringResource(R.string.tab_more))
        SectionCard {
            moreEntries.forEach { entry ->
                ListItem(
                    headlineContent = { Text(stringResource(entry.title)) },
                    leadingContent = {
                        Icon(painterResource(entry.icon), null, tint = MaterialTheme.colorScheme.primary)
                    },
                    colors = ListItemDefaults.colors(containerColor = Color.Transparent),
                    modifier = Modifier.clickable { onOpen(entry) },
                )
            }
        }
    }
}
