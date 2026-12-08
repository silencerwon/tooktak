package io.github.silencerwon.tooktak.ui.list

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.FloatingActionButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.TabRowDefaults
import androidx.compose.material3.TabRowDefaults.tabIndicatorOffset
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import io.github.silencerwon.tooktak.R
import io.github.silencerwon.tooktak.sync.RunState
import io.github.silencerwon.tooktak.ui.common.DueValue
import io.github.silencerwon.tooktak.ui.common.Logo
import io.github.silencerwon.tooktak.ui.common.ThrownLogo
import io.github.silencerwon.tooktak.ui.common.TickCircle
import io.github.silencerwon.tooktak.ui.common.app
import io.github.silencerwon.tooktak.ui.common.isFinished
import io.github.silencerwon.tooktak.ui.common.label
import io.github.silencerwon.tooktak.ui.common.motionOff
import io.github.silencerwon.tooktak.ui.common.rememberConnect
import io.github.silencerwon.tooktak.ui.theme.extra
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.tooktak_mobile.DueState
import uniffi.tooktak_mobile.TaskRow
import uniffi.tooktak_mobile.TaskStatus

/** How long a ticked line stays: the circle fills, then the line slips away. */
private const val LEAVE_MILLIS = 350L

/** A line that was ticked a moment ago, and where it stood. */
private data class Leaving(val tab: Int, val index: Int, val row: TaskRow)

/** The rows of the store with the ticked lines still in their places. */
private fun withLeaving(rows: List<TaskRow>, leaving: List<Leaving>): List<TaskRow> {
    if (leaving.isEmpty()) return rows
    val held = leaving.map { it.row.id }.toSet()
    val shown = rows.filterNot { it.id in held }.toMutableList()
    leaving.sortedBy { it.index }.forEach { shown.add(it.index.coerceAtMost(shown.size), it.row) }
    return shown
}

