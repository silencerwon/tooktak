package io.github.silencerwon.tooktak.ui.common

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import io.github.silencerwon.tooktak.TooktakApp
import io.github.silencerwon.tooktak.sync.TokenResult
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.launch

@Composable
fun app(): TooktakApp = LocalContext.current.applicationContext as TooktakApp

/** A short message at the bottom of the screen, with a way back when there is one. */
class Notice(val message: String, val undo: (suspend () -> Unit)? = null)

/** Carries messages from where something happened to the screen that is showing. */
class Announcer {
    private val _notices = MutableSharedFlow<Notice>(extraBufferCapacity = 8)
    val notices: SharedFlow<Notice> = _notices

    fun say(message: String, undo: (suspend () -> Unit)? = null) {
        _notices.tryEmit(Notice(message, undo))
    }
}

/** How long "되돌리기" stays (contracts/screens.md). */
private const val UNDO_MS = 5_000L

/** Shows the messages one after another. One with "되돌리기" stays for five seconds. */
@Composable
fun Announcements(announcer: Announcer, host: SnackbarHostState) {
    LaunchedEffect(announcer, host) {
        announcer.notices.collect { notice ->
            val undo = notice.undo
            if (undo == null) {
                host.showSnackbar(notice.message, duration = SnackbarDuration.Short)
                return@collect
            }
            coroutineScope {
                val timer = launch {
                    delay(UNDO_MS)
                    host.currentSnackbarData?.dismiss()
                }
                val result = host.showSnackbar(
                    message = notice.message,
                    actionLabel = "되돌리기",
                    duration = SnackbarDuration.Indefinite,
                )
                timer.cancel()
                if (result == SnackbarResult.ActionPerformed) undo()
            }
        }
    }
}

/**
 * The flow of connecting (contracts/screens.md "연결의 흐름"): ask for a token, show Google's
 * screen when it is needed, then connect and synchronize. Also used to sign in again.
 */
@Composable
fun rememberConnect(): () -> Unit {
    val app = app()
    val scope = rememberCoroutineScope()
    fun use(result: TokenResult, launch: (TokenResult.NeedsConsent) -> Unit) {
        when (result) {
            is TokenResult.Token -> app.runner.connect(result.value)
            is TokenResult.NeedsConsent -> launch(result)
            is TokenResult.Failed -> app.announcer.say(result.message)
        }
    }
    val consent = rememberLauncherForActivityResult(
        ActivityResultContracts.StartIntentSenderForResult(),
    ) { result ->
        // Closing or refusing the screen leaves the store unconnected.
        use(app.auth.fromConsent(result.data)) { app.announcer.say("연결하지 않음") }
    }
    return {
        scope.launch {
            use(app.auth.token()) { needed ->
                consent.launch(IntentSenderRequest.Builder(needed.intent.intentSender).build())
            }
        }
    }
}
