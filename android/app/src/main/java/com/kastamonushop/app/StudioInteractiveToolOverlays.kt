package com.kastamonushop.app

import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.foundation.Canvas
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.ui.canvas.VulkanCanvasView
import com.kastamonushop.app.paintstudio.PaintPhase4CanvasOverlay
import com.kastamonushop.app.paintstudio.isPaintPhase4DragTool
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applySymmetryPro
import com.kastamonushop.app.viewmodel.updateProxyMeshWarpPro
import com.kastamonushop.app.viewmodel.liquifyLassoMask
import com.kastamonushop.app.viewmodel.onLiquifyEnd
import com.kastamonushop.app.viewmodel.onLiquifyMove
import com.kastamonushop.app.viewmodel.onLiquifyStartPro
import com.kastamonushop.app.viewmodel.refreshHistogram
import com.kastamonushop.app.viewmodel.resetProxyPreview
import com.kastamonushop.app.viewmodel.sampleColorAtNorm
import com.kastamonushop.app.viewmodel.updateProxyAdaptiveWideAngle
import com.kastamonushop.app.viewmodel.updateProxyReplaceColor
import com.kastamonushop.app.viewmodel.updateProxyAdjustment
import com.kastamonushop.app.viewmodel.updateProxyContentAwareFillPro
import com.kastamonushop.app.viewmodel.updateProxyContentAwareScalePro
import com.kastamonushop.app.viewmodel.updateProxyFilterPro
import com.kastamonushop.app.viewmodel.updateProxyHslMixer
import com.kastamonushop.app.viewmodel.updateProxyPuppetWarp
import com.kastamonushop.app.viewmodel.vectorMoveAnchorPro
import com.kastamonushop.app.viewmodel.vectorMoveHandlePro
import com.kastamonushop.app.viewmodel.loadActiveVectorPathAsync
import uniffi.kastamonushop_ffi.PuppetPinPoint
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.ui.unit.Dp
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

