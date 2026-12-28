package com.motranisoft.samt.feature.adhkar

import androidx.compose.foundation.clickable
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import com.motranisoft.samt.R
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.theme.Samt
import com.motranisoft.samt.ui.ErrorView
import com.motranisoft.samt.ui.LoadingView
import com.motranisoft.samt.ui.Page
import com.motranisoft.samt.ui.PageHeader
import com.motranisoft.samt.ui.SectionCard

@Composable
fun AdhkarLibrary(model: AdhkarViewModel, onOpen: (String) -> Unit) {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) { model.loadLibrary() }
    }
    val state by model.library.collectAsStateWithLifecycle()

    when (val current = state) {
        LibraryState.Loading -> LoadingView()
        LibraryState.Failed -> ErrorView({ model.loadLibrary() })
        is LibraryState.Ready -> Page {
            PageHeader(stringResource(R.string.tab_adhkar))
            current.groups.forEach { group ->
                SectionCard(stringResource(adhkarGroupTitle(group.key))) {
                    group.collections.forEach { CollectionRow(it) { onOpen(it.slug) } }
                }
            }
        }
    }
}

@Composable
private fun CollectionRow(collection: CollectionSummary, onClick: () -> Unit) {
    val title = adhkarTitle(collection.slug) ?: return
    val complete = collection.done == collection.items
    ListItem(
        headlineContent = { Text(stringResource(title), style = MaterialTheme.typography.titleMedium) },
        supportingContent = {
            Text(
                when {
                    complete -> stringResource(R.string.adhkar_done_today)
                    collection.done > 0 -> stringResource(
                        R.string.adhkar_read_of,
                        collection.done.latin(),
                        collection.items.latin(),
                    )
                    else -> pluralStringResource(R.plurals.adhkar_items, collection.items, collection.items.latin())
                },
            )
        },
        trailingContent = {
            if (complete) {
                Icon(Icons.Filled.CheckCircle, null, tint = Samt.colors.gold)
            } else {
                Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, null)
            }
        },
        colors = ListItemDefaults.colors(containerColor = Color.Transparent),
        modifier = Modifier.clickable(onClick = onClick),
    )
}
