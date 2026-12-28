package com.motranisoft.samt.feature.settings

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.res.stringResource
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.R
import com.motranisoft.samt.core.Method
import com.motranisoft.samt.core.methods
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.i18n.ltr
import com.motranisoft.samt.i18n.methodNameRes
import com.motranisoft.samt.ui.ChoiceRow

/** Every calculation method with its angles. Setup and settings both show it. */
@Composable
fun MethodList(selected: String, onSelect: (String) -> Unit) {
    val core = LocalAppGraph.current.core
    val methods by produceState(emptyList<Method>()) {
        value = runCatching { core.methods() }.getOrDefault(emptyList())
    }
    methods.forEach { method ->
        val isha = method.ishaAngle?.let { ltr("${it.latin(1)}°") }
            ?: stringResource(R.string.method_after_maghrib, (method.ishaMinutes ?: 0).latin())
        ChoiceRow(
            title = stringResource(methodNameRes(method.id)),
            subtitle = stringResource(R.string.method_angles, ltr("${method.fajrAngle.latin(1)}°"), isha),
            selected = method.id == selected,
            onClick = { onSelect(method.id) },
        )
    }
}

@Composable
fun AsrChoice(selected: String, onSelect: (String) -> Unit) {
    ChoiceRow(
        title = stringResource(R.string.settings_asr_standard),
        selected = selected == "Standard",
        onClick = { onSelect("Standard") },
    )
    ChoiceRow(
        title = stringResource(R.string.settings_asr_hanafi),
        selected = selected == "Hanafi",
        onClick = { onSelect("Hanafi") },
    )
}
