package com.motranisoft.samt.feature.alerts

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.motranisoft.samt.R
import com.motranisoft.samt.ui.PageHeader
import com.motranisoft.samt.ui.SectionCard

/** The step of the first run that asks for the right to announce the prayers. */
@Composable
fun NotificationStep() {
    val context = LocalContext.current
    val phone = rememberPhoneState()
    val ask = rememberNotificationRequest()

    PageHeader(stringResource(R.string.alerts_step_title))
    Text(
        stringResource(R.string.alerts_step_hint),
        style = MaterialTheme.typography.bodyLarge,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    SectionCard {
        if (phone.notificationsAllowed) {
            ListItem(
                headlineContent = { Text(stringResource(R.string.alerts_step_allowed)) },
                leadingContent = { Icon(Icons.Filled.CheckCircle, null, tint = MaterialTheme.colorScheme.primary) },
                colors = ListItemDefaults.colors(containerColor = Color.Transparent),
            )
        } else {
            Button(
                onClick = ask,
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp).heightIn(min = 52.dp),
            ) { Text(stringResource(R.string.alerts_allow_notifications)) }
        }
    }
    if (!phone.exactAllowed) {
        SectionCard {
            Problem(AlertProblem.ExactAlarms) { context.openExactAlarmSettings() }
        }
    }
    Text(
        stringResource(R.string.alerts_step_later),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}
