package io.github.silencerwon.tooktak

import android.app.Application
import android.content.Intent
import android.net.Uri
import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import io.github.silencerwon.tooktak.fill.copyShared
import io.github.silencerwon.tooktak.fill.picturesOf
import io.github.silencerwon.tooktak.ui.form.SharedInput
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** What another app shared, once its pictures are copied. `key` tells one sharing from the next. */
data class Share(val input: SharedInput, val key: Long)

/**
 * Holds what another app shared. It outlives the activity when the screen is turned or
 * folded, so the form that was opened by sharing stays as it was.
 */
class ShareViewModel(application: Application) : AndroidViewModel(application) {
    /** True while a sharing is being read: the form opens when the pictures are copied. */
    var reading by mutableStateOf(false)
        private set

    var share by mutableStateOf<Share?>(null)
        private set

    private var job: Job? = null

    /** True when no sharing was taken yet: the intent of a new activity is then read. */
    val isEmpty: Boolean
        get() = share == null && !reading

    /** Takes a sharing. One that arrives while another is shown replaces it. */
    fun receive(intent: Intent?) {
        val action = intent?.action
        if (action != Intent.ACTION_SEND && action != Intent.ACTION_SEND_MULTIPLE) return
        val text = intent.getStringExtra(Intent.EXTRA_TEXT).orEmpty()
        val uris = streams(intent)
        val type = intent.type
        reading = true
        job?.cancel()
        // The copies of the sharing this one replaces are not needed any more.
        val replaced = share?.input?.images.orEmpty()
        job = viewModelScope.launch {
            val app = getApplication<TooktakApp>()
            discard(replaced)
            // Only pictures are kept as attachments (FR-031): another file is left out.
            val pictures = picturesOf(app, uris, type)
            val others = uris.size - pictures.size
            if (others > 0) app.announcer.say("사진이 아닌 파일 ${others}개는 첨부하지 않음")
            val images = copyShared(app, pictures, app.sharedDir)
            val lost = pictures.size - images.size
            if (lost > 0) app.announcer.say("사진 ${lost}장을 읽지 못함")
            share = Share(SharedInput(text, images), System.nanoTime())
            reading = false
        }
    }

    /** The activity is closed for good: what was not saved is not kept. */
    override fun onCleared() {
        val left = share?.input?.images.orEmpty()
        if (left.isNotEmpty()) getApplication<TooktakApp>().background { discard(left) }
    }

    private suspend fun discard(paths: List<String>) =
        withContext(Dispatchers.IO) { paths.forEach { File(it).delete() } }

    private fun streams(intent: Intent): List<Uri> =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            if (intent.action == Intent.ACTION_SEND_MULTIPLE) {
                intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java).orEmpty()
            } else {
                listOfNotNull(intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java))
            }
        } else {
            @Suppress("DEPRECATION")
            if (intent.action == Intent.ACTION_SEND_MULTIPLE) {
                intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM).orEmpty()
            } else {
                listOfNotNull(intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM))
            }
        }
}
