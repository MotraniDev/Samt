package com.motranisoft.samt.feature.contact

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.core.AppLog
import com.motranisoft.samt.core.SettingsState
import com.motranisoft.samt.i18n.AppLanguage
import com.motranisoft.samt.i18n.ltr
import com.motranisoft.samt.ui.ChoiceRow
import com.motranisoft.samt.ui.InlineError
import com.motranisoft.samt.ui.Page
import com.motranisoft.samt.ui.PageHeader
import com.motranisoft.samt.ui.SectionCard
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** What the last button did, when there is something to say. */
private enum class Outcome { NoApp, Saved, SaveFailed }

private fun kindName(kind: ReportKind) = when (kind) {
    ReportKind.Problem -> R.string.contact_kind_problem
    ReportKind.Feature -> R.string.contact_kind_feature
    ReportKind.Question -> R.string.contact_kind_question
    ReportKind.Support -> R.string.contact_kind_support
}

@Composable
fun ContactScreen(onBack: () -> Unit) {
    val context = LocalContext.current
    val state by LocalAppGraph.current.settings.state.collectAsStateWithLifecycle()
    val language = AppLanguage.fromSetting(
        (state as? SettingsState.Ready)?.settings?.language.orEmpty(),
    ).code
    val notes = remember { crashNotes(context) }
    val scope = rememberCoroutineScope()

    var kind by rememberSaveable { mutableStateOf(ReportKind.Problem) }
    var message by rememberSaveable { mutableStateOf("") }
    var replyTo by rememberSaveable { mutableStateOf("") }
    var attachLog by rememberSaveable { mutableStateOf(false) }
    var crash by remember { mutableStateOf(notes.read()) }
    // Ticked already only for one who came to send the crash.
    var attachCrash by rememberSaveable { mutableStateOf(CrashReview.take()) }
    var outcome by remember { mutableStateOf<Outcome?>(null) }

    // Read when the box is ticked and kept, so that the preview is what goes.
    val log = remember(attachLog) { if (attachLog) AppLog.recent(MAX_LOG) else null }
    val report = Report(kind, message, replyTo, appFacts(language), log, crash.takeIf { attachCrash })
    val ready = message.isNotBlank() || report.crash != null

    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/plain")) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val text = report.text()
        scope.launch {
            outcome = withContext(Dispatchers.IO) {
                runCatching {
                    checkNotNull(context.contentResolver.openOutputStream(uri, "wt"))
                        .use { it.write(text.toByteArray()) }
                }.fold({ Outcome.Saved }, { Outcome.SaveFailed })
            }
        }
    }
    fun send(opened: Boolean) {
        outcome = if (opened) null else Outcome.NoApp
    }
    val wide = Modifier.fillMaxWidth().padding(horizontal = 16.dp).heightIn(min = 52.dp)

    Page {
        PageHeader(stringResource(R.string.contact_title), onBack)

        SectionCard(stringResource(R.string.contact_kind)) {
            ReportKind.entries.forEach {
                ChoiceRow(stringResource(kindName(it)), it == kind, { kind = it })
            }
        }

        OutlinedTextField(
            value = message,
            onValueChange = { message = it.take(MAX_MESSAGE) },
            label = { Text(stringResource(R.string.contact_message)) },
            minLines = 4,
            textStyle = MaterialTheme.typography.bodyLarge.copy(textDirection = TextDirection.Content),
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = replyTo,
            onValueChange = { replyTo = it.take(MAX_REPLY_TO) },
            label = { Text(stringResource(R.string.contact_reply_to)) },
            singleLine = true,
            textStyle = MaterialTheme.typography.bodyLarge.copy(textDirection = TextDirection.Content),
            modifier = Modifier.fillMaxWidth(),
        )

        SectionCard(stringResource(R.string.contact_attach)) {
            Tick(stringResource(R.string.contact_attach_log), attachLog) { attachLog = it }
            Note(stringResource(R.string.contact_attach_log_hint))
            if (crash != null) {
                Tick(stringResource(R.string.contact_attach_crash), attachCrash) { attachCrash = it }
                TextButton(
                    onClick = {
                        notes.forget()
                        crash = null
                    },
                    modifier = Modifier.padding(horizontal = 4.dp).heightIn(min = 48.dp),
                ) { Text(stringResource(R.string.contact_delete_crash)) }
            }
        }

        SectionCard(stringResource(R.string.contact_preview)) {
            SelectionContainer {
                Text(
                    report.text(),
                    style = MaterialTheme.typography.bodySmall.copy(textDirection = TextDirection.Content),
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                )
            }
        }

        SectionCard(stringResource(R.string.contact_send)) {
            Note(stringResource(R.string.contact_send_hint))
            if (!ready) Note(stringResource(R.string.contact_write_first))
            Button(onClick = { send(context.writeMail(report)) }, enabled = ready, modifier = wide) {
                Text(stringResource(R.string.contact_by_email))
            }
            Note(ltr(SUPPORT_EMAIL))
            Button(onClick = { send(context.writeWhatsApp(report)) }, enabled = ready, modifier = wide) {
                Text(stringResource(R.string.contact_by_whatsapp))
            }
            Note(ltr("+$SUPPORT_WHATSAPP"))
            OutlinedButton(onClick = { send(context.shareReport(report)) }, enabled = ready, modifier = wide) {
                Text(stringResource(R.string.contact_share))
            }
            OutlinedButton(
                onClick = { runCatching { save.launch("samt-report.txt") }.onFailure { send(false) } },
                enabled = ready,
                modifier = wide,
            ) { Text(stringResource(R.string.contact_save)) }
            Column(Modifier.padding(horizontal = 16.dp).semantics { liveRegion = LiveRegionMode.Polite }) {
                when (outcome) {
                    Outcome.NoApp -> InlineError(stringResource(R.string.contact_no_app))
                    Outcome.SaveFailed -> InlineError(stringResource(R.string.contact_save_failed))
                    Outcome.Saved -> Text(stringResource(R.string.contact_saved))
                    null -> Unit
                }
            }
        }
    }
}

@Composable
private fun Note(text: String) {
    Text(
        text,
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
    )
}

/** A box whose whole row is the target. */
@Composable
private fun Tick(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .toggleable(value = checked, role = Role.Checkbox, onValueChange = onChange)
            .heightIn(min = 56.dp)
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(checked = checked, onCheckedChange = null)
        Text(label, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.padding(start = 12.dp))
    }
}
