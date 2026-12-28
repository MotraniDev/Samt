package com.motranisoft.samt.feature.widget

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.text.SpannableString
import android.text.Spanned
import android.text.style.RelativeSizeSpan
import android.view.View
import android.widget.RemoteViews
import com.motranisoft.samt.MainActivity
import com.motranisoft.samt.R
import com.motranisoft.samt.core.PrayerDay
import com.motranisoft.samt.feature.calendar.HijriMonth
import com.motranisoft.samt.feature.calendar.MonthDay
import com.motranisoft.samt.feature.calendar.monthWeeks
import com.motranisoft.samt.i18n.AppLanguage
import com.motranisoft.samt.i18n.latin
import com.motranisoft.samt.i18n.ltr
import com.motranisoft.samt.i18n.prayerNameRes
import com.motranisoft.samt.nav.OpenRequests

/** Builds what the widgets show. [context] speaks the language of the app. */
class WidgetViews(private val context: Context, private val language: AppLanguage) {
    fun prayers(day: PrayerDay): RemoteViews {
        val views = page(R.layout.widget_prayers, "today")
        val hijri = context.getString(
            R.string.date_hijri,
            day.hijri.day.latin(),
            context.resources.getStringArray(R.array.hijri_months)[day.hijri.month - 1],
            day.hijri.year.latin(),
        )
        // The name may hold Latin and Arabic: isolated, it cannot reorder the date.
        views.setTextViewText(R.id.widget_title, "\u2068${day.locationName}\u2069 · \u2068$hijri\u2069")
        views.removeAllViews(R.id.widget_columns)
        fivePrayers(day).forEach { prayer ->
            val column = child(
                if (prayer.next) R.layout.widget_prayer_next else R.layout.widget_prayer,
            )
            // Not the longer "Maghrib (Iftar)": five names share the width.
            val name = context.getString(prayerNameRes(prayer.moment.event))
            column.setTextViewText(R.id.widget_prayer_name, name)
            column.setTextViewText(R.id.widget_prayer_time, prayer.moment.time)
            val next = if (prayer.next) " " + context.getString(R.string.widget_next) else ""
            column.setContentDescription(R.id.widget_prayer, "$name ${prayer.moment.time}$next")
            views.addView(R.id.widget_columns, column)
        }
        return views
    }

    fun calendar(month: HijriMonth): RemoteViews {
        val views = page(R.layout.widget_calendar, "more/calendar")
        val hijriMonths = context.resources.getStringArray(R.array.hijri_months)
        val civilMonths = context.resources.getStringArray(R.array.civil_months)
        views.setTextViewText(
            R.id.widget_title,
            context.getString(
                R.string.calendar_month_of_year,
                hijriMonths[month.ref.month - 1],
                month.ref.year.latin(),
            ),
        )
        val span = listOf(month.days.first().date, month.days.last().date)
            .map { "${civilMonths[it.month - 1]} ${it.year.latin()}" }
            .distinct()
            .joinToString(" – ")
        views.setTextViewText(R.id.widget_subtitle, span)

        views.removeAllViews(R.id.widget_weekdays)
        context.resources.getStringArray(R.array.calendar_weekdays_short).forEach { name ->
            val cell = child(R.layout.widget_calendar_weekday)
            cell.setTextViewText(R.id.widget_day, name)
            views.addView(R.id.widget_weekdays, cell)
        }
        views.removeAllViews(R.id.widget_weeks)
        monthWeeks(month.days).forEach { week ->
            val row = child(R.layout.widget_calendar_week)
            week.forEach { day -> row.addView(R.id.widget_week, cell(day)) }
            views.addView(R.id.widget_weeks, row)
        }
        return views
    }

    fun prayersSetup(): RemoteViews = setup(R.layout.widget_prayers, R.id.widget_columns)

    fun calendarSetup(): RemoteViews = setup(R.layout.widget_calendar, R.id.widget_weeks)

    /** The Hijri day over the civil one; a dot says the day is special. */
    private fun cell(day: MonthDay?): RemoteViews {
        if (day == null) return child(R.layout.widget_calendar_blank)
        val cell = child(
            when {
                day.today -> R.layout.widget_calendar_today
                day.special.isNotEmpty() -> R.layout.widget_calendar_special
                else -> R.layout.widget_calendar_day
            },
        )
        val hijri = day.day.latin()
        // The first of a civil month names it, as day/month.
        val civil = if (day.date.day == 1) {
            ltr("1/${day.date.month.latin()}")
        } else {
            day.date.day.latin()
        }
        val mark = if (day.special.isEmpty()) "" else " •"
        val text = SpannableString("$hijri\n$civil$mark")
        text.setSpan(RelativeSizeSpan(0.7f), hijri.length + 1, text.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        cell.setTextViewText(R.id.widget_day, text)
        return cell
    }

    private fun setup(layout: Int, content: Int): RemoteViews = page(layout, "today").apply {
        removeAllViews(content)
        setTextViewText(R.id.widget_title, context.getString(R.string.widget_setup))
    }

    private fun child(layout: Int) = RemoteViews(context.packageName, layout)

    /** A whole widget: it reads in the direction of the app's language and opens [screen]. */
    private fun page(layout: Int, screen: String): RemoteViews {
        val views = child(layout)
        val direction = if (language == AppLanguage.Arabic) {
            View.LAYOUT_DIRECTION_RTL
        } else {
            View.LAYOUT_DIRECTION_LTR
        }
        views.setInt(R.id.widget_root, "setLayoutDirection", direction)
        val open = Intent(context, MainActivity::class.java)
            .setFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            .putExtra(OpenRequests.EXTRA, screen)
        views.setOnClickPendingIntent(
            R.id.widget_root,
            // One request code per screen, or they would share one intent.
            PendingIntent.getActivity(
                context,
                screen.hashCode(),
                open,
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            ),
        )
        return views
    }
}
