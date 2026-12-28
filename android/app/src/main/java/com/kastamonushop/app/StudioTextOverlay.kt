package com.kastamonushop.app

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyOptimisticLiveTextBounds
import com.kastamonushop.app.viewmodel.hitTestAndSelectLayer
import com.kastamonushop.app.viewmodel.hitTestTextPro
import com.kastamonushop.app.viewmodel.inspectActiveTextLayer
import com.kastamonushop.app.viewmodel.setLiveTextHiddenInProxy
import uniffi.kastamonushop_ffi.LayerSummary
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.roundToInt
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.ui.unit.Dp
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

@Composable
internal fun BoxScope.StudioTextOverlay(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    focusMode: Boolean,
    topHudOffset: Dp
) {
    val density = LocalDensity.current
        val canShowAnglePill = !focusMode && !s.showLayers && !s.showHistoryDrawer && !s.showOpenMenu && !s.showExportProDialog && s.activeWorkspaceV2 == null
        if (s.activePanel == BottomPanel.TEXT_EDIT && canShowAnglePill) {
            val degInt = s.textRotationDeg.roundToInt()
            val isLevel = degInt == 0 || degInt == 90 || degInt == -90 || degInt == 180 || degInt == -180
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .padding(top = topHudOffset, start = 12.dp, end = 160.dp),
                contentAlignment = Alignment.TopStart
            ) {
                Surface(
                    shape = RoundedCornerShape(18.dp),
                    color = if (isLevel) Color(0xE6143326) else Color(0xE6141720),
                    border = androidx.compose.foundation.BorderStroke(1.dp, if (isLevel) Color(0xFF10B981) else Color(0x55FFFFFF)),
                    modifier = Modifier
                        .heightIn(min = 36.dp)
                        .widthIn(max = 172.dp)
                ) {
                    Box(
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                        contentAlignment = Alignment.CenterStart
                    ) {
                        Text(
                            text = if (isLevel) "Açı: ${degInt}° (Düz ✓) • ${s.textSizePx.roundToInt()}px" else "Açı: ${degInt}° • ${s.textSizePx.roundToInt()}px",
                            color = if (isLevel) Color(0xFF6EE7B7) else Color.White,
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
        // v2.9.93 120 FPS GPU Live Text Dragging Overlay (1:1 finger physics + try/finally safety net + 10%..1000% scale)
        if (s.activePanel == BottomPanel.TEXT_EDIT) {
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            val viewRef = s.canvasViewRef
            val tick = s.cameraTick
            val liveTextBitmap by vm.liveTextPreviewBitmap.collectAsState()
            if (viewRef != null && tick >= 0) {
                var textBoxSelected by remember { mutableStateOf(true) }
                val hapticText = androidx.compose.ui.platform.LocalHapticFeedback.current
                val textHandleHitPx = with(density) { 30.dp.toPx() }
                val textRotArmPx = with(density) { 28.dp.toPx() }
                val latestLiveTextBounds by rememberUpdatedState(state.liveTextBoundsDoc)
                var textGestureActive by remember { mutableStateOf(false) }
                var liveTextDxPx by remember { mutableFloatStateOf(0f) }
                var liveTextDyPx by remember { mutableFloatStateOf(0f) }
                var liveTextScaleX by remember { mutableFloatStateOf(1f) }
                var liveTextScaleY by remember { mutableFloatStateOf(1f) }
                var liveTextRotDelta by remember { mutableFloatStateOf(0f) }
                var liveBoxWidthNorm by remember { mutableStateOf<Float?>(null) }
                var liveBoxInitNorm by remember { mutableFloatStateOf(0f) }

                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(
                            if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(docW, docH) {
                                awaitPointerEventScope {
                                    while (true) {
                                        val firstDown = awaitFirstDown(requireUnconsumed = false)
                                        val zNow = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                        val liveB = latestLiveTextBounds?.takeIf { it.x1 > it.x0 && it.y1 > it.y0 }
                                        val (tx0, ty0) = if (liveB != null) {
                                            viewRef.docToScreen((liveB.x0 + liveB.x1) * 0.5f, (liveB.y0 + liveB.y1) * 0.5f)
                                        } else {
                                            viewRef.docToScreen(docW * s.textNormX, docH * s.textNormY)
                                        }
                                        val lineList = s.textDraft.ifBlank { "Metin" }.lines()
                                        val maxCols = (lineList.maxOfOrNull { it.length } ?: 5).coerceAtLeast(3)
                                        val hsFactor = (s.textHScale / 100f).coerceIn(0.10f, 10.0f)
                                        val vsFactor = (s.textVScale / 100f).coerceIn(0.10f, 10.0f)
                                        val hitHalfW = if (liveB != null) {
                                            (((liveB.x1 - liveB.x0) * 0.5f) * zNow + 10f).coerceAtLeast(24f)
                                        } else {
                                            (maxCols * s.textSizePx * 0.42f * zNow * hsFactor).coerceIn(60f, 420f)
                                        }
                                        val hitHalfH = if (liveB != null) {
                                            (((liveB.y1 - liveB.y0) * 0.5f) * zNow + 8f).coerceAtLeast(20f)
                                        } else {
                                            (lineList.size.coerceAtLeast(1) * s.textSizePx * 0.78f * zNow * vsFactor).coerceIn(48f, 340f)
                                        }
                                        val tRad = Math.toRadians(s.textRotationDeg.toDouble()) + viewRef.getRotationRad().toDouble()
                                        val cosP = kotlin.math.cos(tRad).toFloat()
                                        val sinP = kotlin.math.sin(tRad).toFloat()
                                        val cosN = kotlin.math.cos(-tRad).toFloat()
                                        val sinN = kotlin.math.sin(-tRad).toFloat()
                                        fun tPt(lx: Float, ly: Float) = Offset(tx0 + lx * cosP - ly * sinP, ty0 + lx * sinP + ly * cosP)
                                        val tHandles = listOf(
                                            tPt(-hitHalfW, -hitHalfH),
                                            tPt(hitHalfW, -hitHalfH),
                                            tPt(hitHalfW, hitHalfH),
                                            tPt(-hitHalfW, hitHalfH),
                                            tPt(0f, -hitHalfH),
                                            tPt(hitHalfW, 0f),
                                            tPt(0f, hitHalfH),
                                            tPt(-hitHalfW, 0f),
                                            tPt(0f, -hitHalfH - textRotArmPx)
                                        )
                                        val cornerHit = min(textHandleHitPx, min(hitHalfW, hitHalfH) * 0.65f).coerceAtLeast(with(density) { 16.dp.toPx() })
                                        val edgeHit = min(textHandleHitPx, min(hitHalfW, hitHalfH) * 0.75f).coerceAtLeast(with(density) { 18.dp.toPx() })
                                        var grab = -1
                                        if (textBoxSelected) {
                                            var bestD = Float.MAX_VALUE
                                            tHandles.forEachIndexed { idx, pt ->
                                                val limit = when (idx) {
                                                    in 0..3 -> cornerHit
                                                    in 4..7 -> edgeHit
                                                    else -> textHandleHitPx
                                                }
                                                val d = hypot((firstDown.position.x - pt.x).toDouble(), (firstDown.position.y - pt.y).toDouble()).toFloat()
                                                if (d < limit && d < bestD) { bestD = d; grab = idx }
                                            }
                                        }
                                        val relX0 = firstDown.position.x - tx0
                                        val relY0 = firstDown.position.y - ty0
                                        val localX0 = relX0 * cosN - relY0 * sinN
                                        val localY0 = relX0 * sinN + relY0 * cosN
                                        val insideBody = kotlin.math.abs(localX0) <= hitHalfW && kotlin.math.abs(localY0) <= hitHalfH
                                        val firstOnText = grab >= 0 || insideBody
                                        textBoxSelected = firstOnText

                                        val initAng = kotlin.math.atan2(relY0.toDouble(), relX0.toDouble()).toFloat()
                                        val initSizePx = s.textSizePx
                                        val initHScale = s.textHScale
                                        val initVScale = s.textVScale
                                        val initRotDeg = s.textRotationDeg
                                        val initNormX = s.textNormX
                                        val initNormY = s.textNormY
                                        val initBoxWidthNorm = s.textBoxWidthNorm
                                        var pendingBoxWidthNorm = initBoxWidthNorm

                                        var prevSingle = firstDown.position
                                        var totalSingleMove = 0f
                                        var twoFingerMode = 0 // 0=none, 1=text pinch/rotate, 2=canvas camera pinch/pan
                                        var initTwoDist = 1f
                                        var initTwoAng = 0f
                                        var prevDist = 1f
                                        var prevTwoAng = 0f
                                        var prevMid = Offset.Zero
                                        var gpuHiddenStarted = false
                                        var committedChange = false

                                        fun startGpuGestureIfNeeded() {
                                            if (!gpuHiddenStarted) {
                                                s.pushTextUndoSnapshot()
                                                gpuHiddenStarted = true
                                                textGestureActive = true
                                                s.textGestureInProgress = true
                                                vm.setLiveTextHiddenInProxy(true)
                                            }
                                        }

                                        try {
                                            while (true) {
                                                val ev = awaitPointerEvent()
                                                val pressed = ev.changes.filter { it.pressed }
                                                if (pressed.isEmpty()) {
                                                    s.textSnapX = false
                                                    s.textSnapY = false
                                                    if (gpuHiddenStarted) {
                                                        val cz = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                                        val cosC = kotlin.math.cos(-viewRef.getRotationRad().toDouble()).toFloat()
                                                        val sinC = kotlin.math.sin(-viewRef.getRotationRad().toDouble()).toFloat()
                                                        val optDxDoc = (liveTextDxPx * cosC - liveTextDyPx * sinC) / cz
                                                        val optDyDoc = (liveTextDxPx * sinC + liveTextDyPx * cosC) / cz
                                                        vm.applyOptimisticLiveTextBounds(
                                                            dxDoc = optDxDoc,
                                                            dyDoc = optDyDoc,
                                                            scaleX = liveTextScaleX,
                                                            scaleY = liveTextScaleY
                                                        )
                                                        if (kotlin.math.abs(liveTextDxPx) > 0.25f || kotlin.math.abs(liveTextDyPx) > 0.25f) {
                                                            val docDx = (liveTextDxPx * cosC - liveTextDyPx * sinC) / cz
                                                            val docDy = (liveTextDxPx * sinC + liveTextDyPx * cosC) / cz
                                                            s.textNormX = (initNormX + docDx / docW).coerceIn(0.02f, 0.98f)
                                                            s.textNormY = (initNormY + docDy / docH).coerceIn(0.02f, 0.98f)
                                                            committedChange = true
                                                        }
                                                        if (twoFingerMode == 1 || grab in 0..3) {
                                                            val nextSize = (initSizePx * liveTextScaleX).coerceIn(12f, 520f)
                                                            if (kotlin.math.abs(nextSize - initSizePx) > 0.05f) {
                                                                s.textSizePx = nextSize
                                                                committedChange = true
                                                            }
                                                        } else if (grab == 5 || grab == 7) {
                                                            if (initBoxWidthNorm >= 0.05f) {
                                                                if (kotlin.math.abs(pendingBoxWidthNorm - initBoxWidthNorm) > 0.002f) {
                                                                    s.textBoxWidthNorm = pendingBoxWidthNorm
                                                                    committedChange = true
                                                                }
                                                            } else {
                                                                val nextH = (initHScale * liveTextScaleX).coerceIn(10f, 1000f)
                                                                if (kotlin.math.abs(nextH - initHScale) > 0.05f) {
                                                                    s.textHScale = nextH
                                                                    committedChange = true
                                                                }
                                                            }
                                                        } else if (grab == 4 || grab == 6) {
                                                            val nextV = (initVScale * liveTextScaleY).coerceIn(10f, 1000f)
                                                            if (kotlin.math.abs(nextV - initVScale) > 0.05f) {
                                                                s.textVScale = nextV
                                                                committedChange = true
                                                            }
                                                        }
                                                        if (kotlin.math.abs(liveTextRotDelta) > 0.05f) {
                                                            var deg = (initRotDeg + liveTextRotDelta) % 360f
                                                            if (deg > 180f) deg -= 360f
                                                            if (deg < -180f) deg += 360f
                                                            s.textRotationDeg = deg
                                                            committedChange = true
                                                        }
                                                    } else if (grab < 0 && insideBody && twoFingerMode == 0 && totalSingleMove < 12f && s.textEditLayerId != null) {
                                                        val (hitDocX, hitDocY) = viewRef.screenToDoc(firstDown.position.x, firstDown.position.y)
                                                        vm.hitTestTextPro(hitDocX, hitDocY) { charIdx ->
                                                            s.textSelectionStart = charIdx
                                                            s.textSelectionEnd = charIdx
                                                        }
                                                    } else if (!firstOnText && twoFingerMode == 0 && totalSingleMove < 12f) {
                                                        val (tapDocX, tapDocY) = viewRef.screenToDoc(firstDown.position.x, firstDown.position.y)
                                                        vm.hitTestAndSelectLayer(tapDocX, tapDocY) { entry ->
                                                            if (entry != null && entry.layerKind == "text") {
                                                                if (s.textEditLayerId != entry.layerId) {
                                                                    vm.inspectActiveTextLayer { style ->
                                                                        if (style != null) {
                                                                            s.applyInspectedTextStyle(style, docW)
                                                                        } else {
                                                                            s.textEditLayerId = entry.layerId
                                                                        }
                                                                    }
                                                                }
                                                                textBoxSelected = true
                                                                vm.showStatus("${entry.name} seçildi", 1600L)
                                                            } else {
                                                                textBoxSelected = false
                                                            }
                                                        }
                                                    }
                                                    liveBoxWidthNorm = null
                                                    break
                                                }
                                                if (pressed.size >= 2) {
                                                    val p0 = pressed[0].position
                                                    val p1 = pressed[1].position
                                                    val mid = Offset((p0.x + p1.x) * 0.5f, (p0.y + p1.y) * 0.5f)
                                                    val dist = kotlin.math.hypot((p1.x - p0.x).toDouble(), (p1.y - p0.y).toDouble()).toFloat().coerceAtLeast(1f)
                                                    val angle = kotlin.math.atan2((p1.y - p0.y).toDouble(), (p1.x - p0.x).toDouble()).toFloat()
                                                    if (twoFingerMode == 0) {
                                                        twoFingerMode = if (firstOnText) 1 else 2
                                                        textBoxSelected = (twoFingerMode == 1)
                                                        initTwoDist = dist.coerceAtLeast(24f)
                                                        initTwoAng = angle
                                                        prevDist = dist
                                                        prevTwoAng = angle
                                                        prevMid = mid
                                                        if (twoFingerMode == 1) startGpuGestureIfNeeded()
                                                    } else {
                                                        val dPan = mid - prevMid
                                                        if (twoFingerMode == 1) {
                                                            startGpuGestureIfNeeded()
                                                            liveTextDxPx += dPan.x
                                                            liveTextDyPx += dPan.y
                                                            val factor = (dist / initTwoDist).coerceIn(12f / initSizePx, 520f / initSizePx)
                                                            liveTextScaleX = factor
                                                            liveTextScaleY = factor
                                                            var dAng = Math.toDegrees((angle - initTwoAng).toDouble()).toFloat()
                                                            if (dAng > 180f) dAng -= 360f
                                                            if (dAng < -180f) dAng += 360f
                                                            var deg = (initRotDeg + dAng) % 360f
                                                            if (deg > 180f) deg -= 360f
                                                            if (deg < -180f) deg += 360f
                                                            val snapTargets = floatArrayOf(-180f, -90f, 0f, 90f, 180f)
                                                            for (st in snapTargets) {
                                                                if (kotlin.math.abs(deg - st) < 4.0f) {
                                                                    val sn = if (st == -180f) 180f else st
                                                                    if (kotlin.math.abs((initRotDeg + liveTextRotDelta) - sn) >= 0.5f) {
                                                                        hapticText.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                                                                    }
                                                                    dAng = sn - initRotDeg
                                                                    break
                                                                }
                                                            }
                                                            liveTextRotDelta = dAng
                                                        } else {
                                                            val scaleStep = (dist / prevDist.coerceAtLeast(1f)).coerceIn(0.82f, 1.22f)
                                                            val dRot = angle - prevTwoAng
                                                            s.textSnapX = false
                                                            s.textSnapY = false
                                                            viewRef.applyExternalPinchPan(scaleStep, dPan.x, dPan.y, mid.x, mid.y, dRot)
                                                            s.cameraTick++
                                                        }
                                                        prevDist = dist
                                                        prevTwoAng = angle
                                                        prevMid = mid
                                                    }
                                                    pressed.forEach { it.consume() }
                                                } else if (twoFingerMode == 0) {
                                                    val p = pressed[0]
                                                    val pan = p.position - prevSingle
                                                    totalSingleMove += pan.getDistance()
                                                    prevSingle = p.position
                                                    if (pan != Offset.Zero) {
                                                        if (grab in 0..8) {
                                                            startGpuGestureIfNeeded()
                                                            val rx = p.position.x - tx0
                                                            val ry = p.position.y - ty0
                                                            val localXNow = rx * cosN - ry * sinN
                                                            val localYNow = rx * sinN + ry * cosN
                                                            when (grab) {
                                                                in 0..3 -> {
                                                                    // 4 Corners: 1:1 proportional finger distance
                                                                    val dX = if (grab == 1 || grab == 2) (localXNow - localX0) else (localX0 - localXNow)
                                                                    val dY = if (grab == 2 || grab == 3) (localYNow - localY0) else (localY0 - localYNow)
                                                                    val f = ((((hitHalfW + dX).coerceAtLeast(14f) / hitHalfW) + ((hitHalfH + dY).coerceAtLeast(12f) / hitHalfH)) * 0.5f)
                                                                        .coerceIn(12f / initSizePx, 520f / initSizePx)
                                                                    liveTextScaleX = f
                                                                    liveTextScaleY = f
                                                                }
                                                                5, 7 -> {
                                                                    if (initBoxWidthNorm >= 0.05f) {
                                                                        // Paragraf Kutusu: yatay sündürme yok, 1:1 kutu genişliği reflow
                                                                        val zNow = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                                                        val sign = if (grab == 5) 1f else -1f
                                                                        val deltaDocW = sign * (localXNow - localX0) / zNow
                                                                        val minNorm = ((s.textSizePx * 2.5f) / docW).coerceIn(0.12f, 0.90f)
                                                                        val nextBoxNorm = ((initBoxWidthNorm * docW + 2f * deltaDocW) / docW).coerceIn(minNorm, 0.98f)
                                                                        pendingBoxWidthNorm = nextBoxNorm
                                                                        liveTextScaleX = 1f
                                                                        liveTextScaleY = 1f
                                                                        liveBoxInitNorm = initBoxWidthNorm
                                                                        liveBoxWidthNorm = nextBoxNorm
                                                                    } else {
                                                                        // Nokta Metni: 1:1 horizontal stretch (10%..1000%)
                                                                        val dX = if (grab == 5) (localXNow - localX0) else (localX0 - localXNow)
                                                                        liveTextScaleX = ((hitHalfW + dX).coerceAtLeast(14f) / hitHalfW)
                                                                            .coerceIn(10f / initHScale, 1000f / initHScale)
                                                                    }
                                                                }
                                                                4, 6 -> {
                                                                    // Top/Bottom green handles: 1:1 vertical stretch (10%..1000%)
                                                                    val dY = if (grab == 6) (localYNow - localY0) else (localY0 - localYNow)
                                                                    liveTextScaleY = ((hitHalfH + dY).coerceAtLeast(12f) / hitHalfH)
                                                                        .coerceIn(10f / initVScale, 1000f / initVScale)
                                                                }
                                                                8 -> {
                                                                    // Top rotation arm: 360° smooth rotation with 4° haptic snap
                                                                    val curAng = kotlin.math.atan2(ry.toDouble(), rx.toDouble()).toFloat()
                                                                    var dAng = Math.toDegrees((curAng - initAng).toDouble()).toFloat()
                                                                    if (dAng > 180f) dAng -= 360f
                                                                    if (dAng < -180f) dAng += 360f
                                                                    var deg = (initRotDeg + dAng) % 360f
                                                                    if (deg > 180f) deg -= 360f
                                                                    if (deg < -180f) deg += 360f
                                                                    val snapTargets = floatArrayOf(-180f, -90f, 0f, 90f, 180f)
                                                                    for (st in snapTargets) {
                                                                        if (kotlin.math.abs(deg - st) < 4.0f) {
                                                                            val sn = if (st == -180f) 180f else st
                                                                            if (kotlin.math.abs((initRotDeg + liveTextRotDelta) - sn) >= 0.5f) {
                                                                                hapticText.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                                                                            }
                                                                            dAng = sn - initRotDeg
                                                                            break
                                                                        }
                                                                    }
                                                                    liveTextRotDelta = dAng
                                                                }
                                                            }
                                                            p.consume()
                                                        } else if (firstOnText) {
                                                            startGpuGestureIfNeeded()
                                                            liveTextDxPx += pan.x
                                                            liveTextDyPx += pan.y
                                                            val cz = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                                            val cosC = kotlin.math.cos(-viewRef.getRotationRad().toDouble()).toFloat()
                                                            val sinC = kotlin.math.sin(-viewRef.getRotationRad().toDouble()).toFloat()
                                                            val nx = (initNormX + ((liveTextDxPx * cosC - liveTextDyPx * sinC) / cz) / docW).coerceIn(0.02f, 0.98f)
                                                            val ny = (initNormY + ((liveTextDxPx * sinC + liveTextDyPx * cosC) / cz) / docH).coerceIn(0.02f, 0.98f)
                                                            val snapXNow = kotlin.math.abs(nx - 0.5f) < 0.016f
                                                            val snapYNow = kotlin.math.abs(ny - 0.5f) < 0.016f
                                                            if (snapXNow && !s.textSnapX) hapticText.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                                                            if (snapYNow && !s.textSnapY) hapticText.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                                                            s.textSnapX = snapXNow
                                                            s.textSnapY = snapYNow
                                                            p.consume()
                                                        } else {
                                                            s.textSnapX = false
                                                            s.textSnapY = false
                                                            viewRef.applyExternalPinchPan(1f, pan.x, pan.y)
                                                            s.cameraTick++
                                                            p.consume()
                                                        }
                                                    }
                                                }
                                            }
                                        } finally {
                                            val wasHidden = gpuHiddenStarted
                                            liveTextDxPx = 0f
                                            liveTextDyPx = 0f
                                            liveTextScaleX = 1f
                                            liveTextScaleY = 1f
                                            liveTextRotDelta = 0f
                                            liveBoxWidthNorm = null
                                            textGestureActive = false
                                            s.textGestureInProgress = false
                                            if (wasHidden && !committedChange) {
                                                vm.setLiveTextHiddenInProxy(false)
                                            }
                                        }
                                    }
                                }
                            }
                        )
                ) {
                    if (textBoxSelected || textGestureActive || s.textSnapX || s.textSnapY) {
                        Canvas(modifier = Modifier.fillMaxSize()) {
                            val _camTick = s.cameraTick
                            if (_camTick < 0) return@Canvas
                            val zDraw = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                            val liveB = state.liveTextBoundsDoc?.takeIf { it.x1 > it.x0 && it.y1 > it.y0 }
                            val (baseCx, baseCy) = if (liveB != null) {
                                viewRef.docToScreen((liveB.x0 + liveB.x1) * 0.5f, (liveB.y0 + liveB.y1) * 0.5f)
                            } else {
                                viewRef.docToScreen(docW * s.textNormX, docH * s.textNormY)
                            }
                            val tcx = baseCx + (if (textGestureActive) liveTextDxPx else 0f)
                            val tcy = baseCy + (if (textGestureActive) liveTextDyPx else 0f)
                            val lns = s.textDraft.ifBlank { "Metin" }.lines()
                            val mCols = (lns.maxOfOrNull { it.length } ?: 5).coerceAtLeast(3)
                            val hsF = (s.textHScale / 100f).coerceIn(0.10f, 10.0f)
                            val vsF = (s.textVScale / 100f).coerceIn(0.10f, 10.0f)
                            val rawHalfW = if (liveB != null) ((liveB.x1 - liveB.x0) * 0.5f) * zDraw else (mCols * s.textSizePx * 0.42f * zDraw * hsF).coerceIn(50f, 410f)
                            val rawHalfH = if (liveB != null) ((liveB.y1 - liveB.y0) * 0.5f) * zDraw else (lns.size.coerceAtLeast(1) * s.textSizePx * 0.78f * zDraw * vsF).coerceIn(40f, 332f)
                            val baseHw = if (liveB != null) (rawHalfW + 10f).coerceAtLeast(24f) else (rawHalfW + 10f).coerceIn(60f, 420f)
                            val baseHh = if (liveB != null) (rawHalfH + 8f).coerceAtLeast(20f) else (rawHalfH + 8f).coerceIn(48f, 340f)
                            val effScaleX = if (textGestureActive) liveTextScaleX else 1f
                            val effScaleY = if (textGestureActive) liveTextScaleY else 1f
                            val effRotDelta = if (textGestureActive) liveTextRotDelta else 0f
                            val canvasRotDeg = Math.toDegrees(viewRef.getRotationRad().toDouble()).toFloat()

                            // 120 FPS GPU bitmap preview while dragging
                            val editTextTargetId = s.textEditLayerId ?: state.docInfo?.activeLayerId
                            val isTextTargetVisible = isLayerEffectivelyVisible(state.layers, editTextTargetId)
                            val bmp = liveTextBitmap
                            if (textGestureActive && bmp != null && isTextTargetVisible) {
                                withTransform({
                                    translate(left = tcx, top = tcy)
                                    rotate(degrees = s.textRotationDeg + canvasRotDeg + effRotDelta, pivot = Offset.Zero)
                                    scale(scaleX = effScaleX, scaleY = effScaleY, pivot = Offset.Zero)
                                }) {
                                    if (s.textBgEnabled) {
                                        val bgPadX = s.textBgPadding.coerceIn(4f, 120f) * zDraw
                                        val bgPadY = bgPadX * 0.7f
                                        val bgRad = s.textBgRadius.coerceIn(0f, 80f) * zDraw
                                        val bgCol = runCatching { Color(android.graphics.Color.parseColor(s.textBgColor)) }
                                            .getOrElse { Color.Black }
                                            .copy(alpha = s.textBgOpacity.coerceIn(0.05f, 1f))
                                        drawRoundRect(
                                            color = bgCol,
                                            topLeft = Offset(-rawHalfW - bgPadX, -rawHalfH - bgPadY),
                                            size = Size((rawHalfW + bgPadX) * 2f, (rawHalfH + bgPadY) * 2f),
                                            cornerRadius = androidx.compose.ui.geometry.CornerRadius(bgRad, bgRad)
                                        )
                                    }
                                    drawImage(
                                        image = bmp,
                                        dstOffset = androidx.compose.ui.unit.IntOffset(
                                            (-rawHalfW).roundToInt(),
                                            (-rawHalfH).roundToInt()
                                        ),
                                        dstSize = IntSize(
                                            (rawHalfW * 2f).roundToInt().coerceAtLeast(1),
                                            (rawHalfH * 2f).roundToInt().coerceAtLeast(1)
                                        )
                                    )
                                }
                            }

                            if (textBoxSelected) {
                                val liveBoxW = liveBoxWidthNorm
                                val boxWidthRatio = if (liveBoxW != null && liveBoxInitNorm >= 0.05f) {
                                    (liveBoxW / liveBoxInitNorm).coerceIn(0.2f, 8f)
                                } else {
                                    1f
                                }
                                val hw = (baseHw * effScaleX * boxWidthRatio).coerceAtLeast(14f)
                                val hh = (baseHh * effScaleY).coerceAtLeast(12f)
                                val rad = Math.toRadians((s.textRotationDeg + effRotDelta).toDouble()) + viewRef.getRotationRad().toDouble()
                                val cR = kotlin.math.cos(rad).toFloat()
                                val sR = kotlin.math.sin(rad).toFloat()
                                fun rotPt(lx: Float, ly: Float) = Offset(tcx + lx * cR - ly * sR, tcy + lx * sR + ly * cR)
                                val corners = listOf(rotPt(-hw, -hh), rotPt(hw, -hh), rotPt(hw, hh), rotPt(-hw, hh))
                                val mids = listOf(rotPt(0f, -hh), rotPt(hw, 0f), rotPt(0f, hh), rotPt(-hw, 0f))
                                val pTopMid = mids[0]
                                val pRotArm = rotPt(0f, -hh - textRotArmPx)
                                val accent = StudioDesignTokens.Accent
                                val greenStretch = Color(0xFF10B981)
                                for (i in 0..3) {
                                    val a = corners[i]
                                    val bPt = corners[(i + 1) % 4]
                                    drawLine(Color(0x88000000), a, bPt, strokeWidth = 3.5f)
                                    drawLine(accent, a, bPt, strokeWidth = 1.8f)
                                }
                                // Top rotation arm
                                drawLine(Color(0x88000000), pTopMid, pRotArm, strokeWidth = 3.2f)
                                drawLine(accent, pTopMid, pRotArm, strokeWidth = 1.8f)
                                drawCircle(Color.White, radius = 10f, center = pRotArm)
                                drawCircle(accent, radius = 10f, center = pRotArm, style = Stroke(width = 2.5f))
                                drawCircle(accent, radius = 3.5f, center = pRotArm)
                                // 4 Corner round handles (white + amber ring)
                                for (c in corners) {
                                    drawCircle(Color.White, radius = 9f, center = c)
                                    drawCircle(accent, radius = 9f, center = c, style = Stroke(width = 2.5f))
                                }
                                // 4 Edge midpoint round handles (green + white ring)
                                for (m in mids) {
                                    drawCircle(greenStretch, radius = 8f, center = m)
                                    drawCircle(Color.White, radius = 8f, center = m, style = Stroke(width = 2f))
                                }
                            }
                            if (s.textSnapX || s.textSnapY) {
                                val (pL, pT) = viewRef.docToScreen(0f, 0f)
                                val (pR, pB) = viewRef.docToScreen(docW, docH)
                                val left = min(pL, pR)
                                val right = kotlin.math.max(pL, pR)
                                val top = min(pT, pB)
                                val bottom = kotlin.math.max(pT, pB)
                                val (cx, cy) = viewRef.docToScreen(docW * 0.5f, docH * 0.5f)
                                if (s.textSnapX) {
                                    drawLine(Color(0xCCF59E0B), Offset(cx, top), Offset(cx, bottom), strokeWidth = 2f)
                                }
                                if (s.textSnapY) {
                                    drawLine(Color(0xCCF59E0B), Offset(left, cy), Offset(right, cy), strokeWidth = 2f)
                                }
                            }
                        }
                    }
                }
            }
        }
}

internal fun isLayerEffectivelyVisible(layers: List<LayerSummary>, targetId: ULong?): Boolean {
    if (targetId == null) return true
    val idx = layers.indexOfFirst { it.id == targetId }
    if (idx < 0) return true
    if (!layers[idx].visible) return false
    // engine.rs doc.walk() (pre-order) is reversed via .rev(), so state.layers is post-order:
    // every child's ancestor group appears at j > idx with strictly smaller depth.
    var curDepth = layers[idx].depth
    var j = idx + 1
    while (j < layers.size && curDepth > 0u) {
        val cand = layers[j]
        if (cand.depth < curDepth) {
            if (!cand.visible) return false
            curDepth = cand.depth
        }
        j++
    }
    return true
}
