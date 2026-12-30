package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.CompactSliderRow
import com.kastamonushop.app.StudioDesignTokens
import com.kastamonushop.app.StudioSessionState
import com.kastamonushop.app.StudioV2Colors
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.requestPickCloneSource
import com.kastamonushop.app.viewmodel.startPickHealingSource
import com.kastamonushop.app.viewmodel.updateBrush
import com.kastamonushop.app.viewmodel.updateColorReplaceParams
import com.kastamonushop.app.viewmodel.updateMixerParams
import com.kastamonushop.app.viewmodel.updateRedEyeParams
import com.kastamonushop.app.viewmodel.updateRemoveToolSettings
import com.kastamonushop.app.viewmodel.updateV183ToolSettings
import kotlin.math.roundToInt

@Composable
internal fun PaintContextPill(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    modifier: Modifier = Modifier
) {
    var selectedParam by remember(state.activeTool) { mutableIntStateOf(0) }

    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(16.dp),
        color = StudioV2Colors.GlassBar,
        border = BorderStroke(1.dp, StudioV2Colors.GlassBorder),
        tonalElevation = 6.dp
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
            verticalArrangement = Arrangement.spacedBy(5.dp)
        ) {
            PaintRecentColorStrip(
                recentColors = s.paintRecentColors,
                activeHex = state.colorHex,
                onPickHex = { hex -> vm.updateBrush(colorHex = hex) }
            )
            PaintToolSpecificControls(
                vm = vm,
                state = state,
                s = s,
                selectedParam = selectedParam,
                onSelectParam = { selectedParam = it }
            )
        }
    }
}

@Composable
private fun PaintRecentColorStrip(
    recentColors: List<String>,
    activeHex: String,
    onPickHex: (String) -> Unit
) {
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(7.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        recentColors.take(8).forEach { hex ->
            val col = remember(hex) { parseHexColorSafe(hex, Color.White) }
            val selected = hex.equals(activeHex, ignoreCase = true)
            Box(
                modifier = Modifier
                    .size(22.dp)
                    .clip(CircleShape)
                    .background(col)
                    .border(
                        width = if (selected) 2.dp else 1.dp,
                        color = if (selected) StudioDesignTokens.Accent else StudioDesignTokens.HairlineBorder,
                        shape = CircleShape
                    )
                    .clickable { onPickHex(hex) }
            )
        }
    }
}

