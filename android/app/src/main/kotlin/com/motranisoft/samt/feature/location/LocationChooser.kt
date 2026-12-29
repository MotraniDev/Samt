package com.motranisoft.samt.feature.location

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.core.Location
import com.motranisoft.samt.core.Settings
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.ui.InlineError
import com.motranisoft.samt.ui.SectionCard
import com.motranisoft.samt.ui.rememberSaver
import java.util.TimeZone
import org.json.JSONObject

/**
 * Where the times are for: GPS, a saved place, or typed coordinates. Setup and settings
 * both show it.
 */
@Composable
fun LocationChooser(settings: Settings) {
    val repository = LocalAppGraph.current.settings
    val saver = rememberSaver()
    val myLocation = stringResource(R.string.location_my_location)
    /* null: the list; "": a new place; else the id being edited. */
    var editing by rememberSaveable { mutableStateOf<String?>(null) }
    var deleting by rememberSaveable { mutableStateOf<String?>(null) }

    BackHandler(enabled = editing != null) { editing = null }

    editing?.let { id ->
        SectionCard {
            LocationForm(settings.locations.firstOrNull { it.id == id }, onDone = { editing = null })
        }
        return
    }

    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        GpsButton { latitude, longitude ->
            saver.run {
                repository.change(
                    "settings.useGps",
                    JSONObject()
                        .put("latitude", latitude)
                        .put("longitude", longitude)
                        .put("deviceTimeZone", TimeZone.getDefault().id)
                        .put("name", myLocation),
                )
            }
        }
        if (saver.failed || saver.invalidField != null) InlineError(stringResource(R.string.error_save))
        SectionCard(stringResource(R.string.location_saved)) {
            settings.locations.forEach { location ->
                SavedLocation(
                    location = location,
                    selected = location.id == settings.activeLocationId,
                    onSelect = { saver.run { repository.selectLocation(location.id) } },
                    onEdit = { editing = location.id },
                    onDelete = if (settings.locations.size > 1) {
                        { deleting = location.id }
                    } else {
                        null
                    },
                )
            }
        }
        OutlinedButton(onClick = { editing = "" }, modifier = Modifier.fillMaxWidth().heightIn(min = 52.dp)) {
            Icon(Icons.Filled.Add, contentDescription = null)
            Text(stringResource(R.string.location_add), Modifier.padding(start = 8.dp))
        }
    }

    settings.locations.firstOrNull { it.id == deleting }?.let { location ->
        AlertDialog(
            onDismissRequest = { deleting = null },
            title = { Text(stringResource(R.string.location_delete_title)) },
            text = { Text(stringResource(R.string.location_delete_body, location.name)) },
            confirmButton = {
                TextButton(
                    onClick = {
                        deleting = null
                        saver.run { repository.deleteLocation(location.id) }
                    },
                ) {
                    Text(stringResource(R.string.location_delete_confirm), color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = {
                TextButton(onClick = { deleting = null }) { Text(stringResource(R.string.action_cancel)) }
            },
        )
    }
}

@Composable
private fun SavedLocation(
    location: Location,
    selected: Boolean,
    onSelect: () -> Unit,
    onEdit: () -> Unit,
    onDelete: (() -> Unit)?,
) {
    Row(
        Modifier.fillMaxWidth().padding(end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            Modifier
                .weight(1f)
                .selectable(selected = selected, role = Role.RadioButton, onClick = onSelect)
                .heightIn(min = 60.dp)
                .padding(start = 16.dp, top = 4.dp, bottom = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            RadioButton(selected = selected, onClick = null)
            Column {
                // A name may hold both scripts; its first letter sets its direction.
                Text(
                    location.name,
                    style = MaterialTheme.typography.bodyLarge.copy(textDirection = TextDirection.Content),
                    textAlign = if (LocalLayoutDirection.current == LayoutDirection.Rtl) {
                        TextAlign.Right
                    } else {
                        TextAlign.Left
                    },
                )
                // Isolated as left to right, and still aligned with the name.
                Text(
                    "\u2066${location.latitude.latin()}, ${location.longitude.latin()}\u2069",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
        IconButton(onClick = onEdit) {
            Icon(Icons.Filled.Edit, stringResource(R.string.location_edit_named, location.name))
        }
        if (onDelete != null) {
            IconButton(onClick = onDelete) {
                Icon(Icons.Filled.Delete, stringResource(R.string.location_delete_named, location.name))
            }
        }
    }
}
