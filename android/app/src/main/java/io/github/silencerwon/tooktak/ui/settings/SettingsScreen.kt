package io.github.silencerwon.tooktak.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import io.github.silencerwon.tooktak.BuildConfig
import io.github.silencerwon.tooktak.core.Core
import io.github.silencerwon.tooktak.fill.Availability
import io.github.silencerwon.tooktak.fill.FormFiller
import io.github.silencerwon.tooktak.sync.RunState
import io.github.silencerwon.tooktak.sync.SyncRunner
import io.github.silencerwon.tooktak.ui.common.Announcer
import io.github.silencerwon.tooktak.ui.common.app
import io.github.silencerwon.tooktak.ui.common.momentLabel
import io.github.silencerwon.tooktak.ui.common.rememberConnect
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.tooktak_mobile.MobileException
import uniffi.tooktak_mobile.SyncStatus

data class SettingsUi(
    val status: SyncStatus? = null,
    val run: RunState = RunState.Idle,
    val filler: Availability? = null,
    val fillerName: String = "",
)

class SettingsViewModel(
    private val core: Core,
    private val runner: SyncRunner,
    private val filler: FormFiller,
    private val announcer: Announcer,
) : ViewModel() {
    private val _ui = MutableStateFlow(SettingsUi())
    val ui: StateFlow<SettingsUi> = _ui

    init {
        viewModelScope.launch {
            core.revision.collect {
                val status = core.status()
                _ui.update { it.copy(status = status) }
            }
        }
        viewModelScope.launch { runner.state.collect { run -> _ui.update { it.copy(run = run) } } }
        viewModelScope.launch {
            val availability = filler.availability()
            _ui.update { it.copy(filler = availability, fillerName = filler.name) }
        }
    }

    fun sync() = runner.request()

    /** Forgets the connection. The tasks on the phone stay (FR-009). */
    fun disconnect() {
        viewModelScope.launch {
            try {
                core.disconnect()
                announcer.say("연결을 끊음. 휴대폰의 할 일은 그대로 있음")
            } catch (error: MobileException) {
                announcer.say("연결을 끊지 못함")
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen(onBack: () -> Unit) {
    val app = app()
    val model: SettingsViewModel = viewModel { SettingsViewModel(app.core, app.runner, app.filler, app.announcer) }
    val ui by model.ui.collectAsStateWithLifecycle()
    val connect = rememberConnect()
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("설정") },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "뒤로")
                    }
                },
            )
        },
    ) { padding ->
        Column(
            modifier = Modifier.padding(padding).fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            val status = ui.status
            Text("Google Drive", style = MaterialTheme.typography.titleMedium)
            if (status == null) {
                Text("확인하는 중")
            } else if (!status.connected) {
                Text("연결하지 않음")
                Button(shape = MaterialTheme.shapes.small, onClick = connect) { Text("Google Drive에 연결") }
            } else {
                Text(if (status.needsSignIn) "연결됨 (다시 로그인이 필요함)" else "연결됨")
                if (status.needsSignIn) Button(shape = MaterialTheme.shapes.small, onClick = connect) { Text("다시 로그인") }
                OutlinedButton(shape = MaterialTheme.shapes.small, onClick = model::disconnect) { Text("연결 끊기") }
            }
            HorizontalDivider()

            Text("동기화 상태", style = MaterialTheme.typography.titleMedium)
            if (status != null) {
                Text("마지막으로 성공한 시각: ${momentLabel(status.lastSync) ?: "없음"}")
                Text("올리지 못한 변경 ${status.toUpload}개")
                Text("아직 받지 못한 첨부 파일 ${status.pendingAttachments}개")
                Text("충돌 보관함의 사본 ${status.conflicts}개 (정리는 Mac에서 함)")
                status.lastError?.let { Text("마지막 실패: $it", color = MaterialTheme.colorScheme.error) }
                if (status.unreadable > 0u) Text("읽지 못한 파일 ${status.unreadable}개", color = MaterialTheme.colorScheme.error)
                val running = ui.run is RunState.Running
                Button(shape = MaterialTheme.shapes.small, onClick = model::sync, enabled = status.connected && !running) {
                    Text(if (running) "동기화하는 중" else "지금 동기화")
                }
            }
            HorizontalDivider()

            Text("폼 채우기", style = MaterialTheme.typography.titleMedium)
            val filler = when (ui.filler) {
                Availability.Ready -> "쓸 수 있음"
                Availability.Preparing -> "준비 중"
                Availability.Unavailable -> "이 기기에서 쓸 수 없음"
                null -> "확인하는 중"
            }
            Text("$filler · ${ui.fillerName}")
            Text(
                text = "공유한 글과 사진은 기기 안에서만 읽음",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            HorizontalDivider()

            Text("버전 ${BuildConfig.VERSION_NAME}", style = MaterialTheme.typography.bodySmall)
        }
    }
}
