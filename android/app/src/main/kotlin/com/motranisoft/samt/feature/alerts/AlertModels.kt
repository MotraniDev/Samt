package com.motranisoft.samt.feature.alerts

import com.motranisoft.samt.core.Core
import com.motranisoft.samt.core.mapObjects
import com.motranisoft.samt.core.stringOrNull
import org.json.JSONArray
import org.json.JSONObject

enum class AlertKind { Prayer, Before, Adhkar }

/** One alert of `alerts.plan`. */
data class PlannedAlert(
    /** The same alert keeps its key when its time is computed again. */
    val key: String,
    val kind: AlertKind,
    val prayer: String?,
    /** `morning` or `evening`, for Adhkar. */
    val collection: String?,
    val atMs: Long,
    val prayerAtMs: Long?,
    /** `HH:mm` in the location's zone. */
    val prayerTime: String?,
    val minutes: Int?,
    /** The sound to play, or null for a notification only. */
    val sound: String?,
    val banner: Boolean,
    /** Muted: the notification makes no noise at all. */
    val quiet: Boolean,
    val isIftar: Boolean,
)

data class AlertPlan(
    val alerts: List<PlannedAlert>,
    val location: String,
    val language: String,
    val volume: Int,
    val muted: Boolean,
    val showMissed: Boolean,
)

/** One of the two cards: at the prayer, or before it. */
data class AlertCard(val enabled: Boolean, val prayers: Set<String>, val sound: Boolean, val banner: Boolean)

data class AdhkarTimes(
    val enabled: Boolean,
    val morning: Boolean,
    val morningTime: String,
    val evening: Boolean,
    val eveningTime: String,
)

/** The answer of `alerts.get` and `alerts.update`. */
data class AlertChoices(
    val atPrayer: AlertCard,
    val before: AlertCard,
    /** Minutes before every prayer without its own. */
    val minutes: Int,
    val prayerMinutes: Map<String, Int>,
    val adhanSound: String,
    val preAlertSound: String,
    val volume: Int,
    val muted: Boolean,
    val showMissed: Boolean,
    /** `HH:mm` of a fixed Friday prayer, or null when it follows Dhuhr. */
    val fridayTime: String?,
    val suppressDhuhr: Boolean,
    val adhkar: AdhkarTimes,
) {
    companion object {
        private fun strings(array: JSONArray) = List(array.length()) { array.getString(it) }.toSet()

        private fun card(json: JSONObject) = AlertCard(
            json.getBoolean("enabled"),
            strings(json.getJSONArray("prayers")),
            json.getBoolean("sound"),
            json.getBoolean("banner"),
        )

        fun fromJson(json: JSONObject): AlertChoices {
            val before = json.getJSONObject("before")
            val own = before.getJSONObject("prayerMinutes")
            val friday = json.getJSONObject("friday")
            val adhkar = json.getJSONObject("adhkar")
            return AlertChoices(
                atPrayer = card(json.getJSONObject("atPrayer")),
                before = card(before),
                minutes = before.getInt("minutes"),
                prayerMinutes = own.keys().asSequence().associateWith { own.getInt(it) },
                adhanSound = json.getString("adhanSound"),
                preAlertSound = json.getString("preAlertSound"),
                volume = json.getInt("volume"),
                muted = json.getBoolean("muted"),
                showMissed = json.getBoolean("showMissed"),
                fridayTime = friday.stringOrNull("fixedTime"),
                suppressDhuhr = friday.getBoolean("suppressDhuhr"),
                adhkar = AdhkarTimes(
                    adhkar.getBoolean("enabled"),
                    adhkar.getBoolean("morning"),
                    adhkar.getString("morningTime"),
                    adhkar.getBoolean("evening"),
                    adhkar.getString("eveningTime"),
                ),
            )
        }
    }
}

fun planFromJson(json: JSONObject) = AlertPlan(
    alerts = json.getJSONArray("alerts").mapObjects { a ->
        PlannedAlert(
            key = a.getString("key"),
            kind = when (a.getString("kind")) {
                "prayer" -> AlertKind.Prayer
                "before" -> AlertKind.Before
                else -> AlertKind.Adhkar
            },
            prayer = a.stringOrNull("prayer"),
            collection = a.stringOrNull("collection"),
            atMs = a.getLong("atMs"),
            prayerAtMs = if (a.isNull("prayerAtMs")) null else a.getLong("prayerAtMs"),
            prayerTime = a.stringOrNull("prayerTime"),
            minutes = if (a.isNull("minutes")) null else a.getInt("minutes"),
            sound = a.stringOrNull("sound"),
            banner = a.getBoolean("banner"),
            quiet = a.getBoolean("quiet"),
            isIftar = a.getBoolean("isIftar"),
        )
    },
    location = json.getString("location"),
    language = json.getString("language"),
    volume = json.getInt("volume"),
    muted = json.getBoolean("muted"),
    showMissed = json.getBoolean("showMissed"),
)

/** Blocking: the scheduler runs off the main thread. */
fun Core.alertPlan(nowMs: Long, sinceMs: Long, days: Int? = null): AlertPlan {
    val args = JSONObject().put("nowMs", nowMs).put("sinceMs", sinceMs)
    if (days != null) args.put("days", days)
    return planFromJson(request("alerts.plan", args) as JSONObject)
}

suspend fun Core.alertChoices(): AlertChoices = AlertChoices.fromJson(obj("alerts.get"))

suspend fun Core.updateAlerts(change: JSONObject): AlertChoices =
    AlertChoices.fromJson(obj("alerts.update", change))
