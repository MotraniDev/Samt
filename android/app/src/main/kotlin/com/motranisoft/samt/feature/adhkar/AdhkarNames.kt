package com.motranisoft.samt.feature.adhkar

import androidx.annotation.StringRes
import com.motranisoft.samt.R
import com.motranisoft.samt.feature.challenge.DailyAdhkar

private val titles = mapOf(
    "morning" to R.string.adhkar_morning,
    "evening" to R.string.adhkar_evening,
    "sleep" to R.string.adhkar_sleep,
    "wake-up" to R.string.adhkar_wake_up,
    "after-prayer" to R.string.adhkar_after_prayer,
    "prayer" to R.string.adhkar_prayer,
    "adhan" to R.string.adhkar_adhan,
    "mosque" to R.string.adhkar_mosque,
    "tasbeeh" to R.string.adhkar_tasbeeh,
    "istighfar" to R.string.adhkar_istighfar,
    "salawat" to R.string.adhkar_salawat,
    "general-duas" to R.string.adhkar_general_duas,
    "quran-duas" to R.string.adhkar_quran_duas,
    "sunnah-duas" to R.string.adhkar_sunnah_duas,
    "home" to R.string.adhkar_home,
    "travel" to R.string.adhkar_travel,
    "food" to R.string.adhkar_food,
    "clothing" to R.string.adhkar_clothing,
    "sickness" to R.string.adhkar_sickness,
    "distress" to R.string.adhkar_distress,
    "misc" to R.string.adhkar_misc,
)

/** The name of a collection, or null for a slug the app does not know. */
@StringRes
fun adhkarTitle(slug: String): Int? = titles[slug]

@StringRes
fun adhkarGroupTitle(key: String): Int = when (key) {
    "daily" -> R.string.adhkar_group_daily
    "prayer" -> R.string.adhkar_group_prayer
    "praise" -> R.string.adhkar_group_praise
    else -> R.string.adhkar_group_life
}

/** The sets the challenge counts. */
fun dailyAdhkar(slug: String): DailyAdhkar? = when (slug) {
    "morning" -> DailyAdhkar.Morning
    "evening" -> DailyAdhkar.Evening
    else -> null
}

sealed interface AdhkarRequest {
    data object Library : AdhkarRequest
    data class Collection(val slug: String) : AdhkarRequest
}

/** What an [com.motranisoft.samt.nav.OpenRequests] target asks of this tab, if anything. */
fun adhkarRequest(target: String?): AdhkarRequest? {
    if (target == null || target.substringBefore('/') != "adhkar") return null
    val slug = target.substringAfter('/', "")
    return if (adhkarTitle(slug) != null) AdhkarRequest.Collection(slug) else AdhkarRequest.Library
}
