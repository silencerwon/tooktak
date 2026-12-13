package io.github.silencerwon.tooktak.ui.form

import io.github.silencerwon.tooktak.ui.common.DueValue
import uniffi.tooktak_mobile.Draft
import uniffi.tooktak_mobile.DueChange
import uniffi.tooktak_mobile.TaskDetail
import uniffi.tooktak_mobile.TaskInput
import uniffi.tooktak_mobile.TaskStatus

/** Why the form was opened. */
sealed interface FormMode {
    data object New : FormMode

    data class Edit(val id: UInt) : FormMode

    /** Opened by sharing a text or pictures from another app. */
    data object Shared : FormMode
}

/** A value of the form and whether the user changed it by hand. */
data class Field<T>(val value: T, val touched: Boolean = false) {
    fun typed(value: T): Field<T> = Field(value, touched = true)
}

enum class FillState { Idle, Running, Done, Failed, Unavailable }

/** See `data-model.md` "등록 폼의 상태" of feature 005. */
data class FormState(
    val mode: FormMode = FormMode.New,
    val title: Field<String> = Field(""),
    val detail: Field<String> = Field(""),
    val due: Field<DueValue?> = Field(null),
    val status: Field<TaskStatus> = Field(TaskStatus.TODO),
    /** The shared text. It is kept as it came and cannot be edited. */
    val sourceText: String = "",
    /** Paths of the temporary copies of the shared pictures. */
    val attachments: List<String> = emptyList(),
    val filling: FillState = FillState.Idle,
    /** The date expression the model found (FR-038). */
    val dateText: String = "",
    val error: String? = null,
    val saving: Boolean = false,
) {
    /** True when closing would lose something the user typed. */
    val dirty: Boolean
        get() = title.touched || detail.touched || due.touched || status.touched

    /**
     * Puts what the model found into the fields the user has not touched. An empty value
     * leaves its field as it is (FR-034).
     */
    fun filled(draft: Draft): FormState =
        copy(
            title = if (title.touched || draft.title.isBlank()) title else Field(draft.title),
            detail = if (detail.touched || draft.detail.isBlank()) detail else Field(draft.detail),
            due = if (due.touched) due else DueValue.parse(draft.due)?.let { Field(it) } ?: due,
            dateText = draft.dateText,
            filling = FillState.Done,
        )

    /** What is sent to the store. An edit holds only the fields that were changed. */
    fun toInput(): TaskInput =
        when (mode) {
            is FormMode.Edit ->
                TaskInput(
                    title = title.value.takeIf { title.touched },
                    detail = detail.value.takeIf { detail.touched },
                    status = status.value.takeIf { status.touched },
                    due = when {
                        !due.touched -> DueChange.Keep
                        due.value == null -> DueChange.Clear
                        else -> DueChange.Set(due.value.toInput())
                    },
                )
            else ->
                TaskInput(
                    title = title.value,
                    detail = detail.value.takeIf { it.isNotBlank() },
                    due = due.value?.let { DueChange.Set(it.toInput()) },
                    sourceText = sourceText.takeIf { it.isNotBlank() },
                    attach = attachments,
                )
        }

    companion object {
        fun editing(task: TaskDetail): FormState =
            FormState(
                mode = FormMode.Edit(task.row.id),
                title = Field(task.row.title),
                detail = Field(task.detail.trimEnd()),
                due = Field(DueValue.parse(task.row.due)),
                status = Field(task.row.status),
            )

        fun shared(text: String, images: List<String>, filling: FillState): FormState =
            FormState(mode = FormMode.Shared, sourceText = text, attachments = images, filling = filling)
    }
}
