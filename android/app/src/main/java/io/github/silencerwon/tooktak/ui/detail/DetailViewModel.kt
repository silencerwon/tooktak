package io.github.silencerwon.tooktak.ui.detail

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.silencerwon.tooktak.core.Core
import io.github.silencerwon.tooktak.sync.textOf
import io.github.silencerwon.tooktak.ui.common.Announcer
import io.github.silencerwon.tooktak.ui.common.isFinished
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.tooktak_mobile.MobileException
import uniffi.tooktak_mobile.TaskDetail
import uniffi.tooktak_mobile.TaskStatus

data class DetailUi(
    val task: TaskDetail? = null,
    /** The task is gone (removed, or its number changed): the screen goes back. */
    val gone: Boolean = false,
)

class DetailViewModel(
    private val id: UInt,
    private val core: Core,
    private val announcer: Announcer,
) : ViewModel() {
    private val _ui = MutableStateFlow(DetailUi())
    val ui: StateFlow<DetailUi> = _ui

    init {
        viewModelScope.launch { core.revision.collect { reload() } }
    }

    private suspend fun reload() {
        if (_ui.value.gone) return
        try {
            val task = core.show(id)
            _ui.update { it.copy(task = task) }
        } catch (error: MobileException) {
            // A number that changed says which number the task has now.
            announcer.say(error.textOf())
            _ui.update { it.copy(gone = true) }
        }
    }

    /** Finishes the task, or brings a finished one back. */
    fun toggleDone() {
        val row = _ui.value.task?.row ?: return
        val next = if (row.status.isFinished()) TaskStatus.TODO else TaskStatus.DONE
        viewModelScope.launch {
            try {
                core.setStatus(id, next)
            } catch (error: MobileException) {
                announcer.say(error.textOf())
            }
        }
    }

    /** Moves the task to the trash without asking; it can be taken back for five seconds. */
    fun remove() {
        val title = _ui.value.task?.row?.title ?: return
        viewModelScope.launch {
            try {
                _ui.update { it.copy(gone = true) }
                core.remove(id)
                announcer.say("삭제함: $title") { runCatching { core.restore(id) } }
            } catch (error: MobileException) {
                announcer.say(error.textOf())
            }
        }
    }
}
