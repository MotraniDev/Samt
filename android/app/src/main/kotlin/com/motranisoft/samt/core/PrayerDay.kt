package com.motranisoft.samt.core

import org.json.JSONObject

data class CivilDate(val year: Int, val month: Int, val day: Int, val weekday: Int)

data class HijriDate(val year: Int, val month: Int, val day: Int)

/** A prayer (or sunrise) at a time. [time] is `HH:mm` in the location's zone. */
data class Moment(val event: String, val time: String, val epochMs: Long, val isIftar: Boolean)

data class PrayerRow(val moment: Moment, val isNext: Boolean, val passed: Boolean, val adjustment: Int)

/** The answer of `prayer.day`. */
data class PrayerDay(
    val locationName: String,
    val method: String,
    val date: CivilDate,
    val hijri: HijriDate,
    val isFriday: Boolean,
    val isRamadan: Boolean,
    val rows: List<PrayerRow>,
    val imsak: String?,
    val midnight: String?,
    val next: Moment?,
    val previous: Moment?,
    val computedAtMs: Long,
    val dayEndsAtMs: Long,
) {
    companion object {
        private fun moment(json: JSONObject) = Moment(
            event = json.getString("event"),
            time = json.getString("time"),
            epochMs = json.getLong("epochMs"),
            isIftar = json.getBoolean("isIftar"),
        )

        fun date(json: JSONObject) = CivilDate(
            json.getInt("year"), json.getInt("month"), json.getInt("day"), json.getInt("weekday"),
        )

        fun hijri(json: JSONObject) =
            HijriDate(json.getInt("year"), json.getInt("month"), json.getInt("day"))

        fun fromJson(json: JSONObject) = PrayerDay(
            locationName = json.getJSONObject("location").getString("name"),
            method = json.getString("method"),
            date = date(json.getJSONObject("date")),
            hijri = hijri(json.getJSONObject("hijri")),
            isFriday = json.getBoolean("isFriday"),
            isRamadan = json.getBoolean("isRamadan"),
            rows = json.getJSONArray("times").mapObjects {
                PrayerRow(moment(it), it.getBoolean("isNext"), it.getBoolean("passed"), it.getInt("adjustment"))
            },
            imsak = json.stringOrNull("imsak"),
            midnight = json.stringOrNull("midnight"),
            next = json.optJSONObject("next")?.let(::moment),
            previous = json.optJSONObject("previous")?.let(::moment),
            computedAtMs = json.getLong("computedAtMs"),
            dayEndsAtMs = json.getLong("dayEndsAtMs"),
        )
    }
}

suspend fun Core.prayerDay(nowMs: Long): PrayerDay =
    PrayerDay.fromJson(obj("prayer.day", JSONObject().put("nowMs", nowMs)))

/** A calculation method: the Fajr angle, and Isha as an angle or minutes after Maghrib. */
data class Method(val id: String, val fajrAngle: Double, val ishaAngle: Double?, val ishaMinutes: Int?)

suspend fun Core.methods(): List<Method> = array("prayer.methods").mapObjects {
    Method(
        id = it.getString("id"),
        fajrAngle = it.getDouble("fajrAngle"),
        ishaAngle = if (it.isNull("ishaAngle")) null else it.getDouble("ishaAngle"),
        ishaMinutes = if (it.isNull("ishaMinutes")) null else it.getInt("ishaMinutes"),
    )
}
