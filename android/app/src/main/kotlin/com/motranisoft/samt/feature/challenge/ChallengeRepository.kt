package com.motranisoft.samt.feature.challenge

import com.motranisoft.samt.AppGraph
import com.motranisoft.samt.BuildConfig
import com.motranisoft.samt.core.Core
import com.motranisoft.samt.core.CoreException
import java.time.LocalDate
import java.util.WeakHashMap
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import org.json.JSONObject

sealed interface ChallengeLoad {
    data object Loading : ChallengeLoad
    data class Ready(val view: ChallengeView) : ChallengeLoad

    /** The history file cannot be read. It is left as it is. */
    data class Unreadable(val newer: Boolean) : ChallengeLoad
    data object Failed : ChallengeLoad
}

/** The counter rounds, with the taps that are not written yet. */
data class CounterState(val local: Local? = null, val pending: Map<CounterMode, Int> = emptyMap()) {
    fun shown(mode: CounterMode): Int =
        ((local?.counters?.get(mode) ?: 0) + (pending[mode] ?: 0)).coerceAtLeast(0)
}

/** The rewards waiting to be shown. A new [id] is a new celebration. */
data class Reward(val id: Long, val earned: List<Earned>, val atMs: Long = System.currentTimeMillis()) {
    val big get() = earned.any { it.big }
}

/** A reward first seen later than this is shown without its tone. */
private const val TONE_WINDOW_MS = 10_000L

/**
 * The one holder of the challenge: the Challenge tab, the counter, the Today card and the
 * Adhkar reader all change it here. Changes run one after the other, in the order asked,
 * and finish even when the screen that asked goes away.
 */
class ChallengeRepository(private val core: Core, private val scope: CoroutineScope) {
    private val _state = MutableStateFlow<ChallengeLoad>(ChallengeLoad.Loading)
    val state: StateFlow<ChallengeLoad> = _state.asStateFlow()

    private val _counter = MutableStateFlow(CounterState())
    val counter: StateFlow<CounterState> = _counter.asStateFlow()

    private val _reward = MutableStateFlow<Reward?>(null)
    val reward: StateFlow<Reward?> = _reward.asStateFlow()

    private val lock = Mutex()
    private var rewards = 0L
    private var sounded = 0L

    /** Queued at once, so two calls run in the order they were made. */
    private fun <T> queued(block: suspend () -> T) =
        scope.async(start = CoroutineStart.UNDISPATCHED) { lock.withLock { block() } }

    suspend fun refresh(nowMs: Long = System.currentTimeMillis()) = queued { load(nowMs) }.await()

    private suspend fun load(nowMs: Long) {
        val args = JSONObject().put("nowMs", nowMs).put("seedSample", BuildConfig.DEBUG)
        try {
            publish(ChallengeView.fromJson(core.obj("challenge.view", args)))
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            _state.value = failure(e)
            // The free counter works without the history.
            runCatching { publish(Local.fromJson(core.obj("challenge.local", at(nowMs)))) }
        }
    }

    /**
     * Runs a change of the history. Throws [CoreException] for a refusal such as
     * `prayer_not_started`; a file that cannot be read turns into [ChallengeLoad.Unreadable].
     */
    private suspend fun change(op: String, args: JSONObject) = queued {
        try {
            accept(core.obj(op, args))
        } catch (e: CoreException) {
            val failed = failure(e)
            if (failed !is ChallengeLoad.Unreadable) throw e
            _state.value = failed
        }
    }.await()

    suspend fun add(date: LocalDate, task: Task, amount: Int) =
        change("challenge.add", amountArgs(date, task, amount))

    suspend fun remove(date: LocalDate, task: Task, amount: Int) =
        change("challenge.remove", amountArgs(date, task, amount))

    suspend fun setSettings(settings: RuleSettings) = change("challenge.setSettings", settings.toJson())

    suspend fun startPause(from: LocalDate) =
        change("challenge.startPause", JSONObject().put("from", from.toString()))

    suspend fun endPause() = change("challenge.endPause", JSONObject())

    suspend fun startChallenge(kind: ChallengeKind) =
        change("challenge.startChallenge", JSONObject().put("challenge", kind.id))

    suspend fun adhkarDone(which: DailyAdhkar, nowMs: Long = System.currentTimeMillis()) =
        change("challenge.adhkarDone", at(nowMs).put("which", which.name.lowercase()))

