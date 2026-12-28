package com.motranisoft.samt.nav

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import com.motranisoft.samt.R
import com.motranisoft.samt.feature.adhkar.AdhkarScreen
import com.motranisoft.samt.feature.challenge.ChallengeScreen
import com.motranisoft.samt.feature.contact.CrashPrompt
import com.motranisoft.samt.feature.contact.contactMoreEntry
import com.motranisoft.samt.feature.more.MoreScreen
import com.motranisoft.samt.feature.more.moreEntries
import com.motranisoft.samt.feature.settings.settingsMoreEntry
import com.motranisoft.samt.feature.today.TodayScreen

/** The four bottom tabs. Pages of the More tab are `more/<route>`. */
enum class Tab(val route: String, @StringRes val title: Int, @DrawableRes val icon: Int) {
    Today("today", R.string.tab_today, R.drawable.ic_tab_today),
    Challenge("challenge", R.string.tab_challenge, R.drawable.ic_tab_challenge),
    Adhkar("adhkar", R.string.tab_adhkar, R.drawable.ic_tab_adhkar),
    More("more", R.string.tab_more, R.drawable.ic_tab_more),
}

@Composable
fun AppShell(navigation: NavHostController = rememberNavController()) {
    val entry by navigation.currentBackStackEntryAsState()
    val route = entry?.destination?.route ?: Tab.Today.route
    val current = Tab.entries.first { route.substringBefore('/') == it.route }

    fun open(tab: Tab) {
        // Pressing the current tab again goes back to its first page.
        if (tab == current) {
            navigation.popBackStack(tab.route, inclusive = false)
            return
        }
        navigation.navigate(tab.route) {
            popUpTo(navigation.graph.findStartDestination().id) { saveState = true }
            launchSingleTop = true
            restoreState = true
        }
    }

    val request by OpenRequests.target.collectAsState()
    LaunchedEffect(request) {
        val asked = request ?: return@LaunchedEffect
        val tab = Tab.entries.firstOrNull { it.route == asked.substringBefore('/') }
        if (tab != null && tab != current) open(tab)
        // A page of the More tab, such as the calendar asked for by its widget.
        val page = asked.startsWith("${Tab.More.route}/")
        if (page) navigation.navigate(asked) { launchSingleTop = true }
        // Today needs nothing more either; other screens read the request and call done().
        if (tab == null || tab == Tab.Today || page) OpenRequests.done()
    }

    CrashPrompt(
        onReview = {
            open(Tab.More)
            navigation.navigate("more/${contactMoreEntry.route}") { launchSingleTop = true }
        },
    )

    Scaffold(
        bottomBar = {
            NavigationBar {
                Tab.entries.forEach { tab ->
                    NavigationBarItem(
                        selected = tab == current,
                        onClick = { open(tab) },
                        icon = { Icon(painterResource(tab.icon), contentDescription = null) },
                        label = { Text(stringResource(tab.title)) },
                    )
                }
            }
        },
    ) { padding ->
        NavHost(
            navigation,
            startDestination = Tab.Today.route,
            modifier = Modifier.padding(padding).consumeWindowInsets(padding).imePadding(),
        ) {
            composable(Tab.Today.route) {
                TodayScreen(
                    onChangeLocation = {
                        open(Tab.More)
                        navigation.navigate("more/${settingsMoreEntry.route}") { launchSingleTop = true }
                    },
                )
            }
            composable(Tab.Challenge.route) { ChallengeScreen() }
            composable(Tab.Adhkar.route) { AdhkarScreen() }
            composable(Tab.More.route) {
                MoreScreen(onOpen = { navigation.navigate("more/${it.route}") })
            }
            moreEntries.forEach { more ->
                composable("more/${more.route}") { more.content { navigation.popBackStack() } }
            }
        }
    }
}
