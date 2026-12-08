package io.github.silencerwon.tooktak.ui.detail

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.ui.res.painterResource
import io.github.silencerwon.tooktak.R
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.Edit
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import coil3.compose.AsyncImage
import io.github.silencerwon.tooktak.ui.common.DueValue
import io.github.silencerwon.tooktak.ui.common.app
import io.github.silencerwon.tooktak.ui.common.isFinished
import io.github.silencerwon.tooktak.ui.common.label
import java.io.File
import uniffi.tooktak_mobile.Attachment
import uniffi.tooktak_mobile.DueState
import uniffi.tooktak_mobile.TaskDetail

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DetailScreen(id: UInt, onBack: () -> Unit, onEdit: () -> Unit) {
    val app = app()
    val model: DetailViewModel = viewModel(key = "detail-$id") { DetailViewModel(id, app.core, app.announcer) }
    val ui by model.ui.collectAsStateWithLifecycle()
    LaunchedEffect(ui.gone) { if (ui.gone) onBack() }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("#$id") },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "뒤로")
                    }
                },
                actions = {
                    IconButton(onClick = onEdit) { Icon(Icons.Outlined.Edit, contentDescription = "수정") }
                    IconButton(onClick = model::remove) { Icon(Icons.Outlined.Delete, contentDescription = "삭제") }
                },
            )
        },
    ) { padding ->
        val task = ui.task ?: return@Scaffold
        Column(
            modifier = Modifier.padding(padding).fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Header(task)
            if (task.detail.isNotBlank()) Text(task.detail.trim(), style = MaterialTheme.typography.bodyLarge)
            Links(task.links)
            task.attachments.forEach { AttachmentView(it) }
            task.sourceText?.takeIf { it.isNotBlank() }?.let { SourceText(it.trim()) }
            val finished = task.row.status.isFinished()
            if (finished) {
                OutlinedButton(shape = MaterialTheme.shapes.small, onClick = model::toggleDone, modifier = Modifier.fillMaxWidth()) { Text("할 일로 되돌리기") }
            } else {
                Button(shape = MaterialTheme.shapes.small, onClick = model::toggleDone, modifier = Modifier.fillMaxWidth()) { Text("완료") }
            }
        }
    }
}

@Composable
private fun Header(task: TaskDetail) {
    val row = task.row
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(row.title, style = MaterialTheme.typography.headlineSmall)
        Text(
            text = "상태: ${row.status.label()}",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        DueValue.parse(row.due)?.let { due ->
            val (mark, color) = when (row.dueState) {
                DueState.OVERDUE -> " (지남)" to MaterialTheme.colorScheme.error
                DueState.TODAY -> " (오늘)" to MaterialTheme.colorScheme.primary
                else -> "" to MaterialTheme.colorScheme.onSurfaceVariant
            }
            Text("마감일: ${due.label()}$mark", style = MaterialTheme.typography.bodyMedium, color = color)
        }
        if (task.prevIds.isNotEmpty()) {
            Text(
                text = "이전 번호: ${task.prevIds.joinToString(", ")}",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun Links(links: List<String>) {
    val context = LocalContext.current
    links.forEach { link ->
        Text(
            text = link,
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .clickable {
                    runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(link))) }
                }
                .padding(vertical = 12.dp),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.primary,
            textDecoration = TextDecoration.Underline,
        )
    }
}

@Composable
private fun AttachmentView(attachment: Attachment) {
    var full by remember { mutableStateOf(false) }
    when {
        !attachment.present ->
            Text(
                text = "${attachment.name} · 아직 받지 못함",
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        attachment.isImage ->
            AsyncImage(
                model = File(attachment.path),
                contentDescription = "첨부 사진 ${attachment.name}",
                modifier = Modifier.fillMaxWidth().heightIn(max = 360.dp).clickable { full = true },
                contentScale = ContentScale.Fit,
            )
        else ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(
                    painter = painterResource(R.drawable.ic_attach),
                    contentDescription = null,
                    modifier = Modifier.padding(end = 6.dp).size(18.dp),
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(attachment.name, style = MaterialTheme.typography.bodyMedium)
            }
    }
    if (full) {
        Dialog(onDismissRequest = { full = false }, properties = DialogProperties(usePlatformDefaultWidth = false)) {
            Box(
                modifier = Modifier.fillMaxSize().background(Color.Black).clickable { full = false },
                contentAlignment = Alignment.Center,
            ) {
                AsyncImage(
                    model = File(attachment.path),
                    contentDescription = "첨부 사진 ${attachment.name}, 누르면 닫음",
                    modifier = Modifier.fillMaxSize(),
                    contentScale = ContentScale.Fit,
                )
            }
        }
    }
}

/** The text the task came from: folded until pressed, copied by a long press. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun SourceText(text: String) {
    val context = LocalContext.current
    val announcer = app().announcer
    var open by rememberSaveable { mutableStateOf(false) }
    Column {
        HorizontalDivider()
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .combinedClickable(
                    onClick = { open = !open },
                    onLongClick = {
                        val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                        clipboard.setPrimaryClip(ClipData.newPlainText("원문 텍스트", text))
                        announcer.say("원문 텍스트를 복사함")
                    },
                    onClickLabel = if (open) "접기" else "펼치기",
                    onLongClickLabel = "복사",
                )
                .padding(vertical = 12.dp),
        ) {
            Text(
                text = if (open) "원문 텍스트 ▲" else "원문 텍스트 ▼",
                style = MaterialTheme.typography.titleSmall,
            )
            if (open) {
                Text(text, modifier = Modifier.padding(top = 8.dp), style = MaterialTheme.typography.bodyMedium)
            }
        }
    }
}
