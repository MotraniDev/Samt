package com.motranisoft.samt.feature.calendar

import androidx.annotation.StringRes
import com.motranisoft.samt.R

private val specialDays = mapOf(
    "islamic.new_year" to R.string.calendar_day_new_year,
    "islamic.ashura" to R.string.calendar_day_ashura,
    "islamic.mawlid" to R.string.calendar_day_mawlid,
    "islamic.isra_miraj" to R.string.calendar_day_isra_miraj,
    "islamic.mid_shaban" to R.string.calendar_day_mid_shaban,
    "islamic.ramadan_start" to R.string.calendar_day_ramadan_start,
    "islamic.laylat_al_qadr_marker" to R.string.calendar_day_ramadan_27,
    "islamic.eid_fitr" to R.string.calendar_day_eid_fitr,
    "islamic.arafah" to R.string.calendar_day_arafah,
    "islamic.eid_adha" to R.string.calendar_day_eid_adha,
    "islamic.tashreeq_11" to R.string.calendar_day_tashreeq_11,
    "islamic.tashreeq_12" to R.string.calendar_day_tashreeq_12,
    "islamic.tashreeq_13" to R.string.calendar_day_tashreeq_13,
    "dz.new_year" to R.string.calendar_day_dz_new_year,
    "dz.yennayer" to R.string.calendar_day_dz_yennayer,
    "dz.labour" to R.string.calendar_day_dz_labour,
    "dz.independence" to R.string.calendar_day_dz_independence,
    "dz.revolution" to R.string.calendar_day_dz_revolution,
)

@StringRes
fun specialDayName(id: String): Int? = specialDays[id]
