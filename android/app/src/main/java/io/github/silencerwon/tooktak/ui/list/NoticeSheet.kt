package io.github.silencerwon.tooktak.ui.list

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

/** What reconciliation did during the last synchronization (FR-017). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NoticeSheet(notices: List<String>, onClose: () -> Unit) {
    ModalBottomSheet(onDismissRequest = onClose) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 24.dp).padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text("동기화하면서 정리한 내용", style = MaterialTheme.typography.titleMedium)
            notices.forEach { Text(it, style = MaterialTheme.typography.bodyMedium) }
            TextButton(onClick = onClose, modifier = Modifier.align(Alignment.End)) { Text("확인") }
        }
    }
}
