package io.github.silencerwon.tooktak.ui.list

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import io.github.silencerwon.tooktak.sync.RunState
import io.github.silencerwon.tooktak.ui.common.Announcements
import io.github.silencerwon.tooktak.ui.common.DueValue
import io.github.silencerwon.tooktak.ui.common.app
import io.github.silencerwon.tooktak.ui.common.isFinished
import io.github.silencerwon.tooktak.ui.common.label
import io.github.silencerwon.tooktak.ui.common.rememberConnect
import uniffi.tooktak_mobile.DueState
import uniffi.tooktak_mobile.TaskRow
import uniffi.tooktak_mobile.TaskStatus

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ListScreen(
    onOpen: (UInt) -> Unit,
    onAdd: () -> Unit,
    onTrash: () -> Unit,
    onSettings: () -> Unit,
) {
    val app = app()
    val model: ListViewModel = viewModel { ListViewModel(app.core, app.runner, app.announcer) }
    val ui by model.ui.collectAsStateWithLifecycle()
    val connect = rememberConnect()
    val snackbars = remember { SnackbarHostState() }
    var tab by rememberSaveable { mutableIntStateOf(0) }
    var menu by remember { mutableStateOf(false) }
    Announcements(app.announcer, snackbars)

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("Tooktak") },
                actions = {
                    IconButton(onClick = { menu = true }) {
                        Icon(Icons.Filled.MoreVert, contentDescription = "메뉴")
                    }
                    DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                        DropdownMenuItem(text = { Text("휴지통") }, onClick = { menu = false; onTrash() })
                        DropdownMenuItem(text = { Text("설정") }, onClick = { menu = false; onSettings() })
                    }
                },
            )
        },
        floatingActionButton = {
            FloatingActionButton(onClick = onAdd) {
                Icon(Icons.Filled.Add, contentDescription = "할 일 등록")
            }
        },
        snackbarHost = { SnackbarHost(snackbars) },
    ) { padding ->
        Column(Modifier.padding(padding).fillMaxSize()) {
            val run = ui.run
            if (run is RunState.Running) {
                val bar = Modifier.fillMaxWidth().semantics { contentDescription = "동기화하는 중" }
                if (run.total > 0) {
                    LinearProgressIndicator(progress = { run.done.toFloat() / run.total }, modifier = bar)
                } else {
                    LinearProgressIndicator(modifier = bar)
                }
            }
            ui.banner?.let { SyncBanner(it, onConnect = connect, onRetry = model::sync) }
            TabRow(selectedTabIndex = tab) {
                Tab(selected = tab == 0, onClick = { tab = 0 }, text = { Text("할 일") })
                Tab(selected = tab == 1, onClick = { tab = 1 }, text = { Text("끝난 일") })
            }
            PullToRefreshBox(
                isRefreshing = false,
                onRefresh = model::sync,
                modifier = Modifier.fillMaxSize(),
            ) {
                val rows = if (tab == 0) ui.open else ui.finished
                LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 88.dp)) {
                    items(rows, key = { it.id.toLong() }) { row ->
                        TaskLine(
                            row = row,
                            onOpen = { onOpen(row.id) },
                            onTick = { if (row.status.isFinished()) model.reopen(row) else model.complete(row) },
                        )
                    }
                    if (rows.isEmpty() && ui.loaded) {
                        item {
                            val empty = if (tab == 0) "남은 할 일이 없음\n아래의 + 버튼으로 등록함" else "끝난 일이 없음"
                            Text(
                                text = empty,
                                modifier = Modifier.fillMaxWidth().padding(32.dp),
                                style = MaterialTheme.typography.bodyLarge,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                    val unreadable = ui.status?.unreadable?.toInt() ?: 0
                    if (unreadable > 0) {
                        item {
                            Text(
                                text = "읽지 못한 파일 ${unreadable}개",
                                modifier = Modifier.fillMaxWidth().padding(16.dp),
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.error,
                            )
                        }
                    }
                }
            }
        }
    }
    if (ui.notices.isNotEmpty()) NoticeSheet(ui.notices, onClose = model::closeNotices)
}

/** The line under the title: number, status when it is worth showing, due date, attachments. */
@Composable
private fun TaskLine(row: TaskRow, onOpen: () -> Unit, onTick: () -> Unit) {
    val finished = row.status.isFinished()
    Row(
        modifier = Modifier.fillMaxWidth().clickable(onClick = onOpen).heightIn(min = 56.dp).padding(end = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // A circle to tick; 48dp to press.
        Box(Modifier.semantics { contentDescription = if (finished) "할 일로 되돌리기" else "완료로 바꾸기" }) {
            RadioButton(selected = finished, onClick = onTick)
        }
        Column(Modifier.weight(1f).padding(vertical = 8.dp)) {
            Text(
                text = row.title,
                style = MaterialTheme.typography.bodyLarge,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                textDecoration = if (row.status == TaskStatus.CANCELLED) TextDecoration.LineThrough else null,
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                val shown = row.status == TaskStatus.DOING || row.status == TaskStatus.INBOX || row.status == TaskStatus.CANCELLED
                val head = if (shown) "#${row.id} · ${row.status.label()}" else "#${row.id}"
                Text(head, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                DueValue.parse(row.due)?.let { due ->
                    // Overdue is told by a word too, not by colour alone.
                    val (mark, color) = when (row.dueState) {
                        DueState.OVERDUE -> " 지남" to MaterialTheme.colorScheme.error
                        DueState.TODAY -> " 오늘" to MaterialTheme.colorScheme.primary
                        else -> "" to MaterialTheme.colorScheme.onSurfaceVariant
                    }
                    Text(" · ${due.label()}$mark", style = MaterialTheme.typography.bodySmall, color = color)
                }
                if (row.hasAttachments) {
                    Text(
                        text = " · 📎",
                        modifier = Modifier.semantics { contentDescription = "첨부 파일 있음" },
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            }
        }
    }
}
