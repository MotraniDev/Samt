package com.motranisoft.samt.feature.backup

import android.app.Application
import android.net.Uri
import android.provider.DocumentsContract
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.motranisoft.samt.AppGraph
import com.motranisoft.samt.core.AppLog
import com.motranisoft.samt.core.CoreException
import com.motranisoft.samt.feature.alerts.AlertScheduler
import com.motranisoft.samt.feature.challenge.challenge
import com.motranisoft.samt.i18n.AppLanguage
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

sealed interface BackupState {
    data object Idle : BackupState
    data object Working : BackupState

    /** Checked and waiting for the user's yes. */
    data class Confirm(val plan: RestorePlan, val text: String) : BackupState
    data class Saved(val skipped: List<String>) : BackupState
    data object Restored : BackupState

    /** Nothing was changed. */
    data class Failed(val code: String) : BackupState
}

class BackupViewModel(private val app: Application, private val graph: AppGraph) : ViewModel() {
    private val _state = MutableStateFlow<BackupState>(BackupState.Idle)
    val state: StateFlow<BackupState> = _state.asStateFlow()

    private val _previous = MutableStateFlow<Previous?>(null)
    val previous: StateFlow<Previous?> = _previous.asStateFlow()

    private val busy get() = _state.value == BackupState.Working

    init {
        readPrevious()
    }

    private fun readPrevious() {
        viewModelScope.launch {
            _previous.value = runCatching { graph.core.previousBackup() }.getOrNull()
        }
    }

    private fun work(block: suspend () -> BackupState) {
        if (busy) return
        _state.value = BackupState.Working
        viewModelScope.launch {
            _state.value = try {
                block()
            } catch (e: CancellationException) {
                throw e
            } catch (e: CoreException) {
                BackupState.Failed(e.code)
            } catch (e: Exception) {
                // The picked file or folder could not be read or written.
                AppLog.failure("backup file", e)
                BackupState.Failed("file")
            }
        }
    }

    fun save(to: Uri) = work {
        val export = graph.core.exportBackup()
        withContext(Dispatchers.IO) {
            val resolver = app.contentResolver
            try {
                // "wt" empties a file picked again, so no old tail stays behind.
                checkNotNull(resolver.openOutputStream(to, "wt")).use { it.write(export.text.toByteArray()) }
            } catch (e: Exception) {
                // No half a backup under a good name.
                runCatching { DocumentsContract.deleteDocument(resolver, to) }
                throw e
            }
        }
        AppLog.line("backup saved, left out: ${export.skipped.size}")
        BackupState.Saved(export.skipped)
    }

    fun pick(from: Uri) = work {
        val picked = withContext(Dispatchers.IO) {
            checkNotNull(app.contentResolver.openInputStream(from)).use { readBackup(it) }
        }
        when (picked) {
            is Picked.Refused -> BackupState.Failed(picked.code)
            is Picked.Text -> check(picked.text)
        }
    }

    fun bringBack() {
        val text = _previous.value?.text ?: return
        work { check(text) }
    }

    private suspend fun check(text: String) =
        BackupState.Confirm(graph.core.inspectBackup(text), text)

    fun restore() {
        val asked = _state.value as? BackupState.Confirm ?: return
        work {
            // On the app's scope: leaving the screen must not stop half of this.
            graph.scope.async { restoreAndReload(asked.text) }.await()
            readPrevious()
            BackupState.Restored
        }
    }

    fun dismiss() {
        if (!busy) _state.value = BackupState.Idle
    }

    /** Replaces the data, then makes everything that runs read it again. */
    private suspend fun restoreAndReload(text: String) {
        graph.core.restoreBackup(text)
        AppLog.line("backup restored")
        // First, so that no run of the alarms still counts what the old data had set.
        AlertScheduler.rearm(app)
        val settings = graph.settings.change("settings.get", JSONObject())
        runCatching { graph.challenge.refresh() }
        val language = AppLanguage.fromSetting(settings.language)
        if (AppLanguage.needsApply(language)) {
            withContext(Dispatchers.Main) { AppLanguage.apply(language) }
        }
    }
}
