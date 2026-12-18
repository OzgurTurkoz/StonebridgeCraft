package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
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
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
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
    zoom: Float,
    isPureMove: Boolean = true
): DirectSnapResult {
    val safeZoom = zoom.coerceAtLeast(0.15f)
    val canvasThresh = (14f / safeZoom).coerceIn(4f, 36f)
    val layerThresh = (9f / safeZoom).coerceIn(3f, 28f)

    val canvasXTargets = listOf(
        docW * 0.5f to true,
        0f to false,
        docW to false
    )
    val canvasYTargets = listOf(
        docH * 0.5f to true,
        0f to false,
        docH to false
    )

    val aLeft = active.x0.toFloat() + rawDx
    val aCenterX = (active.x0 + active.x1) * 0.5f + rawDx
    val aRight = active.x1.toFloat() + rawDx
    val aAnchorsX = floatArrayOf(aCenterX, aLeft, aRight)

    // 1. Canvas edge/center targets take strict priority over other layers
    var bestDxDelta = 0f
    var bestXDist = canvasThresh + 1f
    var bestXGuide: SmartGuideLine? = null
    for (ax in aAnchorsX) {
        for ((tx, isCenter) in canvasXTargets) {
            val d = abs(tx - ax)
            if (d <= canvasThresh && d < bestXDist) {
                bestXDist = d
                bestDxDelta = tx - ax
                bestXGuide = SmartGuideLine(isVertical = true, docCoord = tx, isCanvasCenter = isCenter)
            }
        }
    }
    if (bestXGuide == null) {
        var bestLayerXDist = layerThresh + 1f
        for (o in others) {
            if (o.layerId == active.layerId) continue
            val ox0 = o.x0.toFloat()
            val ox1 = o.x1.toFloat()
            if (ox1 - ox0 < 2f) continue
            val oTargets = floatArrayOf(ox0, (ox0 + ox1) * 0.5f, ox1)
            for (ax in aAnchorsX) {
                for (tx in oTargets) {
                    val d = abs(tx - ax)
                    if (d <= layerThresh && d < bestLayerXDist) {
                        bestLayerXDist = d
                        bestDxDelta = tx - ax
                        bestXGuide = SmartGuideLine(isVertical = true, docCoord = tx, isCanvasCenter = false)
                    }
                }
            }
        }
    }

    val aTop = active.y0.toFloat() + rawDy
    val aCenterY = (active.y0 + active.y1) * 0.5f + rawDy
    val aBottom = active.y1.toFloat() + rawDy
    val aAnchorsY = floatArrayOf(aCenterY, aTop, aBottom)

    var bestDyDelta = 0f
    var bestYDist = canvasThresh + 1f
    var bestYGuide: SmartGuideLine? = null
    for (ay in aAnchorsY) {
        for ((ty, isCenter) in canvasYTargets) {
            val d = abs(ty - ay)
            if (d <= canvasThresh && d < bestYDist) {
                bestYDist = d
                bestDyDelta = ty - ay
                bestYGuide = SmartGuideLine(isVertical = false, docCoord = ty, isCanvasCenter = isCenter)
            }
        }
    }
    if (bestYGuide == null) {
        var bestLayerYDist = layerThresh + 1f
        for (o in others) {
            if (o.layerId == active.layerId) continue
            val oy0 = o.y0.toFloat()
            val oy1 = o.y1.toFloat()
            if (oy1 - oy0 < 2f) continue
            val oTargets = floatArrayOf(oy0, (oy0 + oy1) * 0.5f, oy1)
            for (ay in aAnchorsY) {
                for (ty in oTargets) {
                    val d = abs(ty - ay)
                    if (d <= layerThresh && d < bestLayerYDist) {
                        bestLayerYDist = d
                        bestDyDelta = ty - ay
                        bestYGuide = SmartGuideLine(isVertical = false, docCoord = ty, isCanvasCenter = false)
                    }
                }
            }
        }
    }

    var finalDx = rawDx + bestDxDelta
    var finalDy = rawDy + bestDyDelta
    if (isPureMove) {
        finalDx = finalDx.roundToInt().toFloat()
        finalDy = finalDy.roundToInt().toFloat()
        if (abs(finalDx) <= 1.5f) finalDx = 0f
        if (abs(finalDy) <= 1.5f) finalDy = 0f
    }

    val guides = buildList {
        bestXGuide?.let { add(it) }
        bestYGuide?.let { add(it) }
    }
    return DirectSnapResult(
        dx = finalDx,
        dy = finalDy,
        guides = guides,
        snappedX = bestXGuide != null,
        snappedY = bestYGuide != null
    )
}

