package io.github.silencerwon.tooktak

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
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
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import androidx.navigation.navArgument
import io.github.silencerwon.tooktak.ui.common.Announcements
import io.github.silencerwon.tooktak.ui.detail.DetailScreen
import io.github.silencerwon.tooktak.ui.form.FormRequest
import io.github.silencerwon.tooktak.ui.form.FormScreen
import io.github.silencerwon.tooktak.ui.list.ListScreen
import io.github.silencerwon.tooktak.ui.settings.SettingsScreen
import io.github.silencerwon.tooktak.ui.theme.TooktakTheme
import io.github.silencerwon.tooktak.ui.trash.TrashScreen

/** Keeps the messages above the list's + button. */
private val SNACKBAR_LIFT = 88.dp

/** The one activity: the screens and the way between them (contracts/screens.md). */
class MainActivity : ComponentActivity() {
    /** What another app shared. It is kept when the screen is turned (ShareViewModel). */
    private val shares: ShareViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        // A turned screen makes a new activity for the same intent: its sharing is already held.
        if (savedInstanceState == null || shares.isEmpty) shares.receive(intent)
        setContent {
            TooktakTheme {
                Surface(Modifier.fillMaxSize()) {
                    val shared = shares.share
                    Box(Modifier.fillMaxSize()) {
                        when {
                            shares.reading ->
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
        shares.receive(intent)
    }
}

/**
 * Leaves the screen of `entry`, once. A second press that arrives while the screen is
 * already leaving does nothing: it would take the list away too and leave nothing to show.
 */
private fun NavController.leave(entry: NavBackStackEntry) {
    if (currentBackStackEntry?.id == entry.id) popBackStack()
}

@Composable
private fun Screens() {
    val nav = rememberNavController()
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
            DetailScreen(id = id, onBack = { nav.leave(entry) }, onEdit = { nav.navigate("form/edit/$id") })
        }
        composable("form/new") { entry -> FormScreen(FormRequest.New, onClose = { nav.leave(entry) }) }
        composable("form/edit/{id}", arguments = listOf(navArgument("id") { type = NavType.LongType })) { entry ->
            val id = (entry.arguments?.getLong("id") ?: 0L).toUInt()
            FormScreen(FormRequest.Edit(id), onClose = { nav.leave(entry) })
        }
        composable("trash") { entry -> TrashScreen(onBack = { nav.leave(entry) }) }
        composable("settings") { entry -> SettingsScreen(onBack = { nav.leave(entry) }) }
    }
}
