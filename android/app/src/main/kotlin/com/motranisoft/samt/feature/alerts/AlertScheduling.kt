package com.motranisoft.samt.feature.alerts

import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

/** An alarm that was set: which alert, and for when. */
data class ArmedAlarm(val key: String, val atMs: Long)

/** What the scheduler remembers between two runs, across reboots. */
data class AlarmMemory(
    val armed: List<ArmedAlarm> = emptyList(),
    /** Alerts that rang or were given up, with their time. They never come again. */
    val handled: Map<String, Long> = emptyMap(),
) {
    /** Nothing set counts any more; what already rang stays rung. */
    fun disarmed() = copy(armed = emptyList())

    fun toJson(): String = JSONObject()
        .put("armed", JSONArray(armed.map { JSONObject().put("key", it.key).put("atMs", it.atMs) }))
        .put("handled", JSONObject().also { json -> handled.forEach { (key, at) -> json.put(key, at) } })
        .toString()

    companion object {
        fun fromJson(text: String?): AlarmMemory = try {
            val json = JSONObject(text ?: "{}")
            val armed = json.optJSONArray("armed") ?: JSONArray()
            val handled = json.optJSONObject("handled") ?: JSONObject()
            AlarmMemory(
                List(armed.length()) {
                    armed.getJSONObject(it).let { a -> ArmedAlarm(a.getString("key"), a.getLong("atMs")) }
                },
                handled.keys().asSequence().associateWith { handled.getLong(it) },
            )
        } catch (e: JSONException) {
            AlarmMemory()
        }
    }
}

/** One alarm of the window. The request code is what Android knows it by. */
data class Slot(val requestCode: Int, val alert: PlannedAlert)

data class Decision(
    /** Due now and on time. */
    val ring: List<PlannedAlert>,
    /** Prayers whose alarm came far too late, or never. */
    val missed: List<PlannedAlert>,
    val set: List<Slot>,
    /** Request codes that must hold no alarm. */
    val cancel: List<Int>,
    val memory: AlarmMemory,
)

/**
 * The decisions of one run of the scheduler. A run happens when an alarm fires, after a
 * boot, and after any change of time or choices; each does the same thing, so it does not
 * matter which one gets there first.
 */
object AlertScheduling {
    /** How many alarms are set ahead. Every run tops them up. */
    const val WINDOW = 12

    private const val FIRST_REQUEST_CODE = 1000

    const val PRAYER_GRACE_MS = 5 * 60_000L
    private const val ADHKAR_GRACE_MS = 60 * 60_000L

    /** A clock read a moment before the alarm's time is still its time. */
    private const val EARLY_MS = 1_000L

    /** How long a handled alert is remembered, and how far back a plan is asked for. */
    const val LOOK_BACK_MS = 48 * 60 * 60_000L

    /**
     * [plan] holds the alerts of the current choices, past ones of [LOOK_BACK_MS] included.
     * Only an alert that was set before can ring or be missed: switching alerts on does not
     * play the Adhan of a prayer already begun.
     */
    fun decide(nowMs: Long, plan: List<PlannedAlert>, memory: AlarmMemory): Decision {
        val armed = memory.armed.mapTo(HashSet()) { it.key }
        val handled = memory.handled.filterValues { it > nowMs - LOOK_BACK_MS }.toMutableMap()
        val ring = mutableListOf<PlannedAlert>()
        val missed = mutableListOf<PlannedAlert>()
        val ahead = mutableListOf<PlannedAlert>()

        for (alert in plan.sortedBy { it.atMs }) {
            if (alert.key in handled) continue
            if (alert.atMs > nowMs + EARLY_MS) {
                ahead += alert
            } else if (alert.key in armed) {
                handled[alert.key] = alert.atMs
                when {
                    onTime(alert, nowMs) -> ring += alert
                    alert.kind == AlertKind.Prayer -> missed += alert
                }
            }
        }

        val set = ahead.take(WINDOW).mapIndexed { slot, alert -> Slot(FIRST_REQUEST_CODE + slot, alert) }
        return Decision(
            ring = ring,
            missed = missed,
            set = set,
            cancel = (set.size until WINDOW).map { FIRST_REQUEST_CODE + it },
            memory = AlarmMemory(set.map { ArmedAlarm(it.alert.key, it.alert.atMs) }, handled),
        )
    }

    private fun onTime(alert: PlannedAlert, nowMs: Long): Boolean {
        val late = nowMs - alert.atMs
        return when (alert.kind) {
            AlertKind.Prayer -> late <= PRAYER_GRACE_MS
            // Once the prayer has begun, "in 15 minutes" is no longer true.
            AlertKind.Before -> late <= PRAYER_GRACE_MS && nowMs < (alert.prayerAtMs ?: alert.atMs)
            AlertKind.Adhkar -> late <= ADHKAR_GRACE_MS
        }
    }

    /** The one prayer alert to show and play when several ring together. */
    fun headline(ring: List<PlannedAlert>): PlannedAlert? =
        ring.lastOrNull { it.kind == AlertKind.Prayer } ?: ring.lastOrNull { it.kind == AlertKind.Before }
}
