package com.motranisoft.samt.core

import org.json.JSONObject

data class Location(
    val id: String,
    val name: String,
    val latitude: Double,
    val longitude: Double,
    val timeZoneId: String,
    val countryCode: String?,
    val source: String,
    val fridayMode: String,
    val fixedFridayTime: String?,
    val suppressDhuhrOnFriday: Boolean,
) {
    val hasFixedFriday get() = fridayMode == "FixedTime"
}

/** What Android shows of `settings.json`. The file holds more, and keeps it. */
data class Settings(
    val setupCompleted: Boolean,
    val language: String,
    val theme: String,
    val method: String,
    val asrMadhab: String,
    val hijriDayOffset: Int,
    val adjustments: Map<String, Int>,
    val activeLocationId: String,
    val locations: List<Location>,
) {
    val activeLocation get() = locations.firstOrNull { it.id == activeLocationId } ?: locations.first()

    companion object {
        fun fromJson(json: JSONObject): Settings {
            val adjustments = json.getJSONObject("adjustments")
            return Settings(
                setupCompleted = json.getBoolean("setupCompleted"),
                language = json.getString("language"),
                theme = json.getString("theme"),
                method = json.getString("method"),
                asrMadhab = json.getString("asrMadhab"),
                hijriDayOffset = json.getInt("hijriDayOffset"),
                adjustments = adjustments.keys().asSequence().associateWith { adjustments.getInt(it) },
                activeLocationId = json.getString("activeLocationId"),
                locations = json.getJSONArray("locations").mapObjects { l ->
                    Location(
                        id = l.getString("id"),
                        name = l.getString("name"),
                        latitude = l.getDouble("latitude"),
                        longitude = l.getDouble("longitude"),
                        timeZoneId = l.getString("timeZoneId"),
                        countryCode = l.stringOrNull("countryCode"),
                        source = l.getString("source"),
                        fridayMode = l.getString("fridayMode"),
                        fixedFridayTime = l.stringOrNull("fixedFridayTime"),
                        suppressDhuhrOnFriday = l.getBoolean("suppressDhuhrOnFriday"),
                    )
                },
            )
        }
    }
}
