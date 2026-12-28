package com.motranisoft.samt.feature.qibla

import com.motranisoft.samt.core.Core

/** The answer of `library.qibla`: [bearing] is degrees from true north. */
data class Qibla(
    val location: String,
    val latitude: Double,
    val longitude: Double,
    val bearing: Float,
    val distanceKm: Double,
    val octant: String,
    val atKaaba: Boolean,
)

suspend fun Core.qibla(): Qibla {
    val json = obj("library.qibla")
    return Qibla(
        location = json.getString("location"),
        latitude = json.getDouble("latitude"),
        longitude = json.getDouble("longitude"),
        bearing = json.getDouble("bearing").toFloat(),
        distanceKm = json.getDouble("distanceKm"),
        octant = json.getString("octant"),
        atKaaba = json.getBoolean("atKaaba"),
    )
}
