package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

/**
 * Translucent 1P/2P/3P Perspective & 30-degree Isometric overlay with draggable
 * vanishing point handles (normalized 0..1 coordinates).
 */
@Composable
internal fun PaintPerspectiveOverlay(
    mode: String,
    assistEnabled: Boolean,
    vp1: Pair<Float, Float>,
    vp2: Pair<Float, Float>,
    vp3: Pair<Float, Float>,
    onMoveVp: (Int, Float, Float) -> Unit,
    modifier: Modifier = Modifier
) {
    if (mode == "off") return
    val vpCount = when (mode) {
        "1pt" -> 1
        "2pt" -> 2
        "3pt" -> 3
        else -> 0
    }
    val vps = listOf(vp1, vp2, vp3).take(vpCount)

    val dragMod = if (vpCount > 0) {
        Modifier.pointerInput(mode, vp1, vp2, vp3) {
            var activeIdx = -1
            detectDragGestures(
                onDragStart = { pos ->
                    val w = size.width.toFloat().coerceAtLeast(1f)
                    val h = size.height.toFloat().coerceAtLeast(1f)
                    activeIdx = vps.indexOfFirst { (nx, ny) ->
                        hypot((nx * w - pos.x).toDouble(), (ny * h - pos.y).toDouble()) < 44.0
                    }
                },
                onDragEnd = { activeIdx = -1 },
                onDragCancel = { activeIdx = -1 },
                onDrag = { change, _ ->
                    if (activeIdx >= 0) {
                        change.consume()
                        val nx = (change.position.x / size.width.toFloat().coerceAtLeast(1f)).coerceIn(0.02f, 0.98f)
                        val ny = (change.position.y / size.height.toFloat().coerceAtLeast(1f)).coerceIn(0.02f, 0.98f)
                        onMoveVp(activeIdx, nx, ny)
                    }
                }
            )
        }
    } else {
        Modifier
    }

    Canvas(modifier = modifier.fillMaxSize().then(dragMod)) {
        val lineColor = if (assistEnabled) Color(0x6638BDF8) else Color(0x44CBD5E1)
        val horizonColor = Color(0x66F59E0B)
        if (mode == "iso") {
            drawIsometricGrid(lineColor)
        } else {
            val pts = vps.map { (nx, ny) -> Offset(nx * size.width, ny * size.height) }
            if (pts.size >= 2) {
                drawLine(
                    color = horizonColor,
                    start = Offset(0f, pts[0].y),
                    end = Offset(size.width, pts[1].y),
                    strokeWidth = 1.5f,
                    pathEffect = PathEffect.dashPathEffect(floatArrayOf(10f, 8f))
                )
            } else if (pts.size == 1) {
                drawLine(
                    color = horizonColor,
                    start = Offset(0f, pts[0].y),
                    end = Offset(size.width, pts[0].y),
                    strokeWidth = 1.5f,
                    pathEffect = PathEffect.dashPathEffect(floatArrayOf(10f, 8f))
                )
            }
            val diag = hypot(size.width.toDouble(), size.height.toDouble()).toFloat()
            pts.forEach { vp ->
                for (i in 0 until 12) {
                    val angle = (i * 30.0) * Math.PI / 180.0
                    val end = Offset(vp.x + cos(angle).toFloat() * diag, vp.y + sin(angle).toFloat() * diag)
                    drawLine(color = lineColor, start = vp, end = end, strokeWidth = 1.1f)
                }
                drawCircle(color = Color(0xCC0F172A), radius = 13f, center = vp)
                drawCircle(color = Color(0xFF38BDF8), radius = 13f, center = vp, style = Stroke(width = 2.2f))
                drawCircle(color = Color.White, radius = 3.5f, center = vp)
            }
        }
    }
}

private fun DrawScope.drawIsometricGrid(color: Color) {
    val step = 72f
    val diag = hypot(size.width.toDouble(), size.height.toDouble()).toFloat()
    val cos30 = 0.8660254f
    val sin30 = 0.5f
    var x = -size.height
    while (x < size.width + size.height) {
        drawLine(color, Offset(x, 0f), Offset(x, size.height), strokeWidth = 1f)
        drawLine(color, Offset(x, 0f), Offset(x + diag * cos30, diag * sin30), strokeWidth = 1f)
        drawLine(color, Offset(x, size.height), Offset(x + diag * cos30, size.height - diag * sin30), strokeWidth = 1f)
        x += step
    }
}
