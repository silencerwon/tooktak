package io.github.silencerwon.tooktak.ui.common

import android.provider.Settings
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext

/**
 * True when the system's setting removes animations. Compose then ends its animations at
 * once by itself; this is for what waits on a clock instead (design.md "움직임").
 */
@Composable
fun motionOff(): Boolean {
    val context = LocalContext.current
    return remember {
        Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
    }
}
