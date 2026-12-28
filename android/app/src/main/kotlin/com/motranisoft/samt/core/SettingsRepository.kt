package com.motranisoft.samt.core

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.async
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import org.json.JSONObject

sealed interface SettingsState {
    data object Loading : SettingsState
    data class Ready(val settings: Settings) : SettingsState
    data object Failed : SettingsState
}

/**
 * The one holder of the settings. Every change goes through [change], so whoever follows
 * [state] (screens, later the alarm scheduler) sees it.
 */
class SettingsRepository(private val core: Core, private val scope: CoroutineScope) {
    private val _state = MutableStateFlow<SettingsState>(SettingsState.Loading)
    val state: StateFlow<SettingsState> = _state.asStateFlow()

    /** Writes and publishes in order. */
    private val lock = Mutex()

    init {
        reload()
    }

    fun reload() {
        scope.launch {
            lock.withLock {
                _state.value = SettingsState.Loading
                _state.value = try {
                    SettingsState.Ready(Settings.fromJson(core.obj("settings.get")))
                } catch (e: Exception) {
                    SettingsState.Failed
                }
            }
        }
    }

    /**
     * Runs a `settings.*` op that answers with the settings. It finishes even when the
     * screen that asked goes away (a language change recreates the activity).
     */
    suspend fun change(op: String, args: JSONObject): Settings = scope.async {
        lock.withLock {
            Settings.fromJson(core.obj(op, args)).also { _state.value = SettingsState.Ready(it) }
        }
    }.await()

    suspend fun update(build: JSONObject.() -> Unit): Settings =
        change("settings.update", JSONObject().apply(build))

    suspend fun selectLocation(id: String) =
        change("settings.selectLocation", JSONObject().put("id", id))

    suspend fun deleteLocation(id: String) =
        change("settings.deleteLocation", JSONObject().put("id", id))
}
