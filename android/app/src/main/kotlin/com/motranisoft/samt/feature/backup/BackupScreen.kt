package com.motranisoft.samt.feature.backup

import android.app.Application
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.i18n.ltr
import com.motranisoft.samt.ui.InlineError
import com.motranisoft.samt.ui.Page
import com.motranisoft.samt.ui.PageHeader
import com.motranisoft.samt.ui.SectionCard

@Composable
fun BackupScreen(onBack: () -> Unit) {
    val graph = LocalAppGraph.current
    val app = LocalContext.current.applicationContext as Application
    val model: BackupViewModel = viewModel { BackupViewModel(app, graph) }
    val state by model.state.collectAsStateWithLifecycle()
    val previous by model.previous.collectAsStateWithLifecycle()
    val idle = state != BackupState.Working

    val create = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/json"),
    ) { uri -> uri?.let(model::save) }
    val open = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        uri?.let(model::pick)
    }
    val wide = Modifier.fillMaxWidth().padding(horizontal = 16.dp).heightIn(min = 52.dp)

    Page {
        PageHeader(stringResource(R.string.backup_title), onBack)
        if (!idle) LinearProgressIndicator(Modifier.fillMaxWidth())
        Result(state)

        SectionCard(stringResource(R.string.backup_save_title)) {
            Body(stringResource(R.string.backup_save_body))
            Body(stringResource(R.string.backup_save_private))
            Button(
                onClick = { create.launch(backupFileName(System.currentTimeMillis())) },
                enabled = idle,
                modifier = wide,
            ) { Text(stringResource(R.string.backup_save_action)) }
        }

        SectionCard(stringResource(R.string.backup_restore_title)) {
            Body(stringResource(R.string.backup_restore_body))
            // Any type: file apps do not agree on what a .json file is.
            OutlinedButton(onClick = { open.launch(arrayOf("*/*")) }, enabled = idle, modifier = wide) {
                Text(stringResource(R.string.backup_restore_action))
            }
        }

        previous?.let {
            SectionCard(stringResource(R.string.backup_previous_title)) {
                Body(stringResource(R.string.backup_previous_body, ltr(momentText(it.savedAtMs))))
                OutlinedButton(onClick = model::bringBack, enabled = idle, modifier = wide) {
                    Text(stringResource(R.string.backup_previous_action))
                }
            }
        }
    }

    (state as? BackupState.Confirm)?.let {
        ConfirmRestore(it.plan, onConfirm = model::restore, onCancel = model::dismiss)
    }
}

@Composable
private fun Body(text: String) {
    Text(
        text,
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
    )
}

/** What the last action did, read aloud when it appears. */
@Composable
private fun Result(state: BackupState) {
    Column(
        Modifier.semantics { liveRegion = LiveRegionMode.Polite },
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        when (state) {
            is BackupState.Saved -> {
                Done(stringResource(R.string.backup_saved))
                if (state.skipped.isNotEmpty()) {
                    InlineError(stringResource(R.string.backup_saved_without, names(state.skipped)))
                }
            }
            BackupState.Restored -> Done(stringResource(R.string.backup_restored))
            is BackupState.Failed -> {
                InlineError(stringResource(problemText(state.code)))
                damagedPart(state.code)?.let {
                    InlineError(stringResource(R.string.backup_error_part, stringResource(dataName(it))))
                }
                InlineError(stringResource(R.string.backup_error_unchanged))
            }
            else -> Unit
        }
    }
}

@Composable
private fun Done(text: String) {
    Text(text, style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.primary)
}

@Composable
private fun names(files: List<String>): String {
    val list = files.map { stringResource(dataName(it)) }
    return list.joinToString(stringResource(R.string.backup_list_separator))
}

@Composable
private fun ConfirmRestore(plan: RestorePlan, onConfirm: () -> Unit, onCancel: () -> Unit) {
    AlertDialog(
        onDismissRequest = onCancel,
        title = { Text(stringResource(R.string.backup_confirm_title)) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(stringResource(R.string.backup_confirm_date, ltr(momentText(plan.createdAtMs))))
                if (plan.replace.isNotEmpty()) {
                    Text(stringResource(R.string.backup_confirm_replace, names(plan.replace)))
                }
                if (plan.erase.isNotEmpty()) {
                    Text(stringResource(R.string.backup_confirm_erase, names(plan.erase)))
                }
                if (plan.keep.isNotEmpty()) {
                    Text(stringResource(R.string.backup_confirm_keep, names(plan.keep)))
                }
                Text(stringResource(R.string.backup_confirm_copy))
            }
        },
        confirmButton = {
            TextButton(onClick = onConfirm) { Text(stringResource(R.string.backup_confirm_action)) }
        },
        dismissButton = {
            TextButton(onClick = onCancel) { Text(stringResource(R.string.action_cancel)) }
        },
    )
}
