package io.github.silencerwon.tooktak.ui.form

import android.graphics.Bitmap
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import io.github.silencerwon.tooktak.fill.FillOutcome
import io.github.silencerwon.tooktak.fill.Filling
import io.github.silencerwon.tooktak.sync.textOf
import io.github.silencerwon.tooktak.ui.common.DueValue
import java.io.File
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.tooktak_mobile.MobileException
import uniffi.tooktak_mobile.TaskDetail
import uniffi.tooktak_mobile.TaskInput
import uniffi.tooktak_mobile.TaskStatus

/** What the form needs from the store. `Core` is the real one. */
interface FormDoor {
    suspend fun show(id: UInt): TaskDetail

    suspend fun add(input: TaskInput)

    suspend fun edit(id: UInt, input: TaskInput)
}

/** What another app shared. See `data-model.md` "공유 입력". */
data class SharedInput(val text: String, val images: List<String>)

class FormViewModel(
    private val door: FormDoor,
    private val filling: Filling?,
    /** Decodes the first shared picture for the model, scaled down. */
    private val picture: suspend (path: String) -> Bitmap? = { null },
) : ViewModel() {
    private val _state = MutableStateFlow(FormState())
    val state: StateFlow<FormState> = _state

    private val _saved = MutableStateFlow(false)

    /** True once the task is saved: the screen closes. */
    val saved: StateFlow<Boolean> = _saved

    private var fill: Job? = null
    private var opened = false

    fun openNew() {
        if (opened) return
        opened = true
    }

    fun openEdit(id: UInt) {
        if (opened) return
        opened = true
        viewModelScope.launch {
            try {
                _state.value = FormState.editing(door.show(id))
            } catch (error: MobileException) {
                _state.update { it.copy(error = error.textOf()) }
            }
        }
    }

    /** Shows the shared text and pictures at once and fills the rest while the user looks. */
    fun openShared(input: SharedInput) {
        if (opened) return
        opened = true
        val filling = filling
        if (filling == null) {
            _state.value = FormState.shared(input.text, input.images, FillState.Unavailable)
            return
        }
        _state.value = FormState.shared(input.text, input.images, FillState.Running)
        fill = viewModelScope.launch {
            val image = input.images.firstOrNull()?.let { picture(it) }
            // A picture that could not be read is not mentioned to the model.
            val outcome = filling.fill(input.text, image)
            _state.update { state ->
                when (outcome) {
                    is FillOutcome.Done -> state.filled(outcome.draft)
                    FillOutcome.Failed -> state.copy(filling = FillState.Failed)
                    FillOutcome.Unavailable -> state.copy(filling = FillState.Unavailable)
                }
            }
        }
    }

    fun title(value: String) = _state.update { it.copy(title = it.title.typed(value), error = null) }

    fun detail(value: String) = _state.update { it.copy(detail = it.detail.typed(value)) }

    fun due(value: DueValue?) = _state.update { it.copy(due = it.due.typed(value), error = null) }

    fun status(value: TaskStatus) = _state.update { it.copy(status = it.status.typed(value)) }

    /** Saves what the fields hold now. A reply of the model that comes later is dropped. */
    fun save() {
        val state = _state.value
        if (state.saving) return
        fill?.cancel()
        _state.value = state.copy(saving = true, error = null)
        viewModelScope.launch {
            try {
                when (val mode = state.mode) {
                    is FormMode.Edit -> door.edit(mode.id, state.toInput())
                    else -> door.add(state.toInput())
                }
                discardShared()
                _saved.value = true
            } catch (error: MobileException) {
                val filling = if (state.filling == FillState.Running) FillState.Idle else state.filling
                _state.update { it.copy(saving = false, error = error.textOf(), filling = filling) }
            }
        }
    }

    /** Deletes the temporary copies of the shared pictures. The store has its own copies. */
    fun discardShared() {
        fill?.cancel()
        _state.value.attachments.forEach { File(it).delete() }
    }
}
