package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.StudioDesignTokens
import com.kastamonushop.app.StudioSessionState
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt

@Composable
internal fun BoxScope.PaintPhase4CanvasOverlay(
    state: EditorUiState,
    s: StudioSessionState
) {
    val p4 = s.paintPhase4
    val activeColor = parseOverlayHexColor(state.colorHex, StudioDesignTokens.Accent)
    val cameraTick = s.cameraTick
    when (state.activeTool) {
        ActiveTool.SHAPE_DRAW -> {
            if (s.retouchTrailPoints.size >= 2) {
                ShapeDragOverlay(
                    a = s.retouchTrailPoints.first(),
                    b = s.retouchTrailPoints.last(),
                    p4 = p4,
                    activeColor = activeColor,
                    s = s
                )
            }
        }
        ActiveTool.SPLINE_CURVE -> {
            if (p4.splinePoints.isNotEmpty()) {
                SplineControlOverlay(
                    docPoints = p4.splinePoints,
                    closed = p4.splineClosed,
                    cameraTick = cameraTick,
                    s = s
                )
            }
        }
        ActiveTool.GRADIENT_DRAW -> {
            if (s.retouchTrailPoints.size >= 2) {
                GradientDragOverlay(
                    a = s.retouchTrailPoints.first(),
                    b = s.retouchTrailPoints.last(),
                    startColor = activeColor,
                    endColor = parseOverlayHexColor(p4.gradientEndHex, Color.White)
                )
            }
        }
        ActiveTool.LASSO_FILL -> {
            if (s.retouchTrailPoints.size >= 2) {
                LassoFillDragOverlay(
                    points = s.retouchTrailPoints,
                    activeColor = activeColor
                )
            }
        }
        else -> Unit
    }
}

@Composable
private fun ShapeDragOverlay(
    a: Offset,
    b: Offset,
    p4: PaintPhase4State,
    activeColor: Color,
    s: StudioSessionState
) {
    val zoom = (s.canvasViewRef?.getCurrentZoom() ?: 1f).coerceAtLeast(0.05f)
    val strokePx = (p4.shapeStrokeWidthPx * zoom).coerceIn(2.2f, 24f)
    val (docW, docH) = computeDocSpan(a, b, s)

    Canvas(modifier = Modifier.fillMaxSize()) {
        val (pts, isClosed) = buildShapePreviewPoints(
            kind = p4.shapeKind,
            a = a,
            b = b,
            sides = p4.shapeSides,
            innerRatio = p4.shapeInnerRatio,
            strokeW = strokePx
        )
        if (pts.size < 2) return@Canvas
        val path = Path().apply {
            moveTo(pts[0].x, pts[0].y)
            for (i in 1 until pts.size) {
                lineTo(pts[i].x, pts[i].y)
            }
            if (isClosed) close()
        }
        if (p4.shapeFillEnabled && isClosed) {
            drawPath(path = path, color = activeColor.copy(alpha = 0.28f))
        }
        if (p4.shapeStrokeEnabled || !isClosed) {
            drawPath(
                path = path,
                color = Color.Black.copy(alpha = 0.55f),
                style = Stroke(width = strokePx + 3f, cap = StrokeCap.Round, join = StrokeJoin.Round)
            )
            drawPath(
                path = path,
                color = StudioDesignTokens.Accent,
                style = Stroke(width = strokePx, cap = StrokeCap.Round, join = StrokeJoin.Round)
            )
        }
        drawCornerHandle(a)
        drawCornerHandle(b)
    }

    Text(
        text = "$docW × $docH px",
        color = Color.White,
        fontSize = 10.5.sp,
        modifier = Modifier
            .offset {
                IntOffset(
                    x = (max(a.x, b.x) + 10f).roundToInt(),
                    y = (max(a.y, b.y) + 10f).roundToInt()
                )
            }
            .background(Color(0xD911141B), RoundedCornerShape(6.dp))
            .border(1.dp, StudioDesignTokens.Accent.copy(alpha = 0.65f), RoundedCornerShape(6.dp))
            .padding(horizontal = 7.dp, vertical = 3.dp)
    )
}

@Composable
private fun SplineControlOverlay(
    docPoints: List<Pair<Float, Float>>,
    closed: Boolean,
    cameraTick: Long,
    s: StudioSessionState
) {
    Canvas(modifier = Modifier.fillMaxSize()) {
        val tickRead = cameraTick
        if (tickRead < 0L) return@Canvas
        val cv = s.canvasViewRef ?: return@Canvas
        val screenPts = docPoints.map { (dx, dy) ->
            val (sx, sy) = cv.docToScreen(dx, dy)
            Offset(sx, sy)
        }
        if (screenPts.size >= 2) {
            val curvePts = samplePreviewCatmullRom(screenPts, closed)
            if (curvePts.size >= 2) {
                val path = Path().apply {
                    moveTo(curvePts[0].x, curvePts[0].y)
                    for (i in 1 until curvePts.size) {
                        lineTo(curvePts[i].x, curvePts[i].y)
                    }
                    if (closed) close()
                }
                drawPath(
                    path = path,
                    color = Color.Black.copy(alpha = 0.5f),
                    style = Stroke(width = 5.5f, cap = StrokeCap.Round, join = StrokeJoin.Round)
                )
                drawPath(
                    path = path,
                    color = StudioDesignTokens.Accent,
                    style = Stroke(width = 2.8f, cap = StrokeCap.Round, join = StrokeJoin.Round)
                )
            }
        }
        screenPts.forEachIndexed { idx, pt ->
            val isStart = idx == 0
            drawCircle(color = Color(0xD90E1117), radius = if (isStart) 11f else 8.5f, center = pt)
            drawCircle(
                color = if (isStart) StudioDesignTokens.Accent else Color.White,
                radius = if (isStart) 7.5f else 5.5f,
                center = pt
            )
            if (isStart) {
                drawCircle(color = Color(0xFF0E1117), radius = 2.6f, center = pt)
            }
        }
    }
}

