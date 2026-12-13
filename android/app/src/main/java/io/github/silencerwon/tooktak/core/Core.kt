package io.github.silencerwon.tooktak.core

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.withContext
import io.github.silencerwon.tooktak.sync.SyncDoor
import uniffi.tooktak_mobile.SyncProgress
import uniffi.tooktak_mobile.SyncReport
import uniffi.tooktak_mobile.SyncStatus
import uniffi.tooktak_mobile.TaskDetail
import uniffi.tooktak_mobile.TaskInput
import uniffi.tooktak_mobile.TaskRow
import uniffi.tooktak_mobile.TaskStatus
import uniffi.tooktak_mobile.TooktakInterface

/** The name of the folder in the user's Drive. The Mac uses the same one. */
const val FOLDER_NAME = "Tooktak"

/**
 * The Rust door, called off the main thread. Every function of the door blocks, so nothing
 * else in the app calls it directly.
 */
class Core(
    private val door: TooktakInterface,
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : SyncDoor {
    private val _revision = MutableStateFlow(0L)

    /** Goes up whenever the store folder may have changed. Screens read again when it does. */
    val revision: StateFlow<Long> = _revision

    private val _edits = MutableSharedFlow<Unit>(extraBufferCapacity = 1)

    /** One value for every change this device made: the cue to synchronize. */
    val edits: SharedFlow<Unit> = _edits

    /** Tells the screens to read again, after a synchronization for example. */
    fun refresh() = _revision.update { it + 1 }

    private suspend fun <T> read(block: TooktakInterface.() -> T): T = withContext(io) { door.block() }

    private suspend fun <T> change(block: TooktakInterface.() -> T): T {
        val result = withContext(io) { door.block() }
        refresh()
        _edits.tryEmit(Unit)
        return result
    }

    suspend fun list(finished: Boolean): List<TaskRow> = read { list(finished) }

    suspend fun show(id: UInt): TaskDetail = read { show(id) }

    suspend fun trashed(): List<TaskRow> = read { trashed() }

    suspend fun status(): SyncStatus = read { status() }

    suspend fun add(input: TaskInput): TaskRow = change { add(input) }

    suspend fun edit(id: UInt, input: TaskInput): TaskRow = change { edit(id, input) }

    suspend fun setStatus(id: UInt, status: TaskStatus): TaskRow = change { setStatus(id, status) }

    suspend fun remove(id: UInt): TaskRow = change { remove(id) }

    suspend fun restore(id: UInt): TaskRow = change { restore(id) }

    override suspend fun connected(): Boolean = status().connected

    override suspend fun connect(token: String, progress: SyncProgress): SyncReport =
        read { connect(token, FOLDER_NAME, progress) }

    override suspend fun sync(token: String, progress: SyncProgress): SyncReport =
        read { sync(token, progress) }

    suspend fun disconnect() {
        read { disconnect() }
        refresh()
    }
}