@Composable
internal fun BoxScope.StudioInteractiveToolOverlays(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    topHudOffset: Dp,
    directDragging: Boolean,
    directHasPendingTransform: Boolean,
    loupeBitmap: ImageBitmap?
) {
        // Parça 9: Interactive 4-Corner Perspective Crop & 3D Vanishing Point Overlay
        AnimatedVisibility(
            visible = s.activePanel == BottomPanel.VANISHING_POINT_EDIT,
            enter = fadeIn(tween(180)),
            exit = fadeOut(tween(140))
        ) {
            val docW = (state.docInfo?.width ?: 2048u).toFloat()
            val docH = (state.docInfo?.height ?: 2048u).toFloat()
            QuadPerspectiveOverlay(
                canvasView = s.canvasViewRef,
                cameraTick = s.cameraTick,
                corners = s.perspCorners,
                accentColor = if (s.activePanel == BottomPanel.VANISHING_POINT_EDIT) Color(0xFF22D3EE) else StudioDesignTokens.Accent,
                isVpCloneMode = s.activePanel == BottomPanel.VANISHING_POINT_EDIT && s.vpMode == "clone",
                vpPickingSource = s.vpPickingCloneSource,
                vpCloneSource = s.vpCloneSource,
                vpCloneStrokes = s.vpCloneStrokes,
                onCornerMove = { idx, nx, ny ->
                    if (idx in 0..3 && s.perspCorners.size == 4) {
                        val clampedX = nx.coerceIn(-docW * 0.25f, docW * 1.25f)
                        val clampedY = ny.coerceIn(-docH * 0.25f, docH * 1.25f)
                        val mut = s.perspCorners.toMutableList()
                        mut[idx] = clampedX to clampedY
                        s.perspCorners = mut
                    }
                },
                onVpSetSource = { dx, dy ->
                    s.vpCloneSource = dx to dy
                    s.vpPickingCloneSource = false
                    vm.showActionHud("3D Klon kaynağı ayarlandı")
                },
                onVpCloneStrokeStart = { dx, dy ->
                    s.vpCloneStrokes = s.vpCloneStrokes + listOf(listOf(dx to dy))
                },
                onVpCloneStrokeAppend = { dx, dy ->
                    val list = s.vpCloneStrokes
                    if (list.isEmpty()) {
                        s.vpCloneStrokes = listOf(listOf(dx to dy))
                    } else {
                        s.vpCloneStrokes = list.dropLast(1) + listOf(list.last() + (dx to dy))
                    }
                }
            )
        }

        // v2.9.12 Interactive Local Light Mask Overlay (Linear / Radial)
        if (s.activePanel == BottomPanel.LOCAL_LIGHT_MASK_PRO_EDIT) {
            val lDocW = (state.docInfo?.width ?: 2048u).toFloat()
            val lDocH = (state.docInfo?.height ?: 2048u).toFloat()
            LocalLightMaskOverlay(
                canvasView = s.canvasViewRef,
                cameraTick = s.cameraTick,
                docW = lDocW,
                docH = lDocH,
                mode = s.llmMode,
                x0Norm = s.llmX0,
                y0Norm = s.llmY0,
                x1Norm = s.llmX1,
                y1Norm = s.llmY1,
                onHandlesChanged = { nx0, ny0, nx1, ny1 ->
                    s.llmX0 = nx0; s.llmY0 = ny0; s.llmX1 = nx1; s.llmY1 = ny1
                }
            )
        }
        // v3.0.6 Real Rust Engine Proxy Mesh Warp + Interactive Grid Overlay
        if (s.activePanel == BottomPanel.MESH_WARP_PRO_EDIT) {
            MeshWarpGridOverlay(
                canvasView = s.canvasViewRef,
                cameraTick = s.cameraTick,
                cols = s.meshWarpCols,
                rows = s.meshWarpRows,
                points = s.meshWarpPoints,
                onPointDragged = { idx, nx, ny ->
                    if (idx in s.meshWarpPoints.indices) {
                        val copy = s.meshWarpPoints.toMutableList()
                        copy[idx] = nx to ny
                        s.meshWarpPoints = copy
                        vm.updateProxyMeshWarpPro(s.meshWarpRect, s.meshWarpCols, s.meshWarpRows, copy, s.meshWarpInterp)
                    }
                }
            )
        }

        // v3.0.6 Real Rust Engine Proxy Free Distort + Interactive 4-Corner Quad Overlay
        if (s.activePanel == BottomPanel.FREE_DISTORT_PRO_EDIT) {
            QuadPerspectiveOverlay(
                canvasView = s.canvasViewRef,
                cameraTick = s.cameraTick,
                corners = s.freeDistortQuad,
                accentColor = Color(0xFFF59E0B),
                isVpCloneMode = false,
                vpPickingSource = false,
                vpCloneSource = null,
                vpCloneStrokes = emptyList(),
                onCornerMove = { idx, nx, ny ->
                    if (idx in s.freeDistortQuad.indices) {
                        val copy = s.freeDistortQuad.toMutableList()
                        copy[idx] = nx to ny
                        s.freeDistortQuad = copy
                    }
                },
                onVpSetSource = { _, _ -> },
                onVpCloneStrokeStart = { _, _ -> },
                onVpCloneStrokeAppend = { _, _ -> }
            )
        }

        // v3.4.1 Perspective Warp 4-Corner Overlay (visible in pan mode, non-interactive while panning)
        if (s.activePanel == BottomPanel.PERSPECTIVE_WARP_EDIT) {
            val activeQuad = if (s.pwPhase == "layout") s.pwSrcQuad else s.pwDstQuad
            if (activeQuad.size == 4) {
                QuadPerspectiveOverlay(
                    canvasView = s.canvasViewRef,
                    cameraTick = s.cameraTick,
                    corners = activeQuad,
                    accentColor = if (s.pwPhase == "layout") Color(0xFF38BDF8) else Color(0xFF22C55E),
                    isVpCloneMode = false,
                    vpPickingSource = false,
                    vpCloneSource = null,
                    vpCloneStrokes = emptyList(),
                    interactive = !s.singleFingerPanMode,
                    onCornerMove = { idx, nx, ny ->
                        if (idx in 0..3) {
                            val candidate = activeQuad.toMutableList()
                            candidate[idx] = nx to ny
                            if (isConvexPerspectiveQuad(candidate)) {
                                if (s.pwPhase == "layout") {
                                    val synced = s.pwSrcQuad == s.pwDstQuad
                                    s.pwSrcQuad = candidate
                                    if (synced) s.pwDstQuad = candidate
                                } else {
                                    s.pwDstQuad = candidate
                                    s.panelHasUnsavedEdits = true
                                }
                            }
                        }
                    },
                    onVpSetSource = { _, _ -> },
                    onVpCloneStrokeStart = { _, _ -> },
                    onVpCloneStrokeAppend = { _, _ -> }
                )
            }
        }

        // v2.9.10 Color to Alpha Tap-on-Canvas Eyedropper Overlay
        if (s.activePanel == BottomPanel.COLOR_TO_ALPHA_PRO_EDIT && s.c2aPickingColor) {
            val view = s.canvasViewRef
            val cDocW = (state.docInfo?.width ?: 2048u).toFloat().coerceAtLeast(1f)
            val cDocH = (state.docInfo?.height ?: 2048u).toFloat().coerceAtLeast(1f)
            if (view != null) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(view, cDocW, cDocH) {
                            awaitPointerEventScope {
                                while (true) {
                                    val down = awaitFirstDown(requireUnconsumed = false)
                                    down.consume()
                                    val (dx, dy) = view.screenToDoc(down.position.x, down.position.y)
                                    vm.sampleColorAtNorm((dx / cDocW).coerceIn(0f, 1f), (dy / cDocH).coerceIn(0f, 1f)) { info ->
                                        s.c2aColorHex = String.format("#%02X%02X%02X", info.r.toInt(), info.g.toInt(), info.b.toInt())
                                        s.c2aPickingColor = false
                                    }
                                }
                            }
                        }
                )
            }
        }

        // v2.9.10 Tilt-Shift / Iris Blur Interactive Focus Handle Overlay
        if (s.activePanel == BottomPanel.TILT_IRIS_PRO_EDIT) {
            val tiW = (state.docInfo?.width ?: 2048u).toFloat().coerceAtLeast(1f)
            val tiH = (state.docInfo?.height ?: 2048u).toFloat().coerceAtLeast(1f)
            BlurFocusHandleOverlay(
                canvasView = s.canvasViewRef,
                cameraTick = s.cameraTick,
                docW = tiW,
                docH = tiH,
                mode = s.tiMode,
                centerXNorm = s.tiCenterXNorm,
                centerYNorm = s.tiCenterYNorm,
                radiusNorm = s.tiRadiusNorm,
                angleDeg = s.tiAngleDeg,
                onUpdate = { cx, cy, rad, ang ->
                    s.tiCenterXNorm = cx
                    s.tiCenterYNorm = cy
                    s.tiRadiusNorm = rad
                    s.tiAngleDeg = ang
                }
            )
        }

        // Parça 10 Live Symmetry & Mandala Axis Guide Overlay (touch-transparent while painting!)
        val symDrawingActive = s.activePanel == BottomPanel.SYMMETRY_PRO_EDIT ||
            s.activePanel == BottomPanel.DRAW_MENU ||
            s.activePanel == BottomPanel.RETOUCH_MENU ||
            state.activeTool != ActiveTool.NONE
        if (s.symMode != "off" && s.symShowGuide && symDrawingActive) {
            val symDocW = (state.docInfo?.width ?: 2048u).toFloat()
            val symDocH = (state.docInfo?.height ?: 2048u).toFloat()
            SymmetryGuideOverlay(
                canvasView = s.canvasViewRef,
                cameraTick = s.cameraTick,
                docW = symDocW,
                docH = symDocH,
                mode = s.symMode,
                centerXNorm = s.symCenterXNorm,
                centerYNorm = s.symCenterYNorm,
                rotationDeg = s.symRotationDeg,
                segments = s.symSegments,
                draggable = s.activePanel == BottomPanel.SYMMETRY_PRO_EDIT,
                onCenterDragged = { nx, ny ->
                    s.symCenterXNorm = nx
                    s.symCenterYNorm = ny
                    vm.applySymmetryPro(
                        mode = s.symMode,
                        centerX = nx * symDocW,
                        centerY = ny * symDocH,
                        rotationDeg = s.symRotationDeg,
                        segments = s.symSegments
                    )
                }
            )
        }


        // v2.9.16 Interactive Vector Node Editor Overlay
        if (s.activePanel == BottomPanel.VECTOR_NODE_PRO_EDIT && s.vnKnots.isNotEmpty()) {
            VectorNodeOverlay(
                canvasView = s.canvasViewRef,
                cameraTick = s.cameraTick,
                knots = s.vnKnots,
                selectedSubpath = s.vnSelectedSubpath,
                selectedKnot = s.vnSelectedKnot,
                onSelectKnot = { sp, kn ->
                    s.vnSelectedSubpath = sp
                    s.vnSelectedKnot = kn
                },
                onMoveKnotCommit = { sp, kn, dx, dy ->
                    vm.vectorMoveAnchorPro(sp, kn, dx, dy) {
                        vm.loadActiveVectorPathAsync { src, knots ->
                            s.vnSource = src
                            s.vnKnots = knots
                        }
                    }
                },
                onMoveHandleCommit = { sp, kn, handle, tx, ty ->
                    vm.vectorMoveHandlePro(sp, kn, handle, tx, ty) {
                        vm.loadActiveVectorPathAsync { src, knots ->
                            s.vnSource = src
                            s.vnKnots = knots
                        }
                    }
                }
            )
        }

        // Parça 8: Design Grid, Custom Guides & Live Pen Bezier Path Overlay
        BrushPathCanvasOverlays(
            canvasView = s.canvasViewRef,
            cameraTick = s.cameraTick,
            docW = (state.docInfo?.width ?: 2048u).toFloat(),
            docH = (state.docInfo?.height ?: 2048u).toFloat(),
            gridEnabled = s.designGridEnabled,
            gridDivisions = s.designGridDivisions,
            vGuides = s.customVGuides,
            hGuides = s.customHGuides,
            penModeActive = s.activePanel == BottomPanel.PEN_PATH_PRO_EDIT,
            penPoints = s.penPathPoints,
            penClosed = s.penPathClosed
        )

        // Live Selection Box & Active Selection Indicator
        s.selectPreviewRect?.let { r ->
            Canvas(modifier = Modifier.fillMaxSize()) {
                val left = min(r[0], r[2])
                val top = min(r[1], r[3])
                val w = kotlin.math.abs(r[2] - r[0])
                val h = kotlin.math.abs(r[3] - r[1])
                if (state.selectEllipse) {
                    drawOval(
                        color = Color(0xFF4F9CFF),
                        topLeft = Offset(left, top),
                        size = Size(w, h),
                        style = Stroke(width = 3f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(12f, 8f)))
                    )
                } else {
                    drawRect(
                        color = Color(0xFF4F9CFF),
                        topLeft = Offset(left, top),
                        size = Size(w, h),
                        style = Stroke(width = 3f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(12f, 8f)))
                    )
                }
            }
        }
        // Active selection pixel mask & organic contour are rendered at 60 FPS directly in blit.wgsl
        // Clone Stamp Source Crosshair
        if (state.activeTool == ActiveTool.CLONE_STAMP || state.activeTool == ActiveTool.HEALING_BRUSH) {
            state.cloneSourceDoc?.let { (cx, cy) ->
                val view = s.canvasViewRef
                if (view != null) {
                    val _tick = s.cameraTick
                    val (sx, sy) = view.docToScreen(cx, cy)
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        drawCircle(color = Color(0xFF2ED573), radius = 14f, center = Offset(sx, sy), style = Stroke(width = 2.5f))
                        drawLine(Color(0xFF2ED573), Offset(sx - 20f, sy), Offset(sx + 20f, sy), strokeWidth = 2.5f)
                        drawLine(Color(0xFF2ED573), Offset(sx, sy - 20f), Offset(sx, sy + 20f), strokeWidth = 2.5f)
                    }
                }
            }
        }

        // v4.6.0 Live BrushSizePreviewRing with amber accent & pixel readout
        if (s.showBrushSizeCircle) {
            val z = s.canvasViewRef?.getCurrentZoom() ?: 1f
            val rPx = (state.brushSize * z * 0.5f).coerceIn(4f, 260f)
            Canvas(modifier = Modifier.fillMaxSize()) {
                val c = Offset(size.width * 0.5f, size.height * 0.42f)
                drawCircle(color = StudioDesignTokens.Accent.copy(alpha = 0.14f), radius = rPx, center = c)
                drawCircle(color = Color(0xAA000000), radius = rPx + 1.5f, center = c, style = Stroke(width = 3.5f))
                drawCircle(color = StudioDesignTokens.Accent, radius = rPx, center = c, style = Stroke(width = 2.2f))
            }
        }

        // Live Ruler Straight-Line Guide Overlay
        s.rulerPreview?.let { line ->
            Canvas(modifier = Modifier.fillMaxSize()) {
                val guideColor = if (line.isSnapped) Color(0xFF2ED573) else Color(0xFF4F9CFF)
                drawLine(
                    color = guideColor,
                    start = Offset(line.startX, line.startY),
                    end = Offset(line.endX, line.endY),
                    strokeWidth = 4f,
                    pathEffect = if (line.isSnapped) null else PathEffect.dashPathEffect(floatArrayOf(16f, 10f))
                )
                drawCircle(color = Color.White, radius = 8f, center = Offset(line.startX, line.startY))
                drawCircle(color = guideColor, radius = 8f, center = Offset(line.endX, line.endY))
            }
            val topStartBusyByHigherPriority = (directDragging || directHasPendingTransform) ||
                s.activePanel == BottomPanel.TEXT_EDIT || s.activePanel == BottomPanel.SHAPE_EDIT
            if (!topStartBusyByHigherPriority) {
                Surface(
                    modifier = Modifier
                        .align(Alignment.TopStart)
                        .statusBarsPadding()
                        .padding(top = topHudOffset, start = 12.dp, end = 160.dp)
                        .heightIn(min = 36.dp)
                        .widthIn(max = 172.dp),
                    shape = RoundedCornerShape(18.dp),
                    color = if (line.isSnapped) Color(0xDD1E462F) else Color(0xDD1A2333)
                ) {
                    Box(
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                        contentAlignment = Alignment.CenterStart
                    ) {
                        Text(
                            text = if (line.isSnapped) "Cetvel · ${line.angleDeg}° (Hizalandı)" else "Cetvel · ${line.angleDeg}°",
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
        // Isolated 60 FPS Live Stroke Ribbon Trail (does NOT trigger StudioScreen recomposition!)
        if (!isPaintPhase4DragTool(state.activeTool)) {
            RetouchTrailOverlay(
                trailPoints = s.retouchTrailPoints,
                activeTool = state.activeTool,
                brushSize = state.brushSize,
                zoomProvider = { s.canvasViewRef?.getCurrentZoom() ?: 1f }
            )
        }
        PaintPhase4CanvasOverlay(state = state, s = s)
        // Fix #5 (v2.8.1): Show symmetry axis guides ONLY while actively in Draw/Brush/Pencil/Eraser mode!
        if (state.symmetryMode != "off" && (s.activePanel == BottomPanel.DRAW_MENU || state.activeTool in setOf(ActiveTool.BRUSH, ActiveTool.PENCIL, ActiveTool.ERASER, ActiveTool.MIXER_BRUSH, ActiveTool.COLOR_REPLACE))) {
            SymmetryAxisOverlay(
                mode = state.symmetryMode,
                canvasViewRef = s.canvasViewRef,
                docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat(),
                docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat(),
                cameraTick = s.cameraTick
            )
        }
        // Live Retouch brush ring indicator while dragging
        s.retouchCursor?.let { (cx, cy) ->
            val zoom = s.canvasViewRef?.getCurrentZoom() ?: 1f
            val rPx = (state.brushSize * 0.5f * zoom).coerceIn(10f, 180f)
            Canvas(modifier = Modifier.fillMaxSize()) {
                drawCircle(color = Color(0x88000000), radius = rPx + 2f, center = Offset(cx, cy), style = Stroke(width = 4f))
                drawCircle(color = Color.White, radius = rPx, center = Offset(cx, cy), style = Stroke(width = 2.5f))
            }
        }
        // Interactive 60 FPS Full-Canvas Draggable Tone Curve Overlay (toggled by tapping the mini curve box)
        if (s.activePanel == BottomPanel.CURVES_LIVE && s.curveOverlayExpanded) {
            val view = s.canvasViewRef
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            if (view != null) {
                val _tick = s.cameraTick
                val density = LocalDensity.current
                val focusBounds = if (s.curveFocusActiveLayer && !state.effectTargetAllLayers) s.curveFocusBounds else null
                val (rawL, rawT) = if (focusBounds != null && focusBounds.size == 4) {
                    view.docToScreen(focusBounds[0], focusBounds[1])
                } else {
                    view.docToScreen(0f, 0f)
                }
                val (rawR, rawB) = if (focusBounds != null && focusBounds.size == 4) {
                    view.docToScreen(focusBounds[2], focusBounds[3])
                } else {
                    view.docToScreen(docW, docH)
                }
                val minBoxPx = with(density) { 200.dp.toPx() }
                val marginPx = with(density) { 18.dp.toPx() }
                val topSafePx = with(density) { 68.dp.toPx() }
                val bottomBarPx = if (s.measuredBottomBarPx > 10f) {
                    s.measuredBottomBarPx + with(density) { 28.dp.toPx() }
                } else {
                    with(density) { 160.dp.toPx() }
                }
                val viewW = view.width.coerceAtLeast(1).toFloat()
                val viewH = view.height.coerceAtLeast(1).toFloat()
                val layout = rememberStudioLayoutInfo()
                val leftSafePx = marginPx
                val rightSafePx = (viewW - marginPx).coerceAtLeast(leftSafePx + 120f)
                val bottomSafePx = if (layout.isLandscape) {
                    (viewH - marginPx).coerceAtLeast(topSafePx + 120f)
                } else {
                    (viewH - bottomBarPx).coerceAtLeast(topSafePx + 120f)
                }
                val maxSafeW = (rightSafePx - leftSafePx).coerceAtLeast(120f)
                val maxSafeH = (bottomSafePx - topSafePx).coerceAtLeast(120f)
                val rawCx = (rawL + rawR) * 0.5f
                val rawCy = (rawT + rawB) * 0.5f
                val boxW = abs(rawR - rawL).coerceIn(min(minBoxPx, maxSafeW), maxSafeW)
                val boxH = abs(rawB - rawT).coerceIn(min(minBoxPx, maxSafeH), maxSafeH)
                val boxL = (rawCx - boxW * 0.5f).coerceIn(leftSafePx, (rightSafePx - boxW).coerceAtLeast(leftSafePx))
                val boxT = (rawCy - boxH * 0.5f).coerceIn(topSafePx, (bottomSafePx - boxH).coerceAtLeast(topSafePx))
                val boxR = boxL + boxW
                val boxB = boxT + boxH

                fun evalMonotoneCurve(x: Float, pts: List<Pair<Float, Float>>): Float {
                    if (pts.isEmpty()) return x.coerceIn(0f, 1f)
                    if (pts.size == 1) return pts[0].second.coerceIn(0f, 1f)
                    val sorted = pts.sortedBy { it.first }
                    if (x <= sorted.first().first) return sorted.first().second.coerceIn(0f, 1f)
                    if (x >= sorted.last().first) return sorted.last().second.coerceIn(0f, 1f)
                    val n = sorted.size
                    val sec = FloatArray(n - 1)
                    for (i in 0 until n - 1) {
                        val dx = (sorted[i + 1].first - sorted[i].first).coerceAtLeast(1e-4f)
                        sec[i] = (sorted[i + 1].second - sorted[i].second) / dx
                    }
                    val tang = FloatArray(n)
                    tang[0] = sec[0]
                    tang[n - 1] = sec[n - 2]
                    for (i in 1 until n - 1) {
                        tang[i] = if (sec[i - 1] * sec[i] <= 0f) 0f else (sec[i - 1] + sec[i]) * 0.5f
                    }
                    var seg = 0
                    while (seg < n - 2 && x > sorted[seg + 1].first) seg++
                    val x0 = sorted[seg].first
                    val x1 = sorted[seg + 1].first
                    val dx = (x1 - x0).coerceAtLeast(1e-4f)
                    val t = ((x - x0) / dx).coerceIn(0f, 1f)
                    val t2 = t * t
                    val t3 = t2 * t
                    val h00 = 2f * t3 - 3f * t2 + 1f
                    val h10 = t3 - 2f * t2 + t
                    val h01 = -2f * t3 + 3f * t2
                    val h11 = t3 - t2
                    return (h00 * sorted[seg].second + h10 * dx * tang[seg] + h01 * sorted[seg + 1].second + h11 * dx * tang[seg + 1]).coerceIn(0f, 1f)
                }

                fun nodeScreen(pt: Pair<Float, Float>): Offset =
                    Offset(boxL + pt.first * boxW, boxB - pt.second * boxH)

                val chColor = when (s.curveChannelIdx) {
                    1 -> Color(0xFFFF5252)
                    2 -> Color(0xFF4ADE80)
                    3 -> Color(0xFF60A5FA)
                    else -> Color.White
                }
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(boxL, boxT, boxW, boxH, s.curveChannelIdx, s.curveEyedropperMode, s.curveFocusActiveLayer) {
                            val hitRadiusPx = with(density) { 34.dp.toPx() }
                            awaitEachGesture {
                                val down = awaitFirstDown(requireUnconsumed = false)
                                down.consume()
                                val pos = down.position
                                if (s.curveEyedropperMode in 1..3 && pos.x in boxL..boxR && pos.y in boxT..boxB) {
                                    val (dx, dy) = view.screenToDoc(pos.x, pos.y)
                                    val nx = (dx / docW).coerceIn(0f, 1f)
                                    val ny = (dy / docH).coerceIn(0f, 1f)
                                    val mode = s.curveEyedropperMode
                                    vm.sampleColorAtNorm(nx, ny) { info ->
                                        if (s.activePanel != BottomPanel.CURVES_LIVE) return@sampleColorAtNorm
                                        s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                                        s.curveRedoStack = emptyList()
                                        val lum = (info.luma.toInt() / 255f).coerceIn(0.02f, 0.98f)
                                        when (mode) {
                                            1 -> {
                                                val pts = s.curveRgbNodes.toMutableList()
                                                pts[0] = (lum.coerceAtMost(0.45f)) to 0f
                                                s.curveRgbNodes = pts.sortedBy { it.first }
                                            }
                                            2 -> {
                                                val rIn = (info.r.toInt() / 255f).coerceIn(0.05f, 0.95f)
                                                val gIn = (info.g.toInt() / 255f).coerceIn(0.05f, 0.95f)
                                                val bIn = (info.b.toInt() / 255f).coerceIn(0.05f, 0.95f)
                                                s.curveRedNodes = listOf(0f to 0f, rIn to lum, 1f to 1f)
                                                s.curveGreenNodes = listOf(0f to 0f, gIn to lum, 1f to 1f)
                                                s.curveBlueNodes = listOf(0f to 0f, bIn to lum, 1f to 1f)
                                            }
                                            3 -> {
                                                val pts = s.curveRgbNodes.toMutableList()
                                                pts[pts.lastIndex] = (lum.coerceAtLeast(0.55f)) to 1f
                                                s.curveRgbNodes = pts.sortedBy { it.first }
                                            }
                                        }
                                        s.curveEyedropperMode = 0
                                        vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                                        vm.refreshHistogram(force = true)
                                    }
                                    s.draggingCurveNode = -1
                                    while (true) {
                                        val ev = awaitPointerEvent()
                                        ev.changes.forEach { it.consume() }
                                        if (ev.changes.none { it.pressed }) break
                                    }
                                    return@awaitEachGesture
                                }

                                val nodes = s.activeCurveNodes()
                                var bestIdx = -1
                                var bestDist = hitRadiusPx
                                nodes.forEachIndexed { i, pt ->
                                    val sp = nodeScreen(pt)
                                    val d = hypot((pos.x - sp.x).toDouble(), (pos.y - sp.y).toDouble()).toFloat()
                                    if (d < bestDist) {
                                        bestDist = d
                                        bestIdx = i
                                    }
                                }
                                if (bestIdx == -1 && pos.x in boxL..boxR && pos.y in boxT..boxB) {
                                    val nx = ((pos.x - boxL) / boxW).coerceIn(0.03f, 0.97f)
                                    val ny = ((boxB - pos.y) / boxH).coerceIn(0f, 1f)
                                    if (nodes.size < 16) {
                                        s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                                        s.curveRedoStack = emptyList()
                                        val updated = (nodes + (nx to ny)).sortedBy { it.first }
                                        s.setActiveCurveNodes(updated)
                                        bestIdx = updated.indexOfFirst { abs(it.first - nx) < 0.002f && abs(it.second - ny) < 0.002f }
                                        vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                                    }
                                } else if (bestIdx >= 0) {
                                    s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                                    s.curveRedoStack = emptyList()
                                }
                                val draggingIdx = bestIdx
                                s.draggingCurveNode = draggingIdx
                                s.curveSelectedNodeIdx = draggingIdx

                                while (true) {
                                    val event = awaitPointerEvent()
                                    if (event.changes.size > 1) break
                                    val change = event.changes.firstOrNull { it.id == down.id } ?: break
                                    if (!change.pressed) break
                                    if (draggingIdx >= 0) {
                                        val curNodes = s.activeCurveNodes()
                                        if (draggingIdx in curNodes.indices) {
                                            change.consume()
                                            val ny = ((boxB - change.position.y) / boxH).coerceIn(0f, 1f)
                                            val nx = if (draggingIdx == 0) {
                                                ((change.position.x - boxL) / boxW).coerceIn(0f, (curNodes[1].first - 0.03f).coerceAtLeast(0f))
                                            } else if (draggingIdx == curNodes.lastIndex) {
                                                ((change.position.x - boxL) / boxW).coerceIn((curNodes[draggingIdx - 1].first + 0.03f).coerceAtMost(1f), 1f)
                                            } else {
                                                val mid = (curNodes[draggingIdx - 1].first + curNodes[draggingIdx + 1].first) * 0.5f
                                                val lo = (curNodes[draggingIdx - 1].first + 0.025f).coerceAtMost(mid)
                                                val hi = (curNodes[draggingIdx + 1].first - 0.025f).coerceAtLeast(mid)
                                                ((change.position.x - boxL) / boxW).coerceIn(lo, hi)
                                            }
                                            val updated = curNodes.toMutableList().apply { this[draggingIdx] = nx to ny }
                                            s.setActiveCurveNodes(updated)
                                            vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                                            vm.refreshHistogram()
                                        }
                                    }
                                }
                                s.draggingCurveNode = -1
                                vm.refreshHistogram(force = true)
                            }
                        })
                ) {
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        // Live RGB / Luma Histogram directly behind the Curves grid (Madde 2)
                        val hist = state.histogram
                        if (hist != null && hist.luma.size >= 2) {
                            fun drawHistArea(bins: List<Float>, fill: Color) {
                                val hp = Path()
                                val step = boxW / (bins.size - 1).toFloat()
                                hp.moveTo(boxL, boxB)
                                bins.forEachIndexed { i, v ->
                                    hp.lineTo(boxL + i * step, boxB - v.coerceIn(0f, 1f) * boxH * 0.42f)
                                }
                                hp.lineTo(boxR, boxB)
                                hp.close()
                                drawPath(hp, color = fill)
                            }
                            when (s.curveChannelIdx) {
                                1 -> drawHistArea(hist.red, Color(0x38FF5252))
                                2 -> drawHistArea(hist.green, Color(0x384ADE80))
                                3 -> drawHistArea(hist.blue, Color(0x3860A5FA))
                                else -> {
                                    drawHistArea(hist.red, Color(0x1CFF5252))
                                    drawHistArea(hist.green, Color(0x1C4ADE80))
                                    drawHistArea(hist.blue, Color(0x1C60A5FA))
                                    drawHistArea(hist.luma, Color(0x28FFFFFF))
                                }
                            }
                        }

                        drawRect(
                            color = if (focusBounds != null) Color(0x66F59E0B) else Color(0xCCFFFFFF),
                            topLeft = Offset(boxL, boxT),
                            size = Size(boxW, boxH),
                            style = Stroke(width = if (focusBounds != null) 2.6f else 2.2f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(14f, 10f)))
                        )
                        for (g in 1..3) {
                            val t = g / 4f
                            drawLine(Color(0x28FFFFFF), Offset(boxL + boxW * t, boxT), Offset(boxL + boxW * t, boxB), 1f)
                            drawLine(Color(0x28FFFFFF), Offset(boxL, boxT + boxH * t), Offset(boxR, boxT + boxH * t), 1f)
                        }
                        drawLine(Color(0x44FFFFFF), Offset(boxL, boxB), Offset(boxR, boxT), 1.5f)

                        val nodes = s.activeCurveNodes()
                        val path = Path()
                        val steps = 72
                        for (i in 0..steps) {
                            val x = i.toFloat() / steps.toFloat()
                            val y = evalMonotoneCurve(x, nodes)
                            val sx = boxL + x * boxW
                            val sy = boxB - y * boxH
                            if (i == 0) path.moveTo(sx, sy) else path.lineTo(sx, sy)
                        }
                        drawPath(path, color = Color(0xBB000000), style = Stroke(width = 6.5f))
                        drawPath(path, color = chColor, style = Stroke(width = 3.2f))

                        nodes.forEachIndexed { i, node ->
                            val pt = nodeScreen(node)
                            val active = s.draggingCurveNode == i || s.curveSelectedNodeIdx == i
                            drawCircle(
                                color = if (active) Color(0xCCF59E0B) else Color(0x77FFFFFF),
                                radius = if (active) 30f else 22f,
                                center = pt
                            )
                            drawCircle(
                                color = if (active) Color(0xFFF59E0B) else Color.White,
                                radius = if (active) 28f else 20f,
                                center = pt,
                                style = Stroke(width = 2.5f)
                            )
                            drawCircle(color = Color.White, radius = 5f, center = pt)
                        }
                    }
                }
            }
        }
        // v3.1.2 Phase 6 (P0-4 + P2-1): Replace Color single & multi-sample (+/-) tap sampling + canvas markers
        if (s.activePanel == BottomPanel.REPLACE_COLOR_EDIT && !s.singleFingerPanMode) {
            val view = s.canvasViewRef
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            if (view != null) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(
                            docW, docH,
                            s.rcFuzziness, s.rcHue, s.rcSaturation, s.rcLightness,
                            s.rcLocalized, s.rcRange, s.rcSampleMode,
                            s.rcAddPoints, s.rcSubtractPoints, s.rcSampleOrder
                        ) {
                            detectTapGestures { pos ->
                                val (dx, dy) = view.screenToDoc(pos.x, pos.y)
                                val cx = dx.coerceIn(0f, docW)
                                val cy = dy.coerceIn(0f, docH)
                                when (s.rcSampleMode) {
                                    1 -> {
                                        val newAdd = s.rcAddPoints + (cx to cy)
                                        val newOrder = s.rcSampleOrder + "+"
                                        s.rcAddPoints = newAdd
                                        s.rcSampleOrder = newOrder
                                        s.rcSampleX = cx
                                        s.rcSampleY = cy
                                        val addFlat = newAdd.flatMap { listOf(it.first, it.second) }
                                        val subFlat = s.rcSubtractPoints.flatMap { listOf(it.first, it.second) }
                                        if (newAdd.size == 1) {
                                            vm.sampleColorAtNorm((cx / docW).coerceIn(0f, 1f), (cy / docH).coerceIn(0f, 1f)) { info ->
                                                val hex = String.format(
                                                    java.util.Locale.US,
                                                    "#%02X%02X%02X",
                                                    info.r.toInt() and 0xFF,
                                                    info.g.toInt() and 0xFF,
                                                    info.b.toInt() and 0xFF
                                                )
                                                s.rcColorHex = hex
                                                vm.updateProxyReplaceColor(
                                                    hex, s.rcFuzziness, s.rcHue, s.rcSaturation, s.rcLightness,
                                                    s.rcLocalized, s.rcRange, cx, cy,
                                                    addFlat, subFlat, newOrder
                                                )
                                            }
                                        } else {
                                            vm.updateProxyReplaceColor(
                                                s.rcColorHex, s.rcFuzziness, s.rcHue, s.rcSaturation, s.rcLightness,
                                                s.rcLocalized, s.rcRange, cx, cy,
                                                addFlat, subFlat, newOrder
                                            )
                                        }
                                    }
                                    2 -> {
                                        val newSub = s.rcSubtractPoints + (cx to cy)
                                        val newOrder = s.rcSampleOrder + "-"
                                        s.rcSubtractPoints = newSub
                                        s.rcSampleOrder = newOrder
                                        val addFlat = s.rcAddPoints.flatMap { listOf(it.first, it.second) }
                                        val subFlat = newSub.flatMap { listOf(it.first, it.second) }
                                        vm.updateProxyReplaceColor(
                                            s.rcColorHex, s.rcFuzziness, s.rcHue, s.rcSaturation, s.rcLightness,
                                            s.rcLocalized, s.rcRange, s.rcSampleX, s.rcSampleY,
                                            addFlat, subFlat, newOrder
                                        )
                                    }
                                    else -> {
                                        s.rcAddPoints = emptyList()
                                        s.rcSubtractPoints = emptyList()
                                        s.rcSampleOrder = emptyList()
                                        s.rcSampleX = cx
                                        s.rcSampleY = cy
                                        vm.sampleColorAtNorm((cx / docW).coerceIn(0f, 1f), (cy / docH).coerceIn(0f, 1f)) { info ->
                                            val hex = String.format(
                                                java.util.Locale.US,
                                                "#%02X%02X%02X",
                                                info.r.toInt() and 0xFF,
                                                info.g.toInt() and 0xFF,
                                                info.b.toInt() and 0xFF
                                            )
                                            s.rcColorHex = hex
                                            vm.updateProxyReplaceColor(
                                                hex, s.rcFuzziness, s.rcHue, s.rcSaturation, s.rcLightness,
                                                s.rcLocalized, s.rcRange, cx, cy,
                                                emptyList(), emptyList(), emptyList()
                                            )
                                        }
                                    }
                                }
                            }
                        }
                ) {
                    val hasMarkers = s.rcAddPoints.isNotEmpty() || s.rcSubtractPoints.isNotEmpty()
                    val showSingleCrosshair = s.rcLocalized && !hasMarkers && s.rcSampleX >= 0f && s.rcSampleY >= 0f
                    if (showSingleCrosshair || hasMarkers) {
                        Canvas(modifier = Modifier.fillMaxSize()) {
                            if (showSingleCrosshair) {
                                val (sx, sy) = view.docToScreen(s.rcSampleX, s.rcSampleY)
                                val center = Offset(sx, sy)
                                drawCircle(color = Color.Black.copy(alpha = 0.65f), radius = 14f, center = center, style = Stroke(width = 3.5f))
                                drawCircle(color = Color.White, radius = 14f, center = center, style = Stroke(width = 1.8f))
                                drawLine(Color.White, Offset(sx - 20f, sy), Offset(sx - 6f, sy), strokeWidth = 2f)
                                drawLine(Color.White, Offset(sx + 6f, sy), Offset(sx + 20f, sy), strokeWidth = 2f)
                                drawLine(Color.White, Offset(sx, sy - 20f), Offset(sx, sy - 6f), strokeWidth = 2f)
                                drawLine(Color.White, Offset(sx, sy + 6f), Offset(sx, sy + 20f), strokeWidth = 2f)
                            }
                            s.rcAddPoints.forEach { (px, py) ->
                                val (sx, sy) = view.docToScreen(px, py)
                                val c = Offset(sx, sy)
                                drawCircle(color = Color(0xFF22C55E), radius = 10f, center = c)
                                drawCircle(color = Color.White, radius = 10f, center = c, style = Stroke(width = 2f))
                                drawLine(Color.White, Offset(sx - 5f, sy), Offset(sx + 5f, sy), strokeWidth = 2f)
                                drawLine(Color.White, Offset(sx, sy - 5f), Offset(sx, sy + 5f), strokeWidth = 2f)
                            }
                            s.rcSubtractPoints.forEach { (px, py) ->
                                val (sx, sy) = view.docToScreen(px, py)
                                val c = Offset(sx, sy)
                                drawCircle(color = Color(0xFFEF4444), radius = 10f, center = c)
                                drawCircle(color = Color.White, radius = 10f, center = c, style = Stroke(width = 2f))
                                drawLine(Color.White, Offset(sx - 5f, sy), Offset(sx + 5f, sy), strokeWidth = 2f)
                            }
                        }
                    }
                }
            }
        }
        // v2.3.0 Parça 2: HSL Targeted Adjustment Tool (TAT) — touch photo to auto-pick HSL color band & drag left/right
        if (s.activePanel == BottomPanel.HSL_MIXER_LIVE && s.hslTatActive && !s.singleFingerPanMode) {
            val view = s.canvasViewRef
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            if (view != null) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(docW, docH, s.hslTatParamIdx) {
                            detectDragGestures(
                                onDragStart = { pos ->
                                    val (dx, dy) = view.screenToDoc(pos.x, pos.y)
                                    val nx = (dx / docW).coerceIn(0f, 1f)
                                    val ny = (dy / docH).coerceIn(0f, 1f)
                                    vm.sampleColorAtNorm(nx, ny) { info ->
                                        s.hslBandIdx = info.hslBand.toInt().coerceIn(0, 7)
                                    }
                                },
                                onDrag = { change, dragAmount ->
                                    change.consume()
                                    val delta = (dragAmount.x * 0.45f)
                                    val idx = s.hslBandIdx.coerceIn(0, 7)
                                    when (s.hslTatParamIdx) {
                                        0 -> s.hslHue = s.hslHue.toMutableList().apply { this[idx] = (this[idx] + delta).coerceIn(-100f, 100f) }
                                        2 -> s.hslLum = s.hslLum.toMutableList().apply { this[idx] = (this[idx] + delta).coerceIn(-100f, 100f) }
                                        else -> s.hslSat = s.hslSat.toMutableList().apply { this[idx] = (this[idx] + delta).coerceIn(-100f, 100f) }
                                    }
                                    vm.updateProxyHslMixer(s.hslHue, s.hslSat, s.hslLum)
                                }
                            )
                        }
                )
            }
        }
        // v2.9.57: Interactive On-Canvas Drag & Pinch-Scale for Render Pro (Tree / Flame / Picture Frame)
        if (s.activePanel == BottomPanel.RENDER_STUDIO_PRO_EDIT &&
            s.renderProCmd in setOf("filter.render.tree", "filter.render.flame", "filter.render.pictureFrame")
        ) {
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            val viewRef = s.canvasViewRef
            if (viewRef != null) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(
                            if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(docW, docH, s.renderProCmd) {
                                awaitPointerEventScope {
                                    while (true) {
                                        val firstDown = awaitFirstDown(requireUnconsumed = false)
                                        var prevSingle = firstDown.position
                                        var isPinch = false
                                        var prevDist = 0f
                                        var prevMid = Offset.Zero
                                        while (true) {
                                            val ev = awaitPointerEvent()
                                            val pressed = ev.changes.filter { it.pressed }
                                            if (pressed.isEmpty()) break
                                            if (pressed.size >= 2) {
                                                val p0 = pressed[0].position
                                                val p1 = pressed[1].position
                                                val mid = Offset((p0.x + p1.x) * 0.5f, (p0.y + p1.y) * 0.5f)
                                                val dist = kotlin.math.hypot((p1.x - p0.x).toDouble(), (p1.y - p0.y).toDouble()).toFloat().coerceAtLeast(1f)
                                                if (!isPinch) {
                                                    isPinch = true
                                                    prevDist = dist
                                                    prevMid = mid
                                                } else {
                                                    val scaleFactor = (dist / prevDist.coerceAtLeast(1f)).coerceIn(0.82f, 1.22f)
                                                    val dPan = mid - prevMid
                                                    val cz = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                                    s.renderScale = (s.renderScale * scaleFactor).coerceIn(0.25f, 2.5f)
                                                    if (dPan != Offset.Zero) {
                                                        s.renderOffsetXNorm = (s.renderOffsetXNorm + (dPan.x / cz) / docW).coerceIn(-0.9f, 0.9f)
                                                        s.renderOffsetYNorm = (s.renderOffsetYNorm + (dPan.y / cz) / docH).coerceIn(-0.9f, 0.9f)
                                                    }
                                                    s.panelHasUnsavedEdits = true
                                                    vm.updateProxyFilterPro(s.renderProCmd, buildRenderProJson(s))
                                                    prevDist = dist
                                                    prevMid = mid
                                                }
                                                pressed.forEach { it.consume() }
                                            } else if (!isPinch) {
                                                val pt = pressed[0]
                                                val pan = pt.position - prevSingle
                                                prevSingle = pt.position
                                                if (pan != Offset.Zero) {
                                                    val cz = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                                    s.renderOffsetXNorm = (s.renderOffsetXNorm + (pan.x / cz) / docW).coerceIn(-0.9f, 0.9f)
                                                    s.renderOffsetYNorm = (s.renderOffsetYNorm + (pan.y / cz) / docH).coerceIn(-0.9f, 0.9f)
                                                    s.panelHasUnsavedEdits = true
                                                    vm.updateProxyFilterPro(s.renderProCmd, buildRenderProJson(s))
                                                    pt.consume()
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        )
                )
            }
        }
        if (s.activePanel == BottomPanel.PUPPET_WARP_EDIT) {
            val puppetMeshSegments by vm.puppetMeshSegments.collectAsState()
            PuppetWarpCanvasOverlay(
                canvasViewRef = s.canvasViewRef,
                cameraTick = s.cameraTick,
                docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat(),
                docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat(),
                pins = s.puppetPins,
                selectedIdx = s.puppetSelectedIdx,
                showMesh = s.puppetShowMesh,
                meshSegments = puppetMeshSegments,
                handPanEnabled = s.singleFingerPanMode,
                onSelectPin = { s.puppetSelectedIdx = it },
                onPushUndo = { snapshot ->
                    s.puppetUndoStack = (s.puppetUndoStack + listOf(snapshot)).takeLast(state.historyLimit.coerceAtLeast(40))
                    s.puppetRedoStack = emptyList()
                },
                onAddPin = { dx, dy ->
                    s.puppetUndoStack = (s.puppetUndoStack + listOf(s.puppetPins)).takeLast(state.historyLimit.coerceAtLeast(40))
                    s.puppetRedoStack = emptyList()
                    val next = s.puppetPins + PuppetPinPoint(dx, dy, dx, dy, null, 0)
                    s.puppetPins = next
                    s.puppetSelectedIdx = next.lastIndex
                },
                onDeletePin = { idx ->
                    if (idx in s.puppetPins.indices) {
                        s.puppetUndoStack = (s.puppetUndoStack + listOf(s.puppetPins)).takeLast(state.historyLimit.coerceAtLeast(40))
                        s.puppetRedoStack = emptyList()
                        val next = s.puppetPins.toMutableList().apply { removeAt(idx) }
                        s.puppetPins = next
                        s.puppetSelectedIdx = if (next.isEmpty()) -1 else (idx.coerceAtMost(next.lastIndex))
                        if (next.isEmpty() && !s.puppetShowMesh) {
                            vm.resetProxyPreview()
                        } else {
                            vm.updateProxyPuppetWarp(next, s.puppetMode, s.puppetDensity, s.puppetExpansion, includeMesh = s.puppetShowMesh)
                        }
                    }
                },
                onMovePin = { idx, nx, ny ->
                    if (idx in s.puppetPins.indices) {
                        val updated = s.puppetPins.toMutableList()
                        val old = updated[idx]
                        updated[idx] = PuppetPinPoint(old.srcX, old.srcY, nx, ny, old.rotateDeg, old.depth)
                        s.puppetPins = updated
                        vm.updateProxyPuppetWarp(updated, s.puppetMode, s.puppetDensity, s.puppetExpansion, includeMesh = s.puppetShowMesh)
                    }
                },
                onRestorePins = { prev ->
                    s.puppetPins = prev
                    if (prev.isEmpty() && !s.puppetShowMesh) {
                        vm.resetProxyPreview()
                    } else {
                        vm.updateProxyPuppetWarp(prev, s.puppetMode, s.puppetDensity, s.puppetExpansion, includeMesh = s.puppetShowMesh)
                    }
                },
                onPinchPan = { dPanX, dPanY, zoomScale, cx, cy, dRotRad ->
                    s.canvasViewRef?.applyExternalPinchPan(zoomScale, dPanX, dPanY, cx, cy, dRotRad)
                    s.cameraTick++
                }
            )
        }
        // v0.9.8 Interactive 60 FPS On-Canvas Liquify Drag Overlay
        if (s.activePanel == BottomPanel.LIQUIFY_EDIT) {
            val viewRef = s.canvasViewRef
            if (viewRef != null) {
                androidx.compose.foundation.Canvas(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(
                            if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(s.liquifyTool, s.liquifySize, s.liquifyPressure) {
                            awaitPointerEventScope {
                                while (true) {
                                    val firstDown = awaitFirstDown(requireUnconsumed = false)
                                var singleStrokeActive = false
                                var pinchActive = false
                                var prevDist = 0f
                                var prevAng = 0f
                                var prevCentroid = Offset.Zero
                                val downPos = firstDown.position

                                while (true) {
                                    val event = awaitPointerEvent()
                                    val pressed = event.changes.filter { it.pressed }
                                    if (pressed.isEmpty()) {
                                        if (singleStrokeActive) {
                                            vm.onLiquifyEnd()
                                        }
                                        s.liquifyCursorScreen = null
                                        break
                                    }
                                    if (pressed.size >= 2) {
                                        if (singleStrokeActive) {
                                            vm.onLiquifyEnd()
                                            singleStrokeActive = false
                                        }
                                        s.liquifyCursorScreen = null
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
                                    } else if (!pinchActive) {
                                        val ch = pressed[0]
                                        val pos = ch.position
                                        ch.consume()
                                        if (!singleStrokeActive) {
                                            val moved = kotlin.math.hypot((pos.x - downPos.x).toDouble(), (pos.y - downPos.y).toDouble()).toFloat()
                                            if (moved > 3f || s.liquifyTool == "bloat" || s.liquifyTool == "pucker" || s.liquifyTool == "twirlCw") {
                                                singleStrokeActive = true
                                                s.liquifyCursorScreen = pos
                                                val (dx0, dy0) = viewRef.screenToDoc(downPos.x, downPos.y)
                                                vm.onLiquifyStartPro(s.liquifyTool, s.liquifySize, s.liquifyPressure, s.liquifyDensity, s.liquifyRate, dx0, dy0)
                                                val (dx, dy) = viewRef.screenToDoc(pos.x, pos.y)
                                                vm.onLiquifyMove(dx, dy)
                                            }
                                        } else {
                                            s.liquifyCursorScreen = pos
                                            val (dx, dy) = viewRef.screenToDoc(pos.x, pos.y)
                                            vm.onLiquifyMove(dx, dy)
                                        }
                                    }
                                }
                                }
                            }
                        }
                        )
                ) {
                    val cur = s.liquifyCursorScreen
                    if (cur != null) {
                        val rPx = (s.liquifySize * 0.5f * viewRef.getCurrentZoom()).coerceIn(10f, 360f)
                        drawCircle(Color.White.copy(alpha = 0.85f), radius = rPx, center = cur, style = Stroke(width = 2.2f))
                        drawCircle(Color(0x884F9CFF), radius = (rPx - 2f).coerceAtLeast(4f), center = cur, style = Stroke(width = 1.2f))
                    }
                }
            }
        }

        // v2.4.0 Parça 3 (Blok 2): Liquify Lasso Freeze Touch Overlay
        if (s.activePanel == BottomPanel.LIQUIFY_EDIT && s.liquifyTool == "lassoFreeze" && !s.singleFingerPanMode) {
            val viewRef = s.canvasViewRef
            if (viewRef != null) {
                Canvas(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(viewRef, s.liquifyTool) {
                            detectDragGestures(
                                onDragStart = { pos -> s.liquifyLassoPoints = listOf(pos) },
                                onDrag = { change, _ ->
                                    change.consume()
                                    val prev = s.liquifyLassoPoints.lastOrNull()
                                    if (prev == null || kotlin.math.hypot((change.position.x - prev.x).toDouble(), (change.position.y - prev.y).toDouble()) > 6.0) {
                                        s.liquifyLassoPoints = s.liquifyLassoPoints + change.position
                                    }
                                },
                                onDragEnd = {
                                    val pts = s.liquifyLassoPoints
                                    s.liquifyLassoPoints = emptyList()
                                    if (pts.size >= 3) {
                                        val docPts = pts.map { p ->
                                            val (dx, dy) = viewRef.screenToDoc(p.x, p.y)
                                            uniffi.kastamonushop_ffi.StrokeSample(dx, dy, 1f, 0f, 0f, 0f, 0.0)
                                        }
                                        vm.liquifyLassoMask(docPts, freeze = true)
                                    }
                                },
                                onDragCancel = { s.liquifyLassoPoints = emptyList() }
                            )
                        }
                ) {
                    if (s.liquifyLassoPoints.size >= 2) {
                        val path = Path().apply {
                            moveTo(s.liquifyLassoPoints.first().x, s.liquifyLassoPoints.first().y)
                            s.liquifyLassoPoints.drop(1).forEach { lineTo(it.x, it.y) }
                        }
                        drawPath(path, color = Color(0xFFFF4D6D), style = Stroke(width = 3f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(12f, 8f))))
                    }
                }
            }
        }

        // v2.4.0 Parça 3 (Blok 5a): CAF Green/Red Sampling Brush Overlay
        if (s.activePanel == BottomPanel.CONTENT_AWARE_FILL_EDIT && s.cafBrushActive && !s.singleFingerPanMode) {
            val viewRef = s.canvasViewRef
            if (viewRef != null) {
                Canvas(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(viewRef, s.cafBrushAdd, s.cafBrushSize) {
                            detectDragGestures(
                                onDragStart = { pos -> s.cafActiveScreenStroke = listOf(pos) },
                                onDrag = { change, _ ->
                                    change.consume()
                                    s.cafActiveScreenStroke = s.cafActiveScreenStroke + change.position
                                },
                                onDragEnd = {
                                    val pts = s.cafActiveScreenStroke
                                    s.cafActiveScreenStroke = emptyList()
                                    if (pts.isNotEmpty()) {
                                        val docPts = pts.map { p ->
                                            val (dx, dy) = viewRef.screenToDoc(p.x, p.y)
                                            uniffi.kastamonushop_ffi.StrokeSample(dx, dy, 1f, 0f, 0f, 0f, 0.0)
                                        }
                                        val entry = uniffi.kastamonushop_ffi.CafSamplingStrokeInput(s.cafBrushAdd, s.cafBrushSize, docPts)
                                        s.cafStrokes = (s.cafStrokes + entry).takeLast(state.historyLimit.coerceAtLeast(32))
                                        if (s.cafBrushAdd && s.cafSampling != "custom") s.cafSampling = "custom"
                                        vm.updateProxyContentAwareFillPro(
                                            s.cafSampling, s.cafColorAdaptation, s.cafRotationAdaptation,
                                            s.cafScale, s.cafMirror, s.cafSampleAllLayers, s.cafStrokes
                                        )
                                    }
                                },
                                onDragCancel = { s.cafActiveScreenStroke = emptyList() }
                            )
                        }
                ) {
                    val col = if (s.cafBrushAdd) Color(0x664ADE80) else Color(0x66FF5252)
                    val rPx = (s.cafBrushSize * 0.5f * viewRef.getCurrentZoom()).coerceIn(8f, 120f)
                    s.cafActiveScreenStroke.forEach { pt -> drawCircle(col, radius = rPx, center = pt) }
                }
            }
        }

        // v2.4.0 Parça 3 (Blok 5b): CAS Blue Protect Mask Brush Overlay
        if (s.activePanel == BottomPanel.CONTENT_AWARE_SCALE_EDIT && s.casBrushActive && !s.singleFingerPanMode) {
            val viewRef = s.canvasViewRef
            if (viewRef != null) {
                Canvas(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(viewRef, s.casBrushAdd, s.casBrushSize) {
                            detectDragGestures(
                                onDragStart = { pos -> s.casActiveScreenStroke = listOf(pos) },
                                onDrag = { change, _ ->
                                    change.consume()
                                    s.casActiveScreenStroke = s.casActiveScreenStroke + change.position
                                },
                                onDragEnd = {
                                    val pts = s.casActiveScreenStroke
                                    s.casActiveScreenStroke = emptyList()
                                    if (pts.isNotEmpty()) {
                                        val docPts = pts.map { p ->
                                            val (dx, dy) = viewRef.screenToDoc(p.x, p.y)
                                            uniffi.kastamonushop_ffi.StrokeSample(dx, dy, 1f, 0f, 0f, 0f, 0.0)
                                        }
                                        val entry = uniffi.kastamonushop_ffi.CafSamplingStrokeInput(s.casBrushAdd, s.casBrushSize, docPts)
                                        s.casProtectStrokes = (s.casProtectStrokes + entry).takeLast(state.historyLimit.coerceAtLeast(32))
                                        vm.updateProxyContentAwareScalePro(s.casScaleX, s.casScaleY, s.casAmount, s.casProtectSkinTones, s.casProtectStrokes)
                                    }
                                },
                                onDragCancel = { s.casActiveScreenStroke = emptyList() }
                            )
                        }
                ) {
                    val col = if (s.casBrushAdd) Color(0x6660A5FA) else Color(0x66FF5252)
                    val rPx = (s.casBrushSize * 0.5f * viewRef.getCurrentZoom()).coerceIn(8f, 120f)
                    s.casActiveScreenStroke.forEach { pt -> drawCircle(col, radius = rPx, center = pt) }
                }
            }
        }
        // v2.9.24 Safe Zone Guide Overlay (Reels 9:16, YouTube 16:9, Instagram 4:5)
        if (s.safeZoneMode != "off" && s.canvasViewRef != null) {
            val szDash = remember { PathEffect.dashPathEffect(floatArrayOf(12f, 8f), 0f) }
            val dw = (state.docInfo?.width?.toInt() ?: 1080).toFloat().coerceAtLeast(1f)
            val dh = (state.docInfo?.height?.toInt() ?: 1920).toFloat().coerceAtLeast(1f)
            val cv = s.canvasViewRef
            Canvas(modifier = Modifier.fillMaxSize()) {
                @Suppress("UNUSED_VARIABLE")
                val tick = s.cameraTick
                if (cv == null) return@Canvas
                val (topFrac, botFrac, leftFrac, rightFrac) = when (s.safeZoneMode) {
                    "reels" -> listOf(0.14f, 0.22f, 0.06f, 0.16f)
                    "youtube" -> listOf(0.08f, 0.16f, 0.08f, 0.08f)
                    else -> listOf(0.10f, 0.10f, 0.08f, 0.08f)
                }
                val x0 = dw * leftFrac
                val y0 = dh * topFrac
                val x1 = dw * (1f - rightFrac)
                val y1 = dh * (1f - botFrac)
                val p0 = cv.docToScreen(x0, y0)
                val p1 = cv.docToScreen(x1, y0)
                val p2 = cv.docToScreen(x1, y1)
                val p3 = cv.docToScreen(x0, y1)
                val col = Color(0xCC38BDF8)
                drawLine(col, Offset(p0.first, p0.second), Offset(p1.first, p1.second), strokeWidth = 2.2f, pathEffect = szDash)
                drawLine(col, Offset(p1.first, p1.second), Offset(p2.first, p2.second), strokeWidth = 2.2f, pathEffect = szDash)
                drawLine(col, Offset(p2.first, p2.second), Offset(p3.first, p3.second), strokeWidth = 2.2f, pathEffect = szDash)
                drawLine(col, Offset(p3.first, p3.second), Offset(p0.first, p0.second), strokeWidth = 2.2f, pathEffect = szDash)
            }
            val szLabel = when (s.safeZoneMode) {
                "reels" -> "Güvenli Alan: Reels/Story  ✕"
                "youtube" -> "Güvenli Alan: YouTube  ✕"
                else -> "Güvenli Alan: Post 4:5  ✕"
            }
            if (!s.showLayers && !s.showHistoryDrawer) {
                Surface(
                    modifier = Modifier
                        .align(Alignment.TopStart)
                        .statusBarsPadding()
                        .padding(start = 12.dp, top = topHudOffset)
                        .heightIn(min = 44.dp)
                        .clickable { s.safeZoneMode = "off" },
                    shape = RoundedCornerShape(16.dp),
                    color = Color(0xDD0F172A),
                    border = androidx.compose.foundation.BorderStroke(1.dp, Color(0xAA38BDF8))
                ) {
                    Box(
                        modifier = Modifier.padding(horizontal = 12.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(szLabel, color = Color(0xFFBAE6FD), fontSize = 10.5.sp)
                    }
                }
            }
        }

        // v2.9.26 Parça 3: Live Face Detection & 5-Landmark Overlay
        if (s.activePanel == BottomPanel.FACE_PORTRAIT_PRO_EDIT && s.detectedFaces.isNotEmpty()) {
            val cv = s.canvasViewRef
            if (cv != null) {
                Canvas(modifier = Modifier.fillMaxSize()) {
                    val _camTick = s.cameraTick
                    s.detectedFaces.forEachIndexed { idx, f ->
                        val isSel = idx == s.selectedFaceIdx
                        val boxColor = if (isSel) Color(0xFFF59E0B) else Color(0xAA38BDF8)
                        val p0 = cv.docToScreen(f.x, f.y)
                        val p1 = cv.docToScreen(f.x + f.w, f.y)
                        val p2 = cv.docToScreen(f.x + f.w, f.y + f.h)
                        val p3 = cv.docToScreen(f.x, f.y + f.h)
                        val sw = if (isSel) 3.5f else 2f
                        drawLine(boxColor, Offset(p0.first, p0.second), Offset(p1.first, p1.second), strokeWidth = sw)
                        drawLine(boxColor, Offset(p1.first, p1.second), Offset(p2.first, p2.second), strokeWidth = sw)
                        drawLine(boxColor, Offset(p2.first, p2.second), Offset(p3.first, p3.second), strokeWidth = sw)
                        drawLine(boxColor, Offset(p3.first, p3.second), Offset(p0.first, p0.second), strokeWidth = sw)
                        if (isSel) {
                            listOf(f.rightEye, f.leftEye, f.nose, f.mouthRight, f.mouthLeft).forEach { (lx, ly) ->
                                val lp = cv.docToScreen(lx, ly)
                                drawCircle(Color(0xFF38BDF8), radius = 5.5f, center = Offset(lp.first, lp.second))
                                drawCircle(Color.White, radius = 2.2f, center = Offset(lp.first, lp.second))
                            }
                        }
                    }
                }
            }
        }

        // v2.9.26 Parça 3: Live Persistent Color Sampler Pins Overlay
        if (s.colorSamplers.isNotEmpty()) {
            val cv = s.canvasViewRef
            val samplerBgPaint = remember {
                android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
                    color = android.graphics.Color.argb(220, 15, 23, 42)
                    style = android.graphics.Paint.Style.FILL
                }
            }
            val samplerTxtPaint = remember {
                android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
                    textSize = 26f
                    isFakeBoldText = true
                }
            }
            if (cv != null) {
                Canvas(modifier = Modifier.fillMaxSize()) {
                    val _camTick = s.cameraTick
                    s.colorSamplers.forEach { pin ->
                        val sp = cv.docToScreen(pin.x, pin.y)
                        val cx = sp.first
                        val cy = sp.second
                        val isMoving = s.movingColorSamplerIdx == pin.index
                        val ringCol = if (isMoving) Color(0xFFF59E0B) else Color.White
                        drawCircle(Color(0xAA000000), radius = 14f, center = Offset(cx, cy))
                        drawCircle(Color(pin.r, pin.g, pin.b), radius = 9f, center = Offset(cx, cy))
                        drawCircle(ringCol, radius = 11f, center = Offset(cx, cy), style = Stroke(width = 2.2f))
                        drawLine(ringCol, Offset(cx - 18f, cy), Offset(cx - 11f, cy), strokeWidth = 2f)
                        drawLine(ringCol, Offset(cx + 11f, cy), Offset(cx + 18f, cy), strokeWidth = 2f)
                        drawLine(ringCol, Offset(cx, cy - 18f), Offset(cx, cy - 11f), strokeWidth = 2f)
                        drawLine(ringCol, Offset(cx, cy + 11f), Offset(cx, cy + 18f), strokeWidth = 2f)
                        drawIntoCanvas { canvas ->
                            samplerTxtPaint.color = if (isMoving) android.graphics.Color.rgb(245, 158, 11) else android.graphics.Color.WHITE
                            val tag = "#${pin.number}"
                            val tw = samplerTxtPaint.measureText(tag)
                            val bx = cx + 13f
                            val by = cy - 14f
                            canvas.nativeCanvas.drawRoundRect(
                                bx - 5f, by - 24f, bx + tw + 6f, by + 6f,
                                8f, 8f, samplerBgPaint
                            )
                            canvas.nativeCanvas.drawText(tag, bx, by, samplerTxtPaint)
                        }
                    }
                }
            }
        }
        // v3.2.1 [P0-2]: Interactive Adaptive Wide Angle Constraint Line Overlay
        if (s.activePanel == BottomPanel.ADAPTIVE_WIDE_ANGLE_EDIT) {
            val cv = s.canvasViewRef
            if (cv != null) {
                var dragStartDoc by remember { mutableStateOf<Pair<Float, Float>?>(null) }
                var dragCurrentDoc by remember { mutableStateOf<Pair<Float, Float>?>(null) }
                Canvas(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(
                            if (!s.singleFingerPanMode) {
                                Modifier.pointerInput(s.activePanel, cv) {
                                    detectDragGestures(
                                        onDragStart = { offset ->
                                            val pt = cv.screenToDoc(offset.x, offset.y)
                                            dragStartDoc = pt
                                            dragCurrentDoc = pt
                                        },
                                        onDrag = { change, _ ->
                                            change.consume()
                                            dragCurrentDoc = cv.screenToDoc(change.position.x, change.position.y)
                                        },
                                        onDragCancel = {
                                            dragStartDoc = null
                                            dragCurrentDoc = null
                                        },
                                        onDragEnd = {
                                            val a = dragStartDoc
                                            val b = dragCurrentDoc
                                            dragStartDoc = null
                                            dragCurrentDoc = null
                                            if (a != null && b != null) {
                                                val dist = hypot((b.first - a.first).toDouble(), (b.second - a.second).toDouble())
                                                if (dist >= 8.0) {
                                                    val nextXy = s.awaConstraintsXy + listOf(a.first, a.second, b.first, b.second)
                                                    val nextOrient = s.awaConstraintOrientations + s.awaActiveOrientation
                                                    s.awaConstraintsXy = nextXy
                                                    s.awaConstraintOrientations = nextOrient
                                                    vm.updateProxyAdaptiveWideAngle(
                                                        s.awaModel, s.awaFocalLength, s.awaCropFactor, s.awaScale,
                                                        nextXy, nextOrient,
                                                        markDirty = true
                                                    )
                                                }
                                            }
                                        }
                                    )
                                }
                            } else {
                                Modifier
                            }
                        )
                ) {
                    val _camTick = s.cameraTick
                    val lineColorFor: (String) -> Color = { orient ->
                        when (orient) {
                            "horizontal" -> Color(0xFF60A5FA)
                            "vertical" -> Color(0xFF34D399)
                            else -> Color(0xFFFBBF24)
                        }
                    }
                    val count = s.awaConstraintsXy.size / 4
                    for (i in 0 until count) {
                        val ax = s.awaConstraintsXy[i * 4]
                        val ay = s.awaConstraintsXy[i * 4 + 1]
                        val bx = s.awaConstraintsXy[i * 4 + 2]
                        val by = s.awaConstraintsXy[i * 4 + 3]
                        val orient = s.awaConstraintOrientations.getOrElse(i) { "free" }
                        val col = lineColorFor(orient)
                        val sa = cv.docToScreen(ax, ay)
                        val sb = cv.docToScreen(bx, by)
                        val pA = Offset(sa.first, sa.second)
                        val pB = Offset(sb.first, sb.second)
                        drawLine(Color(0x99000000), pA, pB, strokeWidth = 6f)
                        drawLine(col, pA, pB, strokeWidth = 3f)
                        drawCircle(Color(0xCC0F172A), radius = 9f, center = pA)
                        drawCircle(col, radius = 6.5f, center = pA)
                        drawCircle(Color(0xCC0F172A), radius = 9f, center = pB)
                        drawCircle(col, radius = 6.5f, center = pB)
                    }
                    val liveA = dragStartDoc
                    val liveB = dragCurrentDoc
                    if (liveA != null && liveB != null) {
                        val col = lineColorFor(s.awaActiveOrientation)
                        val sa = cv.docToScreen(liveA.first, liveA.second)
                        val sb = cv.docToScreen(liveB.first, liveB.second)
                        val pA = Offset(sa.first, sa.second)
                        val pB = Offset(sb.first, sb.second)
                        drawLine(Color(0x99000000), pA, pB, strokeWidth = 6f)
                        drawLine(
                            col, pA, pB, strokeWidth = 3f,
                            pathEffect = PathEffect.dashPathEffect(floatArrayOf(14f, 10f), 0f)
                        )
                        drawCircle(Color.White, radius = 7f, center = pA)
                        drawCircle(col, radius = 4.5f, center = pA)
                        drawCircle(Color.White, radius = 7f, center = pB)
                        drawCircle(col, radius = 4.5f, center = pB)
                    }
                }
            }
        }

        // v0.9.9.5 Floating Touch-Point Magnifier / Loupe (Fine Brush, Eyedropper, Clone Stamp, Perspective Crop)
        val lPos = s.loupeScreenPos
        val lBmp = loupeBitmap
        if (lPos != null && lBmp != null) {
            FloatingLoupeOverlay(
                fingerScreenPos = lPos,
                loupeBitmap = lBmp,
                isEyedropper = state.activeTool == ActiveTool.EYEDROPPER,
                eyedropperColorHex = state.colorHex,
                canvasView = s.canvasViewRef,
                loupeDocPos = s.loupeDocPos,
                loupeHalfExtDocPx = s.loupeHalfExtDocPx,
                trailPointsScreen = s.retouchTrailPoints,
                activeTool = state.activeTool,
                brushSizeDocPx = state.brushSize,
                topHudOffset = topHudOffset
            )
        }
}

@Composable
private fun RetouchTrailOverlay(
    trailPoints: List<Offset>,
    activeTool: ActiveTool,
    brushSize: Float,
    zoomProvider: () -> Float
) {
    val trailColor = when (activeTool) {
        ActiveTool.REMOVE_TOOL -> Color(0x99FF2EA6)
        ActiveTool.SPOT_HEAL -> Color(0x88FF5A5F)
        ActiveTool.SELECT_BRUSH_SUB -> Color(0x88FF4D4F)
        ActiveTool.SELECT_AI_ERASER -> Color(0x99FF5252)
        ActiveTool.SELECT_QUICK -> Color(0x882ED573)
        ActiveTool.SELECT_LASSO -> Color(0xDD00E5FF)
        ActiveTool.SELECT_MAGNETIC_LASSO -> Color(0xDDFFD600)
        ActiveTool.ADJUST_BRUSH -> Color(0x88FFA502)
        ActiveTool.HEALING_BRUSH -> Color(0x882ED573)
        ActiveTool.HISTORY_BRUSH -> Color(0x8870A1FF)
        ActiveTool.PAINT_ERASER -> Color(0x886EE7B7)
        ActiveTool.ART_HISTORY_BRUSH -> Color(0x88C56CF0)
        else -> Color(0x884F9CFF)
    }
    Canvas(modifier = Modifier.fillMaxSize()) {
        val n = trailPoints.size
        if (n == 0) return@Canvas
        val strokeW = if (activeTool == ActiveTool.SELECT_LASSO || activeTool == ActiveTool.SELECT_MAGNETIC_LASSO) {
            6f
        } else {
            (brushSize * zoomProvider()).coerceIn(4f, 360f)
        }
        if (n == 1) {
            drawCircle(trailColor, radius = strokeW * 0.5f, center = trailPoints[0])
        } else {
            val p = Path().apply {
                moveTo(trailPoints[0].x, trailPoints[0].y)
                for (i in 1 until n) {
                    lineTo(trailPoints[i].x, trailPoints[i].y)
                }
            }
            drawPath(
                path = p,
                color = trailColor,
                style = Stroke(
                    width = strokeW,
                    cap = androidx.compose.ui.graphics.StrokeCap.Round,
                    join = androidx.compose.ui.graphics.StrokeJoin.Round
                )
            )
        }
    }
}


@Composable
private fun SymmetryAxisOverlay(
    mode: String,
    canvasViewRef: VulkanCanvasView?,
    docW: Float,
    docH: Float,
    cameraTick: Int
) {
    if (canvasViewRef == null) return
    Canvas(modifier = Modifier.fillMaxSize()) {
        if (cameraTick < 0) return@Canvas
        val (l, t) = canvasViewRef.docToScreen(0f, 0f)
        val (r, b) = canvasViewRef.docToScreen(docW, docH)
        val (cx, cy) = canvasViewRef.docToScreen(docW * 0.5f, docH * 0.5f)
        val dash = PathEffect.dashPathEffect(floatArrayOf(12f, 8f))
        val col = Color(0xBB00E5FF)
        if (mode == "vertical" || mode == "dual") {
            drawLine(col, Offset(cx, t), Offset(cx, b), strokeWidth = 2.2f, pathEffect = dash)
        }
        if (mode == "horizontal" || mode == "dual") {
            drawLine(col, Offset(l, cy), Offset(r, cy), strokeWidth = 2.2f, pathEffect = dash)
        }
        if (mode == "diagonal") {
            drawLine(col, Offset(l, t), Offset(r, b), strokeWidth = 2.2f, pathEffect = dash)
        }
    }
}

internal suspend fun PointerInputScope.detectSingleFingerOrCameraPinch(
    canvasView: VulkanCanvasView?,
    onCameraChanged: () -> Unit,
    onSingleStart: (Offset) -> Unit,
    onSingleDrag: (PointerInputChange, Offset) -> Unit,
    onSingleEnd: () -> Unit = {},
    onSingleCancel: () -> Unit = {}
) {
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false)
        var singleActive = true
        var pinchActive = false
        var prevSpan = 0f
        var prevCentroid = Offset.Zero
        onSingleStart(down.position)
        while (true) {
            val event = awaitPointerEvent()
            val pressed = event.changes.filter { it.pressed }
            if (pressed.isEmpty()) {
                if (singleActive && !pinchActive) onSingleEnd()
                break
            }
            if (pressed.size >= 2) {
                if (singleActive && !pinchActive) {
                    singleActive = false
                    onSingleCancel()
                }
                val p0 = pressed[0].position
                val p1 = pressed[1].position
                val centroid = Offset((p0.x + p1.x) * 0.5f, (p0.y + p1.y) * 0.5f)
                val span = kotlin.math.hypot((p1.x - p0.x).toDouble(), (p1.y - p0.y).toDouble()).toFloat()
                if (pinchActive && prevSpan > 10f && span > 10f) {
                    val zoomFactor = (span / prevSpan).coerceIn(0.5f, 2.0f)
                    val panDx = centroid.x - prevCentroid.x
                    val panDy = centroid.y - prevCentroid.y
                    canvasView?.applyExternalPinchPan(zoomFactor, panDx, panDy, centroid.x, centroid.y)
                    onCameraChanged()
                }
                pinchActive = true
                prevSpan = span
                prevCentroid = centroid
                pressed.forEach { it.consume() }
            } else if (!pinchActive && singleActive) {
                val ch = pressed[0]
                val delta = ch.positionChange()
                if (delta != Offset.Zero) {
                    onSingleDrag(ch, delta)
                }
            }
        }
    }
}
