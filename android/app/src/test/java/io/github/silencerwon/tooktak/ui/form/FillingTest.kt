package io.github.silencerwon.tooktak.ui.form

import android.graphics.Bitmap
import io.github.silencerwon.tooktak.fill.Availability
import io.github.silencerwon.tooktak.fill.Filling
import io.github.silencerwon.tooktak.fill.FormFiller
import io.github.silencerwon.tooktak.ui.common.DueValue
import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import uniffi.tooktak_mobile.Draft
import uniffi.tooktak_mobile.MobileException
import uniffi.tooktak_mobile.TaskDetail
import uniffi.tooktak_mobile.TaskInput

private class FakeFiller(
    var availability: Availability = Availability.Ready,
    /** How long the model takes; `null` never answers. */
    var takesMs: Long? = 1_000,
) : FormFiller {
    var calls = 0
    var cancelled = false
    val prompts = mutableListOf<String>()

    override val name = "가짜"

    override suspend fun availability(): Availability = availability

    override suspend fun run(prompt: String, image: Bitmap?): String {
        calls++
        prompts += prompt
        try {
            takesMs?.let { delay(it) } ?: awaitCancellation()
        } catch (error: CancellationException) {
            cancelled = true
            throw error
        }
        return "reply"
    }
}

private class FakeDoor : FormDoor {
    val added = mutableListOf<TaskInput>()
    var failure: MobileException? = null

    override suspend fun show(id: UInt): TaskDetail = throw MobileException.NotFound("없음")

    override suspend fun add(input: TaskInput) {
        failure?.let { throw it }
        added += input
    }

    override suspend fun edit(id: UInt, input: TaskInput) = Unit
}

@OptIn(ExperimentalCoroutinesApi::class)
class FillingTest {
    private val draft = Draft("관리비 납부", "11월분 187,430원", "12월 15일까지", "2026-12-15")
    private val shared = SharedInput("관리비 187,430원을 12월 15일까지 납부 바랍니다.", emptyList())

    @Before
    fun setUp() = Dispatchers.setMain(StandardTestDispatcher())

    @After
    fun tearDown() = Dispatchers.resetMain()

    private fun model(filler: FakeFiller, door: FakeDoor = FakeDoor(), parse: (String) -> Draft? = { draft }) =
        FormViewModel(door, Filling(
                filler,
                prompt = { text, hasImage -> if (hasImage) "지시문(사진): $text" else "지시문: $text" },
                parse = parse,
            ),
        )

    @Test
    fun theSharedTextIsThereAtOnceAndTheRestIsFilled() = runTest {
        val filler = FakeFiller()
        val model = model(filler)
        model.openShared(shared)
        assertEquals(FillState.Running, model.state.value.filling)
        assertEquals(shared.text, model.state.value.sourceText)
        assertEquals("", model.state.value.title.value)

        advanceUntilIdle()
        val state = model.state.value
        assertEquals(FillState.Done, state.filling)
        assertEquals("관리비 납부", state.title.value)
        assertEquals("11월분 187,430원", state.detail.value)
        assertEquals(DueValue(LocalDate.of(2026, 12, 15)), state.due.value)
        assertEquals("12월 15일까지", state.dateText)
        assertEquals(listOf("지시문: ${shared.text}"), filler.prompts)
    }

    @Test
    fun aFieldTheUserTypedIsNotOverwritten() = runTest {
        val model = model(FakeFiller())
        model.openShared(shared)
        runCurrent()
        model.title("내가 쓴 제목")
        model.due(null)
        advanceUntilIdle()
        val state = model.state.value
        assertEquals("내가 쓴 제목", state.title.value)
        assertEquals(null, state.due.value)
        // The fields that were left alone are filled.
        assertEquals("11월분 187,430원", state.detail.value)
        assertEquals("12월 15일까지", state.dateText)
    }

    @Test
    fun anEmptyValueLeavesItsFieldAlone() = runTest {
        val model = model(FakeFiller(), parse = { Draft("제목만", "", "다음 달 말", null) })
        model.openShared(shared)
        advanceUntilIdle()
        val state = model.state.value
        assertEquals("제목만", state.title.value)
        assertEquals("", state.detail.value)
        assertEquals(null, state.due.value)
        // The words are shown even though no date came of them (FR-038).
        assertEquals("다음 달 말", state.dateText)
    }

