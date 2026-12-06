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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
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

private fun snapAngle90(rawDeg: Float, prevDeg: Float): Pair<Float, Boolean> {
    var deg = rawDeg % 360f
    if (deg > 180f) deg -= 360f
    if (deg < -180f) deg += 360f
    val targets = floatArrayOf(-180f, -90f, 0f, 90f, 180f)
    for (st in targets) {
        if (abs(deg - st) < 4.0f) {
            val snapped = if (st == -180f) 180f else st
            val triggerHaptic = abs(prevDeg - snapped) >= 0.5f
            return snapped to triggerHaptic
        }
    }
    return deg to false
}

@Composable
internal fun DirectManipulationOverlay(
    canvasView: VulkanCanvasView?,
    cameraRev: Int,
    topHudOffset: Dp,
    activeBounds: LayerBoundsEntry?,
    allLayerBounds: List<LayerBoundsEntry>,
    docWidth: Int,
    docHeight: Int,
    isDragging: Boolean,
    dragDx: Float,
    dragDy: Float,
    dragScaleXPct: Float,
    dragScaleYPct: Float,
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
    onGestureUpdate: (dx: Float, dy: Float, scaleXPct: Float, scaleYPct: Float, rotDeg: Float, guides: List<SmartGuideLine>) -> Unit,
    onGestureCommit: (finalDx: Float, finalDy: Float, finalScaleXPct: Float, finalScaleYPct: Float, finalRotDeg: Float) -> Unit,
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
    val liveScaleX = if (isDragging) (dragScaleXPct / 100f).coerceIn(0.10f, 5.0f) else 1f
    val liveScaleY = if (isDragging) (dragScaleYPct / 100f).coerceIn(0.10f, 5.0f) else 1f
    val liveRotRad = Math.toRadians(if (isDragging) dragRotDeg.toDouble() else 0.0)

    val cxDoc = (activeBounds.x0 + activeBounds.x1) * 0.5f + liveDx
    val cyDoc = (activeBounds.y0 + activeBounds.y1) * 0.5f + liveDy
    val halfW = baseW * 0.5f * liveScaleX
    val halfH = baseH * 0.5f * liveScaleY
    val cosL = cos(liveRotRad).toFloat()
    val sinL = sin(liveRotRad).toFloat()

    fun transformedDocPt(lx: Float, ly: Float): Offset {
        val rx = lx * cosL - ly * sinL
        val ry = lx * sinL + ly * cosL
        val (sx, sy) = canvasView.docToScreen(cxDoc + rx, cyDoc + ry)
        return Offset(sx, sy)
    }

    val p0 = transformedDocPt(-halfW, -halfH) // TL
    val p1 = transformedDocPt(halfW, -halfH)  // TR
    val p2 = transformedDocPt(halfW, halfH)   // BR
    val p3 = transformedDocPt(-halfW, halfH)  // BL
    val pTop = Offset((p0.x + p1.x) * 0.5f, (p0.y + p1.y) * 0.5f)
    val pRight = Offset((p1.x + p2.x) * 0.5f, (p1.y + p2.y) * 0.5f)
    val pBottom = Offset((p2.x + p3.x) * 0.5f, (p2.y + p3.y) * 0.5f)
    val pLeft = Offset((p3.x + p0.x) * 0.5f, (p3.y + p0.y) * 0.5f)

    val density = LocalDensity.current
    val haptic = LocalHapticFeedback.current
    val rotArmPx = with(density) { 28.dp.toPx() }
    val padPx = with(density) { 28.dp.toPx() }
    val handleHitPx = with(density) { 30.dp.toPx() }

    // Rotation arm sits 28dp "above" pTop along the box's local -Y axis
    val upVec = Offset(p0.x - p3.x, p0.y - p3.y)
    val upLen = hypot(upVec.x.toDouble(), upVec.y.toDouble()).toFloat().coerceAtLeast(1f)
    val pRot = Offset(pTop.x + (upVec.x / upLen) * rotArmPx, pTop.y + (upVec.y / upLen) * rotArmPx)

    val minX = min(min(p0.x, p1.x), min(p2.x, p3.x))
    val maxX = max(max(p0.x, p1.x), max(p2.x, p3.x))
    val minY = min(min(min(p0.y, p1.y), min(p2.y, p3.y)), pRot.y)
    val maxY = max(max(p0.y, p1.y), max(p2.y, p3.y))

    val curBounds by rememberUpdatedState(activeBounds)
    val curOthers by rememberUpdatedState(allLayerBounds)
    val curLocked by rememberUpdatedState(isLocked)
    val curDocW by rememberUpdatedState(docWidth.toFloat())
    val curDocH by rememberUpdatedState(docHeight.toFloat())

    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
        val viewW = with(density) { maxWidth.toPx() }
        val viewH = with(density) { maxHeight.toPx() }

        // 0. Zero-Jump Direct Manipulation Touch Layer (8 Round Handles + Rotation Handle + 2-Finger Pinch/Rotate)
        Box(
            modifier = Modifier
                .fillMaxSize()
                .pointerInput(activeBounds.layerId, docWidth, docHeight) {
                    awaitPointerEventScope {
                        while (true) {
                            val down = awaitFirstDown(requireUnconsumed = false)
                            val b = curBounds
                            val locked = curLocked
                            val (c0x, c0y) = canvasView.docToScreen(b.x0.toFloat(), b.y0.toFloat())
                            val (c1x, c1y) = canvasView.docToScreen(b.x1.toFloat(), b.y0.toFloat())
                            val (c2x, c2y) = canvasView.docToScreen(b.x1.toFloat(), b.y1.toFloat())
                            val (c3x, c3y) = canvasView.docToScreen(b.x0.toFloat(), b.y1.toFloat())
                            val h0 = Offset(c0x, c0y)
                            val h1 = Offset(c1x, c1y)
                            val h2 = Offset(c2x, c2y)
                            val h3 = Offset(c3x, c3y)
                            val h4 = Offset((c0x + c1x) * 0.5f, (c0y + c1y) * 0.5f)
                            val h5 = Offset((c1x + c2x) * 0.5f, (c1y + c2y) * 0.5f)
                            val h6 = Offset((c2x + c3x) * 0.5f, (c2y + c3y) * 0.5f)
                            val h7 = Offset((c3x + c0x) * 0.5f, (c3y + c0y) * 0.5f)
                            val uV = Offset(h0.x - h3.x, h0.y - h3.y)
                            val uL = hypot(uV.x.toDouble(), uV.y.toDouble()).toFloat().coerceAtLeast(1f)
                            val h8 = Offset(h4.x + (uV.x / uL) * rotArmPx, h4.y + (uV.y / uL) * rotArmPx)
                            val handles = listOf(h0, h1, h2, h3, h4, h5, h6, h7, h8)

                            val (boxCx, boxCy) = canvasView.docToScreen((b.x0 + b.x1) * 0.5f, (b.y0 + b.y1) * 0.5f)
                            val boxRotRad = canvasView.getRotationRad().toDouble()
                            val cosNeg = cos(-boxRotRad).toFloat()
                            val sinNeg = sin(-boxRotRad).toFloat()

                            val bMinX = min(min(c0x, c1x), min(c2x, c3x))
                            val bMaxX = max(max(c0x, c1x), max(c2x, c3x))
                            val bMinY = min(min(c0y, c1y), min(c2y, c3y))
                            val bMaxY = max(max(c0y, c1y), max(c2y, c3y))

                            var grab = -1
                            var bestD = handleHitPx
                            if (!locked) {
                                handles.forEachIndexed { idx, pt ->
                                    val d = hypot((down.position.x - pt.x).toDouble(), (down.position.y - pt.y).toDouble()).toFloat()
                                    if (d < bestD) {
                                        bestD = d
                                        grab = idx
                                    }
                                }
                            }
                            val startInside = !locked && (
                                grab >= 0 ||
                                    (down.position.x >= bMinX - padPx && down.position.x <= bMaxX + padPx &&
                                        down.position.y >= bMinY - padPx && down.position.y <= bMaxY + padPx)
                                )

                            // Fixed initial anchors for ZERO-JUMP ratio math!
                            val initDist = hypot((down.position.x - boxCx).toDouble(), (down.position.y - boxCy).toDouble()).toFloat().coerceAtLeast(24f)
                            val relX0 = down.position.x - boxCx
                            val relY0 = down.position.y - boxCy
                            val localX0 = relX0 * cosNeg - relY0 * sinNeg
                            val localY0 = relX0 * sinNeg + relY0 * cosNeg
                            val initAng = atan2((down.position.y - boxCy).toDouble(), (down.position.x - boxCx).toDouble()).toFloat()

                            var prevSingle = down.position
                            var totalSingleMove = 0f
                            var gestureStarted = false
                            var rawDx = 0f
                            var rawDy = 0f
                            var curDx = 0f
                            var curDy = 0f
                            var curScaleXPct = 100f
                            var curScaleYPct = 100f
                            var curRotDeg = 0f
                            var wasSnapX = false
                            var wasSnapY = false

                            var twoFingerMode = 0 // 0=none, 1=layer pinch/rotate, 2=canvas pinch/pan
                            var initTwoDist = 1f
                            var initTwoAng = 0f
                            var initTwoScaleX = 100f
                            var initTwoScaleY = 100f
                            var initTwoRot = 0f
                            var prevTwoDist = 1f
                            var prevMid = Offset.Zero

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
                                        onGestureCommit(curDx, curDy, curScaleXPct, curScaleYPct, curRotDeg)
                                    } else if (twoFingerMode == 0 && totalSingleMove < 12f && !startInside) {
                                        val (tapDocX, tapDocY) = canvasView.screenToDoc(down.position.x, down.position.y)
                                        onTapOutside(tapDocX, tapDocY)
                                    }
                                    break
                                }

                                if (pressed.size >= 2) {
                                    val a0 = pressed[0].position
                                    val a1 = pressed[1].position
                                    val mid = Offset((a0.x + a1.x) * 0.5f, (a0.y + a1.y) * 0.5f)
                                    val dist = hypot((a1.x - a0.x).toDouble(), (a1.y - a0.y).toDouble()).toFloat().coerceAtLeast(1f)
                                    val ang = atan2((a1.y - a0.y).toDouble(), (a1.x - a0.x).toDouble()).toFloat()

                                    if (twoFingerMode == 0) {
                                        val midNearBox = !locked &&
                                            mid.x >= bMinX - padPx * 1.4f && mid.x <= bMaxX + padPx * 1.4f &&
                                            mid.y >= bMinY - padPx * 1.4f && mid.y <= bMaxY + padPx * 1.4f
                                        twoFingerMode = if (startInside || midNearBox) 1 else 2
                                        if (twoFingerMode == 1) ensureGestureStarted()
                                        initTwoDist = dist.coerceAtLeast(24f)
                                        initTwoAng = ang
                                        initTwoScaleX = curScaleXPct
                                        initTwoScaleY = curScaleYPct
                                        initTwoRot = curRotDeg
                                        prevTwoDist = dist
                                        prevMid = mid
                                    } else {
                                        val dPan = mid - prevMid
                                        if (twoFingerMode == 1) {
                                            val z = canvasView.getCurrentZoom().coerceAtLeast(0.05f)
                                            val factor = (dist / initTwoDist).coerceIn(0.10f, 5.0f)
                                            curScaleXPct = (initTwoScaleX * factor).coerceIn(10f, 500f)
                                            curScaleYPct = (initTwoScaleY * factor).coerceIn(10f, 500f)
                                            rawDx += dPan.x / z
                                            rawDy += dPan.y / z
                                            curDx = rawDx
                                            curDy = rawDy

                                            var dAng = Math.toDegrees((ang - initTwoAng).toDouble()).toFloat()
                                            if (dAng > 180f) dAng -= 360f
                                            if (dAng < -180f) dAng += 360f
                                            val (snapped, trig) = snapAngle90(initTwoRot + dAng, curRotDeg)
                                            if (trig) haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                            curRotDeg = snapped
                                            onGestureUpdate(curDx, curDy, curScaleXPct, curScaleYPct, curRotDeg, emptyList())
                                        } else {
                                            val step = (dist / prevTwoDist.coerceAtLeast(1f)).coerceIn(0.85f, 1.18f)
                                            canvasView.applyExternalPinchPan(step, dPan.x, dPan.y, mid.x, mid.y)
                                            onCameraChanged()
                                        }
                                        prevTwoDist = dist
                                        prevMid = mid
                                    }
                                    pressed.forEach { it.consume() }
                                } else if (twoFingerMode == 0) {
                                    val ch = pressed[0]
                                    val pan = ch.position - prevSingle
                                    prevSingle = ch.position
                                    totalSingleMove += pan.getDistance()

                                    if (pan != Offset.Zero) {
                                        if (startInside) {
                                            if (totalSingleMove >= 3f || gestureStarted) {
                                                ensureGestureStarted()
                                                when (grab) {
                                                    in 0..3 -> {
                                                        // 4 Corners: proportional zero-jump scale relative to initDist
                                                        val dNow = hypot((ch.position.x - boxCx).toDouble(), (ch.position.y - boxCy).toDouble()).toFloat()
                                                        val factor = (dNow / initDist).coerceIn(0.10f, 5.0f)
                                                        val sc = (100f * factor).coerceIn(10f, 500f)
                                                        curScaleXPct = sc
                                                        curScaleYPct = sc
                                                        onGestureUpdate(curDx, curDy, curScaleXPct, curScaleYPct, curRotDeg, emptyList())
                                                    }
                                                    5, 7 -> {
                                                        // Right / Left edge: horizontal-only X stretch
                                                        val rx = ch.position.x - boxCx
                                                        val ry = ch.position.y - boxCy
                                                        val localXNow = rx * cosNeg - ry * sinNeg
                                                        val factorX = (abs(localXNow) / abs(localX0).coerceAtLeast(20f)).coerceIn(0.10f, 5.0f)
                                                        curScaleXPct = (100f * factorX).coerceIn(10f, 500f)
                                                        onGestureUpdate(curDx, curDy, curScaleXPct, curScaleYPct, curRotDeg, emptyList())
                                                    }
                                                    4, 6 -> {
                                                        // Top / Bottom edge: vertical-only Y stretch
                                                        val rx = ch.position.x - boxCx
                                                        val ry = ch.position.y - boxCy
                                                        val localYNow = rx * sinNeg + ry * cosNeg
                                                        val factorY = (abs(localYNow) / abs(localY0).coerceAtLeast(20f)).coerceIn(0.10f, 5.0f)
                                                        curScaleYPct = (100f * factorY).coerceIn(10f, 500f)
                                                        onGestureUpdate(curDx, curDy, curScaleXPct, curScaleYPct, curRotDeg, emptyList())
                                                    }
                                                    8 -> {
                                                        // Rotation arm handle: smooth 360° rotation with 4° snap at 0/±90/180
                                                        val curAng = atan2((ch.position.y - boxCy).toDouble(), (ch.position.x - boxCx).toDouble()).toFloat()
                                                        var dAng = Math.toDegrees((curAng - initAng).toDouble()).toFloat()
                                                        if (dAng > 180f) dAng -= 360f
                                                        if (dAng < -180f) dAng += 360f
                                                        val (snapped, trig) = snapAngle90(dAng, curRotDeg)
                                                        if (trig) haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                        curRotDeg = snapped
                                                        onGestureUpdate(curDx, curDy, curScaleXPct, curScaleYPct, curRotDeg, emptyList())
                                                    }
                                                    else -> {
                                                        // Body drag: 1-finger move with magnetic Smart Guides
                                                        val z = canvasView.getCurrentZoom().coerceAtLeast(0.05f)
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
                                                        onGestureUpdate(curDx, curDy, curScaleXPct, curScaleYPct, curRotDeg, snap.guides)
                                                    }
                                                }
                                            }
                                            ch.consume()
                                        } else if (totalSingleMove >= 6f) {
                                            // Outside box: pan canvas camera freely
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

        // 1. Live dragged / X-Y stretched / rotated layer bitmap preview (60 FPS)
        if (isDragging && dragPreviewBitmap != null) {
            val screenW = hypot((p1.x - p0.x).toDouble(), (p1.y - p0.y).toDouble()).toFloat().coerceAtLeast(4f)
            val screenH = hypot((p3.x - p0.x).toDouble(), (p3.y - p0.y).toDouble()).toFloat().coerceAtLeast(4f)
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

        // 2. Smart Guides + Crisp Selection Box + 8 Round Handles + Top Rotation Arm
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
            val greenStretch = Color(0xFF10B981)
            val corners = listOf(p0, p1, p2, p3)
            for (i in 0..3) {
                val a = corners[i]
                val bPt = corners[(i + 1) % 4]
                drawLine(color = Color(0x88000000), start = a, end = bPt, strokeWidth = 3.5f)
                drawLine(color = accent, start = a, end = bPt, strokeWidth = 1.8f)
            }

            // Rotation arm line + top round handle (grab = 8)
            if (!isLocked) {
                drawLine(color = Color(0x88000000), start = pTop, end = pRot, strokeWidth = 3.2f)
                drawLine(color = accent, start = pTop, end = pRot, strokeWidth = 1.8f)
                drawCircle(color = Color.White, radius = 10f, center = pRot)
                drawCircle(color = accent, radius = 10f, center = pRot, style = Stroke(width = 2.5f))
                drawCircle(color = accent, radius = 3.5f, center = pRot)
            }

            // 4 Corner Round Handles (0..3): white fill + amber ring
            for (c in corners) {
                drawCircle(color = Color.White, radius = 9f, center = c)
                drawCircle(color = accent, radius = 9f, center = c, style = Stroke(width = 2.5f))
            }

            // 4 Edge Midpoint Round Handles (4..7): green fill + white ring (X/Y stretch)
            if (!isLocked) {
                for (m in listOf(pTop, pRight, pBottom, pLeft)) {
                    drawCircle(color = greenStretch, radius = 8f, center = m)
                    drawCircle(color = Color.White, radius = 8f, center = m, style = Stroke(width = 2f))
                }
            }
        }

        // 2b. Live Scale & Rotation HUD pill pinned to TopStart (same row as right Zoom/Compare HUD — zero overlap!)
        if (isDragging && (abs(dragScaleXPct - 100f) >= 0.5f || abs(dragScaleYPct - 100f) >= 0.5f || abs(dragRotDeg) >= 0.5f)) {
            val infoText = if (abs(dragScaleXPct - dragScaleYPct) < 1f) {
                "${dragScaleXPct.roundToInt()}% • ${dragRotDeg.roundToInt()}°"
            } else {
                "${dragScaleXPct.roundToInt()}%×${dragScaleYPct.roundToInt()}% • ${dragRotDeg.roundToInt()}°"
            }
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .padding(top = topHudOffset, start = 12.dp),
                contentAlignment = Alignment.TopStart
            ) {
                Surface(
                    shape = RoundedCornerShape(18.dp),
                    color = Color(0xE6141720),
                    border = BorderStroke(1.dp, StudioDesignTokens.Accent),
                    modifier = Modifier
                        .heightIn(min = 36.dp)
                        .widthIn(max = 172.dp)
                ) {
                    Box(
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                        contentAlignment = Alignment.CenterStart
                    ) {
                        Text(
                            text = infoText,
                            color = Color.White,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            softWrap = false,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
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
