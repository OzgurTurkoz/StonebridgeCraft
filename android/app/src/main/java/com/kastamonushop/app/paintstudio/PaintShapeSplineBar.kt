package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.CompactSliderRow
import com.kastamonushop.app.StudioDesignTokens
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyPaintSplinePro
import kotlin.math.roundToInt

private val SHAPE_TYPES = listOf(
    "line" to "Çizgi",
    "arrow" to "Ok",
    "rect" to "Kare/Dikd.",
    "rounded_rect" to "Yuvarlak K.",
    "ellipse" to "Elips",
    "polygon" to "Çokgen",
    "star" to "Yıldız"
)

@Composable
internal fun PaintShapeSplineBar(
    vm: EditorViewModel,
    activeTool: ActiveTool,
    p4: PaintPhase4State
) {
    val view = LocalView.current
    if (activeTool == ActiveTool.SHAPE_DRAW) {
        Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                SHAPE_TYPES.forEach { (kind, label) ->
                    PaintCtxChip(label, p4.shapeKind == kind) {
                        PaintMotionTokens.performSnapHaptic(view)
                        p4.shapeKind = kind
                    }
                }
            }
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                PaintCtxChip("Kontur", p4.shapeStrokeEnabled) { p4.shapeStrokeEnabled = !p4.shapeStrokeEnabled }
                PaintCtxChip("Dolgu", p4.shapeFillEnabled) { p4.shapeFillEnabled = !p4.shapeFillEnabled }
                PaintCtxChip("Aktif Fırça Ucu", p4.shapeUseActiveBrush) { p4.shapeUseActiveBrush = !p4.shapeUseActiveBrush }
                if (p4.shapeKind == "polygon" || p4.shapeKind == "star") {
                    PaintCtxChip("Köşe: ${p4.shapeSides}", false) {
                        p4.shapeSides = if (p4.shapeSides >= 12) 3 else p4.shapeSides + 1
                    }
                }
            }
            if (p4.shapeKind == "star") {
                CompactSliderRow(
                    label = "İç Oran",
                    valueText = "${(p4.shapeInnerRatio * 100f).roundToInt()}%",
                    value = p4.shapeInnerRatio * 100f,
                    range = 20f..80f,
                    defaultValue = 45f
                ) { p4.shapeInnerRatio = it / 100f }
            }
        }
    } else if (activeTool == ActiveTool.SPLINE_CURVE) {
        val count = p4.splinePoints.size
        Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "Nokta: $count",
                    color = StudioDesignTokens.TextSecondary,
                    fontSize = 10.5.sp
                )
                PaintCtxChip("Kapalı", p4.splineClosed) { p4.splineClosed = !p4.splineClosed }
                PaintCtxChip("Geri Al", false) {
                    if (p4.splinePoints.isNotEmpty()) {
                        p4.splinePoints = p4.splinePoints.dropLast(1)
                    }
                }
                PaintCtxChip("Fırçayla Çiz", count >= 2) {
                    if (count >= 2) {
                        PaintMotionTokens.performConfirmHaptic(view)
                        vm.applyPaintSplinePro(p4.splinePoints, p4.splineClosed, fillEnabled = false, strokeEnabled = true)
                        p4.splinePoints = emptyList()
                    }
                }
                PaintCtxChip("İçi Doldur", count >= 3) {
                    if (count >= 3) {
                        PaintMotionTokens.performConfirmHaptic(view)
                        vm.applyPaintSplinePro(p4.splinePoints, closed = true, fillEnabled = true, strokeEnabled = false)
                        p4.splinePoints = emptyList()
                    }
                }
                PaintCtxChip("İptal", false) { p4.splinePoints = emptyList() }
            }
        }
    }
}
