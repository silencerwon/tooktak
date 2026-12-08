package io.github.silencerwon.tooktak

import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.lifecycleScope
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import androidx.navigation.navArgument
import io.github.silencerwon.tooktak.fill.copyShared
import io.github.silencerwon.tooktak.ui.common.Announcements
import io.github.silencerwon.tooktak.ui.detail.DetailScreen
import io.github.silencerwon.tooktak.ui.form.FormRequest
import io.github.silencerwon.tooktak.ui.form.FormScreen
import io.github.silencerwon.tooktak.ui.form.SharedInput
import io.github.silencerwon.tooktak.ui.list.ListScreen
import io.github.silencerwon.tooktak.ui.settings.SettingsScreen
import io.github.silencerwon.tooktak.ui.theme.TooktakTheme
import io.github.silencerwon.tooktak.ui.trash.TrashScreen
import kotlinx.coroutines.launch

/** Keeps the messages above the list's + button. */
private val SNACKBAR_LIFT = 88.dp

/** What another app shared, once its pictures are copied. `key` tells one sharing from the next. */
private data class Share(val input: SharedInput, val key: Long)

/** The one activity: the screens and the way between them (contracts/screens.md). */
class MainActivity : ComponentActivity() {
    /** True while a sharing is being read: the form opens when the pictures are copied. */
    private var reading by mutableStateOf(false)
    private var share by mutableStateOf<Share?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) receive(intent)
        setContent {
            TooktakTheme {
                Surface(Modifier.fillMaxSize()) {
                    val shared = share
                    Box(Modifier.fillMaxSize()) {
                        when {
                            reading ->
                                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                                    CircularProgressIndicator()
                                }
                            // Shared: only the form, then back to the app that shared.
                            shared != null ->
                                FormScreen(FormRequest.Shared(shared.input, shared.key), onClose = ::finish)
                            else -> Screens()
                        }
                        // One place for every screen: a message said while leaving a screen
                        // (deleting from the detail) still shows on the next one.
                        val snackbars = remember { SnackbarHostState() }
                        Announcements((application as TooktakApp).announcer, snackbars)
                        SnackbarHost(
                            snackbars,
                            Modifier.align(Alignment.BottomCenter)
                                .navigationBarsPadding()
                                .imePadding()
                                .padding(bottom = SNACKBAR_LIFT),
                        )
                    }
                }
            }
        }
    }

    /** A sharing that arrives while the activity is open replaces what is shown. */
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        receive(intent)
    }

    private fun receive(intent: Intent?) {
        val action = intent?.action
        if (action != Intent.ACTION_SEND && action != Intent.ACTION_SEND_MULTIPLE) return
        val text = intent.getStringExtra(Intent.EXTRA_TEXT).orEmpty()
        val uris = streams(intent)
        reading = true
        lifecycleScope.launch {
            val app = application as TooktakApp
            val images = copyShared(this@MainActivity, uris, app.sharedDir)
            val lost = uris.size - images.size
            if (lost > 0) app.announcer.say("사진 ${lost}장을 읽지 못함")
            share = Share(SharedInput(text, images), System.nanoTime())
            reading = false
        }
    }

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

@Composable
private fun Screens() {
    val nav = rememberNavController()
    val back: () -> Unit = { nav.popBackStack() }
    NavHost(navController = nav, startDestination = "list") {
        composable("list") {
            ListScreen(
                onOpen = { id -> nav.navigate("detail/$id") },
                onAdd = { nav.navigate("form/new") },
                onTrash = { nav.navigate("trash") },
                onSettings = { nav.navigate("settings") },
            )
        }
        composable("detail/{id}", arguments = listOf(navArgument("id") { type = NavType.LongType })) { entry ->
            val id = (entry.arguments?.getLong("id") ?: 0L).toUInt()
            DetailScreen(id = id, onBack = back, onEdit = { nav.navigate("form/edit/$id") })
        }
        composable("form/new") { FormScreen(FormRequest.New, onClose = back) }
        composable("form/edit/{id}", arguments = listOf(navArgument("id") { type = NavType.LongType })) { entry ->
            val id = (entry.arguments?.getLong("id") ?: 0L).toUInt()
            FormScreen(FormRequest.Edit(id), onClose = back)
        }
        composable("trash") { TrashScreen(onBack = back) }
        composable("settings") { SettingsScreen(onBack = back) }
    }
}