@Composable
private fun GradientDragOverlay(
    a: Offset,
    b: Offset,
    startColor: Color,
    endColor: Color
) {
    Canvas(modifier = Modifier.fillMaxSize()) {
        val dash = PathEffect.dashPathEffect(floatArrayOf(12f, 8f), 0f)
        drawLine(Color.Black.copy(alpha = 0.6f), a, b, strokeWidth = 5f)
        drawLine(Color.White, a, b, strokeWidth = 2.4f, pathEffect = dash)
        val dx = b.x - a.x
        val dy = b.y - a.y
        val len = hypot(dx.toDouble(), dy.toDouble()).toFloat()
        if (len > 14f) {
            val ux = dx / len
            val uy = dy / len
            val head = 16f
            val wing = 9f
            val bx = b.x - ux * head
            val by = b.y - uy * head
            val px = -uy * wing
            val py = ux * wing
            drawLine(Color.White, b, Offset(bx + px, by + py), strokeWidth = 2.6f, cap = StrokeCap.Round)
            drawLine(Color.White, b, Offset(bx - px, by - py), strokeWidth = 2.6f, cap = StrokeCap.Round)
        }
        drawCircle(Color.Black.copy(alpha = 0.7f), radius = 12f, center = a)
        drawCircle(startColor, radius = 8.5f, center = a)
        drawCircle(Color.White, radius = 10f, center = a, style = Stroke(width = 2f))
        drawCircle(Color.Black.copy(alpha = 0.7f), radius = 12f, center = b)
        drawCircle(endColor, radius = 8.5f, center = b)
        drawCircle(StudioDesignTokens.Accent, radius = 10f, center = b, style = Stroke(width = 2f))
    }
}

@Composable
private fun LassoFillDragOverlay(
    points: List<Offset>,
    activeColor: Color
) {
    Canvas(modifier = Modifier.fillMaxSize()) {
        val path = Path().apply {
            moveTo(points[0].x, points[0].y)
            for (i in 1 until points.size) {
                lineTo(points[i].x, points[i].y)
            }
            close()
        }
        val dash = PathEffect.dashPathEffect(floatArrayOf(10f, 7f), 0f)
        drawPath(path = path, color = activeColor.copy(alpha = 0.25f))
        drawPath(
            path = path,
            color = Color.Black.copy(alpha = 0.55f),
            style = Stroke(width = 3.8f, cap = StrokeCap.Round, join = StrokeJoin.Round)
        )
        drawPath(
            path = path,
            color = StudioDesignTokens.Accent,
            style = Stroke(width = 2.2f, cap = StrokeCap.Round, join = StrokeJoin.Round, pathEffect = dash)
        )
    }
}

private fun DrawScope.drawCornerHandle(pt: Offset) {
    drawCircle(color = Color(0xD90E1117), radius = 7.5f, center = pt)
    drawCircle(color = Color.White, radius = 4.5f, center = pt)
}

private fun computeDocSpan(a: Offset, b: Offset, s: StudioSessionState): Pair<Int, Int> {
    val cv = s.canvasViewRef
    if (cv != null) {
        val (ax, ay) = cv.screenToDoc(a.x, a.y)
        val (bx, by) = cv.screenToDoc(b.x, b.y)
        return abs(bx - ax).roundToInt() to abs(by - ay).roundToInt()
    }
    return abs(b.x - a.x).roundToInt() to abs(b.y - a.y).roundToInt()
}

private fun parseOverlayHexColor(hex: String, fallback: Color): Color {
    return try {
        val clean = if (hex.startsWith("#")) hex else "#$hex"
        Color(android.graphics.Color.parseColor(clean))
    } catch (_: IllegalArgumentException) {
        fallback
    }
}

