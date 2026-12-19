package com.kastamonushop.app

import android.graphics.Color as AndroidColor
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.hideLoupe
import com.kastamonushop.app.viewmodel.loadActiveLayerPreview
import com.kastamonushop.app.viewmodel.updateLoupe
import com.kastamonushop.app.viewmodel.updateProxyContentAwareMove
import com.kastamonushop.app.viewmodel.updateProxyGradientPro
import com.kastamonushop.app.viewmodel.updateProxyTransformPro
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.roundToInt
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import uniffi.kastamonushop_ffi.SelectionBounds

@Composable
internal fun BoxScope.StudioCropTransformOverlays(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    activeLayerPrev: Pair<SelectionBounds, ImageBitmap?>?
) {
    val density = LocalDensity.current
        // 60 FPS Dashed Mirror Axis Overlay with Finger Drag Handle
        if (s.activePanel == BottomPanel.MIRROR_EDIT) {
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            val viewRef = s.canvasViewRef
            val tick = s.cameraTick
            if (viewRef != null && tick >= 0) {
                val (p0, p1) = if (s.selectedMirrorMode.isVerticalAxis) {
                    val ax = docW * s.mirrorAxisRatio
                    viewRef.docToScreen(ax, 0f) to viewRef.docToScreen(ax, docH)
                } else {
                    val ay = docH * s.mirrorAxisRatio
                    viewRef.docToScreen(0f, ay) to viewRef.docToScreen(docW, ay)
                }
                val midX = (p0.first + p1.first) * 0.5f
                val midY = (p0.second + p1.second) * 0.5f
                Canvas(modifier = Modifier.fillMaxSize()) {
                    val dash = PathEffect.dashPathEffect(floatArrayOf(18f, 12f))
                    drawLine(
                        color = Color(0x99000000),
                        start = Offset(p0.first, p0.second),
                        end = Offset(p1.first, p1.second),
                        strokeWidth = 6f,
                        pathEffect = dash
                    )
                    drawLine(
                        color = Color.White,
                        start = Offset(p0.first, p0.second),
                        end = Offset(p1.first, p1.second),
                        strokeWidth = 3f,
                        pathEffect = dash
                    )
                    // Center drag handle ring so user knows they can drag right on the photo
                    drawCircle(color = Color(0xCC19191E), radius = 16f, center = Offset(midX, midY))
                    drawCircle(color = Color.White, radius = 16f, center = Offset(midX, midY), style = Stroke(width = 3f))
                    drawCircle(color = Color(0xFF4F9CFF), radius = 6f, center = Offset(midX, midY))
                }
            }
        }
        // v2.9.90 Root-Fixed Crop Physics (Zero Auto-Zoom, Signed Projection, Dynamic Hit Area, Outer Pan)
        if (s.activePanel == BottomPanel.CROP_RATIO_EDIT) {
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            val viewRef = s.canvasViewRef
            val tick = s.cameraTick
            val cropHaptic = androidx.compose.ui.platform.LocalHapticFeedback.current
            val outerHitPx = with(density) { 52.dp.toPx() }
            val minCornerInnerPx = with(density) { 18.dp.toPx() }
            val minEdgeInnerPx = with(density) { 14.dp.toPx() }
            if (viewRef != null && tick >= 0) {
                val (sx0, sy0) = viewRef.docToScreen(docW * s.cropNormL, docH * s.cropNormT)
                val (sx1, sy1) = viewRef.docToScreen(docW * s.cropNormR, docH * s.cropNormB)
                val left = min(sx0, sx1)
                val top = min(sy0, sy1)
                val boxW = abs(sx1 - sx0)
                val boxH = abs(sy1 - sy0)
                Canvas(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(docW, docH, s.cropFreeMode, s.selectedCropPreset, outerHitPx) {
                            awaitPointerEventScope {
                                while (true) {
                                    val firstDown = awaitFirstDown(requireUnconsumed = false)
                                    val pos0 = firstDown.position
                                    val (curX0, curY0) = viewRef.docToScreen(docW * s.cropNormL, docH * s.cropNormT)
                                    val (curX1, curY1) = viewRef.docToScreen(docW * s.cropNormR, docH * s.cropNormB)
                                    val cL = min(curX0, curX1)
                                    val cT = min(curY0, curY1)
                                    val cR = kotlin.math.max(curX0, curX1)
                                    val cB = kotlin.math.max(curY0, curY1)
                                    val curW = (cR - cL).coerceAtLeast(1f)
                                    val curH = (cB - cT).coerceAtLeast(1f)
                                    val isInsideBox = pos0.x in cL..cR && pos0.y in cT..cB
                                    val cornerHit = if (isInsideBox) {
                                        min(outerHitPx, min(curW, curH) * 0.28f).coerceAtLeast(minCornerInnerPx)
                                    } else {
                                        outerHitPx
                                    }
                                    val edgeBand = if (isInsideBox) {
                                        min(outerHitPx * 0.65f, min(curW, curH) * 0.20f).coerceAtLeast(minEdgeInnerPx)
                                    } else {
                                        outerHitPx * 0.80f
                                    }
                                    val midX = (cL + cR) * 0.5f
                                    val midY = (cT + cB) * 0.5f
                                    val corners = listOf(Offset(cL, cT), Offset(cR, cT), Offset(cR, cB), Offset(cL, cB))
                                    val edges = listOf(
                                        5 to Offset(midX, cT),
                                        6 to Offset(cR, midY),
                                        7 to Offset(midX, cB),
                                        8 to Offset(cL, midY)
                                    )
                                    var bestTarget = -1
                                    var bestDist = cornerHit
                                    corners.forEachIndexed { i, c ->
                                        val d = kotlin.math.hypot((pos0.x - c.x).toDouble(), (pos0.y - c.y).toDouble()).toFloat()
                                        if (d < bestDist) { bestDist = d; bestTarget = i }
                                    }
                                    if (bestTarget == -1) {
                                        var bestEdgeDist = edgeBand
                                        edges.forEach { (id, pt) ->
                                            val d = kotlin.math.hypot((pos0.x - pt.x).toDouble(), (pos0.y - pt.y).toDouble()).toFloat()
                                            if (d < bestEdgeDist) { bestEdgeDist = d; bestTarget = id }
                                        }
                                        if (bestTarget == -1) {
                                            val dTop = if (pos0.x in (cL - edgeBand)..(cR + edgeBand)) abs(pos0.y - cT) else Float.MAX_VALUE
                                            val dRight = if (pos0.y in (cT - edgeBand)..(cB + edgeBand)) abs(pos0.x - cR) else Float.MAX_VALUE
                                            val dBottom = if (pos0.x in (cL - edgeBand)..(cR + edgeBand)) abs(pos0.y - cB) else Float.MAX_VALUE
                                            val dLeft = if (pos0.y in (cT - edgeBand)..(cB + edgeBand)) abs(pos0.x - cL) else Float.MAX_VALUE
                                            val minE = min(min(dTop, dRight), min(dBottom, dLeft))
                                            if (minE < edgeBand) {
                                                bestTarget = when (minE) {
                                                    dTop -> 5
                                                    dRight -> 6
                                                    dBottom -> 7
                                                    else -> 8
                                                }
                                            }
                                        }
                                    }
                                    val (dx0, dy0) = viewRef.screenToDoc(pos0.x, pos0.y)
                                    var lastDocX = dx0
                                    var lastDocY = dy0
                                    var lastScreenX = pos0.x
                                    var lastScreenY = pos0.y
                                    val dragTarget = when {
                                        bestTarget in 0..3 || bestTarget in 5..8 -> bestTarget
                                        isInsideBox -> 4
                                        else -> -1
                                    }
                                    if (dragTarget in 0..3 || dragTarget in 5..8) {
                                        cropHaptic.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                                    }
                                    val handleDocX = when (dragTarget) {
                                        0, 3, 8 -> s.cropNormL * docW
                                        1, 2, 6 -> s.cropNormR * docW
                                        else -> dx0
                                    }
                                    val handleDocY = when (dragTarget) {
                                        0, 1, 5 -> s.cropNormT * docH
                                        2, 3, 7 -> s.cropNormB * docH
                                        else -> dy0
                                    }
                                    val grabOffsetDocX = dx0 - handleDocX
                                    val grabOffsetDocY = dy0 - handleDocY
                                    var pinchActive = false
                                    var prevDist = 0f
                                    var prevAng = 0f
                                    var prevCentroid = Offset.Zero

                                    while (true) {
                                        val ev = awaitPointerEvent()
                                        val pressed = ev.changes.filter { it.pressed }
                                        if (pressed.isEmpty()) break
                                        if (pressed.size >= 2) {
                                            val p0 = pressed[0].position
                                            val p1 = pressed[1].position
                                            val dist = kotlin.math.hypot((p1.x - p0.x).toDouble(), (p1.y - p0.y).toDouble()).toFloat().coerceAtLeast(1f)
                                            val ang = kotlin.math.atan2((p1.y - p0.y).toDouble(), (p1.x - p0.x).toDouble()).toFloat()
                                            val centroid = Offset((p0.x + p1.x) * 0.5f, (p0.y + p1.y) * 0.5f)
                                            if (pinchActive && prevDist > 1f) {
                                                val zf = (dist / prevDist).coerceIn(0.85f, 1.18f)
                                                val dRot = ang - prevAng
                                                viewRef.applyExternalPinchPan(zf, centroid.x - prevCentroid.x, centroid.y - prevCentroid.y, centroid.x, centroid.y, dRot)
                                            }
                                            prevDist = dist
                                            prevAng = ang
                                            prevCentroid = centroid
                                            pinchActive = true
                                            pressed.forEach { it.consume() }
                                        } else if (!pinchActive && dragTarget == -1) {
                                            val ch = pressed[0]
                                            ch.consume()
                                            val panDx = ch.position.x - lastScreenX
                                            val panDy = ch.position.y - lastScreenY
                                            lastScreenX = ch.position.x
                                            lastScreenY = ch.position.y
                                            if (abs(panDx) > 0.25f || abs(panDy) > 0.25f) {
                                                viewRef.applyExternalPinchPan(1f, panDx, panDy, ch.position.x, ch.position.y)
                                            }
                                        } else if (!pinchActive) {
                                            val ch = pressed[0]
                                            ch.consume()
                                            val (dx, dy) = viewRef.screenToDoc(ch.position.x, ch.position.y)
                                            val minFrac = 0.08f
                                            val lockedRatio = if (s.cropFreeMode) null else (s.selectedCropPreset.ratio ?: (docW / docH.coerceAtLeast(1f)))
                                            if (dragTarget == 4) {
                                                val dnx = (dx - lastDocX) / docW
                                                val dny = (dy - lastDocY) / docH
                                                lastDocX = dx
                                                lastDocY = dy
                                                val wFrac = s.cropNormR - s.cropNormL
                                                val hFrac = s.cropNormB - s.cropNormT
                                                val nl = (s.cropNormL + dnx).coerceIn(0f, (1f - wFrac).coerceAtLeast(0f))
                                                val nt = (s.cropNormT + dny).coerceIn(0f, (1f - hFrac).coerceAtLeast(0f))
                                                s.cropNormL = nl; s.cropNormR = nl + wFrac
                                                s.cropNormT = nt; s.cropNormB = nt + hFrac
                                            } else {
                                                val adjX = dx - grabOffsetDocX
                                                val adjY = dy - grabOffsetDocY
                                                val nx = (adjX / docW).coerceIn(0f, 1f)
                                                val ny = (adjY / docH).coerceIn(0f, 1f)
                                                if (lockedRatio == null) {
                                                    when (dragTarget) {
                                                        0 -> { s.cropNormL = nx.coerceAtMost(s.cropNormR - minFrac); s.cropNormT = ny.coerceAtMost(s.cropNormB - minFrac) }
                                                        1 -> { s.cropNormR = nx.coerceAtLeast(s.cropNormL + minFrac); s.cropNormT = ny.coerceAtMost(s.cropNormB - minFrac) }
                                                        2 -> { s.cropNormR = nx.coerceAtLeast(s.cropNormL + minFrac); s.cropNormB = ny.coerceAtLeast(s.cropNormT + minFrac) }
                                                        3 -> { s.cropNormL = nx.coerceAtMost(s.cropNormR - minFrac); s.cropNormB = ny.coerceAtLeast(s.cropNormT + minFrac) }
                                                        5 -> { s.cropNormT = ny.coerceAtMost(s.cropNormB - minFrac) }
                                                        6 -> { s.cropNormR = nx.coerceAtLeast(s.cropNormL + minFrac) }
                                                        7 -> { s.cropNormB = ny.coerceAtLeast(s.cropNormT + minFrac) }
                                                        8 -> { s.cropNormL = nx.coerceAtMost(s.cropNormR - minFrac) }
                                                    }
                                                } else if (dragTarget in 0..3) {
                                                    val anchorX = if (dragTarget == 0 || dragTarget == 3) s.cropNormR * docW else s.cropNormL * docW
                                                    val anchorY = if (dragTarget == 0 || dragTarget == 1) s.cropNormB * docH else s.cropNormT * docH
                                                    val signedW = if (dragTarget == 0 || dragTarget == 3) (anchorX - adjX) else (adjX - anchorX)
                                                    val signedH = if (dragTarget == 0 || dragTarget == 1) (anchorY - adjY) else (adjY - anchorY)
                                                    val projW = ((signedW + signedH * lockedRatio) * 0.5f).coerceAtLeast(docW * minFrac)
                                                    val projH = (projW / lockedRatio).coerceAtLeast(docH * minFrac)
                                                    val maxW = if (dragTarget == 0 || dragTarget == 3) anchorX else (docW - anchorX)
                                                    val maxH = if (dragTarget == 0 || dragTarget == 1) anchorY else (docH - anchorY)
                                                    val scaleFit = min(1f, min(maxW / projW.coerceAtLeast(1f), maxH / projH.coerceAtLeast(1f)))
                                                    val fw = (projW * scaleFit) / docW
                                                    val fh = (projH * scaleFit) / docH
                                                    when (dragTarget) {
                                                        0 -> { s.cropNormL = (s.cropNormR - fw).coerceIn(0f, 1f); s.cropNormT = (s.cropNormB - fh).coerceIn(0f, 1f) }
                                                        1 -> { s.cropNormR = (s.cropNormL + fw).coerceIn(0f, 1f); s.cropNormT = (s.cropNormB - fh).coerceIn(0f, 1f) }
                                                        2 -> { s.cropNormR = (s.cropNormL + fw).coerceIn(0f, 1f); s.cropNormB = (s.cropNormT + fh).coerceIn(0f, 1f) }
                                                        3 -> { s.cropNormL = (s.cropNormR - fw).coerceIn(0f, 1f); s.cropNormB = (s.cropNormT + fh).coerceIn(0f, 1f) }
                                                    }
                                                } else {
                                                    // Locked-aspect edge drag with signed distance (never flips across opposite edge)
                                                    when (dragTarget) {
                                                        5, 7 -> {
                                                            val anchorY = if (dragTarget == 5) s.cropNormB * docH else s.cropNormT * docH
                                                            val maxH = if (dragTarget == 5) anchorY else (docH - anchorY)
                                                            val centerX = (s.cropNormL + s.cropNormR) * 0.5f * docW
                                                            val maxW = min(centerX, docW - centerX) * 2f
                                                            val signedH = (if (dragTarget == 5) (anchorY - adjY) else (adjY - anchorY)).coerceAtLeast(docH * minFrac)
                                                            val rawW = (signedH * lockedRatio).coerceAtLeast(docW * minFrac)
                                                            val scaleFit = min(1f, min(maxW / rawW.coerceAtLeast(1f), maxH / signedH.coerceAtLeast(1f)))
                                                            val fw = (rawW * scaleFit) / docW
                                                            val fh = (signedH * scaleFit) / docH
                                                            val cnx = (s.cropNormL + s.cropNormR) * 0.5f
                                                            s.cropNormL = (cnx - fw * 0.5f).coerceIn(0f, (1f - fw).coerceAtLeast(0f))
                                                            s.cropNormR = (s.cropNormL + fw).coerceIn(0f, 1f)
                                                            if (dragTarget == 5) s.cropNormT = (s.cropNormB - fh).coerceIn(0f, 1f)
                                                            else s.cropNormB = (s.cropNormT + fh).coerceIn(0f, 1f)
                                                        }
                                                        6, 8 -> {
                                                            val anchorX = if (dragTarget == 8) s.cropNormR * docW else s.cropNormL * docW
                                                            val maxW = if (dragTarget == 8) anchorX else (docW - anchorX)
                                                            val centerY = (s.cropNormT + s.cropNormB) * 0.5f * docH
                                                            val maxH = min(centerY, docH - centerY) * 2f
                                                            val signedW = (if (dragTarget == 8) (anchorX - adjX) else (adjX - anchorX)).coerceAtLeast(docW * minFrac)
                                                            val rawH = (signedW / lockedRatio).coerceAtLeast(docH * minFrac)
                                                            val scaleFit = min(1f, min(maxW / signedW.coerceAtLeast(1f), maxH / rawH.coerceAtLeast(1f)))
                                                            val fw = (signedW * scaleFit) / docW
                                                            val fh = (rawH * scaleFit) / docH
                                                            val cny = (s.cropNormT + s.cropNormB) * 0.5f
                                                            s.cropNormT = (cny - fh * 0.5f).coerceIn(0f, (1f - fh).coerceAtLeast(0f))
                                                            s.cropNormB = (s.cropNormT + fh).coerceIn(0f, 1f)
                                                            if (dragTarget == 8) s.cropNormL = (s.cropNormR - fw).coerceIn(0f, 1f)
                                                            else s.cropNormR = (s.cropNormL + fw).coerceIn(0f, 1f)
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        })
                ) {
                    val dim = Color(0x88000000)
                    drawRect(dim, topLeft = Offset(0f, 0f), size = Size(size.width, top.coerceAtLeast(0f)))
                    drawRect(dim, topLeft = Offset(0f, top + boxH), size = Size(size.width, (size.height - top - boxH).coerceAtLeast(0f)))
                    drawRect(dim, topLeft = Offset(0f, top), size = Size(left.coerceAtLeast(0f), boxH))
                    drawRect(dim, topLeft = Offset(left + boxW, top), size = Size((size.width - left - boxW).coerceAtLeast(0f), boxH))
                    val gridColor = Color(0x66FFFFFF)
                    when (s.cropGridMode) {
                        "thirds" -> {
                            for (i in 1..2) {
                                val gx = left + boxW * (i / 3f)
                                val gy = top + boxH * (i / 3f)
                                drawLine(gridColor, Offset(gx, top), Offset(gx, top + boxH), strokeWidth = 1.5f)
                                drawLine(gridColor, Offset(left, gy), Offset(left + boxW, gy), strokeWidth = 1.5f)
                            }
                        }
                        "golden" -> {
                            listOf(0.382f, 0.618f).forEach { r ->
                                val gx = left + boxW * r
                                val gy = top + boxH * r
                                drawLine(gridColor, Offset(gx, top), Offset(gx, top + boxH), strokeWidth = 1.5f)
                                drawLine(gridColor, Offset(left, gy), Offset(left + boxW, gy), strokeWidth = 1.5f)
                            }
                        }
                        "diagonal" -> {
                            drawLine(gridColor, Offset(left, top), Offset(left + boxW, top + boxH), strokeWidth = 1.5f)
                            drawLine(gridColor, Offset(left + boxW, top), Offset(left, top + boxH), strokeWidth = 1.5f)
                        }
                        else -> Unit
                    }
                    drawRect(color = Color(0xDDFFFFFF), topLeft = Offset(left, top), size = Size(boxW, boxH), style = Stroke(width = 2.5f))
                    // Google Photos-style thick white L-shaped corner brackets
                    val armLen = min(46f, min(boxW, boxH) * 0.28f).coerceAtLeast(14f)
                    val bracketStroke = 9f
                    val rEdge = left + boxW
                    val bEdge = top + boxH
                    // Top-Left L
                    drawLine(Color.White, Offset(left, top), Offset(left + armLen, top), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    drawLine(Color.White, Offset(left, top), Offset(left, top + armLen), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    // Top-Right L
                    drawLine(Color.White, Offset(rEdge, top), Offset(rEdge - armLen, top), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    drawLine(Color.White, Offset(rEdge, top), Offset(rEdge, top + armLen), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    // Bottom-Right L
                    drawLine(Color.White, Offset(rEdge, bEdge), Offset(rEdge - armLen, bEdge), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    drawLine(Color.White, Offset(rEdge, bEdge), Offset(rEdge, bEdge - armLen), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    // Bottom-Left L
                    drawLine(Color.White, Offset(left, bEdge), Offset(left + armLen, bEdge), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    drawLine(Color.White, Offset(left, bEdge), Offset(left, bEdge - armLen), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    // 4 short white edge midpoint bars
                    val hBarHalf = min(22f, boxW * 0.14f).coerceAtLeast(8f)
                    val vBarHalf = min(22f, boxH * 0.14f).coerceAtLeast(8f)
                    val midX = left + boxW * 0.5f
                    val midY = top + boxH * 0.5f
                    val edgeStroke = 7f
                    drawLine(Color.White, Offset(midX - hBarHalf, top), Offset(midX + hBarHalf, top), strokeWidth = edgeStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    drawLine(Color.White, Offset(midX - hBarHalf, bEdge), Offset(midX + hBarHalf, bEdge), strokeWidth = edgeStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    drawLine(Color.White, Offset(left, midY - vBarHalf), Offset(left, midY + vBarHalf), strokeWidth = edgeStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    drawLine(Color.White, Offset(rEdge, midY - vBarHalf), Offset(rEdge, midY + vBarHalf), strokeWidth = edgeStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                }
            }
        }

        // Interactive 60 FPS 4-Corner Perspective Crop Overlay
        if (s.activePanel == BottomPanel.PERSPECTIVE_CROP_EDIT) {
            val view = s.canvasViewRef
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            if (view != null) {
                val _tick = s.cameraTick
                fun toScreen(n: Offset): Offset {
                    val (sx, sy) = view.docToScreen(n.x * docW, n.y * docH)
                    return Offset(sx, sy)
                }
                val sTl = toScreen(s.pTl)
                val sTr = toScreen(s.pTr)
                val sBr = toScreen(s.pBr)
                val sBl = toScreen(s.pBl)

                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(docW, docH, _tick) {
                            detectDragGestures(
                                onDragStart = { pos ->
                                    val pts = listOf(toScreen(s.pTl), toScreen(s.pTr), toScreen(s.pBr), toScreen(s.pBl))
                                    var bestIdx = -1
                                    var bestDist = 96f
                                    pts.forEachIndexed { i, pt ->
                                        val d = kotlin.math.hypot((pos.x - pt.x).toDouble(), (pos.y - pt.y).toDouble()).toFloat()
                                        if (d < bestDist) {
                                            bestDist = d
                                            bestIdx = i
                                        }
                                    }
                                    s.draggingCornerIdx = bestIdx
                                },
                                onDragEnd = { s.draggingCornerIdx = -1; s.loupeScreenPos = null; vm.hideLoupe() },
                                onDragCancel = { s.draggingCornerIdx = -1; s.loupeScreenPos = null; vm.hideLoupe() },
                                onDrag = { change, dragAmount ->
                                    if (s.draggingCornerIdx in 0..3) {
                                        change.consume()
                                        val z = view.getCurrentZoom().coerceAtLeast(0.05f)
                                        val dnX = dragAmount.x / (docW * z)
                                        val dnY = dragAmount.y / (docH * z)
                                        val cornerPt = when (s.draggingCornerIdx) {
                                            0 -> { s.pTl = Offset((s.pTl.x + dnX).coerceIn(0f, 1f), (s.pTl.y + dnY).coerceIn(0f, 1f)); s.pTl }
                                            1 -> { s.pTr = Offset((s.pTr.x + dnX).coerceIn(0f, 1f), (s.pTr.y + dnY).coerceIn(0f, 1f)); s.pTr }
                                            2 -> { s.pBr = Offset((s.pBr.x + dnX).coerceIn(0f, 1f), (s.pBr.y + dnY).coerceIn(0f, 1f)); s.pBr }
                                            else -> { s.pBl = Offset((s.pBl.x + dnX).coerceIn(0f, 1f), (s.pBl.y + dnY).coerceIn(0f, 1f)); s.pBl }
                                        }
                                        s.loupeScreenPos = change.position
                                        vm.updateLoupe(cornerPt.x * docW, cornerPt.y * docH, (min(docW, docH) * 0.035f).coerceIn(16f, 64f))
                                    }
                                }
                            )
                        })
                ) {
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        val quad = Path().apply {
                            moveTo(sTl.x, sTl.y)
                            lineTo(sTr.x, sTr.y)
                            lineTo(sBr.x, sBr.y)
                            lineTo(sBl.x, sBl.y)
                            close()
                        }
                        drawPath(quad, color = Color(0xFF4F9CFF), style = Stroke(width = 4f))
                        // 3x3 perspective grid inside the quad
                        for (k in 1..2) {
                            val t = k / 3f
                            val topPt = Offset(sTl.x + (sTr.x - sTl.x) * t, sTl.y + (sTr.y - sTl.y) * t)
                            val botPt = Offset(sBl.x + (sBr.x - sBl.x) * t, sBl.y + (sBr.y - sBl.y) * t)
                            drawLine(Color(0x88FFFFFF), topPt, botPt, strokeWidth = 1.5f)
                            val leftPt = Offset(sTl.x + (sBl.x - sTl.x) * t, sTl.y + (sBl.y - sTl.y) * t)
                            val rightPt = Offset(sTr.x + (sBr.x - sTr.x) * t, sTr.y + (sBr.y - sTr.y) * t)
                            drawLine(Color(0x88FFFFFF), leftPt, rightPt, strokeWidth = 1.5f)
                        }
                        listOf(sTl, sTr, sBr, sBl).forEachIndexed { i, pt ->
                            val active = s.draggingCornerIdx == i
                            drawCircle(
                                color = if (active) Color(0xFF2ED573) else Color(0xFF4F9CFF),
                                radius = if (active) 24f else 18f,
                                center = pt
                            )
                            drawCircle(color = Color.White, radius = 8f, center = pt)
                        }
                    }
                }
            }
        }
        val curActiveLayerId = state.layers.firstOrNull { it.isActive }?.id
        LaunchedEffect(s.activePanel, curActiveLayerId) {
            if (s.activePanel == BottomPanel.LAYER_TRANSFORM && curActiveLayerId != null) {
                s.resetTransformPro()
                vm.loadActiveLayerPreview(hideOriginal = false)
            }
        }

        // Interactive 60 FPS Active Layer Move / Free XY Stretch / Rotate Overlay (8 handles: 4 corners + 4 edges)
        if (s.activePanel == BottomPanel.LAYER_TRANSFORM) {
            val view = s.canvasViewRef
            val prev = activeLayerPrev
            if (view != null && prev != null) {
                val _tick = s.cameraTick
                val b = prev.first
                val baseW = (b.x1 - b.x0).coerceAtLeast(10).toFloat()
                val baseH = (b.y1 - b.y0).coerceAtLeast(10).toFloat()
                val z = view.getCurrentZoom().coerceAtLeast(0.05f)
                val cxDoc = (b.x0 + b.x1) * 0.5f + s.layerDx
                val cyDoc = (b.y0 + b.y1) * 0.5f + s.layerDy
                val curWDoc = baseW * (s.layerScaleXPct / 100f)
                val curHDoc = baseH * (s.layerScaleYPct / 100f)
                val (sCx, sCy) = view.docToScreen(cxDoc, cyDoc)
                val boxW = curWDoc * z
                val boxH = curHDoc * z
                val handleHitPx = with(density) { 26.dp.toPx() }

                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(b, z, s.layerLockAspect) {
                            awaitPointerEventScope {
                                while (true) {
                                    val down = awaitFirstDown(requireUnconsumed = false)
                                    val p0 = down.position
                                    val cW = baseW * (s.layerScaleXPct / 100f) * z
                                    val cH = baseH * (s.layerScaleYPct / 100f) * z
                                    val (cx0, cy0) = view.docToScreen((b.x0 + b.x1) * 0.5f + s.layerDx, (b.y0 + b.y1) * 0.5f + s.layerDy)
                                    val rad = Math.toRadians(s.layerRotDeg.toDouble())
                                    val cosR = kotlin.math.cos(rad).toFloat()
                                    val sinR = kotlin.math.sin(rad).toFloat()
                                    fun toScreenLocal(lx: Float, ly: Float) = Offset(cx0 + lx * cosR - ly * sinR, cy0 + lx * sinR + ly * cosR)
                                    val hw = cW * 0.5f; val hh = cH * 0.5f
                                    // 0=TL, 1=TR, 2=BR, 3=BL, 4=Top, 5=Right, 6=Bottom, 7=Left
                                    val handles = listOf(
                                        toScreenLocal(-hw, -hh), toScreenLocal(hw, -hh),
                                        toScreenLocal(hw, hh), toScreenLocal(-hw, hh),
                                        toScreenLocal(0f, -hh), toScreenLocal(hw, 0f),
                                        toScreenLocal(0f, hh), toScreenLocal(-hw, 0f)
                                    )
                                    var grab = -1
                                    var bestD = handleHitPx
                                    handles.forEachIndexed { idx, pt ->
                                        val d = hypot((p0.x - pt.x).toDouble(), (p0.y - pt.y).toDouble()).toFloat()
                                        if (d < bestD) { bestD = d; grab = idx }
                                    }
                                    val dx0 = p0.x - cx0
                                    val dy0 = p0.y - cy0
                                    val localX0 = dx0 * cosR + dy0 * sinR
                                    val localY0 = -dx0 * sinR + dy0 * cosR
                                    val insideBox = grab >= 0 || (
                                        kotlin.math.abs(localX0) <= hw + handleHitPx &&
                                            kotlin.math.abs(localY0) <= hh + handleHitPx
                                        )
                                    var prevSingle = p0
                                    var prevDist = 0f
                                    var prevAngle = 0f
                                    var prevMid = Offset.Zero
                                    var wasMulti = false
                                    var multiCameraMode = false

                                    while (true) {
                                        val ev = awaitPointerEvent()
                                        val active = ev.changes.filter { it.pressed }
                                        if (active.isEmpty()) break
                                        if (active.size >= 2) {
                                            val a0 = active[0].position
                                            val a1 = active[1].position
                                            val mid = Offset((a0.x + a1.x) * 0.5f, (a0.y + a1.y) * 0.5f)
                                            val dist = hypot((a1.x - a0.x).toDouble(), (a1.y - a0.y).toDouble()).toFloat().coerceAtLeast(1f)
                                            val ang = kotlin.math.atan2((a1.y - a0.y).toDouble(), (a1.x - a0.x).toDouble()).toFloat()
                                            if (!wasMulti) {
                                                val mdx = mid.x - cx0
                                                val mdy = mid.y - cy0
                                                val mLx = mdx * cosR + mdy * sinR
                                                val mLy = -mdx * sinR + mdy * cosR
                                                val midInBox = kotlin.math.abs(mLx) <= hw + handleHitPx * 1.4f &&
                                                    kotlin.math.abs(mLy) <= hh + handleHitPx * 1.4f
                                                multiCameraMode = !insideBox && !midInBox
                                            } else if (prevDist > 1f) {
                                                val zf = (dist / prevDist).coerceIn(0.85f, 1.18f)
                                                if (multiCameraMode) {
                                                    val dRot = ang - prevAngle
                                                    view.applyExternalPinchPan(zf, mid.x - prevMid.x, mid.y - prevMid.y, mid.x, mid.y, dRot)
                                                    s.cameraTick++
                                                } else {
                                                    val curZ = view.getCurrentZoom().coerceAtLeast(0.05f)
                                                    s.layerScaleXPct = (s.layerScaleXPct * zf).coerceIn(10f, 450f)
                                                    s.layerScaleYPct = (s.layerScaleYPct * zf).coerceIn(10f, 450f)
                                                    s.layerScalePct = (s.layerScaleXPct + s.layerScaleYPct) * 0.5f
                                                    s.layerDx += (mid.x - prevMid.x) / curZ
                                                    s.layerDy += (mid.y - prevMid.y) / curZ
                                                    var dAng = Math.toDegrees((ang - prevAngle).toDouble()).toFloat()
                                                    if (dAng > 180f) dAng -= 360f
                                                    if (dAng < -180f) dAng += 360f
                                                    val nextRot = s.layerRotDeg + dAng
                                                    s.layerRotDeg = ((nextRot + 180f) % 360f + 360f) % 360f - 180f
                                                    vm.updateProxyTransformPro(
                                                        s.layerDx, s.layerDy, s.layerScaleXPct, s.layerScaleYPct,
                                                        s.layerRotDeg, s.layerSkewX, s.layerSkewY,
                                                        s.layerPerspX, s.layerPerspY, s.layerFlipH, s.layerFlipV,
                                                        s.layerPivot, s.layerInterp
                                                    )
                                                }
                                            }
                                            prevDist = dist; prevAngle = ang; prevMid = mid; wasMulti = true
                                            active.forEach { it.consume() }
                                        } else if (!wasMulti) {
                                            val ch = active[0]
                                            val prevPt = prevSingle
                                            val dxs = ch.position.x - prevSingle.x
                                            val dys = ch.position.y - prevSingle.y
                                            prevSingle = ch.position
                                            if (!insideBox) {
                                                // Outside blue transform box: pan the canvas camera freely!
                                                view.applyExternalPinchPan(1f, dxs, dys)
                                                s.cameraTick++
                                                ch.consume()
                                            } else {
                                                val curZ = view.getCurrentZoom().coerceAtLeast(0.05f)
                                                if (grab < 0) {
                                                    s.layerDx += dxs / curZ
                                                    s.layerDy += dys / curZ
                                                } else if (grab in 0..3) {
                                                    // Corner handles: smooth center-distance ratio (prevents 450% jumps!)
                                                    val (curCx, curCy) = view.docToScreen(
                                                        (b.x0 + b.x1) * 0.5f + s.layerDx,
                                                        (b.y0 + b.y1) * 0.5f + s.layerDy
                                                    )
                                                    val prevDistC = hypot((prevPt.x - curCx).toDouble(), (prevPt.y - curCy).toDouble()).toFloat().coerceAtLeast(16f)
                                                    val newDistC = hypot((ch.position.x - curCx).toDouble(), (ch.position.y - curCy).toDouble()).toFloat().coerceAtLeast(16f)
                                                    val ratio = (newDistC / prevDistC).coerceIn(0.85f, 1.18f)
                                                    if (s.layerLockAspect) {
                                                        val nextX = (s.layerScaleXPct * ratio).coerceIn(10f, 450f)
                                                        val nextY = (s.layerScaleYPct * ratio).coerceIn(10f, 450f)
                                                        s.layerScaleXPct = nextX
                                                        s.layerScaleYPct = nextY
                                                        s.layerScalePct = (nextX + nextY) * 0.5f
                                                    } else {
                                                        val rRad = Math.toRadians(s.layerRotDeg.toDouble())
                                                        val cR = kotlin.math.cos(rRad).toFloat()
                                                        val sR = kotlin.math.sin(rRad).toFloat()
                                                        val dlx = (dxs * cR + dys * sR) / curZ
                                                        val dly = (-dxs * sR + dys * cR) / curZ
                                                        val sxSign = if (grab == 0 || grab == 3) -1f else 1f
                                                        val sySign = if (grab == 0 || grab == 1) -1f else 1f
                                                        val oldW = (baseW * (s.layerScaleXPct / 100f)).coerceAtLeast(8f)
                                                        val oldH = (baseH * (s.layerScaleYPct / 100f)).coerceAtLeast(8f)
                                                        val rx = ((oldW + dlx * sxSign) / oldW).coerceIn(0.85f, 1.18f)
                                                        val ry = ((oldH + dly * sySign) / oldH).coerceIn(0.85f, 1.18f)
                                                        s.layerScaleXPct = (s.layerScaleXPct * rx).coerceIn(10f, 450f)
                                                        s.layerScaleYPct = (s.layerScaleYPct * ry).coerceIn(10f, 450f)
                                                        s.layerScalePct = (s.layerScaleXPct + s.layerScaleYPct) * 0.5f
                                                    }
                                                } else {
                                                    // Edge handles (4..7): stretch along single axis
                                                    val rRad = Math.toRadians(s.layerRotDeg.toDouble())
                                                    val cR = kotlin.math.cos(rRad).toFloat()
                                                    val sR = kotlin.math.sin(rRad).toFloat()
                                                    val dlx = (dxs * cR + dys * sR) / curZ
                                                    val dly = (-dxs * sR + dys * cR) / curZ
                                                    val sxSign = when (grab) { 7 -> -1f; 5 -> 1f; else -> 0f }
                                                    val sySign = when (grab) { 4 -> -1f; 6 -> 1f; else -> 0f }
                                                    val oldW = baseW * (s.layerScaleXPct / 100f)
                                                    val oldH = baseH * (s.layerScaleYPct / 100f)
                                                    val newW = (oldW + dlx * sxSign).coerceIn(baseW * 0.10f, baseW * 4.5f)
                                                    val newH = (oldH + dly * sySign).coerceIn(baseH * 0.10f, baseH * 4.5f)
                                                    val realDW = newW - oldW
                                                    val realDH = newH - oldH
                                                    s.layerScaleXPct = (newW / baseW) * 100f
                                                    s.layerScaleYPct = (newH / baseH) * 100f
                                                    s.layerScalePct = (s.layerScaleXPct + s.layerScaleYPct) * 0.5f
                                                    val shiftLocalX = realDW * 0.5f * sxSign
                                                    val shiftLocalY = realDH * 0.5f * sySign
                                                    s.layerDx += shiftLocalX * cR - shiftLocalY * sR
                                                    s.layerDy += shiftLocalX * sR + shiftLocalY * cR
                                                }
                                                vm.updateProxyTransformPro(
                                                    s.layerDx, s.layerDy, s.layerScaleXPct, s.layerScaleYPct,
                                                    s.layerRotDeg, s.layerSkewX, s.layerSkewY,
                                                    s.layerPerspX, s.layerPerspY, s.layerFlipH, s.layerFlipV,
                                                    s.layerPivot, s.layerInterp
                                                )
                                                ch.consume()
                                            }
                                        }
                                    }
                                }
                            }
                        })
                ) {
                    val boxWDp = with(density) { boxW.toDp() }
                    val boxHDp = with(density) { boxH.toDp() }
                    Box(
                        modifier = Modifier
                            .offset {
                                androidx.compose.ui.unit.IntOffset(
                                    (sCx - boxW * 0.5f).roundToInt(),
                                    (sCy - boxH * 0.5f).roundToInt()
                                )
                            }
                            .size(boxWDp, boxHDp)
                            .graphicsLayer { rotationZ = s.layerRotDeg }
                            .border(2.dp, Color(0xFF4F9CFF), RoundedCornerShape(4.dp))
                    )
                    // Draw 4 corner handles + 4 edge stretch handles on top (always crisp regardless of scale!)
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        val _t = s.cameraTick
                        if (_t < 0) return@Canvas
                        val rad = Math.toRadians(s.layerRotDeg.toDouble())
                        val cosR = kotlin.math.cos(rad).toFloat()
                        val sinR = kotlin.math.sin(rad).toFloat()
                        val hw = boxW * 0.5f; val hh = boxH * 0.5f
                        fun pt(lx: Float, ly: Float) = Offset(sCx + lx * cosR - ly * sinR, sCy + lx * sinR + ly * cosR)
                        val corners = listOf(pt(-hw, -hh), pt(hw, -hh), pt(hw, hh), pt(-hw, hh))
                        val edges = listOf(pt(0f, -hh), pt(hw, 0f), pt(0f, hh), pt(-hw, 0f))
                        corners.forEach { c ->
                            drawCircle(Color.White, radius = 10f, center = c)
                            drawCircle(Color(0xFF4F9CFF), radius = 6.5f, center = c)
                        }
                        edges.forEach { e ->
                            drawCircle(Color.White, radius = 8f, center = e)
                            drawCircle(Color(0xFF2ED573), radius = 5f, center = e)
                        }
                    }
                }
            }
        }
        // v0.9.5 Interactive On-Canvas Gradient Start/End Drag Overlay (60 FPS Live Proxy)
        if (s.activePanel == BottomPanel.GRADIENT_EDIT) {
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            val viewRef = s.canvasViewRef
            val tick = s.cameraTick
            if (viewRef != null && tick >= 0) {
                val (ax, ay) = viewRef.docToScreen(docW * s.gradFromNormX, docH * s.gradFromNormY)
                val (bx, by) = viewRef.docToScreen(docW * s.gradToNormX, docH * s.gradToNormY)
                val startCol = remember(s.gradStartHex) { runCatching { Color(AndroidColor.parseColor(s.gradStartHex)) }.getOrDefault(Color(0xFF4F9CFF)) }
                val endCol = remember(s.gradEndHex) { runCatching { Color(AndroidColor.parseColor(s.gradEndHex)) }.getOrDefault(Color(0xFFFF4D4F)) }
                androidx.compose.foundation.Canvas(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(docW, docH, s.gradStyle, s.gradStops, s.gradReverse, s.gradDither, s.gradOpacity) {
                            var startFromX = s.gradFromNormX
                            var startFromY = s.gradFromNormY
                            var startToX = s.gradToNormX
                            var startToY = s.gradToNormY
                            var dragMutated = false
                            detectSingleFingerOrCameraPinch(
                                canvasView = viewRef,
                                onCameraChanged = { s.cameraTick++ },
                                onSingleStart = { pos ->
                                    startFromX = s.gradFromNormX
                                    startFromY = s.gradFromNormY
                                    startToX = s.gradToNormX
                                    startToY = s.gradToNormY
                                    dragMutated = false
                                    val (curAx, curAy) = viewRef.docToScreen(docW * s.gradFromNormX, docH * s.gradFromNormY)
                                    val (curBx, curBy) = viewRef.docToScreen(docW * s.gradToNormX, docH * s.gradToNormY)
                                    val dA = kotlin.math.hypot(pos.x - curAx, pos.y - curAy)
                                    val dB = kotlin.math.hypot(pos.x - curBx, pos.y - curBy)
                                    val (dx, dy) = viewRef.screenToDoc(pos.x, pos.y)
                                    if (dA > 70f && dB > 70f) {
                                        s.gradFromNormX = (dx / docW).coerceIn(0f, 1f)
                                        s.gradFromNormY = (dy / docH).coerceIn(0f, 1f)
                                        s.gradToNormX = s.gradFromNormX
                                        s.gradToNormY = s.gradFromNormY
                                        dragMutated = true
                                    }
                                },
                                onSingleCancel = {
                                    if (dragMutated) {
                                        s.gradFromNormX = startFromX
                                        s.gradFromNormY = startFromY
                                        s.gradToNormX = startToX
                                        s.gradToNormY = startToY
                                        dragMutated = false
                                        vm.updateProxyGradientPro(
                                            docW * s.gradFromNormX, docH * s.gradFromNormY,
                                            docW * s.gradToNormX, docH * s.gradToNormY,
                                            s.gradStyle, s.gradStops, s.gradReverse, s.gradDither, s.gradOpacity
                                        )
                                    }
                                },
                                onSingleDrag = { change, _ ->
                                    change.consume()
                                    dragMutated = true
                                    val p = change.position
                                    val (dx, dy) = viewRef.screenToDoc(p.x, p.y)
                                    val nx = (dx / docW).coerceIn(0f, 1f)
                                    val ny = (dy / docH).coerceIn(0f, 1f)
                                    val (curAx, curAy) = viewRef.docToScreen(docW * s.gradFromNormX, docH * s.gradFromNormY)
                                    val (curBx, curBy) = viewRef.docToScreen(docW * s.gradToNormX, docH * s.gradToNormY)
                                    if (kotlin.math.hypot(p.x - curAx, p.y - curAy) < kotlin.math.hypot(p.x - curBx, p.y - curBy)) {
                                        s.gradFromNormX = nx
                                        s.gradFromNormY = ny
                                    } else {
                                        s.gradToNormX = nx
                                        s.gradToNormY = ny
                                    }
                                    vm.updateProxyGradientPro(
                                        docW * s.gradFromNormX, docH * s.gradFromNormY,
                                        docW * s.gradToNormX, docH * s.gradToNormY,
                                        s.gradStyle, s.gradStops, s.gradReverse, s.gradDither, s.gradOpacity
                                    )
                                }
                            )
                        })
                ) {
                    drawLine(Color.White.copy(alpha = 0.85f), Offset(ax, ay), Offset(bx, by), strokeWidth = 3f)
                    drawCircle(Color.White, radius = 16f, center = Offset(ax, ay))
                    drawCircle(startCol, radius = 12f, center = Offset(ax, ay))
                    drawCircle(Color.White, radius = 16f, center = Offset(bx, by))
                    drawCircle(endCol, radius = 12f, center = Offset(bx, by))
                }
            }
        }
        // v2.4.0 Parça 3 (Blok 5c): Content-Aware Move Direct Finger Drag on Canvas
        if (s.activePanel == BottomPanel.CONTENT_AWARE_MOVE_EDIT && !s.singleFingerPanMode) {
            val viewRef = s.canvasViewRef
            if (viewRef != null) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(viewRef, s.camMoveMode, s.camMoveStructure, s.camMoveColor, s.camMoveScale, s.camMoveRotate, s.camMoveSampleAll) {
                            detectDragGestures(
                                onDrag = { change, dragAmount ->
                                    change.consume()
                                    val zoom = viewRef.getCurrentZoom().coerceAtLeast(0.1f)
                                    s.camMoveDx = (s.camMoveDx + dragAmount.x / zoom).coerceIn(-1200f, 1200f)
                                    s.camMoveDy = (s.camMoveDy + dragAmount.y / zoom).coerceIn(-1200f, 1200f)
                                    vm.updateProxyContentAwareMove(
                                        s.camMoveDx, s.camMoveDy, s.camMoveMode,
                                        s.camMoveStructure.roundToInt(), s.camMoveColor.roundToInt(),
                                        s.camMoveScale, s.camMoveRotate, s.camMoveSampleAll
                                    )
                                }
                            )
                        }
                )
            }
        }
        // Interactive On-Canvas Drag Overlay for Content-Aware Move / Extend (v1.8.0)
        if (s.activePanel == BottomPanel.CONTENT_AWARE_MOVE_EDIT) {
            val view = s.canvasViewRef
            val bounds = state.selectionBounds
            if (view != null && bounds != null) {
                val _tick = s.cameraTick
                val z = view.getCurrentZoom().coerceAtLeast(0.05f)
                val (ox0, oy0) = view.docToScreen(bounds.x0.toFloat(), bounds.y0.toFloat())
                val (ox1, oy1) = view.docToScreen(bounds.x1.toFloat(), bounds.y1.toFloat())
                val cxDoc = (bounds.x0 + bounds.x1) * 0.5f + s.camMoveDx
                val cyDoc = (bounds.y0 + bounds.y1) * 0.5f + s.camMoveDy
                val wDoc = (bounds.x1 - bounds.x0).coerceAtLeast(8) * (s.camMoveScale / 100f)
                val hDoc = (bounds.y1 - bounds.y0).coerceAtLeast(8) * (s.camMoveScale / 100f)
                val (tCx, tCy) = view.docToScreen(cxDoc, cyDoc)
                val hw = wDoc * z * 0.5f
                val hh = hDoc * z * 0.5f
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(
                            if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(bounds, z) {
                                detectDragGestures(
                                    onDragEnd = {
                                        vm.updateProxyContentAwareMove(
                                            s.camMoveDx, s.camMoveDy, s.camMoveMode,
                                            s.camMoveStructure.roundToInt(), s.camMoveColor.roundToInt(),
                                            s.camMoveScale, s.camMoveRotate, s.camMoveSampleAll
                                        )
                                    }
                                ) { change, dragAmount ->
                                    change.consume()
                                    s.camMoveDx += dragAmount.x / z
                                    s.camMoveDy += dragAmount.y / z
                                }
                            }
                        )
                ) {
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        // Original selection dashed box
                        drawRect(
                            color = Color(0x88FFFFFF),
                            topLeft = Offset(ox0, oy0),
                            size = Size((ox1 - ox0).coerceAtLeast(2f), (oy1 - oy0).coerceAtLeast(2f)),
                            style = Stroke(width = 2f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(10f, 8f)))
                        )
                        // Destination box (rotated & scaled around destination center)
                        val rad = Math.toRadians(s.camMoveRotate.toDouble())
                        val cosR = kotlin.math.cos(rad).toFloat()
                        val sinR = kotlin.math.sin(rad).toFloat()
                        fun rotPt(lx: Float, ly: Float) = Offset(tCx + lx * cosR - ly * sinR, tCy + lx * sinR + ly * cosR)
                        val p0 = rotPt(-hw, -hh); val p1 = rotPt(hw, -hh)
                        val p2 = rotPt(hw, hh); val p3 = rotPt(-hw, hh)
                        val quad = Path().apply { moveTo(p0.x, p0.y); lineTo(p1.x, p1.y); lineTo(p2.x, p2.y); lineTo(p3.x, p3.y); close() }
                        val accent = if (s.camMoveMode == "extend") Color(0xFF2ED573) else Color(0xFF4F9CFF)
                        drawPath(quad, color = accent.copy(alpha = 0.16f))
                        drawPath(quad, color = accent, style = Stroke(width = 3f))
                        drawLine(accent.copy(alpha = 0.7f), Offset((ox0 + ox1) * 0.5f, (oy0 + oy1) * 0.5f), Offset(tCx, tCy), strokeWidth = 2f)
                        drawCircle(accent, radius = 7f, center = Offset(tCx, tCy))
                    }
                }
            }
        }
}
