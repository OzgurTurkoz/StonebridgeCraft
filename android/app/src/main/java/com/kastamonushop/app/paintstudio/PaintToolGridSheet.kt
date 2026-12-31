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
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.WaterDrop
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.StudioDesignTokens
import com.kastamonushop.app.StudioV2Colors
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.mixerBrushCleanPro
import com.kastamonushop.app.viewmodel.mixerBrushLoadColorPro
import com.kastamonushop.app.viewmodel.mixerBrushLoadFromCanvasPro
import com.kastamonushop.app.viewmodel.mixerBrushTogglePro

@Composable
internal fun PaintToolGridSheet(
    vm: EditorViewModel,
    state: EditorUiState,
    initialTab: Int,
    callbacks: PaintStudioCallbacks,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier
) {
    var tab by remember(initialTab) { mutableIntStateOf(initialTab.coerceIn(0, 2)) }
    val tabs = remember { listOf("Çiz (${paintDrawTools.size})", "Rötuş (${paintRetouchTools.size})", "Karıştır (5)") }

    Surface(
        modifier = modifier.fillMaxWidth().heightIn(max = 360.dp),
        shape = RoundedCornerShape(18.dp),
        color = StudioV2Colors.GlassSheet,
        border = BorderStroke(1.dp, StudioV2Colors.GlassBorder),
        tonalElevation = 12.dp
    ) {
        Column(
            modifier = Modifier.padding(10.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                tabs.forEachIndexed { idx, title ->
                    PaintCtxChip(title, tab == idx) { tab = idx }
                }
                Spacer(modifier = Modifier.weight(1f))
                IconButton(onClick = onDismiss, modifier = Modifier.size(32.dp)) {
                    Icon(Icons.Default.Close, contentDescription = "Kapat", tint = StudioDesignTokens.TextSecondary, modifier = Modifier.size(16.dp))
                }
            }
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                when (tab) {
                    0 -> {
                        PaintToolGridBody(paintDrawTools, state.activeTool) {
                            vm.setTool(it)
                            onDismiss()
                        }
                        PaintDrawProShortcuts(callbacks, onDismiss)
                    }
                    1 -> {
                        PaintToolGridBody(paintRetouchTools, state.activeTool) {
                            vm.setTool(it)
                            onDismiss()
                        }
                        PaintRetouchProShortcuts(callbacks, onDismiss)
                    }
                    else -> PaintMixerSheetSection(vm, state, onDismiss)
                }
            }
        }
    }
}

@Composable
private fun PaintToolGridBody(
    tools: List<PaintToolItem>,
    activeTool: ActiveTool,
    onPick: (ActiveTool) -> Unit
) {
    val rows = remember(tools) { tools.chunked(4) }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        rows.forEach { rowItems ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                rowItems.forEach { item ->
                    val selected = activeTool == item.tool
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(12.dp))
                            .background(if (selected) StudioDesignTokens.AccentSoft else StudioDesignTokens.Surface2)
                            .border(
                                1.dp,
                                if (selected) StudioDesignTokens.AccentBorder else StudioDesignTokens.HairlineBorder,
                                RoundedCornerShape(12.dp)
                            )
                            .clickable { onPick(item.tool) }
                            .padding(vertical = 8.dp, horizontal = 4.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        Icon(
                            item.icon,
                            contentDescription = item.label,
                            tint = if (selected) StudioDesignTokens.Accent else StudioDesignTokens.TextPrimary,
                            modifier = Modifier.size(19.dp)
                        )
                        Text(
                            text = item.label,
                            fontSize = 10.sp,
                            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                            color = if (selected) StudioDesignTokens.Accent else StudioDesignTokens.TextSecondary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            textAlign = TextAlign.Center
                        )
                    }
                }
                repeat(4 - rowItems.size) {
                    Spacer(modifier = Modifier.weight(1f))
                }
            }
        }
    }
}

@Composable
private fun PaintDrawProShortcuts(callbacks: PaintStudioCallbacks, onDismiss: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        PaintCtxChip("Simetri Pro", false) { onDismiss(); callbacks.onOpenSymmetryPro() }
        PaintCtxChip("Degrade", false) { onDismiss(); callbacks.onOpenGradientEdit() }
        PaintCtxChip("Desen Pro", false) { onDismiss(); callbacks.onOpenPatternPro() }
        PaintCtxChip("Kalem/Yol", false) { onDismiss(); callbacks.onOpenPenPath() }
        PaintCtxChip("Vektör Düğüm", false) { onDismiss(); callbacks.onOpenVectorNodes() }
    }
}

@Composable
private fun PaintRetouchProShortcuts(callbacks: PaintStudioCallbacks, onDismiss: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        PaintCtxChip("Sıvılaştır", false) { onDismiss(); callbacks.onOpenLiquify() }
        PaintCtxChip("Yüz/Portre", false) { onDismiss(); callbacks.onOpenFacePortrait() }
        PaintCtxChip("Akıllı Dolgu", false) { onDismiss(); callbacks.onOpenContentAwareFill() }
        PaintCtxChip("Akıllı Taşı", false) { onDismiss(); callbacks.onOpenContentAwareMove() }
        PaintCtxChip("Kukla Çarpıt", false) { onDismiss(); callbacks.onOpenPuppetWarp() }
    }
}

@Composable
private fun PaintMixerSheetSection(
    vm: EditorViewModel,
    state: EditorUiState,
    onDismiss: () -> Unit
) {
    var autoLoad by remember { mutableStateOf(true) }
    var autoClean by remember { mutableStateOf(false) }
    var sampleAll by remember { mutableStateOf(false) }
    val mixerActive = state.activeTool == ActiveTool.MIXER_BRUSH

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(12.dp))
                .background(if (mixerActive) StudioDesignTokens.AccentSoft else StudioDesignTokens.Surface2)
                .border(
                    1.dp,
                    if (mixerActive) StudioDesignTokens.AccentBorder else StudioDesignTokens.HairlineBorder,
                    RoundedCornerShape(12.dp)
                )
                .clickable {
                    vm.setTool(ActiveTool.MIXER_BRUSH)
                    onDismiss()
                }
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Icon(Icons.Default.WaterDrop, contentDescription = null, tint = StudioDesignTokens.Accent, modifier = Modifier.size(18.dp))
            Text("Karıştırıcı Fırça (Mixer Brush)", color = StudioDesignTokens.TextPrimary, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        }
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            PaintCtxChip("Renk Yükle", false) { vm.mixerBrushLoadColorPro(state.colorHex) }
            PaintCtxChip("Tuvalden Örnekle", false) {
                val cx = (state.docInfo?.width?.toFloat() ?: 512f) * 0.5f
                val cy = (state.docInfo?.height?.toFloat() ?: 512f) * 0.5f
                vm.mixerBrushLoadFromCanvasPro(cx, cy, sampleAll)
            }
            PaintCtxChip("Fırçayı Temizle", false) { vm.mixerBrushCleanPro() }
        }
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            PaintCtxChip("Oto Yükle", autoLoad) { vm.mixerBrushTogglePro("autoLoad", !autoLoad) { autoLoad = it } }
            PaintCtxChip("Oto Temizle", autoClean) { vm.mixerBrushTogglePro("autoClean", !autoClean) { autoClean = it } }
            PaintCtxChip("Tüm Katmanlar", sampleAll) { vm.mixerBrushTogglePro("sampleAllLayers", !sampleAll) { sampleAll = it } }
        }
    }
}
