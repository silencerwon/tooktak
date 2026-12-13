package io.github.silencerwon.tooktak.sync

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import uniffi.tooktak_mobile.MobileException
import uniffi.tooktak_mobile.SyncProgress
import uniffi.tooktak_mobile.SyncReport

/** What the runner needs from the store. `Core` is the real one. */
interface SyncDoor {
    suspend fun connected(): Boolean

    suspend fun connect(token: String, progress: SyncProgress): SyncReport

    suspend fun sync(token: String, progress: SyncProgress): SyncReport
}

sealed interface RunState {
    data object Idle : RunState

    /** Actions done, and actions in all. Both are 0 until the plan is known. */
    data class Running(val done: Int, val total: Int) : RunState
}

/** How one synchronization ended. */
sealed interface SyncEnd {
    data class Ok(val report: SyncReport) : SyncEnd

    /** `signIn` is true when the user has to sign in again. */
    data class Failed(val message: String, val signIn: Boolean) : SyncEnd
}

/**
 * The one place synchronizations start (research.md R5). One runs at a time; requests that
 * arrive meanwhile become a single run afterwards. Nothing starts while the app is not on
 * screen or the store is not connected.
 *
 * `scope` runs on the main thread, so the two flags need no lock.
 */
class SyncRunner(
    private val scope: CoroutineScope,
    private val door: SyncDoor,
    private val tokens: TokenSource,
    private val onScreen: () -> Boolean,
    private val finished: () -> Unit = {},
) {
    private val _state = MutableStateFlow<RunState>(RunState.Idle)
    val state: StateFlow<RunState> = _state

    private val _ends = MutableSharedFlow<SyncEnd>(extraBufferCapacity = 16)

    /** One value each time a synchronization ends. */
    val ends: SharedFlow<SyncEnd> = _ends

    private val _last = MutableStateFlow<SyncEnd?>(null)

    /** How the last synchronization of this process ended. */
    val last: StateFlow<SyncEnd?> = _last

    private var running = false
    private var again = false

    /** A token of the consent screen that arrived while a synchronization was running. */
    private var waiting: String? = null

    /** Asks for a synchronization: on coming to the screen, after a change, on pulling the list. */
    fun request() = start(null)

    /** Connects with a token the consent screen just gave, then synchronizes for the first time. */
    fun connect(token: String) = start(token)

    private fun start(fresh: String?) {
        if (!onScreen()) return
        // The token is kept for the next run: without it the store would stay unconnected.
        if (fresh != null) waiting = fresh
        if (running) {
            again = true
            return
        }
        running = true
        scope.launch {
            try {
                do {
                    again = false
                    val token = waiting
                    waiting = null
                    once(token)
                } while ((again || waiting != null) && onScreen())
            } finally {
                running = false
                again = false
                waiting = null
                _state.value = RunState.Idle
            }
        }
    }

    private suspend fun once(fresh: String?) {
        if (fresh == null && !door.connected()) return
        _state.value = RunState.Running(0, 0)
        val end = try {
            SyncEnd.Ok(attempt(fresh))
        } catch (error: CancellationException) {
            throw error
        } catch (error: MobileException.Auth) {
            SyncEnd.Failed(error.text, signIn = true)
        } catch (error: MobileException) {
            SyncEnd.Failed(error.textOf(), signIn = false)
        } catch (error: Exception) {
            SyncEnd.Failed(error.message ?: "동기화하지 못함", signIn = false)
        }
        _state.value = RunState.Idle
        _last.value = end
        finished()
        _ends.emit(end)
    }

    private val progress = object : SyncProgress {
        override fun onProgress(done: UInt, total: UInt) {
            _state.value = RunState.Running(done.toInt(), total.toInt())
        }
    }

    private suspend fun run(token: String, connecting: Boolean): SyncReport =
        if (connecting) door.connect(token, progress) else door.sync(token, progress)

    /** A token Google refuses is forgotten and asked for once more before giving up. */
    private suspend fun attempt(fresh: String?): SyncReport {
        val first = fresh ?: silentToken()
        return try {
            run(first, connecting = fresh != null)
        } catch (error: MobileException.Auth) {
            tokens.invalidate(first)
            run(silentToken(), connecting = fresh != null)
        }
    }

    /** A token without a screen. Needing the consent screen here means signing in again. */
    private suspend fun silentToken(): String =
        when (val result = tokens.token()) {
            is TokenResult.Token -> result.value
            is TokenResult.NeedsConsent -> throw MobileException.Auth("Google 로그인이 필요함")
            is TokenResult.Failed -> throw MobileException.Offline(result.message)
        }
}

/** The sentence of a failure, whatever its kind. */
fun MobileException.textOf(): String =
    when (this) {
        is MobileException.Invalid -> text
        is MobileException.NotFound -> text
        is MobileException.Offline -> text
        is MobileException.Auth -> text
        is MobileException.Remote -> text
        is MobileException.Io -> text
    }
