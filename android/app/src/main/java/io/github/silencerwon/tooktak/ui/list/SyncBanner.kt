package io.github.silencerwon.tooktak.ui.list

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

/** The strip above the list: not connected, failed, or signing in again is needed. */
@Composable
fun SyncBanner(banner: Banner, onConnect: () -> Unit, onRetry: () -> Unit) {
    val (message, action, onAction) = when (banner) {
        Banner.NotConnected -> Triple("Google Drive에 연결하지 않음", "연결", onConnect)
        Banner.SignInAgain -> Triple("다시 로그인이 필요함", "다시 로그인", onConnect)
        is Banner.Failed -> Triple("동기화하지 못함: ${banner.message}", "다시 시도", onRetry)
    }
    val failed = banner !is Banner.NotConnected
    Surface(
        color = if (failed) MaterialTheme.colorScheme.errorContainer else MaterialTheme.colorScheme.surfaceContainer,
        contentColor = if (failed) MaterialTheme.colorScheme.onErrorContainer else MaterialTheme.colorScheme.onSurface,
    ) {
        Column {
            Row(
                modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = message,
                    modifier = Modifier.weight(1f).padding(vertical = 8.dp),
                    style = MaterialTheme.typography.bodyMedium,
                    maxLines = 3,
                    overflow = TextOverflow.Ellipsis,
                )
                TextButton(
                    onClick = onAction,
                    colors = ButtonDefaults.textButtonColors(
                        contentColor = if (failed) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.primary,
                    ),
                ) { Text(action) }
            }
            if (!failed) HorizontalDivider()
        }
    }
}
