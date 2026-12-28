package com.motranisoft.samt.feature.today

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.motranisoft.samt.core.Core
import com.motranisoft.samt.core.PrayerDay
import com.motranisoft.samt.core.SettingsRepository
import com.motranisoft.samt.core.SettingsState
import com.motranisoft.samt.core.prayerDay
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.filterIsInstance
import kotlinx.coroutines.launch

sealed interface TodayState {
    data object Loading : TodayState
    data class Ready(val day: PrayerDay) : TodayState
    data object Failed : TodayState
}

class TodayViewModel(private val core: Core, settings: SettingsRepository) : ViewModel() {
    private val _state = MutableStateFlow<TodayState>(TodayState.Loading)
    val state: StateFlow<TodayState> = _state.asStateFlow()
    private var asking: Job? = null

    init {
        // A changed location or method changes the day.
        viewModelScope.launch {
            settings.state.filterIsInstance<SettingsState.Ready>().collect { refresh() }
        }
    }

    fun refresh() {
        asking?.cancel()
        asking = viewModelScope.launch {
            _state.value = try {
                TodayState.Ready(core.prayerDay(System.currentTimeMillis()))
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                TodayState.Failed
            }
        }
    }
}
