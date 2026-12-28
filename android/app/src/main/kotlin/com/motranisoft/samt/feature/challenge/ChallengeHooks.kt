package com.motranisoft.samt.feature.challenge

import com.motranisoft.samt.AppGraph
import kotlinx.coroutines.CancellationException

/** Which daily Adhkar set the reader just finished. */
enum class DailyAdhkar { Morning, Evening }

/**
 * The Adhkar reader calls this when the morning or evening set is read to the end. Calling
 * it again changes nothing. It never fails the reader: a history that cannot be written is
 * reported on the Challenge tab.
 */
suspend fun onAdhkarCompleted(graph: AppGraph, which: DailyAdhkar) {
    try {
        graph.challenge.adhkarDone(which)
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        // The task stays unticked; the reader has nothing to do about it.
    }
}