    @Test
    fun afterTenSecondsFillingFailsAndTheCallIsCancelled() = runTest {
        val filler = FakeFiller(takesMs = null)
        val model = model(filler)
        model.openShared(shared)
        advanceTimeBy(9_999)
        runCurrent()
        assertEquals(FillState.Running, model.state.value.filling)
        assertFalse(filler.cancelled)

        advanceTimeBy(2)
        runCurrent()
        assertEquals(FillState.Failed, model.state.value.filling)
        assertTrue(filler.cancelled)
        assertEquals(shared.text, model.state.value.sourceText)
    }

    @Test
    fun aReplyThatCannotBeReadIsAFailure() = runTest {
        val model = model(FakeFiller(), parse = { null })
        model.openShared(shared)
        advanceUntilIdle()
        assertEquals(FillState.Failed, model.state.value.filling)
    }

    @Test
    fun withoutAModelOnlyTheSharedTextAndPicturesAreThere() = runTest {
        for (availability in listOf(Availability.Unavailable, Availability.Preparing)) {
            val filler = FakeFiller(availability)
            val model = model(filler)
            model.openShared(SharedInput("문자", listOf("/cache/a.jpg")))
            advanceUntilIdle()
            val state = model.state.value
            assertEquals(FillState.Unavailable, state.filling)
            assertEquals(0, filler.calls)
            assertEquals("문자", state.sourceText)
            assertEquals(listOf("/cache/a.jpg"), state.attachments)
        }
    }

    /** The fake decoder of these tests reads no picture, like a file that is not one. */
    @Test
    fun aPictureThatCannotBeReadIsNotMentionedToTheModel() = runTest {
        val filler = FakeFiller()
        val model = model(filler)
        model.openShared(SharedInput("문자", listOf("/cache/a.jpg")))
        advanceUntilIdle()
        assertEquals(listOf("지시문: 문자"), filler.prompts)
        assertEquals(FillState.Done, model.state.value.filling)
        assertEquals(listOf("/cache/a.jpg"), model.state.value.attachments)
    }

    @Test
    fun withNoTextAndNoReadablePictureTheModelIsNotRun() = runTest {
        val filler = FakeFiller()
        val model = model(filler)
        model.openShared(SharedInput("  ", listOf("/cache/a.jpg")))
        advanceUntilIdle()
        assertEquals(0, filler.calls)
        assertEquals(FillState.Failed, model.state.value.filling)
        assertEquals("", model.state.value.title.value)
    }

    @Test
    fun savingWhileFillingKeepsTheFieldsAndDropsTheLateReply() = runTest {
        val filler = FakeFiller(takesMs = 5_000)
        val door = FakeDoor()
        val model = model(filler, door)
        model.openShared(shared)
        advanceTimeBy(1_000)
        model.title("급한 일")
        model.save()
        advanceUntilIdle()

        assertTrue(model.saved.value)
        assertTrue(filler.cancelled)
        assertEquals(
            listOf(TaskInput(title = "급한 일", due = null, detail = null, sourceText = shared.text)),
            door.added,
        )
        // The reply never reached the form.
        assertEquals("급한 일", model.state.value.title.value)
        assertEquals("", model.state.value.detail.value)
    }

    @Test
    fun aRefusedSaveShowsTheSentenceAndKeepsTheForm() = runTest {
        val door = FakeDoor().apply { failure = MobileException.Invalid("제목이 필요함") }
        val model = model(FakeFiller(Availability.Unavailable), door)
        model.openShared(shared)
        advanceUntilIdle()
        model.save()
        advanceUntilIdle()
        assertFalse(model.saved.value)
        assertEquals("제목이 필요함", model.state.value.error)
        assertFalse(model.state.value.saving)

        // Typing a title clears the sentence, and the next save goes through.
        door.failure = null
        model.title("제목")
        assertEquals(null, model.state.value.error)
        model.save()
        advanceUntilIdle()
        assertTrue(model.saved.value)
        assertEquals("제목", door.added.single().title)
    }
}
