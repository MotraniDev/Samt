package com.motranisoft.samt.feature.location

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.LocationOn
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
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
import androidx.compose.ui.unit.dp
import androidx.core.app.ActivityCompat
import com.motranisoft.samt.R
import com.motranisoft.samt.ui.InlineError
import kotlinx.coroutines.launch

/** Why the last try gave no position. */
enum class GpsProblem { Denied, Blocked, Off, NotFound }

private fun Context.activity(): Activity? =
    generateSequence(this) { (it as? ContextWrapper)?.baseContext }.filterIsInstance<Activity>().firstOrNull()

/** Asks for the permission when needed, finds the position and hands it to [onFound]. */
@Composable
fun GpsButton(onFound: (latitude: Double, longitude: Double) -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var locating by remember { mutableStateOf(false) }
    var problem by rememberSaveable { mutableStateOf<GpsProblem?>(null) }

    fun locate() {
        locating = true
        problem = null
        scope.launch {
            when (val fix = context.findLocation()) {
                is Fix.Found -> onFound(fix.latitude, fix.longitude)
                Fix.Off -> problem = GpsProblem.Off
                Fix.NotFound -> problem = GpsProblem.NotFound
            }
            locating = false
        }
    }

    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) {
            locate()
        } else {
            val mayAskAgain = context.activity()?.let {
                ActivityCompat.shouldShowRequestPermissionRationale(it, Manifest.permission.ACCESS_COARSE_LOCATION)
            } == true
            problem = if (mayAskAgain) GpsProblem.Denied else GpsProblem.Blocked
        }
    }

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Button(
            onClick = {
                if (context.mayUseLocation()) locate()
                else permission.launch(Manifest.permission.ACCESS_COARSE_LOCATION)
            },
            enabled = !locating,
            modifier = Modifier.fillMaxWidth().heightIn(min = 52.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                if (locating) {
                    CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
                    Text(stringResource(R.string.location_locating))
                } else {
                    Icon(Icons.Filled.LocationOn, contentDescription = null)
                    Text(stringResource(R.string.location_use_gps))
                }
            }
        }
        problem?.let { GpsMessage(it) }
    }
}

@Composable
fun GpsMessage(problem: GpsProblem) {
    val context = LocalContext.current
    InlineError(
        stringResource(
            when (problem) {
                GpsProblem.Denied -> R.string.location_permission_denied
                GpsProblem.Blocked -> R.string.location_permission_blocked
                GpsProblem.Off -> R.string.location_off
                GpsProblem.NotFound -> R.string.location_not_found
            },
        ),
    )
    if (problem == GpsProblem.Blocked) {
        TextButton(
            onClick = {
                context.startActivity(
                    Intent(
                        Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                        Uri.fromParts("package", context.packageName, null),
                    ),
                )
            },
        ) { Text(stringResource(R.string.location_open_settings)) }
    }
}
