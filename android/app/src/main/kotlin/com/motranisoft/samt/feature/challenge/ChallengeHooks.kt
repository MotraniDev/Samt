package com.motranisoft.samt.feature.challenge

import com.motranisoft.samt.AppGraph

/** Which daily Adhkar set the reader just finished. */
enum class DailyAdhkar { Morning, Evening }

/** The Adhkar reader calls this when the morning or evening set is read to the end. */
// KNOWN GAP: records nothing until the challenge is built.
@Suppress("UNUSED_PARAMETER")
suspend fun onAdhkarCompleted(graph: AppGraph, which: DailyAdhkar) {
}
