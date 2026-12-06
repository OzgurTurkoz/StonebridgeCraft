package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.ui.canvas.VulkanCanvasView
import uniffi.kastamonushop_ffi.LayerBoundsEntry
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

internal data class SmartGuideLine(
    val isVertical: Boolean,
    val docCoord: Float,
    val isCanvasCenter: Boolean
)

internal data class DirectSnapResult(
    val dx: Float,
    val dy: Float,
    val guides: List<SmartGuideLine>,
    val snappedX: Boolean,
    val snappedY: Boolean
)

/**
 * Computes Canva/Figma-style magnetic Smart Guides snapping an active layer's
 * left/center/right and top/center/bottom edges against both the canvas center/edges
 * and all other visible layers' edges/centers.
 */
internal fun computeDirectSmartSnap(
    active: LayerBoundsEntry,
    rawDx: Float,
    rawDy: Float,
    docW: Float,
    docH: Float,
    others: List<LayerBoundsEntry>,
    zoom: Float
): DirectSnapResult {
    val thresh = (9f / zoom.coerceAtLeast(0.15f)).coerceIn(3f, 28f)

    val xTargets = mutableListOf<Pair<Float, Boolean>>()
    xTargets.add(docW * 0.5f to true)
    xTargets.add(0f to false)
    xTargets.add(docW to false)
    for (o in others) {
        if (o.layerId == active.layerId) continue
        val ox0 = o.x0.toFloat()
        val ox1 = o.x1.toFloat()
        if (ox1 - ox0 < 2f) continue
        xTargets.add(ox0 to false)
        xTargets.add((ox0 + ox1) * 0.5f to false)
        xTargets.add(ox1 to false)
    }

    val yTargets = mutableListOf<Pair<Float, Boolean>>()
    yTargets.add(docH * 0.5f to true)
    yTargets.add(0f to false)
    yTargets.add(docH to false)
    for (o in others) {
        if (o.layerId == active.layerId) continue
        val oy0 = o.y0.toFloat()
        val oy1 = o.y1.toFloat()
        if (oy1 - oy0 < 2f) continue
        yTargets.add(oy0 to false)
        yTargets.add((oy0 + oy1) * 0.5f to false)
        yTargets.add(oy1 to false)
    }

    val aLeft = active.x0.toFloat() + rawDx
    val aCenterX = (active.x0 + active.x1) * 0.5f + rawDx
    val aRight = active.x1.toFloat() + rawDx
    val aAnchorsX = floatArrayOf(aCenterX, aLeft, aRight)

    var bestDxDelta = 0f
    var bestXDist = thresh + 1f
    var bestXGuide: SmartGuideLine? = null
    for (ax in aAnchorsX) {
        for ((tx, isCenter) in xTargets) {
            val d = abs(tx - ax)
            if (d <= thresh && d < bestXDist) {
                bestXDist = d
                bestDxDelta = tx - ax
                bestXGuide = SmartGuideLine(isVertical = true, docCoord = tx, isCanvasCenter = isCenter)
            }
        }
    }

    val aTop = active.y0.toFloat() + rawDy
    val aCenterY = (active.y0 + active.y1) * 0.5f + rawDy
    val aBottom = active.y1.toFloat() + rawDy
    val aAnchorsY = floatArrayOf(aCenterY, aTop, aBottom)

    var bestDyDelta = 0f
    var bestYDist = thresh + 1f
    var bestYGuide: SmartGuideLine? = null
    for (ay in aAnchorsY) {
        for ((ty, isCenter) in yTargets) {
            val d = abs(ty - ay)
            if (d <= thresh && d < bestYDist) {
                bestYDist = d
                bestDyDelta = ty - ay
                bestYGuide = SmartGuideLine(isVertical = false, docCoord = ty, isCanvasCenter = isCenter)
            }
        }
    }

    val guides = buildList {
        bestXGuide?.let { add(it) }
        bestYGuide?.let { add(it) }
    }
    return DirectSnapResult(
        dx = rawDx + bestDxDelta,
        dy = rawDy + bestDyDelta,
        guides = guides,
        snappedX = bestXGuide != null,
        snappedY = bestYGuide != null
    )
}

