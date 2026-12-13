package io.github.silencerwon.tooktak.ui.form

import io.github.silencerwon.tooktak.ui.common.DueValue
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.tooktak_mobile.Draft
import uniffi.tooktak_mobile.DueChange
import uniffi.tooktak_mobile.DueState
import uniffi.tooktak_mobile.TaskDetail
import uniffi.tooktak_mobile.TaskInput
import uniffi.tooktak_mobile.TaskRow
import uniffi.tooktak_mobile.TaskStatus

class FormStateTest {
    private val task = TaskDetail(
        row = TaskRow(3u, "관리비 납부", TaskStatus.DOING, "2026-12-15", DueState.LATER, false),
        detail = "11월분\n",
        sourceText = null,
        links = emptyList(),
        attachments = emptyList(),
        prevIds = emptyList(),
        created = "2026-12-08T09:00:00+09:00",
        updated = "2026-12-08T09:00:00+09:00",
    )

    @Test
    fun closingAsksOnlyWhenSomethingWasTyped() {
        assertFalse(FormState().dirty)
        assertFalse(FormState.editing(task).dirty)
        assertFalse(FormState.shared("문자", listOf("/cache/a.jpg"), FillState.Running).dirty)

        assertTrue(FormState().copy(title = Field("").typed("새 제목")).dirty)
        assertTrue(FormState.editing(task).let { it.copy(due = it.due.typed(null)) }.dirty)
        assertTrue(FormState.editing(task).let { it.copy(status = it.status.typed(TaskStatus.DONE)) }.dirty)
    }

    @Test
    fun whatTheModelFilledIsNotCountedAsTyped() {
        val filled = FormState.shared("문자", emptyList(), FillState.Running)
            .filled(Draft("제목", "상세", "내일", "2026-12-09"))
        assertFalse(filled.dirty)
    }

    @Test
    fun anEditHoldsOnlyTheFieldsThatWereChanged() {
        val state = FormState.editing(task)
        assertEquals(TaskInput(due = DueChange.Keep), state.toInput())

        val retitled = state.copy(title = state.title.typed("관리비 내기"))
        assertEquals(TaskInput(title = "관리비 내기", due = DueChange.Keep), retitled.toInput())

        val moved = state.copy(
            due = state.due.typed(DueValue(LocalDate.of(2026, 12, 20), LocalTime.of(18, 0))),
            status = state.status.typed(TaskStatus.TODO),
        )
        assertEquals(
            TaskInput(due = DueChange.Set("2026-12-20 18:00"), status = TaskStatus.TODO),
            moved.toInput(),
        )
    }

    @Test
    fun clearingTheDueDateOfAnEditClearsIt() {
        val state = FormState.editing(task)
        assertEquals(DueChange.Clear, state.copy(due = state.due.typed(null)).toInput().due)
    }

    @Test
    fun aNewTaskHoldsEverythingTheFormHas() {
        val state = FormState.shared("관리비 187,430원", listOf("/cache/a.jpg"), FillState.Done).copy(
            title = Field("관리비 납부"),
            detail = Field("  "),
            due = Field(DueValue(LocalDate.of(2026, 12, 15))),
        )
        assertEquals(
            TaskInput(
                title = "관리비 납부",
                due = DueChange.Set("2026-12-15"),
                detail = null,
                sourceText = "관리비 187,430원",
                attach = listOf("/cache/a.jpg"),
            ),
            state.toInput(),
        )
        assertNull(FormState().toInput().due)
    }

    @Test
    fun theFormOfAnEditShowsWhatTheTaskHas() {
        val state = FormState.editing(task)
        assertEquals(FormMode.Edit(3u), state.mode)
        assertEquals("관리비 납부", state.title.value)
        assertEquals("11월분", state.detail.value)
        assertEquals(DueValue(LocalDate.of(2026, 12, 15)), state.due.value)
        assertEquals(TaskStatus.DOING, state.status.value)
    }

    @Test
    fun aDueDateIsReadInEveryNotation() {
        val seoul = ZoneId.of("Asia/Seoul")
        assertEquals(DueValue(LocalDate.of(2026, 12, 15)), DueValue.parse("2026-12-15", seoul))
        assertEquals(
            DueValue(LocalDate.of(2026, 12, 22), LocalTime.of(14, 30)),
            DueValue.parse("2026-12-22T14:30:00+09:00", seoul),
        )
        // A time written in another zone is shown in the phone's zone.
        assertEquals(
            DueValue(LocalDate.of(2026, 12, 23), LocalTime.of(1, 0)),
            DueValue.parse("2026-12-22T16:00:00+00:00", seoul),
        )
        assertEquals(
            DueValue(LocalDate.of(2026, 12, 12), LocalTime.of(18, 0)),
            DueValue.parse("2026-12-12 18:00", seoul),
        )
        assertNull(DueValue.parse(null))
        assertNull(DueValue.parse(""))
        assertNull(DueValue.parse("언젠가"))
        assertEquals("2026-12-12 18:00", DueValue.parse("2026-12-12 18:00")?.toInput())
    }
}
