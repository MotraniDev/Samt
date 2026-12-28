package com.motranisoft.samt.nav

import android.content.Intent
import kotlinx.coroutines.flow.MutableStateFlow

/**
 * A screen asked for from outside, such as by a tapped notification. Put [EXTRA] on the
 * intent that starts MainActivity: `today`, `more/<page>`, `adhkar` or `adhkar/<collection slug>`.
 * The shell opens the tab; the screen of that tab reads the rest and then calls [done].
 */
object OpenRequests {
    const val EXTRA = "samt.open"

    val target = MutableStateFlow<String?>(null)

    fun from(intent: Intent?) {
        intent?.getStringExtra(EXTRA)?.let { target.value = it }
        intent?.removeExtra(EXTRA)
    }

    fun done() {
        target.value = null
    }
}
