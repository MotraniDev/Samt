package com.motranisoft.samt.feature.challenge

import androidx.annotation.StringRes
import com.motranisoft.samt.R
import com.motranisoft.samt.core.mapObjects
import com.motranisoft.samt.core.stringOrNull
import org.json.JSONArray
import org.json.JSONObject
import java.time.LocalDate

/* The answers of `challenge.*`. Ids are the ones of the rules crate. */

data class TaskState(
    val task: Task,
    val count: Int,
    val target: Int,
    val points: Int,
    val done: Boolean,
    /** A prayer of today whose time has not started. */
    val locked: Boolean,
)

data class Day(
    val date: LocalDate,
    val excused: Boolean,
    val points: Int,
    val goal: Int,
    val goalMet: Boolean,
    val tasks: List<TaskState>,
) {
    fun state(task: Task): TaskState? = tasks.firstOrNull { it.task == task }
}

data class Streak(val current: Int, val longest: Int, val restDays: Int)

enum class DayStatus(val id: String) {
    Met("met"),
    Partial("partial"),
    Missed("missed"),
    Rested("rested"),
    Excused("excused"),
    Today("today"),
}

data class PathDay(
    val date: LocalDate,
    val status: DayStatus,
    val points: Int,
    /** Null when nothing was ever recorded for the day. */
    val goal: Int?,
    val goalMet: Boolean,
)

data class Weeks(val thisWeek: Int, val previousWeek: Int, val bestWeek: Int, val bestWeekStart: LocalDate?)

data class Badge(val streak: Int, val date: LocalDate)

enum class ChallengeKind(val id: String, val task: Task, @StringRes val title: Int, @StringRes val body: Int) {
    Fajr7("fajr_7", Task.Fajr, R.string.challenge_fajr_7, R.string.challenge_fajr_7_body),
    Wird30("wird_30", Task.Wird, R.string.challenge_wird_30, R.string.challenge_wird_30_body),
    Istighfar30("istighfar_30", Task.Istighfar, R.string.challenge_istighfar_30, R.string.challenge_istighfar_30_body),
}

enum class ChallengeStatus(val id: String) {
    NotStarted("not_started"),
    Active("active"),
    Completed("completed"),
    Ended("ended"),
}

data class ChallengeProgress(
    val kind: ChallengeKind,
    val status: ChallengeStatus,
    val daysDone: Int,
    val daysNeeded: Int,
    val windowLeft: Int,
)

data class RuleSettings(
    val goal: String,
    val disabled: Set<Task>,
    val tasbihTarget: Int,
    val istighfarTarget: Int,
    val wirdPages: Int,
) {
    fun toJson(): JSONObject = JSONObject()
        .put("goal", goal)
        .put("disabled", JSONArray(disabled.map { it.id }))
        .put("tasbihTarget", tasbihTarget)
        .put("istighfarTarget", istighfarTarget)
        .put("wirdPages", wirdPages)
}

/** The counter rounds and the choices that are not rules. */
data class Local(
    val sounds: Boolean,
    val introSeen: Boolean,
    val counters: Map<CounterMode, Int>,
) {
    companion object {
        fun fromJson(json: JSONObject): Local {
            val counters = json.getJSONObject("counters")
            return Local(
                sounds = json.getBoolean("sounds"),
                introSeen = json.getBoolean("introSeen"),
                counters = CounterMode.entries.associateWith { counters.getInt(it.id) },
            )
        }
    }
}

