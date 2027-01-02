package com.kastamonushop.app.paintstudio

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import com.kastamonushop.app.StudioSessionState
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyLassoFillPro
import com.kastamonushop.app.viewmodel.applyPaintGradientQuick
import com.kastamonushop.app.viewmodel.applyPaintShapePro
import com.kastamonushop.app.viewmodel.applyReferenceFloodFillPro
import com.kastamonushop.app.ui.canvas.PredictedCursorPoint
import com.kastamonushop.app.ui.canvas.StylusHoverState
import uniffi.kastamonushop_ffi.StrokeSample
import kotlin.math.roundToInt

internal class PaintPhase4State {
    var shapeKind by mutableStateOf("rect")
    var shapeFillEnabled by mutableStateOf(false)
    var shapeStrokeEnabled by mutableStateOf(true)
    var shapeUseActiveBrush by mutableStateOf(false)
    var shapeStrokeWidthPx by mutableFloatStateOf(4f)
    var shapeSides by mutableIntStateOf(5)
    var shapeInnerRatio by mutableFloatStateOf(0.45f)

    var splinePoints by mutableStateOf<List<Pair<Float, Float>>>(emptyList())
    var splineClosed by mutableStateOf(false)

    var gradientStyle by mutableStateOf("linear")
    var gradientEndHex by mutableStateOf("#FFFFFF")

    var bucketGapClosingPx by mutableIntStateOf(2)
    var bucketExpandPx by mutableIntStateOf(1)
    var bucketReferenceAllLayers by mutableStateOf(true)
    var bucketReferenceLayerId by mutableStateOf<String?>(null)
    var bucketUsePattern by mutableStateOf(false)

    var showTelemetryHud by mutableStateOf(false)
    var stylusHover by mutableStateOf<StylusHoverState?>(null)
    var predictedCursor by mutableStateOf<PredictedCursorPoint?>(null)
    var hasPendingWal by mutableStateOf(false)
    var walInitialized by mutableStateOf(false)
    var lastInputLatencyMs by mutableFloatStateOf(0f)

    // Phase 5 (v4.6.7)
    var perspectiveMode by mutableStateOf("off")
    var perspectiveAssist by mutableStateOf(false)
    var vp1 by mutableStateOf(0.50f to 0.42f)
    var vp2 by mutableStateOf(0.15f to 0.42f)
    var vp3 by mutableStateOf(0.50f to 0.90f)
    var impastoEnabled by mutableStateOf(false)
    var impastoDepth by mutableFloatStateOf(0.35f)
    var liveStrokeLayerEnabled by mutableStateOf(false)
    var timelapseEnabled by mutableStateOf(false)
    var timelapseInitialized by mutableStateOf(false)
    var beforeArtworkBitmap by mutableStateOf<ImageBitmap?>(null)
}

internal fun isPaintPhase4DragTool(tool: ActiveTool): Boolean {
    return tool == ActiveTool.SHAPE_DRAW ||
        tool == ActiveTool.GRADIENT_DRAW ||
        tool == ActiveTool.LASSO_FILL
}

internal fun handlePaintPhase4RetouchCommit(
    tool: ActiveTool,
    samples: List<StrokeSample>,
    vm: EditorViewModel,
    s: StudioSessionState
): Boolean {
    val p4 = s.paintPhase4
    return when (tool) {
        ActiveTool.SHAPE_DRAW -> {
            if (samples.size >= 2) {
                val a = samples.first()
                val b = samples.last()
                vm.applyPaintShapePro(
                    kind = p4.shapeKind,
                    x0 = a.x,
                    y0 = a.y,
                    x1 = b.x,
                    y1 = b.y,
                    sides = p4.shapeSides,
                    innerRatio = p4.shapeInnerRatio,
                    fillEnabled = p4.shapeFillEnabled,
                    strokeEnabled = p4.shapeStrokeEnabled,
                    useActiveBrushStroke = p4.shapeUseActiveBrush,
                    strokeWidthPx = p4.shapeStrokeWidthPx
                )
            }
            true
        }
        ActiveTool.GRADIENT_DRAW -> {
            if (samples.size >= 2) {
                val a = samples.first()
                val b = samples.last()
                vm.applyPaintGradientQuick(
                    x0 = a.x,
                    y0 = a.y,
                    x1 = b.x,
                    y1 = b.y,
                    style = p4.gradientStyle,
                    endHex = p4.gradientEndHex
                )
            }
            true
        }
        ActiveTool.LASSO_FILL -> {
            vm.applyLassoFillPro(samples)
            true
        }
        else -> false
    }
}

internal fun handlePaintPhase4Tap(
    tool: ActiveTool,
    dx: Int,
    dy: Int,
    vm: EditorViewModel,
    s: StudioSessionState
): Boolean {
    val p4 = s.paintPhase4
    return when (tool) {
        ActiveTool.SPLINE_CURVE -> {
            p4.splinePoints = p4.splinePoints + (dx.toFloat() to dy.toFloat())
            true
        }
        ActiveTool.BUCKET -> {
            val pat = if (p4.bucketUsePattern && s.patSelectedId.isNotBlank()) s.patSelectedId else null
            val refId = if (p4.bucketReferenceAllLayers) null else p4.bucketReferenceLayerId
            vm.applyReferenceFloodFillPro(
                x = dx,
                y = dy,
                tolerance = s.bucketTolerance.roundToInt(),
                gapClosingPx = p4.bucketGapClosingPx,
                expandPx = p4.bucketExpandPx,
                referenceLayerId = refId,
                patternName = pat
            )
            true
        }
        else -> false
    }
}
