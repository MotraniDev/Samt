package com.motranisoft.samt.feature.adhkar

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import com.motranisoft.samt.LocalAppGraph
import com.motranisoft.samt.feature.challenge.RewardHost
import com.motranisoft.samt.nav.OpenRequests

/** The Adhkar tab: the library, or the reader of the chosen collection. */
@Composable
fun AdhkarScreen() {
    val graph = LocalAppGraph.current
    val model: AdhkarViewModel = viewModel { AdhkarViewModel(graph) }
    var open by rememberSaveable { mutableStateOf<String?>(null) }

    val target by OpenRequests.target.collectAsState()
    LaunchedEffect(target) {
        val asked = adhkarRequest(target) ?: return@LaunchedEffect
        open = (asked as? AdhkarRequest.Collection)?.slug
        OpenRequests.done()
    }

    val slug = open
    if (slug == null) {
        AdhkarLibrary(model) { open = it }
    } else {
        BackHandler { open = null }
        Box(Modifier.fillMaxSize()) {
            AdhkarReader(model, slug) { open = null }
            // Finishing the morning or evening set ticks its task: the reward shows here.
            RewardHost(Modifier.align(Alignment.TopCenter).padding(16.dp))
        }
    }
}
