package io.github.silencerwon.tooktak.ui.trash

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import io.github.silencerwon.tooktak.core.Core
import io.github.silencerwon.tooktak.sync.textOf
import io.github.silencerwon.tooktak.ui.common.Announcer
import io.github.silencerwon.tooktak.ui.common.app
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import uniffi.tooktak_mobile.MobileException
import uniffi.tooktak_mobile.TaskRow

class TrashViewModel(private val core: Core, private val announcer: Announcer) : ViewModel() {
    private val _rows = MutableStateFlow<List<TaskRow>?>(null)

    /** `null` until the trash has been read. */
    val rows: StateFlow<List<TaskRow>?> = _rows

    init {
        viewModelScope.launch {
            core.revision.collect {
                try {
                    _rows.value = core.trashed()
                } catch (error: MobileException) {
                    announcer.say(error.textOf())
                }
            }
        }
    }

    fun restore(row: TaskRow, done: () -> Unit) {
        viewModelScope.launch {
            try {
                core.restore(row.id)
                announcer.say("되살림: ${row.title}")
                done()
            } catch (error: MobileException) {
                announcer.say(error.textOf())
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TrashScreen(onBack: () -> Unit) {
    val app = app()
    val model: TrashViewModel = viewModel { TrashViewModel(app.core, app.announcer) }
    val rows by model.rows.collectAsStateWithLifecycle()
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("휴지통") },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "뒤로")
                    }
                },
            )
        },
    ) { padding ->
        Column(Modifier.padding(padding).fillMaxSize()) {
            Text(
                text = "영구 삭제는 Mac에서 함",
                modifier = Modifier.fillMaxWidth().padding(16.dp),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            val list = rows
            if (list != null && list.isEmpty()) {
                Text("휴지통이 비어 있음", modifier = Modifier.padding(16.dp), style = MaterialTheme.typography.bodyLarge)
            }
            LazyColumn(Modifier.fillMaxSize()) {
                items(list.orEmpty(), key = { it.id.toLong() }) { row ->
                    Row(
                        modifier = Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(start = 16.dp, end = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(1f)) {
                            Text(row.title, style = MaterialTheme.typography.bodyLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
                            Text(
                                text = "#${row.id}",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        TextButton(onClick = { model.restore(row, onBack) }) { Text("되살리기") }
                    }
                }
            }
        }
    }
}
