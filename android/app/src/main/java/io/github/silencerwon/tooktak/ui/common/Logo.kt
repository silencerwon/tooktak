package io.github.silencerwon.tooktak.ui.common

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import io.github.silencerwon.tooktak.ui.theme.extra

// The logo on a square of 48 (assets/logo/tooktak.svg).
private val RING = Offset(31f, 30f)
private const val RING_RADIUS = 10f
private val TICK = listOf(Offset(26f, 30f), Offset(30f, 34f), Offset(36f, 26f))
private val BALL = Offset(17f, 13f)
private const val BALL_RADIUS = 3.6f
private const val LINE = 3.8f
private const val TAIL = 3f

// The way of the ball when it moves: from the lower left, over the top, into the circle.
private val FROM = Offset(6f, 34f)
private val OVER = Offset(18f, -7f)

/** The part of a flight the ball is in the air; the tick is drawn in the rest. */
private const val LANDS = 0.6f

private fun onWay(t: Float): Offset {
    val u = 1 - t
    return Offset(
        u * u * FROM.x + 2 * u * t * OVER.x + t * t * RING.x,
        u * u * FROM.y + 2 * u * t * OVER.y + t * t * RING.y,
    )
}

/** The tick, drawn as far as `part` (0 to 1) of its length. */
private fun DrawScope.tick(color: Color, part: Float, width: Float = LINE) {
    if (part <= 0f) return
    val first = (TICK[1] - TICK[0]).getDistance()
    val second = (TICK[2] - TICK[1]).getDistance()
    val drawn = part.coerceAtMost(1f) * (first + second)
    val path = Path().apply {
        moveTo(TICK[0].x, TICK[0].y)
        if (drawn <= first) {
            val end = TICK[0] + (TICK[1] - TICK[0]) * (drawn / first)
            lineTo(end.x, end.y)
        } else {
            lineTo(TICK[1].x, TICK[1].y)
            val end = TICK[1] + (TICK[2] - TICK[1]) * ((drawn - first) / second)
            lineTo(end.x, end.y)
        }
    }
    drawPath(path, color, style = Stroke(width, cap = StrokeCap.Round, join = StrokeJoin.Round))
}

/**
 * The logo: a ball thrown into the circle that gets ticked (design.md "로고와 아이콘").
 * `flight` is `null` for the logo as it stands. From 0 to 1 it moves: the ball flies into
 * the circle, then the tick is drawn. `rest` fades in the standing ball and its tail.
 */
@Composable
fun Logo(modifier: Modifier = Modifier, color: Color = MaterialTheme.extra.point, flight: Float? = null, rest: Float = 1f) {
    Canvas(modifier) {
        scale(size.minDimension / 48f, pivot = Offset.Zero) {
            drawCircle(color, RING_RADIUS, RING, style = Stroke(LINE))
            if (flight == null) {
                tick(color, 1f)
            } else if (flight < LANDS) {
                val t = flight / LANDS
                val trail = Path()
                val from = (t - 0.22f).coerceAtLeast(0f)
                for (step in 0..8) {
                    val at = onWay(from + (t - from) * step / 8f)
                    if (step == 0) trail.moveTo(at.x, at.y) else trail.lineTo(at.x, at.y)
                }
                drawPath(trail, color.copy(alpha = 0.5f), style = Stroke(TAIL, cap = StrokeCap.Round))
                drawCircle(color, BALL_RADIUS, onWay(t))
            } else {
                tick(color, (flight - LANDS) / (1 - LANDS))
            }
            val standing = if (flight == null) 1f else rest
            if (standing > 0f) {
                val tail = Path().apply {
                    moveTo(7f, 33f)
                    quadraticTo(7f, 23f, 11f, 18f)
                }
                val faded = color.copy(alpha = color.alpha * standing)
                drawPath(tail, faded, style = Stroke(TAIL, cap = StrokeCap.Round))
                drawCircle(faded, BALL_RADIUS, BALL)
            }
        }
    }
}

/**
 * The logo moving once: the ball flies in and the tick is drawn, then `onEnd` runs. With
 * `settle` the standing ball fades back in, so what stays is the logo. The system's
 * setting that removes animations makes this instant.
 */
@Composable
fun ThrownLogo(
    modifier: Modifier = Modifier,
    color: Color = MaterialTheme.extra.point,
    millis: Int = 500,
    settle: Boolean = false,
    onEnd: () -> Unit = {},
) {
    val flight = remember { Animatable(0f) }
    val rest = remember { Animatable(0f) }
    LaunchedEffect(Unit) {
        flight.animateTo(1f, tween(millis, easing = LinearEasing))
        if (settle) rest.animateTo(1f, tween(300))
        onEnd()
    }
    Logo(modifier, color, flight = flight.value, rest = rest.value)
}

/**
 * The circle of a task: empty while it is open, filled and ticked when it is finished
 * (the circle of the logo). Pressing fills it at once and shakes the phone briefly;
 * `onToggle` is called at the press, not after the filling.
 */
@Composable
fun TickCircle(done: Boolean, onToggle: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true) {
    // What is shown follows the press, before the store has answered.
    var shown by remember(done) { mutableStateOf(done) }
    val filled by animateFloatAsState(if (shown) 1f else 0f, tween(250), label = "tick")
    val haptic = LocalHapticFeedback.current
    val point = MaterialTheme.extra.point
    val onPoint = MaterialTheme.extra.onPoint
    val rim = MaterialTheme.extra.rim
    Box(
        modifier = modifier
            .size(48.dp)
            .toggleable(
                value = shown,
                enabled = enabled,
                interactionSource = remember { MutableInteractionSource() },
                indication = ripple(bounded = false, radius = 20.dp),
                role = Role.Checkbox,
                onValueChange = { now ->
                    shown = now
                    if (now) haptic.performHapticFeedback(HapticFeedbackType.Confirm)
                    onToggle()
                },
            ),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.size(22.dp)) {
            val radius = size.minDimension / 2
            val line = 1.6.dp.toPx()
            drawCircle(rim, radius - line / 2, style = Stroke(line))
            if (filled > 0f) {
                drawCircle(point, radius * filled)
                // The tick of the logo, moved to the middle of this circle.
                val unit = size.minDimension / (RING_RADIUS * 2)
                scale(unit, pivot = Offset.Zero) {
                    drawContext.transform.translate(RING_RADIUS - RING.x, RING_RADIUS - RING.y)
                    tick(onPoint, ((filled - 0.3f) / 0.7f).coerceAtLeast(0f), width = 2.6f)
                    drawContext.transform.translate(RING.x - RING_RADIUS, RING.y - RING_RADIUS)
                }
            }
        }
    }
}
