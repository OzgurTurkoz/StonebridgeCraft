package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.updateProxyShape
import com.kastamonushop.app.viewmodel.updateProxyShapePreset
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * Interactive 60 FPS On-Canvas Vector Shape Overlay (9-Handle Proportional Scale,
 * Local-Axis Stretch, 360° Rotate + Smart Guides + 2-Finger Pinch/Rotate).
 */
@Composable
internal fun VectorShapeOverlay(
    s: StudioSessionState,
    vm: EditorViewModel,
    state: EditorUiState,
    topHudOffset: Dp
) {
    val viewRef = s.canvasViewRef ?: return
    val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
    val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()

    val shapeDensity = LocalDensity.current
    val handleHitPx = with(shapeDensity) { 28.dp.toPx() }
    val rotArmPx = with(shapeDensity) { 40.dp.toPx() }
    val twoFingerMarginPx = with(shapeDensity) { 44.dp.toPx() }
    val shapeHaptic = LocalHapticFeedback.current
    var shapeSmartGuides by remember { mutableStateOf<List<SmartGuideLine>>(emptyList()) }
    val curOtherBounds by rememberUpdatedState(state.allLayerBounds)
    var lastProxyDispatchMs by remember { mutableStateOf(0L) }

    fun dispatchShapeProxy(force: Boolean = false) {
        val now = android.os.SystemClock.uptimeMillis()
        if (!force && (now - lastProxyDispatchMs) < 55L) return
        lastProxyDispatchMs = now
        if (s.shapeKind == "custom") {
            if (s.customShapePreset.isNotBlank()) {
                vm.updateProxyShapePreset(
                    s.customShapePreset, s.customShapeGroup,
                    docW * s.shapeX0Norm, docH * s.shapeY0Norm,
                    docW * s.shapeX1Norm, docH * s.shapeY1Norm,
                    s.shapeFillHex, s.shapeStrokeHex, s.shapeStrokeWidth, keepAspect = false,
                    rotationDeg = s.shapeRotDeg
                )
            }
        } else {
            vm.updateProxyShape(
                s.shapeKind,
                docW * s.shapeX0Norm, docH * s.shapeY0Norm,
                docW * s.shapeX1Norm, docH * s.shapeY1Norm,
                s.shapeFillHex, s.shapeStrokeHex, s.shapeStrokeWidth, s.shapeCornerRadius, s.shapeSides,
                rotationDeg = s.shapeRotDeg
            )
        }
    }

    val shapeWPx = abs(s.shapeX1Norm - s.shapeX0Norm) * docW
    val shapeHPx = abs(s.shapeY1Norm - s.shapeY0Norm) * docH
    val shapeMaxDim = max(shapeWPx, shapeHPx)
    val isShape1to1Now = s.shapeKind != "line" && shapeMaxDim > 4f &&
        (abs(shapeWPx - shapeHPx) / shapeMaxDim) < 0.005f

    Canvas(
        modifier = Modifier
            .fillMaxSize()
            .then(
                if (s.singleFingerPanMode) {
                    Modifier
                } else {
                    Modifier.pointerInput(docW, docH, s.shapeKind) {
                        if (s.shapeKind == "line") {
                            awaitPointerEventScope {
                                while (true) {
                                    val down = awaitFirstDown(requireUnconsumed = false)
                                    down.consume()

                                    val (c0x, c0y) = viewRef.docToScreen(docW * s.shapeX0Norm, docH * s.shapeY0Norm)
                                    val (c1x, c1y) = viewRef.docToScreen(docW * s.shapeX1Norm, docH * s.shapeY1Norm)
                                    val (downDocX, downDocY) = viewRef.screenToDoc(down.position.x, down.position.y)
                                    var lastDocX = downDocX
                                    var lastDocY = downDocY
                                    val d0 = hypot(down.position.x - c0x, down.position.y - c0y)
                                    val d1 = hypot(down.position.x - c1x, down.position.y - c1y)
                                    val dragMode = when {
                                        d0 <= handleHitPx -> 1
                                        d1 <= handleHitPx -> 3
                                        else -> 5
                                    }
                                    var twoFingerMode = 0
                                    var suppressUntilAllUp = false
                                    var prevTwoDist = 1f
                                    var prevTwoAng = 0f
                                    var prevMid = Offset.Zero
                                    var prevSingle = down.position

                                    var lineDirty = false
                                    while (true) {
                                        val ev = awaitPointerEvent()
                                        val pressed = ev.changes.filter { it.pressed }
                                        if (pressed.isEmpty()) {
                                            if (lineDirty) dispatchShapeProxy(force = true)
                                            break
                                        }

                                        if (pressed.size >= 2) {
                                            val a0 = pressed[0].position
                                            val a1 = pressed[1].position
                                            val mid = Offset((a0.x + a1.x) * 0.5f, (a0.y + a1.y) * 0.5f)
                                            val dist = hypot((a1.x - a0.x).toDouble(), (a1.y - a0.y).toDouble()).toFloat().coerceAtLeast(1f)
                                            val ang = atan2((a1.y - a0.y).toDouble(), (a1.x - a0.x).toDouble()).toFloat()
                                            if (twoFingerMode == 0) {
                                                twoFingerMode = 2
                                                prevTwoDist = dist
                                                prevTwoAng = ang
                                                prevMid = mid
                                            } else {
                                                val dPan = mid - prevMid
                                                val step = (dist / prevTwoDist.coerceAtLeast(16f)).coerceIn(0.88f, 1.14f)
                                                val dRot = ang - prevTwoAng
                                                viewRef.applyExternalPinchPan(step, dPan.x, dPan.y, mid.x, mid.y, dRot)
                                                s.cameraTick++
                                                prevTwoDist = dist
                                                prevTwoAng = ang
                                                prevMid = mid
                                            }
                                            pressed.forEach { it.consume() }
                                        } else if (twoFingerMode != 0) {
                                            twoFingerMode = 0
                                            suppressUntilAllUp = true
                                            prevSingle = pressed[0].position
                                            pressed[0].consume()
                                        } else {
                                            if (suppressUntilAllUp) {
                                                pressed[0].consume()
                                                continue
                                            }
                                            val ch = pressed[0]
                                            val pan = ch.position - prevSingle
                                            prevSingle = ch.position
                                            if (pan != Offset.Zero) {
                                                val (dx, dy) = viewRef.screenToDoc(ch.position.x, ch.position.y)
                                                val nx = (dx / docW).coerceIn(-0.2f, 1.2f)
                                                val ny = (dy / docH).coerceIn(-0.2f, 1.2f)
                                                when (dragMode) {
                                                    1 -> { s.shapeX0Norm = nx; s.shapeY0Norm = ny }
                                                    3 -> { s.shapeX1Norm = nx; s.shapeY1Norm = ny }
                                                    else -> {
                                                        val dnx = (dx - lastDocX) / docW
                                                        val dny = (dy - lastDocY) / docH
                                                        lastDocX = dx
                                                        lastDocY = dy
                                                        val bx0 = min(s.shapeX0Norm, s.shapeX1Norm)
                                                        val bx1 = max(s.shapeX0Norm, s.shapeX1Norm)
                                                        val by0 = min(s.shapeY0Norm, s.shapeY1Norm)
                                                        val by1 = max(s.shapeY0Norm, s.shapeY1Norm)
                                                        val loX = -0.2f - bx0
                                                        val hiX = (1.2f - bx1).coerceAtLeast(loX)
                                                        val loY = -0.2f - by0
                                                        val hiY = (1.2f - by1).coerceAtLeast(loY)
                                                        val cdx = dnx.coerceIn(loX, hiX)
                                                        val cdy = dny.coerceIn(loY, hiY)
                                                        s.shapeX0Norm += cdx
                                                        s.shapeX1Norm += cdx
                                                        s.shapeY0Norm += cdy
                                                        s.shapeY1Norm += cdy
                                                    }
                                                }
                                                lineDirty = true
                                                dispatchShapeProxy(force = false)
                                                ch.consume()
                                            }
                                        }
                                    }
                                }
                            }
                        } else {
                            // 9-Handle Zero-Jump Proportional Scale, Local-Axis Stretch, 360° Rotate + Smart Guides + 2-Finger Pinch/Rotate
                            awaitPointerEventScope {
                                while (true) {
                                    val down = awaitFirstDown(requireUnconsumed = false)
                                    down.consume()

                                    val nx0 = min(s.shapeX0Norm, s.shapeX1Norm)
                                    val nx1 = max(s.shapeX0Norm, s.shapeX1Norm)
                                    val ny0 = min(s.shapeY0Norm, s.shapeY1Norm)
                                    val ny1 = max(s.shapeY0Norm, s.shapeY1Norm)
                                    s.shapeX0Norm = nx0; s.shapeX1Norm = nx1; s.shapeY0Norm = ny0; s.shapeY1Norm = ny1

                                    var initCx = (nx0 + nx1) * 0.5f * docW
                                    var initCy = (ny0 + ny1) * 0.5f * docH
                                    var initW = ((nx1 - nx0) * docW).coerceAtLeast(16f)
                                    var initH = ((ny1 - ny0) * docH).coerceAtLeast(16f)
                                    var initRotDeg = s.shapeRotDeg

                                    val initRotRad = Math.toRadians(initRotDeg.toDouble())
                                    val cInit = cos(initRotRad).toFloat()
                                    val sInit = sin(initRotRad).toFloat()

                                    fun initCornerScreen(lx: Float, ly: Float): Offset {
                                        val rx = lx * cInit - ly * sInit
                                        val ry = lx * sInit + ly * cInit
                                        val (sx, sy) = viewRef.docToScreen(initCx + rx, initCy + ry)
                                        return Offset(sx, sy)
                                    }

                                    val h0 = initCornerScreen(-initW * 0.5f, -initH * 0.5f)
                                    val h1 = initCornerScreen(initW * 0.5f, -initH * 0.5f)
                                    val h2 = initCornerScreen(initW * 0.5f, initH * 0.5f)
                                    val h3 = initCornerScreen(-initW * 0.5f, initH * 0.5f)
                                    val h4 = Offset((h0.x + h1.x) * 0.5f, (h0.y + h1.y) * 0.5f)
                                    val h5 = Offset((h1.x + h2.x) * 0.5f, (h1.y + h2.y) * 0.5f)
                                    val h6 = Offset((h2.x + h3.x) * 0.5f, (h2.y + h3.y) * 0.5f)
                                    val h7 = Offset((h3.x + h0.x) * 0.5f, (h3.y + h0.y) * 0.5f)
                                    val uV = Offset(h0.x - h3.x, h0.y - h3.y)
                                    val uL = hypot(uV.x.toDouble(), uV.y.toDouble()).toFloat().coerceAtLeast(1f)
                                    val h8 = Offset(h4.x + (uV.x / uL) * rotArmPx, h4.y + (uV.y / uL) * rotArmPx)
                                    val handles = listOf(h0, h1, h2, h3, h4, h5, h6, h7, h8)

                                    val (boxCx, boxCy) = viewRef.docToScreen(initCx, initCy)
                                    val canvasRotDeg = Math.toDegrees(viewRef.getRotationRad().toDouble()).toFloat()
                                    val phi = Math.toRadians((initRotDeg + canvasRotDeg).toDouble()).toFloat()
                                    val cosNeg = cos(-phi)
                                    val sinNeg = sin(-phi)

                                    val screenHalfW = hypot((h1.x - h0.x).toDouble(), (h1.y - h0.y).toDouble()).toFloat() * 0.5f
                                    val screenHalfH = hypot((h3.x - h0.x).toDouble(), (h3.y - h0.y).toDouble()).toFloat() * 0.5f

                                    var grab = -1
                                    var bestD = handleHitPx
                                    handles.forEachIndexed { idx, pt ->
                                        val d = hypot((down.position.x - pt.x).toDouble(), (down.position.y - pt.y).toDouble()).toFloat()
                                        if (d < bestD) {
                                            bestD = d
                                            grab = idx
                                        }
                                    }

                                    val relX0 = down.position.x - boxCx
                                    val relY0 = down.position.y - boxCy
                                    val localX0 = relX0 * cosNeg - relY0 * sinNeg
                                    val localY0 = relX0 * sinNeg + relY0 * cosNeg
                                    var startInside = grab >= 0 || (abs(localX0) <= screenHalfW && abs(localY0) <= screenHalfH)

                                    val initAng = atan2(relY0.toDouble(), relX0.toDouble()).toFloat()

                                    val initBoundsEntry = uniffi.kastamonushop_ffi.LayerBoundsEntry(
                                        layerId = ULong.MAX_VALUE,
                                        name = "",
                                        layerKind = "shape",
                                        locked = false,
                                        x0 = (initCx - initW * 0.5f).roundToInt(),
                                        y0 = (initCy - initH * 0.5f).roundToInt(),
                                        x1 = (initCx + initW * 0.5f).roundToInt(),
                                        y1 = (initCy + initH * 0.5f).roundToInt(),
                                        orientedCx = initCx,
                                        orientedCy = initCy,
                                        orientedW = initW,
                                        orientedH = initH,
                                        rotDeg = initRotDeg
                                    )

                                    var prevSingle = down.position
                                    var totalSingleMove = 0f
                                    var rawDx = 0f
                                    var rawDy = 0f
                                    var curCx = initCx
                                    var curCy = initCy
                                    var curW = initW
                                    var curH = initH
                                    var curRotDeg = initRotDeg
                                    var wasSnapX = false
                                    var wasSnapY = false

                                    var twoFingerMode = 0 // 0=none, 1=shape pinch/rotate, 2=canvas pinch/pan
                                    var suppressUntilAllUp = false
                                    var initTwoDist = 1f
                                    var initTwoAng = 0f
                                    var initTwoW = initW
                                    var initTwoH = initH
                                    var initTwoRot = initRotDeg
                                    var prevTwoDist = 1f
                                    var prevTwoAng = 0f
                                    var prevMid = Offset.Zero

                                    var shapeDirty = false
                                    fun commitShapeRect(cx: Float, cy: Float, w: Float, h: Float, rotDeg: Float, forceProxy: Boolean = false) {
                                        s.shapeX0Norm = (cx - w * 0.5f) / docW
                                        s.shapeX1Norm = (cx + w * 0.5f) / docW
                                        s.shapeY0Norm = (cy - h * 0.5f) / docH
                                        s.shapeY1Norm = (cy + h * 0.5f) / docH
                                        s.shapeRotDeg = rotDeg
                                        shapeDirty = true
                                        dispatchShapeProxy(force = forceProxy)
                                    }

                                    while (true) {
                                        val ev = awaitPointerEvent()
                                        val pressed = ev.changes.filter { it.pressed }
                                        if (pressed.isEmpty()) {
                                            shapeSmartGuides = emptyList()
                                            if (shapeDirty) dispatchShapeProxy(force = true)
                                            break
                                        }

                                        if (pressed.size >= 2) {
                                            val a0 = pressed[0].position
                                            val a1 = pressed[1].position
                                            val mid = Offset((a0.x + a1.x) * 0.5f, (a0.y + a1.y) * 0.5f)
                                            val dist = hypot((a1.x - a0.x).toDouble(), (a1.y - a0.y).toDouble()).toFloat().coerceAtLeast(1f)
                                            val ang = atan2((a1.y - a0.y).toDouble(), (a1.x - a0.x).toDouble()).toFloat()

                                            if (twoFingerMode == 0) {
                                                val (curSCx, curSCy) = viewRef.docToScreen(curCx, curCy)
                                                val curPhi = Math.toRadians((curRotDeg + Math.toDegrees(viewRef.getRotationRad().toDouble())).toDouble()).toFloat()
                                                val cN = cos(-curPhi)
                                                val sN = sin(-curPhi)
                                                val zNow = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                                val curHalfSW = curW * 0.5f * zNow
                                                val curHalfSH = curH * 0.5f * zNow
                                                val a0LocX = (a0.x - curSCx) * cN - (a0.y - curSCy) * sN
                                                val a0LocY = (a0.x - curSCx) * sN + (a0.y - curSCy) * cN
                                                val a1LocX = (a1.x - curSCx) * cN - (a1.y - curSCy) * sN
                                                val a1LocY = (a1.x - curSCx) * sN + (a1.y - curSCy) * cN
                                                val p0In = abs(a0LocX) <= curHalfSW + twoFingerMarginPx &&
                                                    abs(a0LocY) <= curHalfSH + twoFingerMarginPx
                                                val p1In = abs(a1LocX) <= curHalfSW + twoFingerMarginPx &&
                                                    abs(a1LocY) <= curHalfSH + twoFingerMarginPx
                                                twoFingerMode = if (p0In && p1In) 1 else 2
                                                initTwoDist = dist.coerceAtLeast(20f)
                                                initTwoAng = ang
                                                initTwoW = curW
                                                initTwoH = curH
                                                initTwoRot = curRotDeg
                                                prevTwoDist = dist
                                                prevTwoAng = ang
                                                prevMid = mid
                                                shapeSmartGuides = emptyList()
                                            } else {
                                                val dPan = mid - prevMid
                                                if (twoFingerMode == 1) {
                                                    val z = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                                    val factor = (dist / initTwoDist).coerceIn(0.10f, 5.0f)
                                                    curW = (initTwoW * factor).coerceIn(16f, docW * 2f)
                                                    curH = (initTwoH * factor).coerceIn(16f, docH * 2f)
                                                    val cRot = viewRef.getRotationRad()
                                                    val cR = cos(-cRot)
                                                    val sR = sin(-cRot)
                                                    curCx = (curCx + (dPan.x * cR - dPan.y * sR) / z).coerceIn(-docW * 0.2f, docW * 1.2f)
                                                    curCy = (curCy + (dPan.x * sR + dPan.y * cR) / z).coerceIn(-docH * 0.2f, docH * 1.2f)
                                                    var dAng = Math.toDegrees((ang - initTwoAng).toDouble()).toFloat()
                                                    if (dAng > 180f) dAng -= 360f
                                                    if (dAng < -180f) dAng += 360f
                                                    val (snapped, trig) = snapAngle90(initTwoRot + dAng, curRotDeg)
                                                    if (trig) shapeHaptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                    curRotDeg = snapped
                                                    commitShapeRect(curCx, curCy, curW, curH, curRotDeg)
                                                } else {
                                                    val step = (dist / prevTwoDist.coerceAtLeast(16f)).coerceIn(0.88f, 1.14f)
                                                    val dRot = ang - prevTwoAng
                                                    viewRef.applyExternalPinchPan(step, dPan.x, dPan.y, mid.x, mid.y, dRot)
                                                    s.cameraTick++
                                                }
                                                prevTwoDist = dist
                                                prevTwoAng = ang
                                                prevMid = mid
                                            }
                                            pressed.forEach { it.consume() }
                                        } else if (twoFingerMode != 0) {
                                            twoFingerMode = 0
                                            suppressUntilAllUp = true
                                            startInside = false
                                            grab = -1
                                            prevSingle = pressed[0].position
                                            pressed[0].consume()
                                        } else {
                                            if (suppressUntilAllUp) {
                                                pressed[0].consume()
                                                continue
                                            }
                                            val ch = pressed[0]
                                            val pan = ch.position - prevSingle
                                            prevSingle = ch.position
                                            totalSingleMove += pan.getDistance()

                                            if (pan != Offset.Zero) {
                                                if (startInside) {
                                                    if (totalSingleMove >= 2f) {
                                                        when (grab) {
                                                            in 0..7 -> {
                                                                val rx = ch.position.x - boxCx
                                                                val ry = ch.position.y - boxCy
                                                                val localXNow = rx * cosNeg - ry * sinNeg
                                                                val localYNow = rx * sinNeg + ry * cosNeg
                                                                val next = computeShapeHandleDrag(
                                                                    grab = grab,
                                                                    localXNow = localXNow,
                                                                    localYNow = localYNow,
                                                                    localX0 = localX0,
                                                                    localY0 = localY0,
                                                                    initCx = initCx,
                                                                    initCy = initCy,
                                                                    initW = initW,
                                                                    initH = initH,
                                                                    initRotDeg = initRotDeg,
                                                                    docW = docW,
                                                                    docH = docH,
                                                                    zoom = viewRef.getCurrentZoom(),
                                                                    keepAspect = s.customShapeKeepAspect
                                                                )
                                                                curCx = next.cx
                                                                curCy = next.cy
                                                                curW = next.w
                                                                curH = next.h
                                                                shapeSmartGuides = emptyList()
                                                                commitShapeRect(curCx, curCy, curW, curH, curRotDeg)
                                                            }
                                                            8 -> {
                                                                // Top Rotation Arm: smooth 360° + ±4° magnetic snap at 0°/±90°/180° + haptic
                                                                val curAng = atan2((ch.position.y - boxCy).toDouble(), (ch.position.x - boxCx).toDouble()).toFloat()
                                                                var dAng = Math.toDegrees((curAng - initAng).toDouble()).toFloat()
                                                                if (dAng > 180f) dAng -= 360f
                                                                if (dAng < -180f) dAng += 360f
                                                                val (snapped, trig) = snapAngle90(initRotDeg + dAng, curRotDeg)
                                                                if (trig) shapeHaptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                                curRotDeg = snapped
                                                                shapeSmartGuides = emptyList()
                                                                commitShapeRect(curCx, curCy, curW, curH, curRotDeg)
                                                            }
                                                            else -> {
                                                                // Body Drag: canvas-rotation-aware delta + Smart Guides
                                                                val z = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                                                val rotRad = viewRef.getRotationRad()
                                                                val cR = cos(-rotRad)
                                                                val sR = sin(-rotRad)
                                                                rawDx += (pan.x * cR - pan.y * sR) / z
                                                                rawDy += (pan.x * sR + pan.y * cR) / z
                                                                val snap = computeDirectSmartSnap(
                                                                    active = initBoundsEntry,
                                                                    rawDx = rawDx,
                                                                    rawDy = rawDy,
                                                                    docW = docW,
                                                                    docH = docH,
                                                                    others = curOtherBounds,
                                                                    zoom = z,
                                                                    isPureMove = false
                                                                )
                                                                if ((snap.snappedX && !wasSnapX) || (snap.snappedY && !wasSnapY)) {
                                                                    shapeHaptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                                }
                                                                var nextCx = (initCx + snap.dx).coerceIn(-docW * 0.2f, docW * 1.2f)
                                                                var nextCy = (initCy + snap.dy).coerceIn(-docH * 0.2f, docH * 1.2f)
                                                                val extraGuides = ArrayList<SmartGuideLine>(snap.guides)
                                                                val edgeSnapX = docW * 0.015f
                                                                val edgeSnapY = docH * 0.015f
                                                                var edgeSnappedX = snap.snappedX
                                                                var edgeSnappedY = snap.snappedY
                                                                val leftEdge = nextCx - curW * 0.5f
                                                                val rightEdge = nextCx + curW * 0.5f
                                                                val topEdge = nextCy - curH * 0.5f
                                                                val bottomEdge = nextCy + curH * 0.5f
                                                                if (!edgeSnappedX && abs(leftEdge) <= edgeSnapX) {
                                                                    nextCx = curW * 0.5f
                                                                    edgeSnappedX = true
                                                                    extraGuides.add(SmartGuideLine(isVertical = true, docCoord = 0f, isCanvasCenter = false))
                                                                } else if (!edgeSnappedX && abs(rightEdge - docW) <= edgeSnapX) {
                                                                    nextCx = docW - curW * 0.5f
                                                                    edgeSnappedX = true
                                                                    extraGuides.add(SmartGuideLine(isVertical = true, docCoord = docW, isCanvasCenter = false))
                                                                }
                                                                if (!edgeSnappedY && abs(topEdge) <= edgeSnapY) {
                                                                    nextCy = curH * 0.5f
                                                                    edgeSnappedY = true
                                                                    extraGuides.add(SmartGuideLine(isVertical = false, docCoord = 0f, isCanvasCenter = false))
                                                                } else if (!edgeSnappedY && abs(bottomEdge - docH) <= edgeSnapY) {
                                                                    nextCy = docH - curH * 0.5f
                                                                    edgeSnappedY = true
                                                                    extraGuides.add(SmartGuideLine(isVertical = false, docCoord = docH, isCanvasCenter = false))
                                                                }
                                                                if ((edgeSnappedX && !wasSnapX) || (edgeSnappedY && !wasSnapY)) {
                                                                    shapeHaptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                                }
                                                                wasSnapX = edgeSnappedX
                                                                wasSnapY = edgeSnappedY
                                                                shapeSmartGuides = extraGuides
                                                                curCx = nextCx
                                                                curCy = nextCy
                                                                commitShapeRect(curCx, curCy, curW, curH, curRotDeg)
                                                            }
                                                        }
                                                    }
                                                    ch.consume()
                                                } else if (totalSingleMove >= 6f) {
                                                    viewRef.applyExternalPinchPan(1f, pan.x, pan.y)
                                                    s.cameraTick++
                                                    ch.consume()
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            )
    ) {
        val camT = s.cameraTick
        if (camT < 0) return@Canvas
        if (s.shapeKind == "line") {
            val (sx0, sy0) = viewRef.docToScreen(docW * s.shapeX0Norm, docH * s.shapeY0Norm)
            val (sx1, sy1) = viewRef.docToScreen(docW * s.shapeX1Norm, docH * s.shapeY1Norm)
            drawLine(Color(0xCC4F9CFF), Offset(sx0, sy0), Offset(sx1, sy1), strokeWidth = 2.5f)
            listOf(Offset(sx0, sy0), Offset(sx1, sy1)).forEach { pt ->
                drawCircle(Color.White, radius = 10f, center = pt)
                drawCircle(Color(0xFF4F9CFF), radius = 6f, center = pt)
            }
        } else {
            val dash = PathEffect.dashPathEffect(floatArrayOf(10f, 6f), 0f)
            for (g in shapeSmartGuides) {
                val guideColor = if (g.isCanvasCenter) Color(0xFFFF3B9A) else Color(0xFF22D3EE)
                if (g.isVertical) {
                    val (gx0, gy0) = viewRef.docToScreen(g.docCoord, 0f)
                    val (gx1, gy1) = viewRef.docToScreen(g.docCoord, docH)
                    drawLine(
                        color = guideColor,
                        start = Offset(gx0, gy0),
                        end = Offset(gx1, gy1),
                        strokeWidth = 2.2f,
                        pathEffect = if (g.isCanvasCenter) null else dash
                    )
                } else {
                    val (gx0, gy0) = viewRef.docToScreen(0f, g.docCoord)
                    val (gx1, gy1) = viewRef.docToScreen(docW, g.docCoord)
                    drawLine(
                        color = guideColor,
                        start = Offset(gx0, gy0),
                        end = Offset(gx1, gy1),
                        strokeWidth = 2.2f,
                        pathEffect = if (g.isCanvasCenter) null else dash
                    )
                }
            }

            val cx = (s.shapeX0Norm + s.shapeX1Norm) * 0.5f * docW
            val cy = (s.shapeY0Norm + s.shapeY1Norm) * 0.5f * docH
            val halfW = (abs(s.shapeX1Norm - s.shapeX0Norm) * docW * 0.5f).coerceAtLeast(8f)
            val halfH = (abs(s.shapeY1Norm - s.shapeY0Norm) * docH * 0.5f).coerceAtLeast(8f)
            val rotRad = Math.toRadians(s.shapeRotDeg.toDouble())
            val cR = cos(rotRad).toFloat()
            val sR = sin(rotRad).toFloat()

            fun docCornerScreen(lx: Float, ly: Float): Offset {
                val rx = lx * cR - ly * sR
                val ry = lx * sR + ly * cR
                val (sx, sy) = viewRef.docToScreen(cx + rx, cy + ry)
                return Offset(sx, sy)
            }

            val p0 = docCornerScreen(-halfW, -halfH)
            val p1 = docCornerScreen(halfW, -halfH)
            val p2 = docCornerScreen(halfW, halfH)
            val p3 = docCornerScreen(-halfW, halfH)
            val pTop = Offset((p0.x + p1.x) * 0.5f, (p0.y + p1.y) * 0.5f)
            val pRight = Offset((p1.x + p2.x) * 0.5f, (p1.y + p2.y) * 0.5f)
            val pBottom = Offset((p2.x + p3.x) * 0.5f, (p2.y + p3.y) * 0.5f)
            val pLeft = Offset((p3.x + p0.x) * 0.5f, (p3.y + p0.y) * 0.5f)
            val upVec = Offset(p0.x - p3.x, p0.y - p3.y)
            val upLen = hypot(upVec.x.toDouble(), upVec.y.toDouble()).toFloat().coerceAtLeast(1f)
            val pRot = Offset(pTop.x + (upVec.x / upLen) * rotArmPx, pTop.y + (upVec.y / upLen) * rotArmPx)

            val accent = StudioDesignTokens.Accent
            val turquoiseStretch = Color(0xFF14B8A6)
            if (s.shapeKind == "roundedRect" && s.shapeCornerRadius > 1f) {
                val (scx, scy) = viewRef.docToScreen(cx, cy)
                val screenW = hypot((p1.x - p0.x).toDouble(), (p1.y - p0.y).toDouble()).toFloat().coerceAtLeast(1f)
                val screenH = hypot((p3.x - p0.x).toDouble(), (p3.y - p0.y).toDouble()).toFloat().coerceAtLeast(1f)
                val screenScalePx = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                val cornerPx = (s.shapeCornerRadius * screenScalePx).coerceIn(0f, min(screenW, screenH) * 0.5f)
                val totalRotDeg = s.shapeRotDeg + Math.toDegrees(viewRef.getRotationRad().toDouble()).toFloat()
                withTransform({
                    translate(left = scx, top = scy)
                    rotate(degrees = totalRotDeg, pivot = Offset.Zero)
                }) {
                    drawRoundRect(
                        color = Color(0x88E8A85A),
                        topLeft = Offset(-screenW * 0.5f, -screenH * 0.5f),
                        size = Size(screenW, screenH),
                        cornerRadius = CornerRadius(cornerPx, cornerPx),
                        style = Stroke(width = 1.5f)
                    )
                }
            }

            val corners = listOf(p0, p1, p2, p3)
            for (i in 0..3) {
                val a = corners[i]
                val bPt = corners[(i + 1) % 4]
                drawLine(color = Color(0x88000000), start = a, end = bPt, strokeWidth = 3.5f)
                drawLine(color = accent, start = a, end = bPt, strokeWidth = 1.8f)
            }

            // Rotation arm + top round handle (grab = 8)
            drawLine(color = Color(0x88000000), start = pTop, end = pRot, strokeWidth = 3.2f)
            drawLine(color = accent, start = pTop, end = pRot, strokeWidth = 1.8f)
            drawCircle(color = Color.White, radius = 10f, center = pRot)
            drawCircle(color = accent, radius = 10f, center = pRot, style = Stroke(width = 2.5f))
            drawCircle(color = accent, radius = 3.5f, center = pRot)

            // 4 Amber Corner Handles (0..3)
            for (c in corners) {
                drawCircle(color = Color.White, radius = 9f, center = c)
                drawCircle(color = accent, radius = 9f, center = c, style = Stroke(width = 2.5f))
            }

            // 4 Turquoise Edge Midpoint Handles (4..7)
            for (m in listOf(pTop, pRight, pBottom, pLeft)) {
                drawCircle(color = turquoiseStretch, radius = 8f, center = m)
                drawCircle(color = Color.White, radius = 8f, center = m, style = Stroke(width = 2f))
            }
        }
    }

    if (s.shapeKind != "line") {
        val wPct = (abs(s.shapeX1Norm - s.shapeX0Norm) * 100f).roundToInt()
        val hPct = (abs(s.shapeY1Norm - s.shapeY0Norm) * 100f).roundToInt()
        val rotInt = normalizeDeg(s.shapeRotDeg).roundToInt()
        val hudText = if (isShape1to1Now) {
            "1:1 · $wPct% · ${rotInt}°"
        } else {
            "$wPct%×$hPct% · ${rotInt}°"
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
                color = if (isShape1to1Now) Color(0xE6143326) else Color(0xE6141822),
                border = BorderStroke(
                    1.dp,
                    if (isShape1to1Now) Color(0xFF10B981) else StudioDesignTokens.Accent
                ),
                modifier = Modifier
                    .heightIn(min = 36.dp)
                    .widthIn(max = 188.dp)
            ) {
                Box(
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                    contentAlignment = Alignment.CenterStart
                ) {
                    Text(
                        text = hudText,
                        color = if (isShape1to1Now) Color(0xFF6EE7B7) else Color.White,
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
}

private data class ShapeHandleDragResult(
    val cx: Float,
    val cy: Float,
    val w: Float,
    val h: Float
)

private fun computeShapeHandleDrag(
    grab: Int,
    localXNow: Float,
    localYNow: Float,
    localX0: Float,
    localY0: Float,
    initCx: Float,
    initCy: Float,
    initW: Float,
    initH: Float,
    initRotDeg: Float,
    docW: Float,
    docH: Float,
    zoom: Float,
    keepAspect: Boolean
): ShapeHandleDragResult {
    val z = zoom.coerceAtLeast(0.05f)
    val aspect = (initW / initH.coerceAtLeast(1f)).coerceIn(0.05f, 20f)
    val rotRad = Math.toRadians(initRotDeg.toDouble()).toFloat()
    val cosR = cos(rotRad)
    val sinR = sin(rotRad)
    return when (grab) {
        5, 7 -> {
            val sign = if (grab == 5) 1f else -1f
            val deltaDocX = sign * (localXNow - localX0) / z
            val newW = (initW + deltaDocX).coerceIn(16f, docW * 2f)
            val shiftX = sign * (newW - initW) * 0.5f
            ShapeHandleDragResult(initCx + shiftX * cosR, initCy + shiftX * sinR, newW, initH)
        }
        4, 6 -> {
            val sign = if (grab == 6) 1f else -1f
            val deltaDocY = sign * (localYNow - localY0) / z
            val newH = (initH + deltaDocY).coerceIn(16f, docH * 2f)
            val shiftY = sign * (newH - initH) * 0.5f
            ShapeHandleDragResult(initCx - shiftY * sinR, initCy + shiftY * cosR, initW, newH)
        }
        else -> {
            val signX = if (grab == 1 || grab == 2) 1f else -1f
            val signY = if (grab == 2 || grab == 3) 1f else -1f
            val dDocX = signX * (localXNow - localX0) / z
            val dDocY = signY * (localYNow - localY0) / z
            if (keepAspect) {
                val diag = hypot(initW.toDouble(), initH.toDouble()).toFloat().coerceAtLeast(1f)
                val proj = dDocX * (initW / diag) + dDocY * (initH / diag)
                val scale = ((diag + proj).coerceAtLeast(16f)) / diag
                var newW = (initW * scale).coerceIn(16f, docW * 2f)
                val newH = (newW / aspect).coerceIn(16f, docH * 2f)
                newW = (newH * aspect).coerceIn(16f, docW * 2f)
                val shiftX = signX * (newW - initW) * 0.5f
                val shiftY = signY * (newH - initH) * 0.5f
                ShapeHandleDragResult(
                    initCx + shiftX * cosR - shiftY * sinR,
                    initCy + shiftX * sinR + shiftY * cosR,
                    newW,
                    newH
                )
            } else {
                val newW = (initW + dDocX).coerceIn(16f, docW * 2f)
                val newH = (initH + dDocY).coerceIn(16f, docH * 2f)
                val shiftX = signX * (newW - initW) * 0.5f
                val shiftY = signY * (newH - initH) * 0.5f
                ShapeHandleDragResult(
                    initCx + shiftX * cosR - shiftY * sinR,
                    initCy + shiftX * sinR + shiftY * cosR,
                    newW,
                    newH
                )
            }
        }
    }
}
