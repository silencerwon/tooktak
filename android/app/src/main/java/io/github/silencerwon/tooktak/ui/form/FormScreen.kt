package io.github.silencerwon.tooktak.ui.form

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import io.github.silencerwon.tooktak.core.Core
import io.github.silencerwon.tooktak.fill.pictureForModel
import io.github.silencerwon.tooktak.ui.common.DueValue
import io.github.silencerwon.tooktak.ui.common.ThrownLogo
import io.github.silencerwon.tooktak.ui.common.app
import io.github.silencerwon.tooktak.ui.common.label
import io.github.silencerwon.tooktak.ui.common.motionOff
import java.io.File
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneOffset
import uniffi.tooktak_mobile.TaskDetail
import uniffi.tooktak_mobile.TaskInput
import uniffi.tooktak_mobile.TaskStatus

private fun Core.asFormDoor(): FormDoor =
    object : FormDoor {
        override suspend fun show(id: UInt): TaskDetail = this@asFormDoor.show(id)

        override suspend fun add(input: TaskInput) {
            this@asFormDoor.add(input)
        }

        override suspend fun edit(id: UInt, input: TaskInput) {
            this@asFormDoor.edit(id, input)
        }
    }

/** What the form is opened for. `key` tells one opening from the next. */
sealed interface FormRequest {
    data object New : FormRequest

    data class Edit(val id: UInt) : FormRequest

    data class Shared(val input: SharedInput, val key: Long) : FormRequest
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FormScreen(request: FormRequest, onClose: () -> Unit) {
    val app = app()
    val key = when (request) {
        FormRequest.New -> "form-new"
        is FormRequest.Edit -> "form-edit-${request.id}"
        is FormRequest.Shared -> "form-shared-${request.key}"
    }
    val model: FormViewModel = viewModel(key = key) {
        FormViewModel(app.core.asFormDoor(), app.filling, ::pictureForModel)
    }
    LaunchedEffect(model) {
        when (request) {
            FormRequest.New -> model.openNew()
            is FormRequest.Edit -> model.openEdit(request.id)
            is FormRequest.Shared -> model.openShared(request.input)
        }
    }
    val state by model.state.collectAsStateWithLifecycle()
    val saved by model.saved.collectAsStateWithLifecycle()
    // A shared task is thrown in before the form closes; the saving is already done.
    var thrown by remember { mutableStateOf(false) }
    LaunchedEffect(saved) {
        if (saved) {
            if (state.mode is FormMode.Shared) {
                thrown = true
            } else {
                if (state.mode !is FormMode.Edit) app.announcer.say("등록함: ${state.title.value.trim()}")
                onClose()
            }
        }
    }
    if (thrown) {
        Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background), contentAlignment = Alignment.Center) {
            Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(16.dp)) {
                ThrownLogo(Modifier.size(120.dp), millis = 500, onEnd = onClose)
                Text("등록함", style = MaterialTheme.typography.titleMedium)
            }
        }
        return
    }

    var asking by remember { mutableStateOf(false) }
    val close = {
        if (state.dirty) {
            asking = true
        } else {
            model.discardShared()
            onClose()
        }
    }
    BackHandler(onBack = close)

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(if (state.mode is FormMode.Edit) "수정" else "할 일 등록") },
                navigationIcon = {
                    IconButton(onClick = close) { Icon(Icons.Filled.Close, contentDescription = "닫기") }
                },
                actions = {
                    TextButton(onClick = model::save, enabled = !state.saving) { Text("저장") }
                },
            )
        },
    ) { padding ->
        Column(
            modifier = Modifier
                .padding(padding)
                .fillMaxSize()
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            OutlinedTextField(
                value = state.title.value,
                onValueChange = model::title,
                modifier = Modifier.fillMaxWidth(),
                label = { Text("제목") },
                singleLine = true,
                isError = state.error != null,
                supportingText = state.error?.let { message -> { Text(message) } },
            )
            when (state.filling) {
                FillState.Running -> Reading()
                FillState.Failed, FillState.Unavailable ->
                    Text(
                        text = "자동으로 채우지 못함. 직접 입력해 주세요",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                else -> Unit
            }
            DueField(state.due.value, state.dateText, model::due)
            OutlinedTextField(
                value = state.detail.value,
                onValueChange = model::detail,
                modifier = Modifier.fillMaxWidth().heightIn(min = 120.dp),
                label = { Text("상세") },
            )
            if (state.mode is FormMode.Edit) StatusField(state.status.value, model::status)
            if (state.attachments.isNotEmpty()) {
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    state.attachments.forEachIndexed { index, path ->
                        AsyncImage(
                            model = File(path),
                            contentDescription = "첨부할 사진 ${index + 1}",
                            modifier = Modifier.size(96.dp),
                            contentScale = ContentScale.Crop,
                        )
                    }
                }
            }
            if (state.sourceText.isNotBlank()) SharedText(state.sourceText)
        }
    }

    if (asking) {
        AlertDialog(
            onDismissRequest = { asking = false },
            text = { Text("고친 내용을 버릴까요?") },
            confirmButton = {
                TextButton(onClick = { asking = false; model.discardShared(); onClose() }) { Text("버리기") }
            },
            dismissButton = { TextButton(onClick = { asking = false }) { Text("계속 고치기") } },
        )
    }
}