data class ChallengeView(
    val day: Day,
    val yesterday: Day?,
    /** `HH:mm` of today's prayers. */
    val times: Map<Task, String>,
    val nextChangeMs: Long,
    val streak: Streak,
    val path: List<PathDay>,
    val weeks: Weeks,
    val badges: List<Badge>,
    val challenges: List<ChallengeProgress>,
    val settings: RuleSettings,
    val pausedSince: LocalDate?,
    val sample: Boolean,
    val local: Local,
) {
    val today: LocalDate get() = day.date

    companion object {
        private fun date(json: JSONObject, key: String): LocalDate? =
            json.stringOrNull(key)?.let(LocalDate::parse)

        private fun day(json: JSONObject) = Day(
            date = LocalDate.parse(json.getString("date")),
            excused = json.getBoolean("excused"),
            points = json.getInt("points"),
            goal = json.getInt("goal"),
            goalMet = json.getBoolean("goalMet"),
            tasks = json.getJSONArray("tasks").mapObjects {
                TaskState(
                    task = Task.of(it.getString("task")),
                    count = it.getInt("count"),
                    target = it.getInt("target"),
                    points = it.getInt("points"),
                    done = it.getBoolean("done"),
                    locked = it.getBoolean("locked"),
                )
            },
        )

        fun fromJson(json: JSONObject): ChallengeView {
            val streak = json.getJSONObject("streak")
            val weeks = json.getJSONObject("week")
            val settings = json.getJSONObject("settings")
            val disabled = settings.getJSONArray("disabled")
            val times = json.getJSONObject("times")
            return ChallengeView(
                day = day(json.getJSONObject("day")),
                yesterday = json.optJSONObject("yesterday")?.let(::day),
                times = times.keys().asSequence().associate { Task.of(it) to times.getString(it) },
                nextChangeMs = json.getLong("nextChangeMs"),
                streak = Streak(streak.getInt("current"), streak.getInt("longest"), streak.getInt("restDays")),
                path = json.getJSONArray("path").mapObjects { d ->
                    val status = d.getString("status")
                    PathDay(
                        date = LocalDate.parse(d.getString("date")),
                        status = DayStatus.entries.first { it.id == status },
                        points = d.getInt("points"),
                        goal = if (d.isNull("goal")) null else d.getInt("goal"),
                        goalMet = d.getBoolean("goalMet"),
                    )
                },
                weeks = Weeks(
                    thisWeek = weeks.getInt("thisWeek"),
                    previousWeek = weeks.getInt("previousWeek"),
                    bestWeek = weeks.getInt("bestWeek"),
                    bestWeekStart = date(weeks, "bestWeekStart"),
                ),
                badges = json.getJSONArray("badges").mapObjects {
                    Badge(it.getInt("streak"), LocalDate.parse(it.getString("date")))
                },
                challenges = json.getJSONArray("challenges").mapObjects { c ->
                    val id = c.getString("challenge")
                    val status = c.getString("status")
                    ChallengeProgress(
                        kind = ChallengeKind.entries.first { it.id == id },
                        status = ChallengeStatus.entries.first { it.id == status },
                        daysDone = c.getInt("daysDone"),
                        daysNeeded = c.getInt("daysNeeded"),
                        windowLeft = c.getInt("windowLeft"),
                    )
                },
                settings = RuleSettings(
                    goal = settings.getString("goal"),
                    disabled = List(disabled.length()) { Task.of(disabled.getString(it)) }.toSet(),
                    tasbihTarget = settings.getInt("tasbihTarget"),
                    istighfarTarget = settings.getInt("istighfarTarget"),
                    wirdPages = settings.getInt("wirdPages"),
                ),
                pausedSince = date(json, "pausedSince"),
                sample = json.getBoolean("sample"),
                local = Local.fromJson(json.getJSONObject("local")),
            )
        }
    }
}

/** Something a change earned. Each is reported once. */
sealed interface Earned {
    data class TaskDone(val task: Task) : Earned
    data object Goal : Earned
    data class BadgeWon(val streak: Int) : Earned
    data class ChallengeDone(val kind: ChallengeKind) : Earned

    /** Worth the larger celebration. */
    val big: Boolean get() = this !is TaskDone

    companion object {
        fun fromJson(events: JSONArray): List<Earned> = events.mapObjects { e ->
            when (e.getString("type")) {
                "task_completed" -> TaskDone(Task.of(e.getString("task")))
                "goal_reached" -> Goal
                "badge_earned" -> BadgeWon(e.getInt("streak"))
                else -> {
                    val id = e.getString("challenge")
                    ChallengeDone(ChallengeKind.entries.first { it.id == id })
                }
            }
        }
    }
}
