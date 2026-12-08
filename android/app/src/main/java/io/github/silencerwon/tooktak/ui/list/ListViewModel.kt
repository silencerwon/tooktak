package io.github.silencerwon.tooktak.ui.list

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.silencerwon.tooktak.core.Core
import io.github.silencerwon.tooktak.sync.RunState
import io.github.silencerwon.tooktak.sync.SyncEnd
import io.github.silencerwon.tooktak.sync.SyncRunner
import io.github.silencerwon.tooktak.sync.textOf
import io.github.silencerwon.tooktak.ui.common.Announcer
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.tooktak_mobile.MobileException
import uniffi.tooktak_mobile.SyncStatus
import uniffi.tooktak_mobile.TaskRow
import uniffi.tooktak_mobile.TaskStatus

/** What the strip above the list says (contracts/screens.md "동기화 표시"). */
sealed interface Banner {
    data object NotConnected : Banner

    data object SignInAgain : Banner

    data class Failed(val message: String) : Banner
}

data class ListUi(
    val loaded: Boolean = false,
    val open: List<TaskRow> = emptyList(),
    val finished: List<TaskRow> = emptyList(),
    val status: SyncStatus? = null,
    val banner: Banner? = null,
    val run: RunState = RunState.Idle,
    /** Sentences about what reconciliation did, until the user closes them. */
    val notices: List<String> = emptyList(),
)

class ListViewModel(
    private val core: Core,
    private val runner: SyncRunner,
    private val announcer: Announcer,
) : ViewModel() {
    private val _ui = MutableStateFlow(ListUi())
    val ui: StateFlow<ListUi> = _ui

    init {
        viewModelScope.launch { core.revision.collect { reload() } }
        viewModelScope.launch { runner.state.collect { run -> _ui.update { it.copy(run = run) } } }
        viewModelScope.launch {
            runner.ends.collect { end ->
                if (end is SyncEnd.Ok && end.report.notices.isNotEmpty()) {
                    _ui.update { it.copy(notices = it.notices + end.report.notices) }
                }
                reload()
            }
        }
    }

    private suspend fun reload() {
        try {
            val open = core.list(finished = false)
            val finished = core.list(finished = true)
            val status = core.status()
            _ui.update {
                it.copy(loaded = true, open = open, finished = finished, status = status, banner = banner(status))
            }
        } catch (error: MobileException) {
            _ui.update { it.copy(loaded = true) }
            announcer.say(error.textOf())
        }
    }

    private fun banner(status: SyncStatus): Banner? {
        val last = runner.last.value as? SyncEnd.Failed
        return when {
            !status.connected -> Banner.NotConnected
            status.needsSignIn || last?.signIn == true -> Banner.SignInAgain
            last != null -> Banner.Failed(last.message)
            status.lastError != null -> Banner.Failed(status.lastError.orEmpty())
            else -> null
        }
    }

    fun sync() = runner.request()

    fun closeNotices() = _ui.update { it.copy(notices = emptyList()) }

    /** Ticks a task off. It can be taken back for five seconds. */
    fun complete(row: TaskRow) = setStatus(row, TaskStatus.DONE, "완료함: ${row.title}")

    /** Brings a finished task back to the list. */
    fun reopen(row: TaskRow) = setStatus(row, TaskStatus.TODO, "할 일로 되돌림: ${row.title}")

    private fun setStatus(row: TaskRow, status: TaskStatus, message: String) {
        viewModelScope.launch {
            try {
                core.setStatus(row.id, status)
                announcer.say(message) { runCatching { core.setStatus(row.id, row.status) } }
            } catch (error: MobileException) {
                announcer.say(error.textOf())
            }
        }
    }
}
