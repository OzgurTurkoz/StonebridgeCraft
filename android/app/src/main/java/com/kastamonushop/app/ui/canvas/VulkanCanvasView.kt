package com.kastamonushop.app.ui.canvas

import android.annotation.SuppressLint
import android.content.Context
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import uniffi.kastamonushop_ffi.StrokeSample
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

data class RulerLinePreview(
    val startX: Float,
    val startY: Float,
    val endX: Float,
    val endY: Float,
    val angleDeg: Int,
    val isSnapped: Boolean
)

/**
 * Hardware-accelerated Vulkan/GLES canvas:
 * - Canvas movement (pan, zoom, rotate) is STRICTLY two-finger only.
 * - 1-finger handles: Mirror axis drag (60 FPS), Text placement drag (60 FPS),
 *   Retouch strokes (Spot Heal / Smudge / Dodge / Burn), Eyedropper, Ruler, and Freehand Brush/Eraser.
 */
class VulkanCanvasView(
    context: Context,
    private val getDocSize: () -> Pair<Int, Int>,
    private val getBrushSize: () -> Float,
    private val isDrawingActive: () -> Boolean,
    private val isRetouchActive: () -> Boolean,
    private val isEyedropperActive: () -> Boolean,
    private val isRulerEnabled: () -> Boolean,
    private val isMirrorDragActive: () -> Boolean,
    private val isMirrorVerticalAxis: () -> Boolean,
    private val isTextDragActive: () -> Boolean,
    private val isSelectRectActive: () -> Boolean = { false },
    private val isSelectWandActive: () -> Boolean = { false },
    private val isBucketActive: () -> Boolean = { false },
    private val isCloneSourcePickActive: () -> Boolean = { false },
    private val isHandPanActive: () -> Boolean = { false },
    private val onStrokeBegin: (StrokeSample) -> Unit,
    private val onStrokeMove: (List<StrokeSample>) -> Unit,
    private val onStrokeEnd: () -> Unit,
    private val onStrokeCancel: () -> Unit,
    private val onRetouchPreview: (Pair<Float, Float>?) -> Unit,
    private val onRetouchCommit: (List<StrokeSample>) -> Unit,
    private val onRulerPreview: (RulerLinePreview?) -> Unit,
    private val onRulerStrokeCommit: (List<StrokeSample>) -> Unit,
    private val onEyedropperSample: (Float, Float) -> Unit,
    private val onMirrorAxisDrag: (Float) -> Unit,
    private val onTextPositionDrag: (Float, Float) -> Unit,
    private val onSelectRectPreview: (FloatArray?) -> Unit = {},
    private val onSelectRectCommit: (Int, Int, Int, Int) -> Unit = { _, _, _, _ -> },
    private val onSelectWandTap: (Float, Float) -> Unit = { _, _ -> },
    private val onBucketTap: (Float, Float) -> Unit = { _, _ -> },
    private val onTwoFingerUndo: () -> Unit = {},
    private val onThreeFingerRedo: () -> Unit = {},
    private val onCloneSourcePick: (Float, Float) -> Unit = { _, _ -> },
    private val onLoupePointer: (Float, Float, Float, Float, Boolean) -> Unit = { _, _, _, _, _ -> },
    private val onCameraChanged: () -> Unit = {},
    private val onCameraSettled: () -> Unit = {},
    private val isDirectSelectActive: () -> Boolean = { false },
    private val onDirectTap: (Float, Float) -> Unit = { _, _ -> },
    private val onDirectDoubleTap: (Float, Float) -> Unit = { _, _ -> },
    private val onDirectDragStart: (Float, Float) -> Boolean = { _, _ -> false },
    private val onDirectDragMove: (Float, Float) -> Unit = { _, _ -> },
    private val onDirectDragEnd: () -> Unit = {},
    private val isCameraLocked: () -> Boolean = { false },
    private val isColorSamplerMode: () -> Boolean = { false },
    private val onColorSamplerTap: (Float, Float) -> Unit = { _, _ -> },
    private val onColorSamplerMove: (Float, Float) -> Unit = { _, _ -> },
    private val onColorSamplerUp: () -> Unit = {},
    private val onQuickShapeHold: (List<StrokeSample>, (Boolean) -> Unit) -> Unit = { _, cb -> cb(false) }
) : SurfaceView(context), SurfaceHolder.Callback {

    private var panX = 0f
    private var panY = 0f
    private var zoom = 0.45f
    private var rotationRad = 0f

    private var isMultiTouch = false
    private var multiTouchStartMs = 0L
    private var multiTouchMaxPointers = 0
    private var multiTouchTotalMovePx = 0f
    private var singlePanActive = false
    private var lastSinglePanX = 0f
    private var lastSinglePanY = 0f
    private var singlePanDownX = 0f
    private var singlePanDownY = 0f
    private var singlePanTotalMove = 0f
    private var cameraMovedInGesture = false
    private val touchSlopPx: Float = android.view.ViewConfiguration.get(context).scaledTouchSlop.toFloat().coerceAtLeast(24f)
    private var strokeActive = false
    private var strokeDownEventTimeMs: Double = 0.0
    private var lastStrokeTimeMs: Double = -1.0
    private var pendingStrokeSample: StrokeSample? = null
    private var quickEyedropperRunnable: Runnable? = null
    private fun cancelQuickEyedropper() {
        quickEyedropperRunnable?.let { removeCallbacks(it) }
        quickEyedropperRunnable = null
    }
    private val quickShapeBuffer = ArrayList<StrokeSample>(64)
    private var quickShapeHoldRunnable: Runnable? = null
    private var quickShapeLastScreenX = 0f
    private var quickShapeLastScreenY = 0f
    private var quickShapeLockedInStroke = false
    private fun cancelQuickShapeHold() {
        quickShapeHoldRunnable?.let { removeCallbacks(it) }
        quickShapeHoldRunnable = null
    }
    private fun scheduleQuickShapeHold(sx: Float, sy: Float) {
        if (quickShapeLockedInStroke) return
        quickShapeLastScreenX = sx
        quickShapeLastScreenY = sy
        cancelQuickShapeHold()
        val r = Runnable {
            if (strokeActive && !isMultiTouch && !quickShapeLockedInStroke && quickShapeBuffer.size >= 5) {
                onQuickShapeHold(ArrayList(quickShapeBuffer)) { snapped ->
                    if (snapped && strokeActive && !isMultiTouch) {
                        quickShapeLockedInStroke = true
                        performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                    }
                }
            }
        }
        quickShapeHoldRunnable = r
        postDelayed(r, 350L)
    }
    private var pendingStrokeDownMs = 0L
    private var pendingStrokeDownX = 0f
    private var pendingStrokeDownY = 0f
    private var wasRotSnapped = false
    private var directTouchPending = false
    private var directDraggingLayer = false
    private var directDownX = 0f
    private var directDownY = 0f
    private var directDownMs = 0L
    private var lastDirectTapMs = 0L
    private var lastDirectTapX = 0f
    private var lastDirectTapY = 0f
    private var retouchActive = false
    private var pendingRetouchSample: StrokeSample? = null
    private var pendingRetouchDownMs = 0L
    private var pendingRetouchDownX = 0f
    private var pendingRetouchDownY = 0f
    private var rulerActive = false
    private var rulerWasSnapped = false
    private var eyedropperActive = false
    private var colorSamplerActive = false
    private var mirrorDragActive = false
    private var textDragActive = false
    private var selectDragActive = false
    private var selectStartScreenX = 0f
    private var selectStartScreenY = 0f
    private var selectEndScreenX = 0f
    private var selectEndScreenY = 0f

    private val retouchBuffer = ArrayList<StrokeSample>(64)

    private var activePointerIdA: Int = MotionEvent.INVALID_POINTER_ID
    private var activePointerIdB: Int = MotionEvent.INVALID_POINTER_ID
    private var prevMidX = 0f
    private var prevMidY = 0f
    private var prevDist = 1f
    private var prevAngle = 0f
    private var rotAccumRad = 0f
    private var rotUnlocked = false
    private var rawRotationRad = 0f

    private fun wrapAngleRad(a: Float): Float {
        return atan2(sin(a.toDouble()), cos(a.toDouble())).toFloat()
    }

    private var rulerStartScreenX = 0f
    private var rulerStartScreenY = 0f
    private var rulerEndScreenX = 0f
    private var rulerEndScreenY = 0f

    private var lastSampleDocX = 0f
    private var lastSampleDocY = 0f

    init {
        holder.addCallback(this)
    }

    var onHoverStateChanged: ((StylusHoverState?) -> Unit)? = null
    var onPredictedCursorChanged: ((PredictedCursorPoint?) -> Unit)? = null
    private val inputPipeline = CanvasInputPipeline { batch ->
        onStrokeMove(batch)
    }

    fun getLastInputLatencyMs(): Float = inputPipeline.lastInputLatencyMs

    private var hasInitialFit = false

    override fun surfaceCreated(holder: SurfaceHolder) {
        val w = width.coerceAtLeast(1)
        val h = height.coerceAtLeast(1)
        if (NativeSurfaceBridge.nativeAttachSurface(holder.surface, w, h)) {
            if (!hasInitialFit) {
                hasInitialFit = true
                fitToDocument()
            } else {
                NativeSurfaceBridge.nativeSetCamera(panX, panY, zoom, rotationRad)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        NativeSurfaceBridge.nativeResizeSurface(width.coerceAtLeast(1), height.coerceAtLeast(1))
        NativeSurfaceBridge.nativeSetCamera(panX, panY, zoom, rotationRad)
        NativeSurfaceBridge.nativeRenderFrame()
        onCameraChanged()
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        inputPipeline.clearPending()
        NativeSurfaceBridge.nativeDetachSurface()
    }

    override fun onDetachedFromWindow() {
        inputPipeline.release()
        super.onDetachedFromWindow()
    }

    override fun onHoverEvent(event: MotionEvent): Boolean {
        val toolType = if (event.pointerCount > 0) event.getToolType(0) else MotionEvent.TOOL_TYPE_UNKNOWN
        val isStylus = toolType == MotionEvent.TOOL_TYPE_STYLUS || toolType == MotionEvent.TOOL_TYPE_ERASER
        if (!isStylus) {
            return super.onHoverEvent(event)
        }
        when (event.actionMasked) {
            MotionEvent.ACTION_HOVER_ENTER, MotionEvent.ACTION_HOVER_MOVE -> {
                val state = StylusHoverState(
                    screenX = event.x,
                    screenY = event.y,
                    distance = event.getAxisValue(MotionEvent.AXIS_DISTANCE),
                    tiltRad = event.getAxisValue(MotionEvent.AXIS_TILT),
                    orientationRad = event.orientation,
                    wheelDelta = event.getAxisValue(MotionEvent.AXIS_WHEEL),
                    deviceId = event.deviceId,
                    isEraser = toolType == MotionEvent.TOOL_TYPE_ERASER,
                    active = true
                )
                onHoverStateChanged?.invoke(state)
                return true
            }
            MotionEvent.ACTION_HOVER_EXIT -> {
                onHoverStateChanged?.invoke(null)
                return true
            }
        }
        return super.onHoverEvent(event)
    }

    fun getCurrentZoom(): Float = zoom
    fun getRotationRad(): Float = rotationRad

    fun getCurrentRotationDeg(): Int {
        val deg = Math.toDegrees(rotationRad.toDouble()).roundToInt() % 360
        return when {
            deg > 180 -> deg - 360
            deg < -180 -> deg + 360
            else -> deg
        }
    }

    fun fitToDocument(
        previewQuarterTurnsCw: Int = 0,
        topInsetPx: Float = 0f,
        bottomInsetPx: Float = 0f,
        leftInsetPx: Float = 0f,
        rightInsetPx: Float = 0f
    ) {
        val (rawW, rawH) = getDocSize()
        val turns = ((previewQuarterTurnsCw % 4) + 4) % 4
        val effW = if (turns % 2 == 1) rawH else rawW
        val effH = if (turns % 2 == 1) rawW else rawH
        val viewW = width.coerceAtLeast(1).toFloat()
        val viewH = height.coerceAtLeast(1).toFloat()
        val availW = (viewW - leftInsetPx - rightInsetPx).coerceAtLeast(120f)
        val availH = (viewH - topInsetPx - bottomInsetPx).coerceAtLeast(120f)
        val padFactor = if (bottomInsetPx > 10f || rightInsetPx > 10f || leftInsetPx > 10f) 0.90f else 0.86f
        val fitZoom = min(availW / effW.coerceAtLeast(1), availH / effH.coerceAtLeast(1)) * padFactor
        panX = (leftInsetPx - rightInsetPx) * 0.5f
        panY = (topInsetPx - bottomInsetPx) * 0.5f
        zoom = fitZoom.coerceIn(0.05f, 16f)
        rotationRad = (turns * (PI / 2.0)).toFloat()
        rawRotationRad = rotationRad
        wasRotSnapped = true
        NativeSurfaceBridge.nativeSetCamera(panX, panY, zoom, rotationRad)
        NativeSurfaceBridge.nativeRenderFrame()
        onCameraChanged()
    }

    fun fitToDocRect(
        minX: Float,
        minY: Float,
        maxX: Float,
        maxY: Float,
        topInsetPx: Float = 0f,
        bottomInsetPx: Float = 0f,
        leftInsetPx: Float = 0f,
        rightInsetPx: Float = 0f
    ) {
        val (docW, docH) = getDocSize()
        val rectW = (maxX - minX).coerceAtLeast(16f)
        val rectH = (maxY - minY).coerceAtLeast(16f)
        val viewW = width.coerceAtLeast(1).toFloat()
        val viewH = height.coerceAtLeast(1).toFloat()
        val availW = (viewW - leftInsetPx - rightInsetPx).coerceAtLeast(120f)
        val availH = (viewH - topInsetPx - bottomInsetPx).coerceAtLeast(120f)
        val fitZoom = min(availW / rectW, availH / rectH) * 0.84f
        zoom = fitZoom.coerceIn(0.05f, 16f)
        rotationRad = 0f
        rawRotationRad = 0f
        wasRotSnapped = true
        val rectCx = (minX + maxX) * 0.5f
        val rectCy = (minY + maxY) * 0.5f
        val targetScreenCx = (leftInsetPx - rightInsetPx) * 0.5f
        val targetScreenCy = (topInsetPx - bottomInsetPx) * 0.5f
        panX = targetScreenCx - (rectCx - docW * 0.5f) * zoom
        panY = targetScreenCy - (rectCy - docH * 0.5f) * zoom
        NativeSurfaceBridge.nativeSetCamera(panX, panY, zoom, rotationRad)
        NativeSurfaceBridge.nativeRenderFrame()
        onCameraChanged()
    }

    fun docToScreen(dx: Float, dy: Float): Pair<Float, Float> {
        val (docW, docH) = getDocSize()
        val cx = width * 0.5f
        val cy = height * 0.5f
        val rx = (dx - docW * 0.5f) * zoom
        val ry = (dy - docH * 0.5f) * zoom
        val c = cos(rotationRad)
        val s = sin(rotationRad)
        val px = rx * c - ry * s
        val py = rx * s + ry * c
        return (px + cx + panX) to (py + cy + panY)
    }

    fun fillDocSegmentsPath(segments: List<Float>, outPath: androidx.compose.ui.graphics.Path) {
        outPath.reset()
        val limit = segments.size - 3
        if (limit <= 0) return
        val (docW, docH) = getDocSize()
        val halfDocW = docW * 0.5f
        val halfDocH = docH * 0.5f
        val cx = width * 0.5f + panX
        val cy = height * 0.5f + panY
        val z = zoom
        val c = cos(rotationRad) * z
        val s = sin(rotationRad) * z
        var i = 0
        while (i < limit) {
            val rx0 = segments[i] - halfDocW
            val ry0 = segments[i + 1] - halfDocH
            val rx1 = segments[i + 2] - halfDocW
            val ry1 = segments[i + 3] - halfDocH
            outPath.moveTo(rx0 * c - ry0 * s + cx, rx0 * s + ry0 * c + cy)
            outPath.lineTo(rx1 * c - ry1 * s + cx, rx1 * s + ry1 * c + cy)
            i += 4
        }
    }

    fun screenToDoc(sx: Float, sy: Float): Pair<Float, Float> {
        val (docW, docH) = getDocSize()
        val cx = width * 0.5f
        val cy = height * 0.5f
        val px = sx - cx - panX
        val py = sy - cy - panY
        val c = cos(-rotationRad)
        val s = sin(-rotationRad)
        val rx = px * c - py * s
        val ry = px * s + py * c
        val dx = rx / zoom + docW * 0.5f
        val dy = ry / zoom + docH * 0.5f
        return dx to dy
    }

    private fun clampCameraBounds() {
        val (docW, docH) = getDocSize()
        val vw = width.coerceAtLeast(1).toFloat()
        val vh = height.coerceAtLeast(1).toFloat()
        val fit = min(vw / docW.coerceAtLeast(1), vh / docH.coerceAtLeast(1))
        val minZ = (fit * 0.45f).coerceIn(0.08f, 0.85f)
        zoom = zoom.coerceIn(minZ, 24f)
        val c = abs(cos(rotationRad))
        val s = abs(sin(rotationRad))
        val rotDocW = docW * c + docH * s
        val rotDocH = docW * s + docH * c
        val halfW = (rotDocW * zoom) * 0.5f + vw * 0.35f
        val halfH = (rotDocH * zoom) * 0.5f + vh * 0.35f
        panX = panX.coerceIn(-halfW, halfW)
        panY = panY.coerceIn(-halfH, halfH)
    }

    private fun applyRotationStep(stepAngleRad: Float): Float {
        if (!stepAngleRad.isFinite() || stepAngleRad == 0f || isCameraLocked()) return 0f
        val step = wrapAngleRad(stepAngleRad).coerceIn(-0.45f, 0.45f)
        rawRotationRad = wrapAngleRad(rawRotationRad + step)
        val halfPi = (Math.PI * 0.5).toFloat()
        val nearestRight = kotlin.math.round(rawRotationRad / halfPi) * halfPi
        val snapThresh = Math.toRadians(4.0).toFloat()
        val isSnappedNow = abs(wrapAngleRad(rawRotationRad - nearestRight)) < snapThresh
        if (isSnappedNow && !wasRotSnapped) {
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
        }
        wasRotSnapped = isSnappedNow
        val targetRot = if (isSnappedNow) nearestRight else rawRotationRad
        val dRot = wrapAngleRad(targetRot - rotationRad)
        rotationRad = targetRot
        return dRot
    }

    fun applyExternalPinchPan(
        zoomFactor: Float,
        panDx: Float,
        panDy: Float,
        focusX: Float = width * 0.5f,
        focusY: Float = height * 0.5f,
        rotationDeltaRad: Float = 0f
    ) {
        val oldZoom = zoom.coerceAtLeast(0.05f)
        val cx = width * 0.5f
        val cy = height * 0.5f
        val (docW, docH) = getDocSize()
        val fit = min(width.coerceAtLeast(1).toFloat() / docW.coerceAtLeast(1), height.coerceAtLeast(1).toFloat() / docH.coerceAtLeast(1))
        val minZ = (fit * 0.45f).coerceIn(0.08f, 0.85f)
        val newZoom = (oldZoom * zoomFactor).coerceIn(minZ, 24f)
        val ratio = newZoom / oldZoom
        val safeRotDelta = if (rotationDeltaRad.isFinite()) rotationDeltaRad else 0f
        val dRot = if (safeRotDelta != 0f) applyRotationStep(safeRotDelta) else 0f
        // SE(2) x R+ focal-point preservation (zoom + rotation + pan with zero double-pan)
        val prevFocusX = focusX - panDx
        val prevFocusY = focusY - panDy
        val vx = (prevFocusX - cx) - panX
        val vy = (prevFocusY - cy) - panY
        val cR = cos(dRot)
        val sR = sin(dRot)
        panX = (focusX - cx) - (vx * cR - vy * sR) * ratio
        panY = (focusY - cy) - (vx * sR + vy * cR) * ratio
        zoom = newZoom
        clampCameraBounds()
        NativeSurfaceBridge.nativeSetCamera(panX, panY, zoom, rotationRad)
        NativeSurfaceBridge.nativeRenderFrame()
        onCameraChanged()
    }

    private fun updateMirrorRatioFromScreen(sx: Float, sy: Float) {
        val (docW, docH) = getDocSize()
        val (dx, dy) = screenToDoc(sx, sy)
        val ratio = if (isMirrorVerticalAxis()) {
            (dx / docW.coerceAtLeast(1).toFloat()).coerceIn(0.05f, 0.95f)
        } else {
            (dy / docH.coerceAtLeast(1).toFloat()).coerceIn(0.05f, 0.95f)
        }
        onMirrorAxisDrag(ratio)
    }

    private fun updateTextPosFromScreen(sx: Float, sy: Float) {
        val (docW, docH) = getDocSize()
        val (dx, dy) = screenToDoc(sx, sy)
        val nx = (dx / docW.coerceAtLeast(1).toFloat()).coerceIn(0.04f, 0.96f)
        val ny = (dy / docH.coerceAtLeast(1).toFloat()).coerceIn(0.06f, 0.94f)
        onTextPositionDrag(nx, ny)
    }

    private fun effectivePressure(event: MotionEvent, pointerIndex: Int, rawPressure: Float): Float {
        val toolType = if (pointerIndex in 0 until event.pointerCount) {
            event.getToolType(pointerIndex)
        } else {
            MotionEvent.TOOL_TYPE_FINGER
        }
        return when (toolType) {
            MotionEvent.TOOL_TYPE_STYLUS,
            MotionEvent.TOOL_TYPE_ERASER -> rawPressure.coerceIn(0.05f, 1.0f)
            else -> 1.0f
        }
    }

    private fun makeSample(sx: Float, sy: Float, pressure: Float, tilt: Float, orientation: Float, eventTimeMs: Double = 0.0): StrokeSample {
        val (dx, dy) = screenToDoc(sx, sy)
        val tiltX = (sin(tilt.toDouble()) * cos(orientation.toDouble())).toFloat()
        val tiltY = (sin(tilt.toDouble()) * sin(orientation.toDouble())).toFloat()
        val twistDeg = Math.toDegrees(orientation.toDouble()).toFloat().let { ((it % 360f) + 360f) % 360f }
        return StrokeSample(
            x = dx,
            y = dy,
            pressure = pressure.coerceIn(0.05f, 1.0f),
            tiltX = tiltX,
            tiltY = tiltY,
            twist = twistDeg,
            timeMs = eventTimeMs
        )
    }

    private fun nextRelativeStrokeTimeMs(eventTimeMs: Long): Double {
        val rel = (eventTimeMs.toDouble() - strokeDownEventTimeMs).coerceAtLeast(0.0)
        val mono = if (lastStrokeTimeMs >= 0.0 && rel <= lastStrokeTimeMs) {
            lastStrokeTimeMs + 0.25
        } else {
            rel
        }
        lastStrokeTimeMs = mono
        return mono
    }

    private fun acceptSampleIfMoved(sample: StrokeSample): Boolean {
        val minStep = (getBrushSize() * 0.15f).coerceIn(0.25f, 4.0f)
        val dist = hypot((sample.x - lastSampleDocX).toDouble(), (sample.y - lastSampleDocY).toDouble()).toFloat()
        if (dist >= minStep) {
            lastSampleDocX = sample.x
            lastSampleDocY = sample.y
            return true
        }
        return false
    }

    private fun computeSnappedRulerEnd(sx: Float, sy: Float): Triple<Float, Float, Pair<Int, Boolean>> {
        val dx = sx - rulerStartScreenX
        val dy = sy - rulerStartScreenY
        val len = hypot(dx.toDouble(), dy.toDouble()).toFloat()
        if (len < 4f) return Triple(sx, sy, 0 to false)

        val canvasRotDeg = Math.toDegrees(rotationRad.toDouble()).toFloat()
        val rawScreenDeg = (atan2(dy.toDouble(), dx.toDouble()) * 180.0 / PI).toFloat()
        val rawDocDeg = rawScreenDeg - canvasRotDeg
        val nearest45 = (rawDocDeg / 45f).roundToInt() * 45f
        val isCardinal = ((nearest45.roundToInt() % 90) == 0)
        val snapThreshold = if (isCardinal) {
            if (rulerWasSnapped) 13.0f else 10.0f
        } else {
            if (rulerWasSnapped) 8.0f else 6.0f
        }
        val snapped = abs(rawDocDeg - nearest45) <= snapThreshold
        if (snapped && !rulerWasSnapped) {
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
        }
        rulerWasSnapped = snapped
        val finalDocDeg = if (snapped) nearest45 else rawDocDeg
        val finalScreenRad = (finalDocDeg + canvasRotDeg) * PI / 180.0
        val ex = rulerStartScreenX + (cos(finalScreenRad) * len).toFloat()
        val ey = rulerStartScreenY + (sin(finalScreenRad) * len).toFloat()
        val normDocDeg = ((finalDocDeg.roundToInt() % 360) + 360) % 360
        return Triple(ex, ey, normDocDeg to snapped)
    }

    private fun buildRulerStrokeSamples(): List<StrokeSample> {
        val (x0, y0) = screenToDoc(rulerStartScreenX, rulerStartScreenY)
        val (x1, y1) = screenToDoc(rulerEndScreenX, rulerEndScreenY)
        val dist = hypot((x1 - x0).toDouble(), (y1 - y0).toDouble()).toFloat()
        val step = max(2f, getBrushSize() * 0.18f)
        val count = max(2, (dist / step).roundToInt() + 1).coerceAtMost(400)
        val out = ArrayList<StrokeSample>(count)
        for (i in 0 until count) {
            val t = if (count <= 1) 0f else i.toFloat() / (count - 1).toFloat()
            out.add(
                StrokeSample(
                    x = x0 + (x1 - x0) * t,
                    y = y0 + (y1 - y0) * t,
                    pressure = 1.0f,
                    tiltX = 0f,
                    tiltY = 0f,
                    twist = 0f,
                    timeMs = i.toDouble() * 4.0
                )
            )
        }
        return out
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (event.pointerCount >= 2) {
            onLoupePointer(0f, 0f, 0f, 0f, false)

            when (event.actionMasked) {
                MotionEvent.ACTION_POINTER_DOWN -> {
                    if (!isMultiTouch) {
                        multiTouchStartMs = System.currentTimeMillis()
                        multiTouchTotalMovePx = 0f
                        multiTouchMaxPointers = event.pointerCount
                    } else if (event.pointerCount > multiTouchMaxPointers) {
                        multiTouchMaxPointers = event.pointerCount
                    }
                    isMultiTouch = true
                    singlePanActive = false
                    if (colorSamplerActive) {
                        colorSamplerActive = false
                        onColorSamplerUp()
                    }
                    eyedropperActive = false
                    mirrorDragActive = false
                    textDragActive = false
                    if (selectDragActive) {
                        selectDragActive = false
                        onSelectRectPreview(null)
                    }
                    pendingRetouchSample = null
                    if (retouchActive) {
                        retouchActive = false
                        retouchBuffer.clear()
                        onRetouchPreview(null)
                    }
                    if (rulerActive) {
                        rulerActive = false
                        rulerWasSnapped = false
                        onRulerPreview(null)
                    }
                    cancelQuickEyedropper()
                    pendingStrokeSample = null
                    directTouchPending = false
                    if (directDraggingLayer) {
                        directDraggingLayer = false
                        onDirectDragEnd()
                    }
                    if (strokeActive) {
                        strokeActive = false
                        onStrokeCancel()
                    }
                    if (activePointerIdA == MotionEvent.INVALID_POINTER_ID ||
                        activePointerIdB == MotionEvent.INVALID_POINTER_ID ||
                        event.findPointerIndex(activePointerIdA) < 0 ||
                        event.findPointerIndex(activePointerIdB) < 0
                    ) {
                        activePointerIdA = event.getPointerId(0)
                        activePointerIdB = event.getPointerId(1)
                    }
                    val idxA = event.findPointerIndex(activePointerIdA).takeIf { it >= 0 } ?: 0
                    val idxB = event.findPointerIndex(activePointerIdB).takeIf { it >= 0 } ?: 1
                    val ax = event.getX(idxA); val ay = event.getY(idxA)
                    val bx = event.getX(idxB); val by = event.getY(idxB)
                    prevMidX = (ax + bx) * 0.5f
                    prevMidY = (ay + by) * 0.5f
                    prevDist = hypot((bx - ax).toDouble(), (by - ay).toDouble()).toFloat().coerceAtLeast(1f)
                    prevAngle = atan2((by - ay).toDouble(), (bx - ax).toDouble()).toFloat()
                    rotAccumRad = 0f
                    rotUnlocked = false
                    rawRotationRad = rotationRad
                }
                MotionEvent.ACTION_MOVE -> {
                    if (isMultiTouch) {
                        val idxA = event.findPointerIndex(activePointerIdA)
                        val idxB = event.findPointerIndex(activePointerIdB)
                        if (idxA < 0 || idxB < 0) {
                            activePointerIdA = event.getPointerId(0)
                            activePointerIdB = event.getPointerId(1)
                            val ax = event.getX(0); val ay = event.getY(0)
                            val bx = event.getX(1); val by = event.getY(1)
                            prevMidX = (ax + bx) * 0.5f
                            prevMidY = (ay + by) * 0.5f
                            prevDist = hypot((bx - ax).toDouble(), (by - ay).toDouble()).toFloat().coerceAtLeast(1f)
                            prevAngle = atan2((by - ay).toDouble(), (bx - ax).toDouble()).toFloat()
                            return true
                        }
                        val x0 = event.getX(idxA)
                        val y0 = event.getY(idxA)
                        val x1 = event.getX(idxB)
                        val y1 = event.getY(idxB)
                        val midX = (x0 + x1) * 0.5f
                        val midY = (y0 + y1) * 0.5f
                        val dist = hypot((x1 - x0).toDouble(), (y1 - y0).toDouble()).toFloat().coerceAtLeast(1f)
                        val angle = atan2((y1 - y0).toDouble(), (x1 - x0).toDouble()).toFloat()

                        val dMidX = midX - prevMidX
                        val dMidY = midY - prevMidY
                        val dDist = dist - prevDist
                        multiTouchTotalMovePx += hypot(dMidX.toDouble(), dMidY.toDouble()).toFloat() + abs(dDist)
                        // Distance-proportional deadzone on pinch scale so pure 2-finger panning never jitters zoom
                        val camLocked = isCameraLocked()
                        val scaleDeadzone = max(2.5f, prevDist * 0.012f)
                        val rawScale = if (!camLocked && prevDist > 16f && abs(dDist) > scaleDeadzone) (dist / prevDist).coerceIn(0.84f, 1.20f) else 1f
                        val oldZoom = zoom.coerceAtLeast(0.05f)
                        val cx = width * 0.5f
                        val cy = height * 0.5f
                        val (docW, docH) = getDocSize()
                        val fit = min(width.coerceAtLeast(1).toFloat() / docW.coerceAtLeast(1), height.coerceAtLeast(1).toFloat() / docH.coerceAtLeast(1))
                        val minZ = (fit * 0.45f).coerceIn(0.08f, 0.85f)
                        val newZoom = (oldZoom * rawScale).coerceIn(minZ, 24f)
                        val ratio = newZoom / oldZoom
                        // Wrap-safe angle delta + 14° intentional rotation deadzone (paused during active pinch-zoom)
                        val stepAngle = wrapAngleRad(angle - prevAngle).coerceIn(-0.45f, 0.45f)
                        if (abs(dDist) <= 6f) {
                            rotAccumRad += stepAngle
                        }
                        val unlockThresh = Math.toRadians(14.0).toFloat()
                        if (!camLocked && !rotUnlocked && abs(rotAccumRad) > unlockThresh) {
                            rotUnlocked = true
                            rawRotationRad = rotationRad
                        }
                        val dRot = if (!camLocked && rotUnlocked) {
                            applyRotationStep(stepAngle)
                        } else {
                            0f
                        }

                        // Focal-point zoom + rotation around previous midpoint -> current midpoint (ZERO double-pan)
                        val vx = (prevMidX - cx) - panX
                        val vy = (prevMidY - cy) - panY
                        val cR = cos(dRot)
                        val sR = sin(dRot)
                        val rvx = (vx * cR - vy * sR) * ratio
                        val rvy = (vx * sR + vy * cR) * ratio
                        panX = (midX - cx) - rvx
                        panY = (midY - cy) - rvy
                        zoom = newZoom
                        clampCameraBounds()

                        prevMidX = midX
                        prevMidY = midY
                        prevDist = dist
                        prevAngle = angle

                        NativeSurfaceBridge.nativeSetCamera(panX, panY, zoom, rotationRad)
                        NativeSurfaceBridge.nativePresentCameraFrame()
                        cameraMovedInGesture = true
                        onCameraChanged()
                    }
                }
                MotionEvent.ACTION_POINTER_UP -> {
                    val upIdx = event.actionIndex
                    val upId = event.getPointerId(upIdx)
                    val remaining = event.pointerCount - 1
                    if (upId == activePointerIdA || upId == activePointerIdB) {
                        if (remaining >= 2) {
                            var pA = -1
                            var pB = -1
                            for (idx in 0 until event.pointerCount) {
                                if (idx == upIdx) continue
                                if (pA == -1) pA = idx else if (pB == -1) { pB = idx; break }
                            }
                            if (pA != -1 && pB != -1) {
                                activePointerIdA = event.getPointerId(pA)
                                activePointerIdB = event.getPointerId(pB)
                                val ax = event.getX(pA); val ay = event.getY(pA)
                                val bx = event.getX(pB); val by = event.getY(pB)
                                prevMidX = (ax + bx) * 0.5f
                                prevMidY = (ay + by) * 0.5f
                                prevDist = hypot((bx - ax).toDouble(), (by - ay).toDouble()).toFloat().coerceAtLeast(1f)
                                prevAngle = atan2((by - ay).toDouble(), (bx - ax).toDouble()).toFloat()
                            }
                        } else {
                            activePointerIdA = MotionEvent.INVALID_POINTER_ID
                            activePointerIdB = MotionEvent.INVALID_POINTER_ID
                        }
                    }
                }
            }
            return true
        }

        if (isMultiTouch) {
            if (event.actionMasked == MotionEvent.ACTION_UP || event.actionMasked == MotionEvent.ACTION_CANCEL) {
                if (event.actionMasked == MotionEvent.ACTION_UP &&
                    (System.currentTimeMillis() - multiTouchStartMs) < 300L &&
                    multiTouchTotalMovePx < 32f
                ) {
                    if (multiTouchMaxPointers >= 3) {
                        onThreeFingerRedo()
                    } else if (multiTouchMaxPointers == 2) {
                        onTwoFingerUndo()
                    }
                }
                isMultiTouch = false
                rotUnlocked = false
                activePointerIdA = MotionEvent.INVALID_POINTER_ID
                activePointerIdB = MotionEvent.INVALID_POINTER_ID
                rotAccumRad = 0f
                multiTouchMaxPointers = 0
                multiTouchTotalMovePx = 0f
                if (cameraMovedInGesture) {
                    cameraMovedInGesture = false
                    onCameraSettled()
                }
            }
            return true
        }

        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                if (isHandPanActive()) {
                    singlePanActive = true
                    lastSinglePanX = event.x
                    lastSinglePanY = event.y
                    singlePanDownX = event.x
                    singlePanDownY = event.y
                    singlePanTotalMove = 0f
                } else if (isMirrorDragActive()) {
                    mirrorDragActive = true
                    updateMirrorRatioFromScreen(event.x, event.y)
                } else if (isTextDragActive()) {
                    textDragActive = true
                    updateTextPosFromScreen(event.x, event.y)
                } else if (isCloneSourcePickActive()) {
                    val (dx, dy) = screenToDoc(event.x, event.y)
                    onCloneSourcePick(dx, dy)
                } else if (isSelectWandActive()) {
                    val (dx, dy) = screenToDoc(event.x, event.y)
                    onSelectWandTap(dx, dy)
                } else if (isBucketActive()) {
                    val (dx, dy) = screenToDoc(event.x, event.y)
                    onBucketTap(dx, dy)
                } else if (isSelectRectActive()) {
                    selectDragActive = true
                    selectStartScreenX = event.x
                    selectStartScreenY = event.y
                    selectEndScreenX = event.x
                    selectEndScreenY = event.y
                    onSelectRectPreview(floatArrayOf(event.x, event.y, event.x, event.y))
                } else if (isColorSamplerMode()) {
                    colorSamplerActive = true
                    val (dx, dy) = screenToDoc(event.x, event.y)
                    onColorSamplerTap(dx, dy)
                } else if (isEyedropperActive()) {
                    eyedropperActive = true
                    val (dx, dy) = screenToDoc(event.x, event.y)
                    onEyedropperSample(dx, dy)
                    onLoupePointer(event.x, event.y, dx, dy, true)
                } else if (isRulerEnabled() && (isDrawingActive() || isRetouchActive())) {
                    rulerActive = true
                    rulerWasSnapped = false
                    rulerStartScreenX = event.x
                    rulerStartScreenY = event.y
                    rulerEndScreenX = event.x
                    rulerEndScreenY = event.y
                    onRulerPreview(RulerLinePreview(event.x, event.y, event.x, event.y, 0, false))
                    val (dx, dy) = screenToDoc(event.x, event.y)
                    onLoupePointer(event.x, event.y, dx, dy, true)
                } else if (isRetouchActive()) {
                    val sample = makeSample(event.x, event.y, effectivePressure(event, 0, event.pressure), 0f, 0f, event.eventTime.toDouble())
                    pendingRetouchSample = sample
                    pendingRetouchDownMs = System.currentTimeMillis()
                    pendingRetouchDownX = event.x
                    pendingRetouchDownY = event.y
                    lastSampleDocX = sample.x
                    lastSampleDocY = sample.y
                } else if (isDrawingActive()) {
                    strokeDownEventTimeMs = event.eventTime.toDouble()
                    lastStrokeTimeMs = 0.0
                    val sample = makeSample(
                        event.x,
                        event.y,
                        effectivePressure(event, 0, event.pressure),
                        event.getAxisValue(MotionEvent.AXIS_TILT),
                        event.orientation,
                        0.0
                    )
                    pendingStrokeSample = sample
                    pendingStrokeDownMs = System.currentTimeMillis()
                    pendingStrokeDownX = event.x
                    pendingStrokeDownY = event.y
                    lastSampleDocX = sample.x
                    lastSampleDocY = sample.y
                    cancelQuickEyedropper()
                    val sx = event.x
                    val sy = event.y
                    val r = Runnable {
                        if (pendingStrokeSample != null && !strokeActive && !isMultiTouch) {
                            pendingStrokeSample = null
                            eyedropperActive = true
                            performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
                            val (dx, dy) = screenToDoc(sx, sy)
                            onEyedropperSample(dx, dy)
                            onLoupePointer(sx, sy, dx, dy, true)
                        }
                    }
                    quickEyedropperRunnable = r
                    postDelayed(r, 320L)
                } else if (isDirectSelectActive()) {
                    directTouchPending = true
                    directDraggingLayer = false
                    directDownX = event.x
                    directDownY = event.y
                    directDownMs = System.currentTimeMillis()
                }
            }
            MotionEvent.ACTION_MOVE -> {
                if (singlePanActive) {
                    val dx = event.x - lastSinglePanX
                    val dy = event.y - lastSinglePanY
                    singlePanTotalMove += hypot(dx.toDouble(), dy.toDouble()).toFloat()
                    lastSinglePanX = event.x
                    lastSinglePanY = event.y
                    if (singlePanTotalMove >= 10f) {
                        panX += dx
                        panY += dy
                        clampCameraBounds()
                        NativeSurfaceBridge.nativeSetCamera(panX, panY, zoom, rotationRad)
                        NativeSurfaceBridge.nativePresentCameraFrame()
                        cameraMovedInGesture = true
                        onCameraChanged()
                    }
                    return true
                }
                if (mirrorDragActive) {
                    updateMirrorRatioFromScreen(event.x, event.y)
                    return true
                }
                if (textDragActive) {
                    updateTextPosFromScreen(event.x, event.y)
                    return true
                }
                if (selectDragActive) {
                    selectEndScreenX = event.x
                    selectEndScreenY = event.y
                    onSelectRectPreview(floatArrayOf(selectStartScreenX, selectStartScreenY, event.x, event.y))
                    return true
                }
                if (colorSamplerActive) {
                    val (dx, dy) = screenToDoc(event.x, event.y)
                    onColorSamplerMove(dx, dy)
                    return true
                }
                if (eyedropperActive) {
                    val (dx, dy) = screenToDoc(event.x, event.y)
                    onEyedropperSample(dx, dy)
                    onLoupePointer(event.x, event.y, dx, dy, true)
                    return true
                }
                val pendingRetouch = pendingRetouchSample
                if (pendingRetouch != null) {
                    val dt = System.currentTimeMillis() - pendingRetouchDownMs
                    val dist = hypot((event.x - pendingRetouchDownX).toDouble(), (event.y - pendingRetouchDownY).toDouble()).toFloat()
                    if (dt >= 35L || dist >= 6f) {
                        pendingRetouchSample = null
                        retouchActive = true
                        retouchBuffer.clear()
                        retouchBuffer.add(pendingRetouch)
                        val sample = makeSample(event.x, event.y, effectivePressure(event, 0, event.pressure), 0f, 0f, event.eventTime.toDouble())
                        if (acceptSampleIfMoved(sample)) {
                            retouchBuffer.add(sample)
                        }
                        onRetouchPreview(event.x to event.y)
                        onLoupePointer(event.x, event.y, sample.x, sample.y, true)
                    }
                    return true
                }
                if (retouchActive) {
                    val sample = makeSample(event.x, event.y, effectivePressure(event, 0, event.pressure), 0f, 0f, event.eventTime.toDouble())
                    if (acceptSampleIfMoved(sample)) {
                        retouchBuffer.add(sample)
                    }
                    onRetouchPreview(event.x to event.y)
                    onLoupePointer(event.x, event.y, sample.x, sample.y, true)
                    return true
                }
                if (rulerActive) {
                    val (ex, ey, degInfo) = computeSnappedRulerEnd(event.x, event.y)
                    rulerEndScreenX = ex
                    rulerEndScreenY = ey
                    onRulerPreview(
                        RulerLinePreview(
                            startX = rulerStartScreenX,
                            startY = rulerStartScreenY,
                            endX = ex,
                            endY = ey,
                            angleDeg = degInfo.first,
                            isSnapped = degInfo.second
                        )
                    )
                    val (dx, dy) = screenToDoc(ex, ey)
                    onLoupePointer(ex, ey, dx, dy, true)
                    return true
                }
                if (directDraggingLayer) {
                    val (dx, dy) = screenToDoc(event.x, event.y)
                    onDirectDragMove(dx, dy)
                    return true
                }
                if (directTouchPending) {
                    val moved = hypot((event.x - directDownX).toDouble(), (event.y - directDownY).toDouble()).toFloat()
                    if (moved >= 10f) {
                        directTouchPending = false
                        val (startDx, startDy) = screenToDoc(directDownX, directDownY)
                        if (onDirectDragStart(startDx, startDy)) {
                            directDraggingLayer = true
                            val (curDx, curDy) = screenToDoc(event.x, event.y)
                            onDirectDragMove(curDx, curDy)
                        } else if (isHandPanActive()) {
                            singlePanActive = true
                            lastSinglePanX = event.x
                            lastSinglePanY = event.y
                        }
                    }
                    return true
                }
                val pending = pendingStrokeSample
                if (pending != null) {
                    val dist = hypot((event.x - pendingStrokeDownX).toDouble(), (event.y - pendingStrokeDownY).toDouble()).toFloat()
                    if (dist >= 6f) {
                        cancelQuickEyedropper()
                        pendingStrokeSample = null
                        strokeActive = true
                        quickShapeLockedInStroke = false
                        quickShapeBuffer.clear()
                        quickShapeBuffer.add(pending)
                        onStrokeBegin(pending)
                        scheduleQuickShapeHold(event.x, event.y)
                        onLoupePointer(event.x, event.y, pending.x, pending.y, true)
                    } else {
                        return true
                    }
                }
                if (!strokeActive) return true
                val batch = ArrayList<StrokeSample>(4)
                for (h in 0 until event.historySize) {
                    val s = makeSample(
                        event.getHistoricalX(h),
                        event.getHistoricalY(h),
                        effectivePressure(event, 0, event.getHistoricalPressure(h)),
                        event.getHistoricalAxisValue(MotionEvent.AXIS_TILT, h),
                        event.getHistoricalOrientation(h),
                        nextRelativeStrokeTimeMs(event.getHistoricalEventTime(h))
                    )
                    if (acceptSampleIfMoved(s)) batch.add(s)
                }
                val cur = makeSample(
                    event.x,
                    event.y,
                    effectivePressure(event, 0, event.pressure),
                    event.getAxisValue(MotionEvent.AXIS_TILT),
                    event.orientation,
                    nextRelativeStrokeTimeMs(event.eventTime)
                )
                if (acceptSampleIfMoved(cur)) batch.add(cur)
                if (batch.isNotEmpty() && !quickShapeLockedInStroke) {
                    quickShapeBuffer.addAll(batch)
                    inputPipeline.enqueue(batch)
                    onPredictedCursorChanged?.invoke(
                        inputPipeline.predictNextScreenPoint(event.x, event.y, event.eventTime)
                    )
                }
                val qsMove = hypot((event.x - quickShapeLastScreenX).toDouble(), (event.y - quickShapeLastScreenY).toDouble()).toFloat()
                if (!quickShapeLockedInStroke && qsMove >= 4f) {
                    scheduleQuickShapeHold(event.x, event.y)
                }
                onLoupePointer(event.x, event.y, cur.x, cur.y, true)
            }
            MotionEvent.ACTION_UP -> {
                cancelQuickShapeHold()
                quickShapeLockedInStroke = false
                onLoupePointer(0f, 0f, 0f, 0f, false)
                val wasSinglePan = singlePanActive
                singlePanActive = false
                if (wasSinglePan && !isMultiTouch && singlePanTotalMove < touchSlopPx && isDirectSelectActive()) {
                    val (docX, docY) = screenToDoc(event.x, event.y)
                    onDirectTap(docX, docY)
                }
                if (wasSinglePan && cameraMovedInGesture) {
                    cameraMovedInGesture = false
                    onCameraSettled()
                }
                singlePanTotalMove = 0f
                mirrorDragActive = false
                textDragActive = false
                if (selectDragActive) {
                    selectDragActive = false
                    onSelectRectPreview(null)
                    val (c0x, c0y) = screenToDoc(selectStartScreenX, selectStartScreenY)
                    val (c1x, c1y) = screenToDoc(selectEndScreenX, selectStartScreenY)
                    val (c2x, c2y) = screenToDoc(selectStartScreenX, selectEndScreenY)
                    val (c3x, c3y) = screenToDoc(selectEndScreenX, selectEndScreenY)
                    val minX = minOf(c0x, c1x, c2x, c3x)
                    val maxX = maxOf(c0x, c1x, c2x, c3x)
                    val minY = minOf(c0y, c1y, c2y, c3y)
                    val maxY = maxOf(c0y, c1y, c2y, c3y)
                    val rx = minX.roundToInt()
                    val ry = minY.roundToInt()
                    val rw = (maxX - minX).roundToInt()
                    val rh = (maxY - minY).roundToInt()
                    if (rw >= 4 && rh >= 4) {
                        onSelectRectCommit(rx, ry, rw, rh)
                    } else if (isSelectRectActive()) {
                        onSelectRectCommit(rx, ry, rw.coerceAtLeast(1), rh.coerceAtLeast(1))
                    }
                }
                if (colorSamplerActive) {
                    colorSamplerActive = false
                    onColorSamplerUp()
                }
                eyedropperActive = false
                val pendingRetouchUp = pendingRetouchSample
                if (pendingRetouchUp != null) {
                    pendingRetouchSample = null
                    onRetouchCommit(listOf(pendingRetouchUp))
                }
                if (retouchActive) {
                    retouchActive = false
                    onRetouchPreview(null)
                    if (retouchBuffer.isNotEmpty()) {
                        onRetouchCommit(ArrayList(retouchBuffer))
                    }
                    retouchBuffer.clear()
                }
                activePointerIdA = MotionEvent.INVALID_POINTER_ID
                activePointerIdB = MotionEvent.INVALID_POINTER_ID
                if (rulerActive) {
                    rulerActive = false
                    rulerWasSnapped = false
                    onRulerPreview(null)
                    val samples = buildRulerStrokeSamples()
                    if (samples.size >= 2) {
                        onRulerStrokeCommit(samples)
                    }
                }
                cancelQuickEyedropper()
                val pendingUp = pendingStrokeSample
                if (pendingUp != null) {
                    pendingStrokeSample = null
                    onStrokeBegin(pendingUp)
                    onStrokeEnd()
                }
                if (directDraggingLayer) {
                    directDraggingLayer = false
                    onDirectDragEnd()
                } else if (directTouchPending) {
                    directTouchPending = false
                    val now = System.currentTimeMillis()
                    val dtTap = now - directDownMs
                    val moved = hypot((event.x - directDownX).toDouble(), (event.y - directDownY).toDouble()).toFloat()
                    if (dtTap <= 300L && moved < touchSlopPx) {
                        val (docX, docY) = screenToDoc(event.x, event.y)
                        val isDouble = (now - lastDirectTapMs) <= 320L &&
                            hypot((event.x - lastDirectTapX).toDouble(), (event.y - lastDirectTapY).toDouble()) < 48.0
                        if (isDouble) {
                            lastDirectTapMs = 0L
                            onDirectDoubleTap(docX, docY)
                        } else {
                            lastDirectTapMs = now
                            lastDirectTapX = event.x
                            lastDirectTapY = event.y
                            onDirectTap(docX, docY)
                        }
                    }
                }
                lastStrokeTimeMs = -1.0
                onPredictedCursorChanged?.invoke(null)
                inputPipeline.resetPrediction()
                if (strokeActive) {
                    strokeActive = false
                    inputPipeline.flushNow()
                    onStrokeEnd()
                }
            }
            MotionEvent.ACTION_CANCEL -> {
                cancelQuickShapeHold()
                quickShapeLockedInStroke = false
                onLoupePointer(0f, 0f, 0f, 0f, false)
                if (cameraMovedInGesture) {
                    cameraMovedInGesture = false
                    onCameraSettled()
                }
                singlePanActive = false
                singlePanTotalMove = 0f
                mirrorDragActive = false
                textDragActive = false
                if (colorSamplerActive) {
                    colorSamplerActive = false
                    onColorSamplerUp()
                }
                eyedropperActive = false
                pendingRetouchSample = null
                if (retouchActive) {
                    retouchActive = false
                    retouchBuffer.clear()
                    onRetouchPreview(null)
                }
                if (rulerActive) {
                    rulerActive = false
                    rulerWasSnapped = false
                    onRulerPreview(null)
                }
                pendingStrokeSample = null
                activePointerIdA = MotionEvent.INVALID_POINTER_ID
                activePointerIdB = MotionEvent.INVALID_POINTER_ID
                directTouchPending = false
                if (directDraggingLayer) {
                    directDraggingLayer = false
                    onDirectDragEnd()
                }
                lastStrokeTimeMs = -1.0
                onPredictedCursorChanged?.invoke(null)
                inputPipeline.clearPending()
                if (strokeActive) {
                    strokeActive = false
                    onStrokeCancel()
                }
            }
        }
        return true
    }
}
