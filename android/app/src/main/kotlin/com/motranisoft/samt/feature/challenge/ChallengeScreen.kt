package com.motranisoft.samt.feature.challenge

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.motranisoft.samt.R
import com.motranisoft.samt.ui.Page
import com.motranisoft.samt.ui.PageHeader

// KNOWN GAP: the challenge (الدرب) is not built; this is its placeholder.
@Composable
fun ChallengeScreen() {
    Page {
        PageHeader(stringResource(R.string.tab_challenge))
        Text(
            stringResource(R.string.challenge_soon),
            style = MaterialTheme.typography.bodyLarge,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

/** Today's progress, shown on the Today screen under the times. */
// KNOWN GAP: draws nothing until the challenge is built.
@Composable
fun ChallengeTodayCard() {
}