private fun buildShapePreviewPoints(
    kind: String,
    a: Offset,
    b: Offset,
    sides: Int,
    innerRatio: Float,
    strokeW: Float
): Pair<List<Offset>, Boolean> {
    val minX = min(a.x, b.x)
    val maxX = max(a.x, b.x)
    val minY = min(a.y, b.y)
    val maxY = max(a.y, b.y)
    val cx = 0.5f * (minX + maxX)
    val cy = 0.5f * (minY + maxY)
    val rx = max(1f, 0.5f * (maxX - minX))
    val ry = max(1f, 0.5f * (maxY - minY))

    return when (kind) {
        "line" -> listOf(a, b) to false
        "arrow" -> {
            val dx = b.x - a.x
            val dy = b.y - a.y
            val len = max(1f, hypot(dx.toDouble(), dy.toDouble()).toFloat())
            val ux = dx / len
            val uy = dy / len
            val head = (len * 0.24f).coerceIn(max(strokeW * 2.8f, 14f), 72f)
            val wing = head * 0.58f
            val bx = b.x - ux * head
            val by = b.y - uy * head
            val px = -uy * wing
            val py = ux * wing
            listOf(a, b, Offset(bx + px, by + py), b, Offset(bx - px, by - py)) to false
        }
        "rounded_rect" -> {
            val r = min(rx, ry) * 0.28f
            val pts = ArrayList<Offset>(37)
            val corners = listOf(
                Triple(maxX - r, minY + r, (-PI / 2.0) to 0.0),
                Triple(maxX - r, maxY - r, 0.0 to (PI / 2.0)),
                Triple(minX + r, maxY - r, (PI / 2.0) to PI),
                Triple(minX + r, minY + r, PI to (1.5 * PI))
            )
            for ((ccx, ccy, angles) in corners) {
                for (step in 0..8) {
                    val ang = angles.first + (angles.second - angles.first) * (step / 8.0)
                    pts.add(Offset(ccx + r * cos(ang).toFloat(), ccy + r * sin(ang).toFloat()))
                }
            }
            pts to true
        }
        "ellipse" -> {
            val n = 48
            val pts = List(n) { i ->
                val ang = (i.toDouble() / n.toDouble()) * 2.0 * PI
                Offset(cx + rx * cos(ang).toFloat(), cy + ry * sin(ang).toFloat())
            }
            pts to true
        }
        "polygon" -> {
            val n = sides.coerceIn(3, 12)
            val pts = List(n) { i ->
                val ang = -PI / 2.0 + (i.toDouble() / n.toDouble()) * 2.0 * PI
                Offset(cx + rx * cos(ang).toFloat(), cy + ry * sin(ang).toFloat())
            }
            pts to true
        }
        "star" -> {
            val n = sides.coerceIn(4, 12)
            val ir = innerRatio.coerceIn(0.2f, 0.8f)
            val total = n * 2
            val pts = List(total) { i ->
                val ang = -PI / 2.0 + (i.toDouble() / total.toDouble()) * 2.0 * PI
                val sc = if (i % 2 == 0) 1f else ir
                Offset(cx + rx * sc * cos(ang).toFloat(), cy + ry * sc * sin(ang).toFloat())
            }
            pts to true
        }
        else -> listOf(
            Offset(minX, minY),
            Offset(maxX, minY),
            Offset(maxX, maxY),
            Offset(minX, maxY)
        ) to true
    }
}

private fun samplePreviewCatmullRom(pts: List<Offset>, closed: Boolean): List<Offset> {
    val n = pts.size
    if (n < 3) return pts
    val segCount = if (closed) n else n - 1
    val steps = 10
    val out = ArrayList<Offset>(segCount * steps + 1)

    fun getPt(idx: Int): Offset {
        return when {
            closed -> pts[((idx % n) + n) % n]
            idx < 0 -> Offset(2f * pts[0].x - pts[1].x, 2f * pts[0].y - pts[1].y)
            idx >= n -> Offset(2f * pts[n - 1].x - pts[n - 2].x, 2f * pts[n - 1].y - pts[n - 2].y)
            else -> pts[idx]
        }
    }

    fun dt(p: Offset, q: Offset): Float {
        val d = hypot((q.x - p.x).toDouble(), (q.y - p.y).toDouble()).toFloat()
        return sqrt(max(d, 1e-3f))
    }

    fun lerp2(p: Offset, q: Offset, w: Float): Offset {
        return Offset(p.x + (q.x - p.x) * w, p.y + (q.y - p.y) * w)
    }

    for (seg in 0 until segCount) {
        val p0 = getPt(seg - 1)
        val p1 = getPt(seg)
        val p2 = getPt(seg + 1)
        val p3 = getPt(seg + 2)
        val t0 = 0f
        val t1 = t0 + dt(p0, p1)
        val t2 = t1 + dt(p1, p2)
        val t3 = t2 + dt(p2, p3)
        val startK = if (seg == 0) 0 else 1
        for (k in startK..steps) {
            val t = t1 + (t2 - t1) * (k.toFloat() / steps.toFloat())
            val a1 = lerp2(p0, p1, (t - t0) / (t1 - t0))
            val a2 = lerp2(p1, p2, (t - t1) / (t2 - t1))
            val a3 = lerp2(p2, p3, (t - t2) / (t3 - t2))
            val b1 = lerp2(a1, a2, (t - t0) / (t2 - t0))
            val b2 = lerp2(a2, a3, (t - t1) / (t3 - t1))
            out.add(lerp2(b1, b2, (t - t1) / (t2 - t1)))
        }
    }
    return out
}
