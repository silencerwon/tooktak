package io.github.silencerwon.tooktak

import android.app.Application
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.ProcessLifecycleOwner
import io.github.silencerwon.tooktak.core.Core
import io.github.silencerwon.tooktak.fill.Filling
import io.github.silencerwon.tooktak.fill.NanoFormFiller
import io.github.silencerwon.tooktak.fill.clearShared
import io.github.silencerwon.tooktak.sync.Auth
import io.github.silencerwon.tooktak.sync.SyncRunner
import io.github.silencerwon.tooktak.ui.common.Announcer
import java.io.File
import java.time.LocalDate
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.tooktak_mobile.Tooktak
import uniffi.tooktak_mobile.fillParse
import uniffi.tooktak_mobile.fillPrompt

/**
 * Holds what the app has one of: the store, the synchronization runner and the form filler.
 * There is no dependency-injection tool; screens take these from here.
 */
class TooktakApp : Application() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    @Volatile
    private var onScreen = false

    lateinit var core: Core
        private set
    lateinit var auth: Auth
        private set
    lateinit var runner: SyncRunner
        private set

    /** Short messages for whichever screen is showing. */
    val announcer = Announcer()

    val filler = NanoFormFiller()

    /** Fills the form with the model of this device. Another filler is swapped in here. */
    val filling: Filling by lazy {
        Filling(
            filler = filler,
            prompt = { text, hasImage -> fillPrompt(text, hasImage, LocalDate.now().toString()) },
            parse = { reply -> fillParse(reply, LocalDate.now().toString()) },
        )
    }

    /** Where pictures shared from other apps wait until the form is saved or closed. */
    val sharedDir: File
        get() = File(cacheDir, "shared")

    /** Runs work that has to finish after the screen that asked for it is gone. */
    fun background(block: suspend () -> Unit) {
        scope.launch { block() }
    }

    override fun onCreate() {
        super.onCreate()
        val store = File(filesDir, "store")
        val state = File(filesDir, "state")
        core = Core(Tooktak.open(store.path, state.path))
        auth = Auth(this)
        runner = SyncRunner(scope, core, auth, onScreen = { onScreen }, finished = core::refresh)

        // Copies of shared pictures that an earlier run left behind are cleared.
        val started = System.currentTimeMillis()
        background { withContext(Dispatchers.IO) { clearShared(sharedDir, started) } }

        // A change on this device is uploaded right away.
        scope.launch { core.edits.collect { runner.request() } }

        ProcessLifecycleOwner.get().lifecycle.addObserver(
            object : DefaultLifecycleObserver {
                override fun onStart(owner: LifecycleOwner) {
                    onScreen = true
                    runner.request()
                    scope.launch { filler.prepare() }
                }

                override fun onStop(owner: LifecycleOwner) {
                    // A synchronization that is running finishes; no new one starts.
                    onScreen = false
                }
            },
        )
    }
}
