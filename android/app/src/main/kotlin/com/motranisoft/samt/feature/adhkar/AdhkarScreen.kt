package com.motranisoft.samt.feature.adhkar

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.motranisoft.samt.R
import com.motranisoft.samt.ui.Page
import com.motranisoft.samt.ui.PageHeader

// KNOWN GAP: the Adhkar collections and reader are not built; this is their placeholder.
@Composable
fun AdhkarScreen() {
    Page {
        PageHeader(stringResource(R.string.tab_adhkar))
        Text(
            stringResource(R.string.adhkar_soon),
            style = MaterialTheme.typography.bodyLarge,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