@Composable
internal fun DirectManipulationOverlay(
    canvasView: VulkanCanvasView?,
    cameraRev: Int,
    activeBounds: LayerBoundsEntry?,
    allLayerBounds: List<LayerBoundsEntry>,
    docWidth: Int,
    docHeight: Int,
    isDragging: Boolean,
    dragDx: Float,
    dragDy: Float,
    dragScalePct: Float,
    dragRotDeg: Float,
    dragPreviewBitmap: ImageBitmap?,
    smartGuides: List<SmartGuideLine>,
    showFloatingBar: Boolean,
    isTextLayer: Boolean,
    isLocked: Boolean,
    canDelete: Boolean,
    onEdit: () -> Unit,
    onFlipHorizontal: () -> Unit,
    onDuplicate: () -> Unit,
    onToggleLock: () -> Unit,
    onBringForward: () -> Unit,
    onDelete: () -> Unit,
    onGestureBegin: () -> Unit,
    onGestureUpdate: (dx: Float, dy: Float, scalePct: Float, rotDeg: Float, guides: List<SmartGuideLine>) -> Unit,
    onGestureCommit: (finalDx: Float, finalDy: Float, finalScalePct: Float, finalRotDeg: Float) -> Unit,
    onTapOutside: (docX: Float, docY: Float) -> Unit,
    onCameraChanged: () -> Unit,
    modifier: Modifier = Modifier
) {
    if (canvasView == null || activeBounds == null) return
    @Suppress("UNUSED_VARIABLE")
    val rev = cameraRev

    val baseW = (activeBounds.x1 - activeBounds.x0).toFloat()
    val baseH = (activeBounds.y1 - activeBounds.y0).toFloat()
    if (baseW < 2f || baseH < 2f) return

    val liveDx = if (isDragging) dragDx else 0f
    val liveDy = if (isDragging) dragDy else 0f
    val liveScale = if (isDragging) (dragScalePct / 100f).coerceIn(0.15f, 5.0f) else 1f
    val liveRotRad = Math.toRadians(if (isDragging) dragRotDeg.toDouble() else 0.0)

    val cxDoc = (activeBounds.x0 + activeBounds.x1) * 0.5f + liveDx
    val cyDoc = (activeBounds.y0 + activeBounds.y1) * 0.5f + liveDy
    val halfW = baseW * 0.5f * liveScale
    val halfH = baseH * 0.5f * liveScale
    val cosL = cos(liveRotRad).toFloat()
    val sinL = sin(liveRotRad).toFloat()

    fun transformedDocCorner(lx: Float, ly: Float): Pair<Float, Float> {
        val rx = lx * cosL - ly * sinL
        val ry = lx * sinL + ly * cosL
        return canvasView.docToScreen(cxDoc + rx, cyDoc + ry)
    }

    val (s0x, s0y) = transformedDocCorner(-halfW, -halfH)
    val (s1x, s1y) = transformedDocCorner(halfW, -halfH)
    val (s2x, s2y) = transformedDocCorner(halfW, halfH)
    val (s3x, s3y) = transformedDocCorner(-halfW, halfH)

    val minX = min(min(s0x, s1x), min(s2x, s3x))
    val maxX = max(max(s0x, s1x), max(s2x, s3x))
    val minY = min(min(s0y, s1y), min(s2y, s3y))
    val maxY = max(max(s0y, s1y), max(s2y, s3y))

    val density = LocalDensity.current
    val haptic = LocalHapticFeedback.current
    val padPx = with(density) { 28.dp.toPx() }
    val cornerHitPx = with(density) { 30.dp.toPx() }

    val curBounds by rememberUpdatedState(activeBounds)
    val curOthers by rememberUpdatedState(allLayerBounds)
    val curLocked by rememberUpdatedState(isLocked)
    val curDocW by rememberUpdatedState(docWidth.toFloat())
    val curDocH by rememberUpdatedState(docHeight.toFloat())

    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
        val viewW = with(density) { maxWidth.toPx() }
        val viewH = with(density) { maxHeight.toPx() }

        // 0. Smart Direct Touch Layer (v2.9.65):
        //    - Inside box / 4 corners (when unlocked): 1-finger move, corner aspect-locked scale, 2-finger pinch scale & rotate
        //    - Outside box: short tap deselects / selects another layer; drag & 2-finger pinch smoothly pan/zoom canvas
        Box(
            modifier = Modifier
                .fillMaxSize()
                .pointerInput(activeBounds.layerId, docWidth, docHeight) {
                    awaitPointerEventScope {
                        while (true) {
                            val down = awaitFirstDown(requireUnconsumed = false)
                            val b = curBounds
                            val locked = curLocked
                            val (sc0x, sc0y) = canvasView.docToScreen(b.x0.toFloat(), b.y0.toFloat())
                            val (sc1x, sc1y) = canvasView.docToScreen(b.x1.toFloat(), b.y0.toFloat())
                            val (sc2x, sc2y) = canvasView.docToScreen(b.x1.toFloat(), b.y1.toFloat())
                            val (sc3x, sc3y) = canvasView.docToScreen(b.x0.toFloat(), b.y1.toFloat())
                            val screenCorners = listOf(
                                Offset(sc0x, sc0y),
                                Offset(sc1x, sc1y),
                                Offset(sc2x, sc2y),
                                Offset(sc3x, sc3y)
                            )
                            val bMinX = min(min(sc0x, sc1x), min(sc2x, sc3x))
                            val bMaxX = max(max(sc0x, sc1x), max(sc2x, sc3x))
                            val bMinY = min(min(sc0y, sc1y), min(sc2y, sc3y))
                            val bMaxY = max(max(sc0y, sc1y), max(sc2y, sc3y))

                            var cornerIdx = -1
                            var bestCornerD = cornerHitPx
                            if (!locked) {
                                screenCorners.forEachIndexed { idx, pt ->
                                    val d = hypot((down.position.x - pt.x).toDouble(), (down.position.y - pt.y).toDouble()).toFloat()
                                    if (d < bestCornerD) {
                                        bestCornerD = d
                                        cornerIdx = idx
                                    }
                                }
                            }
                            val startInside = !locked && (
                                cornerIdx >= 0 ||
                                    (down.position.x >= bMinX - padPx && down.position.x <= bMaxX + padPx &&
                                        down.position.y >= bMinY - padPx && down.position.y <= bMaxY + padPx)
                                )

                            var prevSingle = down.position
                            var totalSingleMove = 0f
                            var gestureStarted = false
                            var rawDx = 0f
                            var rawDy = 0f
                            var curDx = 0f
                            var curDy = 0f
                            var curScalePct = 100f
                            var curRotDeg = 0f
                            var wasSnapX = false
                            var wasSnapY = false
                            var twoFingerMode = 0 // 0=none, 1=layer pinch/rotate, 2=canvas pinch/pan
                            var prevDist = 0f
                            var prevMid = Offset.Zero
                            var prevAngle = 0f

                            fun ensureGestureStarted() {
                                if (!gestureStarted) {
                                    gestureStarted = true
                                    onGestureBegin()
                                }
                            }

                            while (true) {
                                val ev = awaitPointerEvent()
                                val pressed = ev.changes.filter { it.pressed }
                                if (pressed.isEmpty()) {
                                    if (gestureStarted) {
                                        onGestureCommit(curDx, curDy, curScalePct, curRotDeg)
                                    } else if (twoFingerMode == 0 && totalSingleMove < 12f && !startInside) {
                                        val (tapDocX, tapDocY) = canvasView.screenToDoc(down.position.x, down.position.y)
                                        onTapOutside(tapDocX, tapDocY)
                                    }
                                    break
                                }

                                if (pressed.size >= 2) {
                                    val p0 = pressed[0].position
                                    val p1 = pressed[1].position
                                    val mid = Offset((p0.x + p1.x) * 0.5f, (p0.y + p1.y) * 0.5f)
                                    val dist = hypot((p1.x - p0.x).toDouble(), (p1.y - p0.y).toDouble()).toFloat().coerceAtLeast(1f)
                                    val ang = atan2((p1.y - p0.y).toDouble(), (p1.x - p0.x).toDouble()).toFloat()

                                    if (twoFingerMode == 0) {
                                        val midNearBox = !locked &&
                                            mid.x >= bMinX - padPx * 1.4f && mid.x <= bMaxX + padPx * 1.4f &&
                                            mid.y >= bMinY - padPx * 1.4f && mid.y <= bMaxY + padPx * 1.4f
                                        twoFingerMode = if (startInside || midNearBox) 1 else 2
                                        if (twoFingerMode == 1) ensureGestureStarted()
                                        prevDist = dist
                                        prevMid = mid
                                        prevAngle = ang
                                    } else {
                                        val scaleStep = (dist / prevDist.coerceAtLeast(1f)).coerceIn(0.85f, 1.18f)
                                        val dPan = mid - prevMid
                                        if (twoFingerMode == 1) {
                                            val z = canvasView.getCurrentZoom().coerceAtLeast(0.05f)
                                            curScalePct = (curScalePct * scaleStep).coerceIn(15f, 500f)
                                            rawDx += dPan.x / z
                                            rawDy += dPan.y / z
                                            curDx = rawDx
                                            curDy = rawDy

                                            var dAng = Math.toDegrees((ang - prevAngle).toDouble()).toFloat()
                                            if (dAng > 180f) dAng -= 360f
                                            if (dAng < -180f) dAng += 360f
                                            if (abs(dAng) > 0.1f) {
                                                var deg = (curRotDeg + dAng) % 360f
                                                if (deg > 180f) deg -= 360f
                                                if (deg < -180f) deg += 360f
                                                val snapTargets = floatArrayOf(-180f, -90f, 0f, 90f, 180f)
                                                for (st in snapTargets) {
                                                    if (abs(deg - st) < 4.0f) {
                                                        if (abs(curRotDeg - st) >= 0.5f) {
                                                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                        }
                                                        deg = if (st == -180f) 180f else st
                                                        break
                                                    }
                                                }
                                                curRotDeg = deg
                                            }
                                            onGestureUpdate(curDx, curDy, curScalePct, curRotDeg, emptyList())
                                        } else {
                                            canvasView.applyExternalPinchPan(scaleStep, dPan.x, dPan.y, mid.x, mid.y)
                                            onCameraChanged()
                                        }
                                        prevDist = dist
                                        prevMid = mid
                                        prevAngle = ang
                                    }
                                    pressed.forEach { it.consume() }
                                } else if (twoFingerMode == 0) {
                                    val ch = pressed[0]
                                    val pan = ch.position - prevSingle
                                    val prevPt = prevSingle
                                    prevSingle = ch.position
                                    totalSingleMove += pan.getDistance()

                                    if (pan != Offset.Zero) {
                                        if (startInside) {
                                            if (totalSingleMove >= 4f || gestureStarted) {
                                                ensureGestureStarted()
                                                val z = canvasView.getCurrentZoom().coerceAtLeast(0.05f)
                                                if (cornerIdx >= 0) {
                                                    // 1-finger aspect-locked corner scale with smooth per-frame ratio clamp
                                                    val (boxCx, boxCy) = canvasView.docToScreen(
                                                        (b.x0 + b.x1) * 0.5f + curDx,
                                                        (b.y0 + b.y1) * 0.5f + curDy
                                                    )
                                                    val dPrev = hypot((prevPt.x - boxCx).toDouble(), (prevPt.y - boxCy).toDouble()).toFloat().coerceAtLeast(16f)
                                                    val dNow = hypot((ch.position.x - boxCx).toDouble(), (ch.position.y - boxCy).toDouble()).toFloat().coerceAtLeast(16f)
                                                    val ratio = (dNow / dPrev).coerceIn(0.85f, 1.18f)
                                                    curScalePct = (curScalePct * ratio).coerceIn(15f, 500f)
                                                    onGestureUpdate(curDx, curDy, curScalePct, curRotDeg, emptyList())
                                                } else {
                                                    // 1-finger move with Canva/Figma magnetic Smart Guides
                                                    val rotRad = canvasView.getRotationRad()
                                                    val cR = cos(-rotRad)
                                                    val sR = sin(-rotRad)
                                                    rawDx += (pan.x * cR - pan.y * sR) / z
                                                    rawDy += (pan.x * sR + pan.y * cR) / z
                                                    val snap = computeDirectSmartSnap(
                                                        active = b,
                                                        rawDx = rawDx,
                                                        rawDy = rawDy,
                                                        docW = curDocW,
                                                        docH = curDocH,
                                                        others = curOthers,
                                                        zoom = z
                                                    )
                                                    if ((snap.snappedX && !wasSnapX) || (snap.snappedY && !wasSnapY)) {
                                                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                    }
                                                    wasSnapX = snap.snappedX
                                                    wasSnapY = snap.snappedY
                                                    curDx = snap.dx
                                                    curDy = snap.dy
                                                    onGestureUpdate(curDx, curDy, curScalePct, curRotDeg, snap.guides)
                                                }
                                            }
                                            ch.consume()
                                        } else if (totalSingleMove >= 6f) {
                                            // Outside layer box: smoothly pan the canvas camera
                                            canvasView.applyExternalPinchPan(1f, pan.x, pan.y)
                                            onCameraChanged()
                                            ch.consume()
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
        )

        // 1. Live dragged/scaled/rotated layer bitmap preview (60 FPS smooth direct manipulation)
        if (isDragging && dragPreviewBitmap != null) {
            val screenW = hypot((s1x - s0x).toDouble(), (s1y - s0y).toDouble()).toFloat().coerceAtLeast(4f)
            val screenH = hypot((s3x - s0x).toDouble(), (s3y - s0y).toDouble()).toFloat().coerceAtLeast(4f)
            val (scx, scy) = canvasView.docToScreen(cxDoc, cyDoc)
            val canvasRotDeg = Math.toDegrees(canvasView.getRotationRad().toDouble()).toFloat()
            Image(
                bitmap = dragPreviewBitmap,
                contentDescription = null,
                contentScale = ContentScale.FillBounds,
                modifier = Modifier
                    .offset {
                        IntOffset(
                            (scx - screenW * 0.5f).roundToInt(),
                            (scy - screenH * 0.5f).roundToInt()
                        )
                    }
                    .size(
                        width = with(density) { screenW.toDp() },
                        height = with(density) { screenH.toDp() }
                    )
                    .graphicsLayer { rotationZ = canvasRotDeg + dragRotDeg }
            )
        }

        // 2. Smart Guides + Crisp Selection Bounding Box + Corner Handles
        Canvas(modifier = Modifier.fillMaxSize()) {
            val dash = PathEffect.dashPathEffect(floatArrayOf(10f, 6f), 0f)
            for (g in smartGuides) {
                val guideColor = if (g.isCanvasCenter) Color(0xFFFF3B9A) else Color(0xFF22D3EE)
                if (g.isVertical) {
                    val (gx0, gy0) = canvasView.docToScreen(g.docCoord, 0f)
                    val (gx1, gy1) = canvasView.docToScreen(g.docCoord, docHeight.toFloat())
                    drawLine(
                        color = guideColor,
                        start = Offset(gx0, gy0),
                        end = Offset(gx1, gy1),
                        strokeWidth = 2.2f,
                        pathEffect = if (g.isCanvasCenter) null else dash
                    )
                } else {
                    val (gx0, gy0) = canvasView.docToScreen(0f, g.docCoord)
                    val (gx1, gy1) = canvasView.docToScreen(docWidth.toFloat(), g.docCoord)
                    drawLine(
                        color = guideColor,
                        start = Offset(gx0, gy0),
                        end = Offset(gx1, gy1),
                        strokeWidth = 2.2f,
                        pathEffect = if (g.isCanvasCenter) null else dash
                    )
                }
            }

            val accent = if (isLocked) StudioDesignTokens.TextMuted else StudioDesignTokens.Accent
            val corners = listOf(
                Offset(s0x, s0y),
                Offset(s1x, s1y),
                Offset(s2x, s2y),
                Offset(s3x, s3y)
            )
            for (i in 0..3) {
                val a = corners[i]
                val bPt = corners[(i + 1) % 4]
                drawLine(color = Color(0x88000000), start = a, end = bPt, strokeWidth = 3.5f)
                drawLine(color = accent, start = a, end = bPt, strokeWidth = 1.8f)
            }
            val hSize = 14f
            for (c in corners) {
                drawRect(
                    color = Color.White,
                    topLeft = Offset(c.x - hSize * 0.5f, c.y - hSize * 0.5f),
                    size = Size(hSize, hSize)
                )
                drawRect(
                    color = accent,
                    topLeft = Offset(c.x - hSize * 0.5f, c.y - hSize * 0.5f),
                    size = Size(hSize, hSize),
                    style = Stroke(width = 2.2f)
                )
            }
        }

        // 2b. Live Scale & Rotation HUD pill during direct pinch/corner manipulation
        if (isDragging && (abs(dragScalePct - 100f) >= 0.5f || abs(dragRotDeg) >= 0.5f)) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .padding(top = 64.dp),
                contentAlignment = Alignment.TopCenter
            ) {
                Surface(
                    shape = RoundedCornerShape(16.dp),
                    color = Color(0xE6141720),
                    border = BorderStroke(1.dp, StudioDesignTokens.Accent)
                ) {
                    Text(
                        text = "${dragScalePct.roundToInt()}% • ${dragRotDeg.roundToInt()}°",
                        color = Color.White,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 5.dp)
                    )
                }
            }
        }

        // 3. Floating Contextual Action Bar above (or below) the selected layer
        if (showFloatingBar && !isDragging) {
            val barWpx = min(with(density) { 336.dp.toPx() }, (viewW - with(density) { 24.dp.toPx() }).coerceAtLeast(220f))
            val barHpx = with(density) { 42.dp.toPx() }
            val marginPx = with(density) { 12.dp.toPx() }
            val topSafePx = with(density) { 78.dp.toPx() }
            val bottomSafePx = viewH - with(density) { 150.dp.toPx() }

            val centerX = (minX + maxX) * 0.5f
            val barX = (centerX - barWpx * 0.5f).coerceIn(marginPx, (viewW - barWpx - marginPx).coerceAtLeast(marginPx))
            val preferredAboveY = minY - barHpx - marginPx
            val barY = if (preferredAboveY >= topSafePx) {
                preferredAboveY
            } else {
                (maxY + marginPx).coerceIn(topSafePx, bottomSafePx.coerceAtLeast(topSafePx))
            }

            Surface(
                modifier = Modifier
                    .offset { IntOffset(barX.roundToInt(), barY.roundToInt()) }
                    .widthIn(max = with(density) { barWpx.toDp() }),
                shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
                color = StudioDesignTokens.Surface1.copy(alpha = 0.96f),
                shadowElevation = 8.dp
            ) {
                Row(
                    modifier = Modifier
                        .horizontalScroll(rememberScrollState())
                        .border(
                            width = 1.dp,
                            color = StudioDesignTokens.HairlineBorder,
                            shape = RoundedCornerShape(StudioDesignTokens.RadiusPill)
                        )
                        .padding(horizontal = 6.dp, vertical = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    FloatingContextActionButton(
                        icon = if (isTextLayer) Icons.Default.Edit else Icons.Default.OpenWith,
                        label = if (isTextLayer) "Yazı" else "Dönüştür",
                        tint = StudioDesignTokens.Accent,
                        onClick = onEdit
                    )
                    FloatingContextActionButton(
                        icon = Icons.Default.Flip,
                        label = "Çevir",
                        tint = StudioDesignTokens.TextPrimary,
                        onClick = onFlipHorizontal
                    )
                    FloatingContextActionButton(
                        icon = Icons.Default.ContentCopy,
                        label = "Çoğalt",
                        tint = StudioDesignTokens.TextPrimary,
                        onClick = onDuplicate
                    )
                    FloatingContextActionButton(
                        icon = if (isLocked) Icons.Default.Lock else Icons.Default.LockOpen,
                        label = if (isLocked) "Aç" else "Kilitle",
                        tint = if (isLocked) StudioDesignTokens.Accent else StudioDesignTokens.TextPrimary,
                        onClick = onToggleLock
                    )
                    FloatingContextActionButton(
                        icon = Icons.Default.FlipToFront,
                        label = "Öne",
                        tint = StudioDesignTokens.TextPrimary,
                        onClick = onBringForward
                    )
                    if (canDelete) {
                        FloatingContextActionButton(
                            icon = Icons.Default.DeleteOutline,
                            label = "Sil",
                            tint = StudioDesignTokens.Danger,
                            onClick = onDelete
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun FloatingContextActionButton(
    icon: ImageVector,
    label: String,
    tint: Color,
    onClick: () -> Unit
) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(StudioDesignTokens.RadiusPill))
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        Icon(
            imageVector = icon,
            contentDescription = label,
            tint = tint,
            modifier = Modifier.size(16.dp)
        )
        Text(
            text = label,
            color = tint,
            fontSize = 11.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1
        )
    }
}