@Composable
private fun PaintToolSpecificControls(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    selectedParam: Int,
    onSelectParam: (Int) -> Unit
) {
    when (state.activeTool) {
        ActiveTool.BRUSH, ActiveTool.ERASER, ActiveTool.PAINT_ERASER -> {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                PaintCtxChip("Sertlik ${(state.brushHardness * 100f).roundToInt()}%", selectedParam == 0) {
                    onSelectParam(0)
                }
                PaintCtxChip("Akış ${(state.brushFlow * 100f).roundToInt()}%", selectedParam == 1) {
                    onSelectParam(1)
                }
            }
            if (selectedParam == 0) {
                CompactSliderRow("Sertlik", "${(state.brushHardness * 100f).roundToInt()}%", state.brushHardness * 100f, 0f..100f, 80f) {
                    vm.updateBrush(hardness = it / 100f)
                }
            } else {
                CompactSliderRow("Akış", "${(state.brushFlow * 100f).roundToInt()}%", state.brushFlow * 100f, 1f..100f, 100f) {
                    vm.updateBrush(flow = it / 100f)
                }
            }
        }
        ActiveTool.MIXER_BRUSH -> {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                PaintCtxChip("Islak ${state.mixerWet.roundToInt()}%", selectedParam == 0) { onSelectParam(0) }
                PaintCtxChip("Yük ${state.mixerLoad.roundToInt()}%", selectedParam == 1) { onSelectParam(1) }
                PaintCtxChip("Karışım ${state.mixerMix.roundToInt()}%", selectedParam == 2) { onSelectParam(2) }
                PaintCtxChip("Akış ${state.mixerFlow.roundToInt()}%", selectedParam == 3) { onSelectParam(3) }
            }
            when (selectedParam) {
                0 -> CompactSliderRow("Islaklık", "${state.mixerWet.roundToInt()}%", state.mixerWet, 0f..100f, 55f) { vm.updateMixerParams(wet = it) }
                1 -> CompactSliderRow("Yük", "${state.mixerLoad.roundToInt()}%", state.mixerLoad, 0f..100f, 50f) { vm.updateMixerParams(load = it) }
                2 -> CompactSliderRow("Karışım", "${state.mixerMix.roundToInt()}%", state.mixerMix, 0f..100f, 50f) { vm.updateMixerParams(mix = it) }
                else -> CompactSliderRow("Akış", "${state.mixerFlow.roundToInt()}%", state.mixerFlow, 1f..100f, 100f) { vm.updateMixerParams(flow = it) }
            }
        }
        ActiveTool.CLONE_STAMP, ActiveTool.HEALING_BRUSH -> {
            PaintCtxChip(
                label = if (state.pickingCloneSource) "Kaynak Seçiliyor — Tuvale Dokun" else "Kaynak Noktası Seç",
                active = state.pickingCloneSource
            ) {
                if (state.activeTool == ActiveTool.CLONE_STAMP) vm.requestPickCloneSource() else vm.startPickHealingSource()
            }
        }
        ActiveTool.BUCKET -> {
            CompactSliderRow("Tolerans", "${s.bucketTolerance.roundToInt()}", s.bucketTolerance, 1f..200f, 32f) {
                s.bucketTolerance = it
            }
        }
        ActiveTool.MAGIC_ERASER -> {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                PaintCtxChip("Bitişik", state.magicEraserContiguous) { vm.updateV183ToolSettings(magicContiguous = !state.magicEraserContiguous) }
                PaintCtxChip("Tüm Katmanlar", state.magicEraserSampleAll) { vm.updateV183ToolSettings(magicSampleAll = !state.magicEraserSampleAll) }
            }
            CompactSliderRow("Tolerans", "${state.magicEraserTolerance.roundToInt()}", state.magicEraserTolerance, 0f..255f, 32f) {
                vm.updateV183ToolSettings(magicTol = it)
            }
        }
        ActiveTool.BG_ERASER -> {
            Row(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                PaintCtxChip("Bitişik", state.bgEraserLimits == "contiguous") { vm.updateV183ToolSettings(bgLimits = "contiguous") }
                PaintCtxChip("Serbest", state.bgEraserLimits == "discontiguous") { vm.updateV183ToolSettings(bgLimits = "discontiguous") }
                PaintCtxChip("Kenar", state.bgEraserLimits == "findEdges") { vm.updateV183ToolSettings(bgLimits = "findEdges") }
                PaintCtxChip("Ön Rengi Koru", state.bgEraserProtectFg) { vm.updateV183ToolSettings(bgProtectFg = !state.bgEraserProtectFg) }
            }
            CompactSliderRow("Tolerans", "${state.bgEraserTolerance.roundToInt()}", state.bgEraserTolerance, 1f..100f, 50f) {
                vm.updateV183ToolSettings(bgTol = it)
            }
        }
        ActiveTool.COLOR_REPLACE -> {
            CompactSliderRow("Tolerans", "${state.colorReplaceTolerance.roundToInt()}", state.colorReplaceTolerance, 1f..100f, 32f) {
                vm.updateColorReplaceParams(tolerance = it)
            }
        }
        ActiveTool.REMOVE_TOOL -> {
            PaintCtxChip("Yeni Katmanda Kaldır", state.removeNewLayer) {
                vm.updateRemoveToolSettings(newLayer = !state.removeNewLayer)
            }
        }
        ActiveTool.RED_EYE -> {
            CompactSliderRow("Göz Bebeği", "${state.redEyePupilSize.roundToInt()}%", state.redEyePupilSize, 1f..100f, 50f) {
                vm.updateRedEyeParams(pupilSize = it)
            }
        }
        ActiveTool.ADJUST_BRUSH -> {
            Row(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                PaintCtxChip("Ekle (+)", !state.adjBrushSubtract) { vm.updateV183ToolSettings(adjSubtract = false) }
                PaintCtxChip("Sil (-)", state.adjBrushSubtract) { vm.updateV183ToolSettings(adjSubtract = true) }
            }
        }
        else -> Unit
    }
}

@Composable
internal fun PaintCtxChip(label: String, active: Boolean, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(10.dp))
            .background(if (active) StudioDesignTokens.AccentSoft else StudioDesignTokens.Surface2)
            .border(
                1.dp,
                if (active) StudioDesignTokens.AccentBorder else StudioDesignTokens.HairlineBorder,
                RoundedCornerShape(10.dp)
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 5.dp)
    ) {
        Text(
            text = label,
            fontSize = 10.5.sp,
            fontWeight = FontWeight.SemiBold,
            color = if (active) StudioDesignTokens.Accent else StudioDesignTokens.TextPrimary,
            maxLines = 1
        )
    }
}
