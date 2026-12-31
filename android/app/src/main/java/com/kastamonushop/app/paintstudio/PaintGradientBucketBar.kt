package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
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
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.listPatternsAsync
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

private val FALLBACK_PATTERNS = listOf(
    "Dots" to "Nokta",
    "Stripes" to "Çizgi",
    "Checkerboard" to "Kare",
    "Noise" to "Doku"
)

@Composable
internal fun PaintGradientBucketBar(
    vm: EditorViewModel,
    activeTool: ActiveTool,
    state: EditorUiState,
    s: StudioSessionState,
    p4: PaintPhase4State
) {
    if (activeTool == ActiveTool.GRADIENT_DRAW) {
        PaintGradientControls(p4 = p4)
    } else if (activeTool == ActiveTool.BUCKET) {
        PaintBucketControls(vm = vm, state = state, s = s, p4 = p4)
    }
}

@Composable
private fun PaintGradientControls(p4: PaintPhase4State) {
    val view = LocalView.current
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
}

@Composable
private fun PaintBucketControls(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    p4: PaintPhase4State
) {
    var sliderIdx by remember { mutableIntStateOf(-1) }
    LaunchedEffect(sliderIdx) {
        if (sliderIdx == 4 && s.patList.isEmpty()) {
            vm.listPatternsAsync { items ->
                s.patList = items
                if (s.patSelectedId.isBlank() && items.isNotEmpty()) {
                    s.patSelectedId = items.first().first
                }
            }
        }
    }
    val patternOptions = if (s.patList.isNotEmpty()) s.patList else FALLBACK_PATTERNS
    val refLabel = if (p4.bucketReferenceAllLayers) {
        "Ref: Tümü"
    } else {
        val layerName = state.layers.firstOrNull { it.id.toString() == p4.bucketReferenceLayerId }?.name
        if (layerName != null) "Ref: $layerName" else "Ref: Aktif"
    }
    val activePatName = patternOptions.firstOrNull { it.first == s.patSelectedId || it.second == s.patSelectedId }?.second
        ?: s.patSelectedId.ifBlank { "Desen" }
    val patternChipLabel = if (p4.bucketUsePattern) "Desen: $activePatName" else "Düz Renk"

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
            PaintCtxChip(refLabel, sliderIdx == 3 || !p4.bucketReferenceAllLayers) {
                sliderIdx = if (sliderIdx == 3) -1 else 3
            }
            PaintCtxChip(patternChipLabel, sliderIdx == 4 || p4.bucketUsePattern) {
                sliderIdx = if (sliderIdx == 4) -1 else 4
                if (sliderIdx == 4 && s.patSelectedId.isBlank() && patternOptions.isNotEmpty()) {
                    s.patSelectedId = patternOptions.first().first
                }
            }
        }
        when (sliderIdx) {
            0 -> CompactSliderRow("Tolerans", "${s.bucketTolerance.roundToInt()}", s.bucketTolerance, 0f..255f, 32f) { s.bucketTolerance = it }
            1 -> CompactSliderRow("Boşluk Kapatma", "${p4.bucketGapClosingPx} px", p4.bucketGapClosingPx.toFloat(), 0f..8f, 2f) { p4.bucketGapClosingPx = it.roundToInt() }
            2 -> CompactSliderRow("Anti-Boşluk Genişlet", "+${p4.bucketExpandPx} px", p4.bucketExpandPx.toFloat(), 0f..4f, 1f) { p4.bucketExpandPx = it.roundToInt() }
            3 -> Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                PaintCtxChip("Tüm Katmanlar", p4.bucketReferenceAllLayers) {
                    p4.bucketReferenceAllLayers = true
                    p4.bucketReferenceLayerId = null
                }
                state.layers.forEach { layer ->
                    val idStr = layer.id.toString()
                    val selected = !p4.bucketReferenceAllLayers && p4.bucketReferenceLayerId == idStr
                    PaintCtxChip(layer.name.ifBlank { "Katman $idStr" }, selected) {
                        p4.bucketReferenceAllLayers = false
                        p4.bucketReferenceLayerId = idStr
                    }
                }
            }
            4 -> Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                PaintCtxChip("Düz Renk", !p4.bucketUsePattern) {
                    p4.bucketUsePattern = false
                }
                patternOptions.forEach { (id, name) ->
                    val selected = p4.bucketUsePattern && (s.patSelectedId == id || s.patSelectedId == name)
                    PaintCtxChip(name, selected) {
                        s.patSelectedId = id
                        p4.bucketUsePattern = true
                    }
                }
            }
        }
    }
}
