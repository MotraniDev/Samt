package com.motranisoft.samt.feature.location

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.core.Location
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.i18n.ltr
import com.motranisoft.samt.ui.InlineError
import com.motranisoft.samt.ui.rememberSaver
import java.util.TimeZone
import org.json.JSONObject

/** The same value with the other sign: decimal keyboards have no minus key. */
fun toggleSign(value: String): String =
    if (value.startsWith("-") || value.startsWith("−")) value.drop(1) else "-$value"

/** Adds a place from typed coordinates, or edits [location]. */
@Composable
fun LocationForm(location: Location?, onDone: () -> Unit) {
    val repository = LocalAppGraph.current.settings
    val saver = rememberSaver()
    var name by rememberSaveable { mutableStateOf(location?.name.orEmpty()) }
    var latitude by rememberSaveable { mutableStateOf(location?.latitude?.latin(6).orEmpty()) }
    var longitude by rememberSaveable { mutableStateOf(location?.longitude?.latin(6).orEmpty()) }
    var fixedFriday by rememberSaveable { mutableStateOf(location?.hasFixedFriday == true) }
    var fridayTime by rememberSaveable { mutableStateOf(location?.fixedFridayTime ?: "13:00") }
    var suppressDhuhr by rememberSaveable { mutableStateOf(location?.suppressDhuhrOnFriday != false) }
    val field = saver.invalidField

    Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(
            stringResource(if (location == null) R.string.location_add_title else R.string.location_edit_title),
            style = MaterialTheme.typography.titleMedium,
        )
        OutlinedTextField(
            value = name,
            onValueChange = { name = it },
            label = { Text(stringResource(R.string.location_name)) },
            isError = field == "name",
            supportingText = if (field == "name") {
                { Text(stringResource(R.string.location_error_name)) }
            } else {
                null
            },
            singleLine = true,
            textStyle = MaterialTheme.typography.bodyLarge.copy(textDirection = TextDirection.Content),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
            modifier = Modifier.fillMaxWidth(),
        )
        CoordinateField(
            value = latitude,
            onChange = { latitude = it },
            label = stringResource(R.string.location_latitude),
            hint = stringResource(R.string.location_latitude_hint, ltr("-90"), ltr("90")),
            error = stringResource(R.string.location_error_latitude, ltr("-90"), ltr("90"))
                .takeIf { field == "latitude" },
        )
        CoordinateField(
            value = longitude,
            onChange = { longitude = it },
            label = stringResource(R.string.location_longitude),
            hint = stringResource(R.string.location_longitude_hint, ltr("-180"), ltr("180")),
            error = stringResource(R.string.location_error_longitude, ltr("-180"), ltr("180"))
                .takeIf { field == "longitude" },
        )
        SwitchRow(stringResource(R.string.location_fixed_friday), fixedFriday) { fixedFriday = it }
        if (fixedFriday) {
            OutlinedTextField(
                value = fridayTime,
                onValueChange = { fridayTime = it },
                label = { Text(stringResource(R.string.location_fixed_friday_time)) },
                isError = field == "fridayTime",
                supportingText = if (field == "fridayTime") {
                    { Text(stringResource(R.string.location_error_friday, ltr("HH:mm"))) }
                } else {
                    null
                },
                singleLine = true,
                textStyle = MaterialTheme.typography.bodyLarge.copy(textDirection = TextDirection.Ltr),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Ascii, imeAction = ImeAction.Done),
                modifier = Modifier.fillMaxWidth(),
            )
            SwitchRow(stringResource(R.string.location_suppress_dhuhr), suppressDhuhr) { suppressDhuhr = it }
        }
        if (saver.failed || field == "timeZone" || field == "countryCode") {
            InlineError(stringResource(R.string.error_save))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End), modifier = Modifier.fillMaxWidth()) {
            TextButton(onClick = onDone) { Text(stringResource(R.string.action_cancel)) }
            Button(
                onClick = {
                    saver.run {
                        val args = JSONObject()
                            .put("name", name)
                            .put("latitude", latitude)
                            .put("longitude", longitude)
                            .put("fridayMode", if (fixedFriday) "FixedTime" else "FollowDhuhr")
                            .put("suppressDhuhrOnFriday", suppressDhuhr)
                            .put("deviceTimeZone", TimeZone.getDefault().id)
                        if (fixedFriday) args.put("fixedFridayTime", fridayTime)
                        if (location != null) args.put("id", location.id)
                        repository.change("settings.saveLocation", args)
                        onDone()
                    }
                },
            ) { Text(stringResource(R.string.action_save)) }
        }
    }
}

@Composable
private fun CoordinateField(value: String, onChange: (String) -> Unit, label: String, hint: String, error: String?) {
    val toggle = stringResource(R.string.location_toggle_sign)
    OutlinedTextField(
        value = value,
        onValueChange = onChange,
        label = { Text(label) },
        isError = error != null,
        supportingText = { Text(error ?: hint) },
        singleLine = true,
        textStyle = MaterialTheme.typography.bodyLarge.copy(textDirection = TextDirection.Ltr),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal, imeAction = ImeAction.Next),
        trailingIcon = {
            TextButton(
                onClick = { onChange(toggleSign(value)) },
                modifier = Modifier.semantics { contentDescription = toggle },
            ) { Text("±", style = MaterialTheme.typography.titleLarge) }
        },
        modifier = Modifier.fillMaxWidth(),
    )
}

@Composable
private fun SwitchRow(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().toggleable(value = checked, role = Role.Switch, onValueChange = onChange)
            .heightIn(min = 48.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(label, style = MaterialTheme.typography.bodyLarge, modifier = Modifier.weight(1f))
        Switch(checked = checked, onCheckedChange = null)
    }
}