/** The empty list shows the logo moving once, the first time it is seen. */
private var emptySeen = false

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
    var tab by rememberSaveable { mutableIntStateOf(0) }
    var menu by remember { mutableStateOf(false) }
    var leaving by remember { mutableStateOf(listOf<Leaving>()) }
    val scope = rememberCoroutineScope()
    val still = motionOff()
    val point = MaterialTheme.extra.point

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Logo(Modifier.size(30.dp))
                        Spacer(Modifier.width(8.dp))
                        Text("Tooktak")
                    }
                },
                colors = TopAppBarDefaults.topAppBarColors(
                    containerColor = MaterialTheme.colorScheme.background,
                    scrolledContainerColor = MaterialTheme.colorScheme.background,
                ),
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
            FloatingActionButton(
                onClick = onAdd,
                shape = MaterialTheme.shapes.large,
                containerColor = point,
                contentColor = MaterialTheme.extra.onPoint,
                elevation = FloatingActionButtonDefaults.elevation(0.dp, 0.dp, 0.dp, 0.dp),
            ) {
                Icon(Icons.Filled.Add, contentDescription = "할 일 등록")
            }
        },
    ) { padding ->
        Column(Modifier.padding(padding).fillMaxSize()) {
            val run = ui.run
            if (run is RunState.Running) {
                val bar = Modifier.fillMaxWidth().semantics { contentDescription = "동기화하는 중" }
                if (run.total > 0) {
                    LinearProgressIndicator(
                        progress = { run.done.toFloat() / run.total },
                        modifier = bar,
                        color = point,
                        trackColor = MaterialTheme.colorScheme.outlineVariant,
                    )
                } else {
                    LinearProgressIndicator(modifier = bar, color = point, trackColor = MaterialTheme.colorScheme.outlineVariant)
                }
            }
            ui.banner?.let { SyncBanner(it, onConnect = connect, onRetry = model::sync) }
            TabRow(
                selectedTabIndex = tab,
                containerColor = MaterialTheme.colorScheme.background,
                indicator = { places ->
                    TabRowDefaults.SecondaryIndicator(Modifier.tabIndicatorOffset(places[tab]), color = point)
                },
            ) {
                listOf("할 일", "끝난 일").forEachIndexed { index, name ->
                    Tab(
                        selected = tab == index,
                        onClick = { tab = index },
                        text = { Text(name) },
                        selectedContentColor = MaterialTheme.colorScheme.onSurface,
                        unselectedContentColor = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            PullToRefreshBox(
                isRefreshing = false,
                onRefresh = model::sync,
                modifier = Modifier.fillMaxSize(),
            ) {
                val stored = if (tab == 0) ui.open else ui.finished
                val rows = withLeaving(stored, leaving.filter { it.tab == tab })
                LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 88.dp)) {
                    itemsIndexed(rows, key = { _, row -> row.id.toLong() }) { index, row ->
                        val held = leaving.any { it.row.id == row.id }
                        TaskLine(
                            row = row,
                            leaving = held,
                            onOpen = { onOpen(row.id) },
                            onTick = {
                                // The store is told at the press; the line only stays to show it.
                                if (!still) {
                                    leaving = leaving + Leaving(tab, index, row)
                                    scope.launch {
                                        delay(LEAVE_MILLIS)
                                        leaving = leaving.filterNot { it.row.id == row.id }
                                    }
                                }
                                if (row.status.isFinished()) model.reopen(row) else model.complete(row)
                            },
                            modifier = Modifier.animateItem(),
                        )
                    }
                    if (rows.isEmpty() && ui.loaded) {
                        item {
                            Column(
                                modifier = Modifier.fillParentMaxWidth().padding(top = 72.dp, start = 32.dp, end = 32.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(16.dp),
                            ) {
                                if (tab == 0) {
                                    val faint = MaterialTheme.extra.rim
                                    if (emptySeen) {
                                        Logo(Modifier.size(96.dp), color = faint)
                                    } else {
                                        ThrownLogo(Modifier.size(96.dp), color = faint, millis = 600, settle = true) {
                                            emptySeen = true
                                        }
                                    }
                                }
                                Text(
                                    text = if (tab == 0) "남은 할 일이 없음\n아래의 + 버튼으로 등록함" else "끝난 일이 없음",
                                    style = MaterialTheme.typography.bodyLarge,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    textAlign = TextAlign.Center,
                                )
                            }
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
private fun TaskLine(row: TaskRow, leaving: Boolean, onOpen: () -> Unit, onTick: () -> Unit, modifier: Modifier = Modifier) {
    val finished = row.status.isFinished()
    val faint = MaterialTheme.colorScheme.onSurfaceVariant
    // A ticked line slips to the side once its circle has changed.
    val gone by animateFloatAsState(if (leaving) 1f else 0f, tween(180, delayMillis = 170), label = "leave")
    Column(modifier.graphicsLayer { translationX = gone * size.width * 0.3f; alpha = 1f - gone }) {
        Row(
            modifier = Modifier.fillMaxWidth().clickable(onClick = onOpen).heightIn(min = 60.dp).padding(start = 4.dp, end = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TickCircle(
                done = finished,
                onToggle = onTick,
                modifier = Modifier.semantics { contentDescription = if (finished) "할 일로 되돌리기" else "완료로 바꾸기" },
                enabled = !leaving,
            )
            Column(Modifier.weight(1f).padding(vertical = 10.dp)) {
                Text(
                    text = row.title,
                    style = MaterialTheme.typography.bodyLarge,
                    color = if (finished) faint else MaterialTheme.colorScheme.onSurface,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    textDecoration = if (row.status == TaskStatus.CANCELLED) TextDecoration.LineThrough else null,
                )
                Row(verticalAlignment = Alignment.CenterVertically) {
                    val shown = row.status == TaskStatus.DOING || row.status == TaskStatus.INBOX || row.status == TaskStatus.CANCELLED
                    val head = if (shown) "#${row.id} · ${row.status.label()}" else "#${row.id}"
                    Text(head, style = MaterialTheme.typography.bodySmall, color = faint)
                    DueValue.parse(row.due)?.let { due ->
                        Text(" · ${due.label()}", style = MaterialTheme.typography.bodySmall, color = faint)
                        // Overdue is told by a word too, not by colour alone.
                        when (row.dueState) {
                            DueState.OVERDUE ->
                                Text(" 지남", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error, fontWeight = FontWeight.Bold)
                            DueState.TODAY ->
                                Text(" 오늘", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.primary, fontWeight = FontWeight.Bold)
                            else -> Unit
                        }
                    }
                    if (row.hasAttachments) {
                        Text(" · ", style = MaterialTheme.typography.bodySmall, color = faint)
                        Icon(
                            painter = painterResource(R.drawable.ic_attach),
                            contentDescription = "첨부 파일 있음",
                            modifier = Modifier.size(14.dp),
                            tint = faint,
                        )
                    }
                }
            }
        }
        HorizontalDivider(Modifier.padding(start = 52.dp))
    }
}
