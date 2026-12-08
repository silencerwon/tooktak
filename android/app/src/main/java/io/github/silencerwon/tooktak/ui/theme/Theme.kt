package io.github.silencerwon.tooktak.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

private fun Long.color(): Color = Color(0xFF000000 or this)

/** What Material has no name for: the point colour as a fill, and the rim of a circle. */
data class Extra(val point: Color, val onPoint: Color, val rim: Color)

private val LocalExtra = staticCompositionLocalOf {
    Extra(Palette.Light.point.color(), Palette.Light.onPoint.color(), Palette.Light.rim.color())
}

val MaterialTheme.extra: Extra
    @Composable @ReadOnlyComposable get() = LocalExtra.current

/**
 * The palette under Material's names. `primary` is the point colour for text, so buttons
 * made of text and the focus of a field read well; fills take `extra.point`.
 */
private fun Palette.scheme(dark: Boolean): ColorScheme {
    val base = if (dark) darkColorScheme() else lightColorScheme()
    return base.copy(
        primary = pointText.color(),
        onPrimary = (if (dark) onPoint else 0xFFFFFF).color(),
        primaryContainer = pointWash.color(),
        onPrimaryContainer = onPointWash.color(),
        inversePrimary = (if (dark) Palette.Light.pointText else Palette.Dark.pointText).color(),
        secondary = faint.color(),
        onSecondary = ground.color(),
        secondaryContainer = dent.color(),
        onSecondaryContainer = text.color(),
        tertiary = pointText.color(),
        onTertiary = (if (dark) onPoint else 0xFFFFFF).color(),
        tertiaryContainer = pointWash.color(),
        onTertiaryContainer = onPointWash.color(),
        background = ground.color(),
        onBackground = text.color(),
        surface = ground.color(),
        onSurface = text.color(),
        surfaceVariant = dent.color(),
        onSurfaceVariant = faint.color(),
        // No tint over raised things: the greys stay grey.
        surfaceTint = Color.Transparent,
        inverseSurface = (if (dark) Palette.Light.plane else Palette.Dark.dent).color(),
        inverseOnSurface = (if (dark) Palette.Light.text else Palette.Dark.text).color(),
        error = late.color(),
        onError = onLate.color(),
        errorContainer = lateWash.color(),
        onErrorContainer = onLateWash.color(),
        outline = rim.color(),
        outlineVariant = line.color(),
        surfaceBright = plane.color(),
        surfaceDim = ground.color(),
        surfaceContainerLowest = plane.color(),
        surfaceContainerLow = plane.color(),
        surfaceContainer = plane.color(),
        surfaceContainerHigh = plane.color(),
        surfaceContainerHighest = dent.color(),
    )
}

private val Corners = Shapes(
    extraSmall = RoundedCornerShape(12.dp),
    small = RoundedCornerShape(12.dp),
    medium = RoundedCornerShape(12.dp),
    large = RoundedCornerShape(16.dp),
    extraLarge = RoundedCornerShape(20.dp),
)

/**
 * Material 3 in the app's own colours, light or dark as the system says. The colours of
 * the phone's wallpaper are not used (design.md "색").
 */
@Composable
fun TooktakTheme(content: @Composable () -> Unit) {
    val dark = isSystemInDarkTheme()
    val palette = if (dark) Palette.Dark else Palette.Light
    val extra = Extra(palette.point.color(), palette.onPoint.color(), palette.rim.color())
    CompositionLocalProvider(LocalExtra provides extra) {
        MaterialTheme(colorScheme = palette.scheme(dark), shapes = Corners, content = content)
    }
}