/**
 * Shown while the form is being filled: pale bars where the values will come, slowly
 * getting lighter and darker (design.md "움직임").
 */
@Composable
private fun Reading() {
    val light = if (motionOff()) {
        0.6f
    } else {
        val pulse = rememberInfiniteTransition(label = "reading")
        val value by pulse.animateFloat(0.3f, 1f, infiniteRepeatable(tween(900), RepeatMode.Reverse), label = "light")
        value
    }
    val bar = MaterialTheme.colorScheme.surfaceVariant
    Column(
        modifier = Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        listOf(0.7f, 0.45f).forEach { width ->
            Box(Modifier.fillMaxWidth(width).height(14.dp).graphicsLayer { alpha = light }.background(bar, MaterialTheme.shapes.small))
        }
        Text("내용을 읽는 중", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DueField(due: DueValue?, dateText: String, onChange: (DueValue?) -> Unit) {
    var pickingDate by remember { mutableStateOf(false) }
    var pickingTime by remember { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text("마감일", style = MaterialTheme.typography.labelLarge)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            OutlinedButton(shape = MaterialTheme.shapes.small, onClick = { pickingDate = true }) { Text(due?.copy(time = null)?.label() ?: "날짜 고르기") }
            if (due != null) {
                OutlinedButton(shape = MaterialTheme.shapes.small, onClick = { pickingTime = true }) { Text(due.time?.toString() ?: "시각 고르기") }
                TextButton(onClick = { onChange(null) }) { Text("지우기") }
            }
        }
        if (dateText.isNotBlank()) {
            Text(
                text = "\"$dateText\"에서 읽음",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
    if (pickingDate) {
        // The picker counts days in UTC.
        val start = (due?.date ?: LocalDate.now()).atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli()
        val picker = rememberDatePickerState(initialSelectedDateMillis = start)
        DatePickerDialog(
            onDismissRequest = { pickingDate = false },
            confirmButton = {
                TextButton(
                    onClick = {
                        picker.selectedDateMillis?.let { millis ->
                            val date = Instant.ofEpochMilli(millis).atZone(ZoneOffset.UTC).toLocalDate()
                            onChange(DueValue(date, due?.time))
                        }
                        pickingDate = false
                    },
                ) { Text("확인") }
            },
            dismissButton = { TextButton(onClick = { pickingDate = false }) { Text("취소") } },
        ) { DatePicker(state = picker) }
    }
    if (pickingTime && due != null) {
        val picker = rememberTimePickerState(
            initialHour = due.time?.hour ?: 9,
            initialMinute = due.time?.minute ?: 0,
            is24Hour = true,
        )
        AlertDialog(
            onDismissRequest = { pickingTime = false },
            text = { TimePicker(state = picker) },
            confirmButton = {
                TextButton(
                    onClick = {
                        onChange(due.copy(time = LocalTime.of(picker.hour, picker.minute)))
                        pickingTime = false
                    },
                ) { Text("확인") }
            },
            dismissButton = {
                // Taking the time away leaves the date.
                TextButton(onClick = { onChange(due.copy(time = null)); pickingTime = false }) { Text("시각 없음") }
            },
        )
    }
}

@Composable
private fun StatusField(status: TaskStatus, onChange: (TaskStatus) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text("상태", style = MaterialTheme.typography.labelLarge)
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            TaskStatus.entries.forEach { option ->
                FilterChip(
                    selected = option == status,
                    onClick = { onChange(option) },
                    label = { Text(option.label()) },
                )
            }
        }
    }
}

/** The shared text: kept with the task as it came, so it is shown and cannot be edited. */
@Composable
private fun SharedText(text: String) {
    var open by rememberSaveable { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth().clickable(onClickLabel = if (open) "접기" else "펼치기") { open = !open }.padding(vertical = 12.dp)) {
        Text(if (open) "원문 텍스트 ▲" else "원문 텍스트 ▼", style = MaterialTheme.typography.titleSmall)
        if (open) Text(text, modifier = Modifier.padding(top = 8.dp), style = MaterialTheme.typography.bodyMedium)
    }
}
