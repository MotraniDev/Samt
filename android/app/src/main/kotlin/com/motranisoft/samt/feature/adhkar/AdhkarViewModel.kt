package com.motranisoft.samt.feature.adhkar

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.motranisoft.samt.AppGraph
import com.motranisoft.samt.feature.challenge.onAdhkarCompleted
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

sealed interface LibraryState {
    data object Loading : LibraryState
    data class Ready(val groups: List<AdhkarGroup>) : LibraryState
    data object Failed : LibraryState
}

sealed interface ReaderState {
    data object Loading : ReaderState
    data class Ready(val reader: Reader) : ReaderState
    data object Failed : ReaderState
}

/** Brief hold so the finished count is seen before the next item comes. */
private const val ADVANCE_DELAY_MS = 400L

class AdhkarViewModel(private val graph: AppGraph) : ViewModel() {
    private val core = graph.core

    private val _library = MutableStateFlow<LibraryState>(LibraryState.Loading)
    val library: StateFlow<LibraryState> = _library.asStateFlow()

    private val _reader = MutableStateFlow<ReaderState>(ReaderState.Loading)
    val reader: StateFlow<ReaderState> = _reader.asStateFlow()

    private val _saveFailed = MutableStateFlow(false)
    val saveFailed: StateFlow<Boolean> = _saveFailed.asStateFlow()

    /** The bridge calls run one after the other, in the order they were asked. */
    private val lock = Mutex()

    private val shown get() = (_reader.value as? ReaderState.Ready)?.reader

    /**
     * Runs on the app's scope, so a count is stored and reported even when the screen
     * goes away in the middle.
     */
    private fun inOrder(onFailure: () -> Unit = { _saveFailed.value = true }, block: suspend () -> Unit) {
        graph.scope.launch(start = CoroutineStart.UNDISPATCHED) {
            lock.withLock {
                try {
                    block()
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    onFailure()
                }
            }
        }
    }

    fun loadLibrary() = inOrder({ _library.value = LibraryState.Failed }) {
        _library.value = LibraryState.Ready(core.adhkarLibrary())
    }

    /** Also reads again the collection on screen: a new day may have begun. */
    fun open(slug: String) {
        if (shown?.slug != slug) {
            _reader.value = ReaderState.Loading
            _saveFailed.value = false
        }
        inOrder({ _reader.value = ReaderState.Failed }) {
            _reader.value = ReaderState.Ready(core.adhkarReader(slug))
        }
    }

    private fun change(slug: String, transform: (Reader) -> Reader) = _reader.update { state ->
        if (state is ReaderState.Ready && state.reader.slug == slug) {
            ReaderState.Ready(transform(state.reader))
        } else {
            state
        }
    }

    /** One repetition of the item on screen, or all that are left when [finish]. */
    fun count(finish: Boolean = false) {
        val reader = shown ?: return
        val item = reader.current
        if (item.done) return
        inOrder {
            val slug = reader.slug
            val answer = if (finish) core.finishDhikr(slug, item.id) else core.countDhikr(slug, item.id)
            _saveFailed.value = false
            change(slug) { it.withCount(item.id, answer.count) }
            answer.advanceTo?.let { advance(slug, from = reader.index, to = it) }
            if (answer.completedNow) {
                dailyAdhkar(slug)?.let { onAdhkarCompleted(graph, it) }
            }
        }
    }

    private fun advance(slug: String, from: Int, to: Int) {
        viewModelScope.launch {
            delay(ADVANCE_DELAY_MS)
            // Not if the user has moved on, or started over, in the meantime.
            val now = shown
            if (now?.slug == slug && now.index == from && now.current.done) go(to)
        }
    }

    fun go(index: Int) {
        val reader = shown ?: return
        if (index !in reader.items.indices) return
        change(reader.slug) { it.copy(index = index) }
        inOrder { core.seekDhikr(reader.slug, index) }
    }

    fun reset() {
        val slug = shown?.slug ?: return
        inOrder {
            core.resetAdhkar(slug)
            _reader.value = ReaderState.Ready(core.adhkarReader(slug))
        }
    }

    fun setTextStep(step: Int) {
        val slug = shown?.slug ?: return
        inOrder {
            val kept = core.setAdhkarTextStep(step.coerceAtLeast(0))
            change(slug) { it.copy(textStep = kept) }
        }
    }

    fun setAutoAdvance(enabled: Boolean) {
        val slug = shown?.slug ?: return
        inOrder {
            core.setAdhkarAutoAdvance(enabled)
            change(slug) { it.copy(autoAdvance = enabled) }
        }
    }
}