    suspend fun startOver() = change("challenge.startOver", JSONObject())

    suspend fun clearSample() = change("challenge.clearSample", JSONObject())

    suspend fun setSounds(on: Boolean) = setPrefs(JSONObject().put("sounds", on))

    suspend fun introSeen() = setPrefs(JSONObject().put("introSeen", true))

    private suspend fun setPrefs(args: JSONObject) = queued {
        publish(Local.fromJson(core.obj("challenge.setPrefs", args)))
    }.await()

    /**
     * A tap on the counter (+1) or an undo (-1). The number moves at once; the answer of the
     * write replaces it. Returns a deferred that is false when nothing could be written.
     */
    fun count(mode: CounterMode, by: Int, nowMs: Long = System.currentTimeMillis()) = run {
        _counter.update { it.copy(pending = it.pending.plus(mode, by)) }
        queued {
            try {
                val answer = core.obj("challenge.count", at(nowMs).put("mode", mode.id).put("by", by))
                accept(answer, written = mode to by)
                true
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _counter.update { it.copy(pending = it.pending.plus(mode, -by)) }
                if (e is CoreException) {
                    val failed = failure(e)
                    if (failed is ChallengeLoad.Unreadable) _state.value = failed
                }
                false
            }
        }
    }

    suspend fun resetCounter(mode: CounterMode, nowMs: Long = System.currentTimeMillis()) = queued {
        publish(Local.fromJson(core.obj("challenge.resetCounter", at(nowMs).put("mode", mode.id))))
    }.await()

    fun dismiss(reward: Reward) {
        _reward.update { if (it?.id == reward.id) null else it }
    }

    /**
     * True once per reward, so two screens do not both play its tone, and only while it is
     * fresh: a tone long after the Adhkar were read would come out of nowhere.
     */
    @Synchronized
    fun claimSound(reward: Reward, nowMs: Long = System.currentTimeMillis()): Boolean {
        if (reward.id <= sounded) return false
        sounded = reward.id
        return nowMs - reward.atMs < TONE_WINDOW_MS
    }

    private fun accept(answer: JSONObject, written: Pair<CounterMode, Int>? = null) {
        val view = answer.optJSONObject("view")?.let(ChallengeView::fromJson)
        val local = answer.optJSONObject("local")?.let(Local::fromJson) ?: view?.local
        if (view != null) _state.value = ChallengeLoad.Ready(view)
        _counter.update {
            CounterState(
                local = local ?: it.local,
                pending = if (written == null) it.pending else it.pending.plus(written.first, -written.second),
            )
        }
        celebrate(Earned.fromJson(answer.getJSONArray("events")))
    }

    private fun publish(view: ChallengeView) {
        _state.value = ChallengeLoad.Ready(view)
        publish(view.local)
    }

    private fun publish(local: Local) {
        _counter.update { it.copy(local = local) }
        // The views carry the prefs too: keep them in step.
        _state.update { if (it is ChallengeLoad.Ready) ChallengeLoad.Ready(it.view.copy(local = local)) else it }
    }

    private fun celebrate(earned: List<Earned>) {
        if (earned.isEmpty()) return
        _reward.update { showing ->
            when {
                // A large one stays until seen; a task finished meanwhile does not restart it.
                showing?.big != true -> Reward(++rewards, earned)
                earned.none { it.big } -> showing
                else -> Reward(++rewards, showing.earned + earned)
            }
        }
    }

    private fun failure(error: Exception): ChallengeLoad = when ((error as? CoreException)?.code) {
        "challenge_unreadable" -> ChallengeLoad.Unreadable(newer = false)
        "challenge_newer" -> ChallengeLoad.Unreadable(newer = true)
        else -> ChallengeLoad.Failed
    }

    private fun at(nowMs: Long) = JSONObject().put("nowMs", nowMs)

    private fun amountArgs(date: LocalDate, task: Task, amount: Int) =
        JSONObject().put("date", date.toString()).put("task", task.id).put("amount", amount)

    private fun Map<CounterMode, Int>.plus(mode: CounterMode, by: Int) = this + (mode to (this[mode] ?: 0) + by)
}

private val repositories = WeakHashMap<AppGraph, ChallengeRepository>()

/** One per process, built on the first use. */
val AppGraph.challenge: ChallengeRepository
    get() = synchronized(repositories) { repositories.getOrPut(this) { ChallengeRepository(core, scope) } }
