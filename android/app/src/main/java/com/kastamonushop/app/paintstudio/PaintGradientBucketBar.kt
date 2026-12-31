package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.dp
import com.kastamonushop.app.CompactSliderRow
import com.kastamonushop.app.StudioSessionState
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import kotlin.math.roundToInt

private val GRADIENT_STYLES = listOf(
    "linear" to "Doğrusal",
    "radial" to "Radyal",
    "angle" to "Açısal",
    "diamond" to "Elmas"
)

private val GRADIENT_END_SWATCHES = listOf(
    "#FFFFFF" to "Beyaz",
    "#000000" to "Siyah",
    "#E8A85A" to "Amber",
    "#2563EB" to "Mavi"
)

@Composable
internal fun PaintGradientBucketBar(
    activeTool: ActiveTool,
    state: EditorUiState,
    s: StudioSessionState,
    p4: PaintPhase4State
) {
    val view = LocalView.current
    if (activeTool == ActiveTool.GRADIENT_DRAW) {
        Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                GRADIENT_STYLES.forEach { (key, lbl) ->
                    PaintCtxChip(lbl, p4.gradientStyle == key) {
                        PaintMotionTokens.performSnapHaptic(view)
                        p4.gradientStyle = key
                    }
                }
            }
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                GRADIENT_END_SWATCHES.forEach { (hex, lbl) ->
                    PaintCtxChip("Son: $lbl", p4.gradientEndHex.equals(hex, ignoreCase = true)) {
                        p4.gradientEndHex = hex
                    }
                }
            }
        }
    } else if (activeTool == ActiveTool.BUCKET) {
        var sliderIdx by remember { mutableIntStateOf(-1) }
        val refLabel = if (p4.bucketReferenceAllLayers) {
            "Ref: Tümü"
        } else {
            val layerName = state.layers.firstOrNull { it.id.toString() == p4.bucketReferenceLayerId }?.name
            if (layerName != null) "Ref: $layerName" else "Ref: Aktif"
        }
        Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                PaintCtxChip("Tolerans ${s.bucketTolerance.roundToInt()}", sliderIdx == 0) {
                    sliderIdx = if (sliderIdx == 0) -1 else 0
                }
                PaintCtxChip("Boşluk ${p4.bucketGapClosingPx}px", sliderIdx == 1) {
                    sliderIdx = if (sliderIdx == 1) -1 else 1
                }
                PaintCtxChip("Genişlet +${p4.bucketExpandPx}px", sliderIdx == 2) {
                    sliderIdx = if (sliderIdx == 2) -1 else 2
                }
                PaintCtxChip(refLabel, !p4.bucketReferenceAllLayers) {
                    if (p4.bucketReferenceAllLayers) {
                        p4.bucketReferenceAllLayers = false
                        p4.bucketReferenceLayerId = state.layers.firstOrNull { it.isActive }?.id?.toString()
                    } else {
                        p4.bucketReferenceAllLayers = true
                        p4.bucketReferenceLayerId = null
                    }
                }
                PaintCtxChip(
                    if (p4.bucketUsePattern) "Desen: Aktif" else "Düz Renk",
                    p4.bucketUsePattern
                ) {
                    p4.bucketUsePattern = !p4.bucketUsePattern
                }
            }
            when (sliderIdx) {
                0 -> CompactSliderRow("Tolerans", "${s.bucketTolerance.roundToInt()}", s.bucketTolerance, 0f..255f, 32f) { s.bucketTolerance = it }
                1 -> CompactSliderRow("Boşluk Kapatma", "${p4.bucketGapClosingPx} px", p4.bucketGapClosingPx.toFloat(), 0f..8f, 2f) { p4.bucketGapClosingPx = it.roundToInt() }
                2 -> CompactSliderRow("Anti-Boşluk Genişlet", "+${p4.bucketExpandPx} px", p4.bucketExpandPx.toFloat(), 0f..4f, 1f) { p4.bucketExpandPx = it.roundToInt() }
            }
        }
    }
}
