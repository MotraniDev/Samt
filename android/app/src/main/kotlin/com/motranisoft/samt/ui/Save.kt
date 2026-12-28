package com.motranisoft.samt.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import com.motranisoft.samt.core.CoreException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** Runs the changes of one screen and remembers why the last one failed. */
@Stable
class Saver(private val scope: CoroutineScope) {
    /** The field the last change was refused for, or null. */
    var invalidField by mutableStateOf<String?>(null)
        private set

    /** The last change failed for another reason. */
    var failed by mutableStateOf(false)
        private set

    fun run(change: suspend () -> Unit) {
        scope.launch {
            invalidField = null
            failed = false
            try {
                change()
            } catch (e: CancellationException) {
                throw e
            } catch (e: CoreException) {
                invalidField = e.invalidField
                failed = e.invalidField == null
            } catch (e: Exception) {
                failed = true
            }
        }
    }
}

@Composable
fun rememberSaver(): Saver {
    val scope = rememberCoroutineScope()
    return remember(scope) { Saver(scope) }
}