internal fun normalizeDeg(rawDeg: Float): Float {
    var deg = rawDeg % 360f
    if (deg > 180f) deg -= 360f
    if (deg <= -180f) deg += 360f
    return if (abs(deg) < 0.05f) 0f else deg
}

internal fun snapAngle90(rawDeg: Float, prevDeg: Float): Pair<Float, Boolean> {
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
    hasPendingTransform: Boolean,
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
    onCommitTransform: () -> Unit,
    onResetTransform: () -> Unit,
    onEdit: () -> Unit,
    onEditText: (() -> Unit)? = null,
    onFlipHorizontal: () -> Unit,
    onDuplicate: () -> Unit,
    onToggleLock: () -> Unit,
    onBringForward: () -> Unit,
    onDelete: () -> Unit,
    onGestureBegin: () -> Unit,
    onGestureUpdate: (dx: Float, dy: Float, scaleXPct: Float, scaleYPct: Float, rotDeg: Float, guides: List<SmartGuideLine>) -> Unit,
    onGestureRelease: () -> Unit,
    onTapOutside: (docX: Float, docY: Float) -> Unit,
    onCameraChanged: () -> Unit,
    modifier: Modifier = Modifier
) {
    if (canvasView == null || activeBounds == null) return
    @Suppress("UNUSED_VARIABLE")
    val rev = cameraRev

    val aabbW = (activeBounds.x1 - activeBounds.x0).toFloat()
    val aabbH = (activeBounds.y1 - activeBounds.y0).toFloat()
    if (aabbW < 2f || aabbH < 2f) return

    val baseW = if (activeBounds.orientedW >= 2f) activeBounds.orientedW else aabbW
    val baseH = if (activeBounds.orientedH >= 2f) activeBounds.orientedH else aabbH
    val baseCx = if (activeBounds.orientedW >= 2f) activeBounds.orientedCx else (activeBounds.x0 + activeBounds.x1) * 0.5f
    val baseCy = if (activeBounds.orientedH >= 2f) activeBounds.orientedCy else (activeBounds.y0 + activeBounds.y1) * 0.5f
    val baseRotDeg = activeBounds.rotDeg

    val activeSession = isDragging || hasPendingTransform
    val liveDx = if (activeSession) dragDx else 0f
    val liveDy = if (activeSession) dragDy else 0f
    val liveScaleX = if (activeSession) (dragScaleXPct / 100f).coerceIn(0.10f, 5.0f) else 1f
    val liveScaleY = if (activeSession) (dragScaleYPct / 100f).coerceIn(0.10f, 5.0f) else 1f
    val liveRotDeg = if (activeSession) dragRotDeg else 0f
    val totalRotDeg = baseRotDeg + liveRotDeg
    val totalRotRad = Math.toRadians(totalRotDeg.toDouble())

    val cxDoc = baseCx + liveDx
    val cyDoc = baseCy + liveDy
    val halfW = baseW * 0.5f * liveScaleX
    val halfH = baseH * 0.5f * liveScaleY
    val cosL = cos(totalRotRad).toFloat()
    val sinL = sin(totalRotRad).toFloat()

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
    val twoFingerMarginPx = with(density) { 12.dp.toPx() }
    val handleHitPx = with(density) { 20.dp.toPx() }

    // Rotation arm sits 28dp "above" pTop along the rotated box's local -Y axis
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
    val curTotalDx by rememberUpdatedState(dragDx)
    val curTotalDy by rememberUpdatedState(dragDy)
    val curTotalScaleX by rememberUpdatedState(dragScaleXPct)
    val curTotalScaleY by rememberUpdatedState(dragScaleYPct)
    val curTotalRot by rememberUpdatedState(dragRotDeg)

    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
        val viewW = with(density) { maxWidth.toPx() }
        val viewH = with(density) { maxHeight.toPx() }

        // 0. Non-Destructive Cumulative Direct Manipulation Touch Layer (v2.9.67):
        //    - Every gesture builds on the cumulative directTotal* values without raster baking!
        //    - Local rotated-box axes prevent any shear/diagonal collapse when stretching after rotation.
        Box(
            modifier = Modifier
                .fillMaxSize()
                .pointerInput(activeBounds.layerId, docWidth, docHeight) {
                    awaitPointerEventScope {
                        while (true) {
                            val down = awaitFirstDown(requireUnconsumed = false)
                            down.consume()
                            val b = curBounds
                            val locked = curLocked
                            val initDx = curTotalDx
                            val initDy = curTotalDy
                            val initScaleX = curTotalScaleX.coerceIn(10f, 500f)
                            val initScaleY = curTotalScaleY.coerceIn(10f, 500f)
                            val initRot = curTotalRot

                            val bW = if (b.orientedW >= 2f) b.orientedW else (b.x1 - b.x0).toFloat().coerceAtLeast(2f)
                            val bH = if (b.orientedH >= 2f) b.orientedH else (b.y1 - b.y0).toFloat().coerceAtLeast(2f)
                            val bBaseCx = if (b.orientedW >= 2f) b.orientedCx else (b.x0 + b.x1) * 0.5f
                            val bBaseCy = if (b.orientedH >= 2f) b.orientedCy else (b.y0 + b.y1) * 0.5f
                            val bBaseRot = b.rotDeg
                            val initHalfW = bW * 0.5f * (initScaleX / 100f)
                            val initHalfH = bH * 0.5f * (initScaleY / 100f)
                            val initCxDoc = bBaseCx + initDx
                            val initCyDoc = bBaseCy + initDy
                            val initRotRad = Math.toRadians((bBaseRot + initRot).toDouble())
                            val cInit = cos(initRotRad).toFloat()
                            val sInit = sin(initRotRad).toFloat()

                            fun initCornerScreen(lx: Float, ly: Float): Offset {
                                val rx = lx * cInit - ly * sInit
                                val ry = lx * sInit + ly * cInit
                                val (sx, sy) = canvasView.docToScreen(initCxDoc + rx, initCyDoc + ry)
                                return Offset(sx, sy)
                            }

                            val h0 = initCornerScreen(-initHalfW, -initHalfH)
                            val h1 = initCornerScreen(initHalfW, -initHalfH)
                            val h2 = initCornerScreen(initHalfW, initHalfH)
                            val h3 = initCornerScreen(-initHalfW, initHalfH)
                            val h4 = Offset((h0.x + h1.x) * 0.5f, (h0.y + h1.y) * 0.5f)
                            val h5 = Offset((h1.x + h2.x) * 0.5f, (h1.y + h2.y) * 0.5f)
                            val h6 = Offset((h2.x + h3.x) * 0.5f, (h2.y + h3.y) * 0.5f)
                            val h7 = Offset((h3.x + h0.x) * 0.5f, (h3.y + h0.y) * 0.5f)
                            val uV = Offset(h0.x - h3.x, h0.y - h3.y)
                            val uL = hypot(uV.x.toDouble(), uV.y.toDouble()).toFloat().coerceAtLeast(1f)
                            val h8 = Offset(h4.x + (uV.x / uL) * rotArmPx, h4.y + (uV.y / uL) * rotArmPx)
                            val handles = listOf(h0, h1, h2, h3, h4, h5, h6, h7, h8)

                            val (boxCx, boxCy) = canvasView.docToScreen(initCxDoc, initCyDoc)
                            val totalScreenRotRad = initRotRad + canvasView.getRotationRad().toDouble()
                            val cosNeg = cos(-totalScreenRotRad).toFloat()
                            val sinNeg = sin(-totalScreenRotRad).toFloat()

                            val screenHalfW = hypot((h1.x - h0.x).toDouble(), (h1.y - h0.y).toDouble()).toFloat() * 0.5f
                            val screenHalfH = hypot((h3.x - h0.x).toDouble(), (h3.y - h0.y).toDouble()).toFloat() * 0.5f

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
                            val relX0 = down.position.x - boxCx
                            val relY0 = down.position.y - boxCy
                            val localX0 = relX0 * cosNeg - relY0 * sinNeg
                            val localY0 = relX0 * sinNeg + relY0 * cosNeg
                            val startInside = !locked && (
                                grab >= 0 ||
                                    (abs(localX0) <= screenHalfW && abs(localY0) <= screenHalfH)
                                )

                            val initDist = hypot(relX0.toDouble(), relY0.toDouble()).toFloat().coerceAtLeast(24f)
                            val initAng = atan2(relY0.toDouble(), relX0.toDouble()).toFloat()

                            var prevSingle = down.position
                            var totalSingleMove = 0f
                            var gestureStarted = false
                            var rawDx = initDx
                            var rawDy = initDy
                            var curDx = initDx
                            var curDy = initDy
                            var curScaleXPct = initScaleX
                            var curScaleYPct = initScaleY
                            var curRotDeg = initRot
                            var wasSnapX = false
                            var wasSnapY = false

                            var twoFingerMode = 0 // 0=none, 1=layer pinch/rotate, 2=canvas pinch/pan
                            var hadTwoFinger = false
                            var initTwoDist = 1f
                            var initTwoAng = 0f
                            var initTwoScaleX = initScaleX
                            var initTwoScaleY = initScaleY
                            var initTwoRot = initRot
                            var prevTwoDist = 1f
                            var prevTwoAng = 0f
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
                                        // Release ONLY ends the drag state — keeps cumulative non-destructive preview!
                                        onGestureRelease()
                                    } else if (!hadTwoFinger && totalSingleMove < 12f && !startInside) {
                                        val (tapDocX, tapDocY) = canvasView.screenToDoc(down.position.x, down.position.y)
                                        onTapOutside(tapDocX, tapDocY)
                                    }
                                    break
                                }

                                if (pressed.size >= 2) {
                                    hadTwoFinger = true
                                    val a0 = pressed[0].position
                                    val a1 = pressed[1].position
                                    val mid = Offset((a0.x + a1.x) * 0.5f, (a0.y + a1.y) * 0.5f)
                                    val dist = hypot((a1.x - a0.x).toDouble(), (a1.y - a0.y).toDouble()).toFloat().coerceAtLeast(1f)
                                    val ang = atan2((a1.y - a0.y).toDouble(), (a1.x - a0.x).toDouble()).toFloat()

                                    if (twoFingerMode == 0) {
                                        val a0RelX = a0.x - boxCx
                                        val a0RelY = a0.y - boxCy
                                        val a0LocX = a0RelX * cosNeg - a0RelY * sinNeg
                                        val a0LocY = a0RelX * sinNeg + a0RelY * cosNeg
                                        val a1RelX = a1.x - boxCx
                                        val a1RelY = a1.y - boxCy
                                        val a1LocX = a1RelX * cosNeg - a1RelY * sinNeg
                                        val a1LocY = a1RelX * sinNeg + a1RelY * cosNeg
                                        val p0In = abs(a0LocX) <= screenHalfW + twoFingerMarginPx &&
                                            abs(a0LocY) <= screenHalfH + twoFingerMarginPx
                                        val p1In = abs(a1LocX) <= screenHalfW + twoFingerMarginPx &&
                                            abs(a1LocY) <= screenHalfH + twoFingerMarginPx
                                        twoFingerMode = if (!locked && p0In && p1In) 1 else 2
                                        if (twoFingerMode == 1) ensureGestureStarted()
                                        initTwoDist = dist.coerceAtLeast(24f)
                                        initTwoAng = ang
                                        initTwoScaleX = curScaleXPct
                                        initTwoScaleY = curScaleYPct
                                        initTwoRot = curRotDeg
                                        prevTwoDist = dist
                                        prevTwoAng = ang
                                        prevMid = mid
                                    } else {
                                        val dPan = mid - prevMid
                                        if (twoFingerMode == 1) {
                                            val z = canvasView.getCurrentZoom().coerceAtLeast(0.05f)
                                            val factor = (dist / initTwoDist).coerceIn(0.10f, 5.0f)
                                            curScaleXPct = (initTwoScaleX * factor).coerceIn(10f, 500f)
                                            curScaleYPct = (initTwoScaleY * factor).coerceIn(10f, 500f)
                                            val cRot = canvasView.getRotationRad()
                                            val cR = cos(-cRot)
                                            val sR = sin(-cRot)
                                            rawDx += (dPan.x * cR - dPan.y * sR) / z
                                            rawDy += (dPan.x * sR + dPan.y * cR) / z
                                            curDx = rawDx
                                            curDy = rawDy

                                            var dAng = Math.toDegrees((ang - initTwoAng).toDouble()).toFloat()
                                            if (dAng > 180f) dAng -= 360f
                                            if (dAng < -180f) dAng += 360f
                                            val (snappedTotal, trig) = snapAngle90(bBaseRot + initTwoRot + dAng, normalizeDeg(bBaseRot + curRotDeg))
                                            if (trig) haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                            curRotDeg = normalizeDeg(snappedTotal - bBaseRot)
                                            onGestureUpdate(curDx, curDy, curScaleXPct, curScaleYPct, curRotDeg, emptyList())
                                        } else {
                                            val step = (dist / prevTwoDist.coerceAtLeast(16f)).coerceIn(0.88f, 1.14f)
                                            val dRot = ang - prevTwoAng
                                            canvasView.applyExternalPinchPan(step, dPan.x, dPan.y, mid.x, mid.y, dRot)
                                            onCameraChanged()
                                        }
                                        prevTwoDist = dist
                                        prevTwoAng = ang
                                        prevMid = mid
                                    }
                                    pressed.forEach { it.consume() }
                                } else if (twoFingerMode != 0) {
                                    // Transitioning from 2 fingers down to 1 finger: cleanly reset so next pinch starts fresh!
                                    twoFingerMode = 0
                                    prevSingle = pressed[0].position
                                    pressed[0].consume()
                                } else {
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
                                                        // 4 Corners: proportional zero-jump scale on top of initScaleX/Y
                                                        val dNow = hypot((ch.position.x - boxCx).toDouble(), (ch.position.y - boxCy).toDouble()).toFloat()
                                                        val factor = (dNow / initDist).coerceIn(0.10f, 5.0f)
                                                        curScaleXPct = (initScaleX * factor).coerceIn(10f, 500f)
                                                        curScaleYPct = (initScaleY * factor).coerceIn(10f, 500f)
                                                        onGestureUpdate(curDx, curDy, curScaleXPct, curScaleYPct, curRotDeg, emptyList())
                                                    }
                                                    5, 7 -> {
                                                        // Right / Left green handles: local-X stretch (zero shear even when rotated!)
                                                        val rx = ch.position.x - boxCx
                                                        val ry = ch.position.y - boxCy
                                                        val localXNow = rx * cosNeg - ry * sinNeg
                                                        val factorX = (abs(localXNow) / abs(localX0).coerceAtLeast(20f)).coerceIn(0.10f, 5.0f)
                                                        curScaleXPct = (initScaleX * factorX).coerceIn(10f, 500f)
                                                        onGestureUpdate(curDx, curDy, curScaleXPct, curScaleYPct, curRotDeg, emptyList())
                                                    }
                                                    4, 6 -> {
                                                        // Top / Bottom green handles: local-Y stretch (zero shear even when rotated!)
                                                        val rx = ch.position.x - boxCx
                                                        val ry = ch.position.y - boxCy
                                                        val localYNow = rx * sinNeg + ry * cosNeg
                                                        val factorY = (abs(localYNow) / abs(localY0).coerceAtLeast(20f)).coerceIn(0.10f, 5.0f)
                                                        curScaleYPct = (initScaleY * factorY).coerceIn(10f, 500f)
                                                        onGestureUpdate(curDx, curDy, curScaleXPct, curScaleYPct, curRotDeg, emptyList())
                                                    }
                                                    8 -> {
                                                        // Rotation arm handle: smooth 360° cumulative rotation with 4° snap
                                                        val curAng = atan2((ch.position.y - boxCy).toDouble(), (ch.position.x - boxCx).toDouble()).toFloat()
                                                        var dAng = Math.toDegrees((curAng - initAng).toDouble()).toFloat()
                                                        if (dAng > 180f) dAng -= 360f
                                                        if (dAng < -180f) dAng += 360f
                                                        val (snappedTotal, trig) = snapAngle90(bBaseRot + initRot + dAng, normalizeDeg(bBaseRot + curRotDeg))
                                                        if (trig) haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                        curRotDeg = normalizeDeg(snappedTotal - bBaseRot)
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
                                                        val pureMove = abs(curScaleXPct - 100f) < 0.05f &&
                                                            abs(curScaleYPct - 100f) < 0.05f &&
                                                            abs(curRotDeg) < 0.05f
                                                        val snap = computeDirectSmartSnap(
                                                            active = b,
                                                            rawDx = rawDx,
                                                            rawDy = rawDy,
                                                            docW = curDocW,
                                                            docH = curDocH,
                                                            others = curOthers,
                                                            zoom = z,
                                                            isPureMove = pureMove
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

        // 1. Live non-destructive original-pixel layer bitmap preview + Smart Guides + Selection Box + 8 Round Handles + Top Rotation Arm
        Canvas(modifier = Modifier.fillMaxSize()) {
            if (activeSession && dragPreviewBitmap != null) {
                // dragPreviewBitmap is already rendered at baseRotDeg in its AABB (aabbW x aabbH),
                // so draw it with ONLY the live delta rotation (liveRotDeg) to avoid double-rotation or cropping!
                val z = canvasView.getCurrentZoom().coerceAtLeast(0.05f)
                val basePreviewW = (aabbW * z).coerceAtLeast(1f)
                val basePreviewH = (aabbH * z).coerceAtLeast(1f)
                val aabbCxDoc = (activeBounds.x0 + activeBounds.x1) * 0.5f + liveDx
                val aabbCyDoc = (activeBounds.y0 + activeBounds.y1) * 0.5f + liveDy
                val (scx, scy) = canvasView.docToScreen(aabbCxDoc, aabbCyDoc)
                val canvasRotDeg = Math.toDegrees(canvasView.getRotationRad().toDouble()).toFloat()
                withTransform({
                    translate(left = scx, top = scy)
                    rotate(degrees = canvasRotDeg + baseRotDeg + liveRotDeg, pivot = Offset.Zero)
                    scale(scaleX = liveScaleX, scaleY = liveScaleY, pivot = Offset.Zero)
                    rotate(degrees = -baseRotDeg, pivot = Offset.Zero)
                }) {
                    drawImage(
                        image = dragPreviewBitmap,
                        dstOffset = IntOffset((-basePreviewW * 0.5f).roundToInt(), (-basePreviewH * 0.5f).roundToInt()),
                        dstSize = IntSize(basePreviewW.roundToInt().coerceAtLeast(1), basePreviewH.roundToInt().coerceAtLeast(1))
                    )
                }
            }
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

            // 4 Edge Midpoint Round Handles (4..7): green fill + white ring (local X/Y stretch)
            if (!isLocked) {
                for (m in listOf(pTop, pRight, pBottom, pLeft)) {
                    drawCircle(color = greenStretch, radius = 8f, center = m)
                    drawCircle(color = Color.White, radius = 8f, center = m, style = Stroke(width = 2f))
                }
            }
        }

        // 2b. Live Scale & Rotation HUD pill pinned to TopStart (central TopStart HUD slot, zero overlap)
        if (activeSession && (abs(dragScaleXPct - 100f) >= 0.5f || abs(dragScaleYPct - 100f) >= 0.5f || abs(dragRotDeg) >= 0.5f)) {
            val displayRotDeg = normalizeDeg(baseRotDeg + dragRotDeg).roundToInt()
            val infoText = if (abs(dragScaleXPct - dragScaleYPct) < 1f) {
                "${dragScaleXPct.roundToInt()}% • ${displayRotDeg}°"
            } else {
                "${dragScaleXPct.roundToInt()}%×${dragScaleYPct.roundToInt()}% • ${displayRotDeg}°"
            }
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .padding(top = topHudOffset, start = 12.dp, end = 160.dp),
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

        // 3. Compact Floating Contextual Icon Bar above (or below) the selected layer
        var moreMenuOpen by remember { mutableStateOf(false) }
        LaunchedEffect(isDragging) {
            if (isDragging) moreMenuOpen = false
        }
        if (showFloatingBar && !isDragging) {
            val buttonCount = 2 + // Duplicate + More
                (if (hasPendingTransform) 1 else 0) +
                (if (isTextLayer && onEditText != null) 1 else 0) +
                (if (canDelete) 1 else 0)
            val estBarWdp = (buttonCount * 38f + 12f).coerceIn(120f, 240f)
            val barWpx = min(with(density) { estBarWdp.dp.toPx() }, (viewW - with(density) { 24.dp.toPx() }).coerceAtLeast(120f))
            val barHpx = with(density) { 34.dp.toPx() }
            val marginPx = with(density) { 10.dp.toPx() }
            val topSafePx = with(density) { 78.dp.toPx() }
            val bottomSafePx = viewH - with(density) { 150.dp.toPx() }
            val boxH = (maxY - minY).coerceAtLeast(0f)
            val isTallBox = boxH > (bottomSafePx - topSafePx).coerceAtLeast(1f) * 0.65f

            val centerX = if (isTallBox) viewW * 0.5f else (minX + maxX) * 0.5f
            val barX = (centerX - barWpx * 0.5f).coerceIn(marginPx, (viewW - barWpx - marginPx).coerceAtLeast(marginPx))
            val preferredAboveY = minY - barHpx - marginPx
            val barY = when {
                isTallBox -> topSafePx
                preferredAboveY >= topSafePx -> preferredAboveY
                else -> (maxY + marginPx).coerceIn(topSafePx, bottomSafePx.coerceAtLeast(topSafePx))
            }

            Box(
                modifier = Modifier.offset { IntOffset(barX.roundToInt(), barY.roundToInt()) }
            ) {
                Surface(
                    modifier = Modifier.widthIn(max = 240.dp),
                    shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
                    color = StudioDesignTokens.Surface1.copy(alpha = 0.88f),
                    shadowElevation = 4.dp,
                    border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder)
                ) {
                    Row(
                        modifier = Modifier
                            .height(34.dp)
                            .padding(horizontal = 4.dp),
                        horizontalArrangement = Arrangement.spacedBy(0.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        if (hasPendingTransform) {
                            FloatingContextIconButton(
                                icon = Icons.Default.Check,
                                description = "Uygula",
                                tint = StudioDesignTokens.Accent,
                                onClick = onCommitTransform
                            )
                        }
                        if (isTextLayer && onEditText != null) {
                            FloatingContextIconButton(
                                icon = Icons.Default.Edit,
                                description = "Metni Düzenle",
                                tint = StudioDesignTokens.Accent,
                                onClick = onEditText
                            )
                        }
                        FloatingContextIconButton(
                            icon = Icons.Default.ContentCopy,
                            description = "Çoğalt",
                            tint = StudioDesignTokens.TextPrimary,
                            onClick = onDuplicate
                        )
                        if (canDelete) {
                            FloatingContextIconButton(
                                icon = Icons.Default.DeleteOutline,
                                description = "Sil",
                                tint = Color(0xFFFF7A7A),
                                onClick = onDelete
                            )
                        }
                        FloatingContextIconButton(
                            icon = Icons.Default.MoreHoriz,
                            description = "Diğer İşlemler",
                            tint = StudioDesignTokens.TextPrimary,
                            onClick = { moreMenuOpen = true }
                        )
                    }
                }
                DropdownMenu(
                    expanded = moreMenuOpen,
                    onDismissRequest = { moreMenuOpen = false }
                ) {
                    if (hasPendingTransform) {
                        DropdownMenuItem(
                            text = { Text("Sıfırla", fontSize = 12.sp) },
                            leadingIcon = { Icon(Icons.Default.Refresh, contentDescription = null, modifier = Modifier.size(16.dp)) },
                            onClick = { moreMenuOpen = false; onResetTransform() }
                        )
                    }
                    DropdownMenuItem(
                        text = { Text("Dönüştür", fontSize = 12.sp) },
                        leadingIcon = { Icon(Icons.Default.OpenWith, contentDescription = null, modifier = Modifier.size(16.dp)) },
                        onClick = { moreMenuOpen = false; onEdit() }
                    )
                    DropdownMenuItem(
                        text = { Text("Yatay Çevir", fontSize = 12.sp) },
                        leadingIcon = { Icon(Icons.Default.Flip, contentDescription = null, modifier = Modifier.size(16.dp)) },
                        onClick = { moreMenuOpen = false; onFlipHorizontal() }
                    )
                    DropdownMenuItem(
                        text = { Text(if (isLocked) "Kilidi Aç" else "Kilitle", fontSize = 12.sp) },
                        leadingIcon = {
                            Icon(
                                if (isLocked) Icons.Default.LockOpen else Icons.Default.Lock,
                                contentDescription = null,
                                modifier = Modifier.size(16.dp)
                            )
                        },
                        onClick = { moreMenuOpen = false; onToggleLock() }
                    )
                    DropdownMenuItem(
                        text = { Text("Öne Getir", fontSize = 12.sp) },
                        leadingIcon = { Icon(Icons.Default.FlipToFront, contentDescription = null, modifier = Modifier.size(16.dp)) },
                        onClick = { moreMenuOpen = false; onBringForward() }
                    )
                }
            }
        }
    }
}

@Composable
private fun FloatingContextIconButton(
    icon: ImageVector,
    description: String,
    tint: Color,
    onClick: () -> Unit
) {
    Box(
        modifier = Modifier
            .size(width = 38.dp, height = 34.dp)
            .clip(RoundedCornerShape(StudioDesignTokens.RadiusPill))
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center
    ) {
        Icon(
            imageVector = icon,
            contentDescription = description,
            tint = tint,
            modifier = Modifier.size(17.dp)
        )
    }
}
