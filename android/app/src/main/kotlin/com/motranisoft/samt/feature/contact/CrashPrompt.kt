package com.motranisoft.samt.feature.contact

import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.motranisoft.samt.R

/** Carries "I came to send the crash" from the question to the contact screen, once. */
object CrashReview {
    private var asked = false

    fun ask() {
        asked = true
    }

    fun take(): Boolean = asked.also { asked = false }
}

/** At the start after a crash: whether to send a report. Nothing goes without a yes. */
@Composable
fun CrashPrompt(onReview: () -> Unit) {
    val context = LocalContext.current
    val notes = remember { crashNotes(context) }
    var open by remember { mutableStateOf(notes.unasked()) }
    if (!open) return

    AlertDialog(
        // Closed without an answer: asked again at the next start.
        onDismissRequest = { open = false },
        title = { Text(stringResource(R.string.contact_crash_title)) },
        text = { Text(stringResource(R.string.contact_crash_body)) },
        confirmButton = {
            TextButton(
                onClick = {
                    open = false
                    notes.markAsked()
                    CrashReview.ask()
                    onReview()
                },
            ) { Text(stringResource(R.string.contact_crash_review)) }
        },
        dismissButton = {
            TextButton(
                onClick = {
                    open = false
                    notes.forget()
                },
            ) { Text(stringResource(R.string.contact_crash_discard)) }
        },
    )
}
