package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Redo
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.Brush
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.CleaningServices
import androidx.compose.material.icons.filled.Flip
import androidx.compose.material.icons.filled.Fullscreen
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.Layers
import androidx.compose.material.icons.filled.Straighten
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.StudioDesignTokens
import com.kastamonushop.app.StudioSessionState
import com.kastamonushop.app.StudioV2Colors
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applySymmetryPro
import com.kastamonushop.app.viewmodel.redo
import com.kastamonushop.app.viewmodel.setLayerLock
import com.kastamonushop.app.viewmodel.toggleRuler
import com.kastamonushop.app.viewmodel.undo

@Composable
internal fun PaintTopBar(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    lastPaintTool: ActiveTool,
    showToolGrid: Boolean,
    showBrushSheet: Boolean,
    onToggleToolGrid: () -> Unit,
    onToggleBrushSheet: () -> Unit,
    onOpenColorWheel: () -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier
) {
    val activeLayer = remember(state.layers) { state.layers.firstOrNull { it.isActive } }
    val alphaLocked = activeLayer?.lockTransparency == true
    val (toolIcon, toolLabel) = paintActiveToolMeta(state.activeTool)
    val isEraser = state.activeTool == ActiveTool.ERASER || state.activeTool == ActiveTool.PAINT_ERASER
    val activeColor = remember(state.colorHex) { parseHexColorSafe(state.colorHex) }

    Surface(
        modifier = modifier.fillMaxWidth().height(46.dp),
        shape = RoundedCornerShape(16.dp),
        color = StudioV2Colors.GlassBar,
        border = BorderStroke(1.dp, StudioV2Colors.GlassBorder),
        tonalElevation = 8.dp
    ) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                PaintTopIconBtn(Icons.AutoMirrored.Filled.ArrowBack, "Çık", false) { onClose() }
                PaintToolPickerIconBtn(toolIcon, toolLabel, showToolGrid) { onToggleToolGrid() }
                PaintTopIconBtn(Icons.Default.Brush, "Fırçalar", showBrushSheet) { onToggleBrushSheet() }
                PaintTopIconBtn(Icons.Default.CleaningServices, "Silgi", isEraser) {
                    vm.setTool(if (isEraser) lastPaintTool else ActiveTool.ERASER)
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                PaintTopIconBtn(Icons.AutoMirrored.Filled.Undo, "Geri Al", false, enabled = state.docInfo?.canUndo == true) {
                    vm.undo()
                }
                PaintTopIconBtn(Icons.AutoMirrored.Filled.Redo, "İleri Al", false, enabled = state.docInfo?.canRedo == true) {
                    vm.redo()
                }
                PaintLayersIconBtn(active = s.showLayers, alphaLocked = alphaLocked) {
                    s.showLayers = !s.showLayers
                }
                Box(
                    modifier = Modifier
                        .padding(start = 2.dp, end = 2.dp)
                        .size(28.dp)
                        .clip(CircleShape)
                        .border(1.5.dp, Color(0xCC0A0B0F), CircleShape)
                        .padding(1.5.dp)
                        .clip(CircleShape)
                        .background(activeColor)
                        .border(1.5.dp, StudioDesignTokens.TextPrimary, CircleShape)
                        .clickable { onOpenColorWheel() }
                )
            }
        }
    }
}

@Composable
internal fun PaintQuickAssistsBar(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    showLooksSheet: Boolean = false,
    showArtworkReadySheet: Boolean = false,
    onToggleLooksSheet: () -> Unit = {},
    onToggleArtworkReady: () -> Unit = {},
    modifier: Modifier = Modifier
) {
    val activeLayer = remember(state.layers) { state.layers.firstOrNull { it.isActive } }
    val alphaLocked = activeLayer?.lockTransparency == true
    val symOrder = remember { listOf("off", "vertical", "horizontal", "dual", "radial") }

    Surface(
        modifier = modifier.height(32.dp),
        shape = RoundedCornerShape(12.dp),
        color = StudioV2Colors.GlassBar,
        border = BorderStroke(1.dp, StudioV2Colors.GlassBorder),
        tonalElevation = 6.dp
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(2.dp)
        ) {
            Box(
                modifier = Modifier
                    .size(28.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(if (alphaLocked) StudioDesignTokens.AccentSoft else Color.Transparent)
                    .clickable {
                        val layer = activeLayer ?: return@clickable
                        vm.setLayerLock(layer.id, "transparency", !layer.lockTransparency)
                    },
                contentAlignment = Alignment.Center
            ) {
                Text(
                    text = "α",
                    style = MaterialTheme.typography.labelLarge,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Bold,
                    color = if (alphaLocked) StudioDesignTokens.Accent else StudioDesignTokens.TextSecondary
                )
            }
            PaintAssistIconBtn(Icons.Default.Flip, "Simetri", s.symMode != "off") {
                val idx = symOrder.indexOf(s.symMode).coerceAtLeast(0)
                val next = symOrder[(idx + 1) % symOrder.size]
                s.symMode = next
                val docW = state.docInfo?.width?.toFloat() ?: 1080f
                val docH = state.docInfo?.height?.toFloat() ?: 1080f
                vm.applySymmetryPro(next, s.symCenterXNorm * docW, s.symCenterYNorm * docH, s.symRotationDeg, s.symSegments)
            }
            PaintAssistIconBtn(Icons.Default.Straighten, "Cetvel", state.rulerEnabled) {
                vm.toggleRuler()
            }
            PaintAssistIconBtn(Icons.Default.AutoAwesome, "Görünümler & Reçete", showLooksSheet, onToggleLooksSheet)
            PaintAssistIconBtn(Icons.Default.CheckCircle, "Eserin Hazır", showArtworkReadySheet, onToggleArtworkReady)
            PaintAssistIconBtn(Icons.Default.Fullscreen, "Tam Ekran", false) {
                s.paintFullScreenUiHidden = true
            }
        }
    }
}

@Composable
private fun PaintTopIconBtn(
    icon: ImageVector,
    label: String,
    active: Boolean,
    enabled: Boolean = true,
    onClick: () -> Unit
) {
    val tint = when {
        !enabled -> StudioDesignTokens.TextMuted.copy(alpha = 0.38f)
        active -> StudioDesignTokens.Accent
        else -> StudioDesignTokens.TextPrimary
    }
    Box(
        modifier = Modifier
            .size(34.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(if (active) StudioDesignTokens.AccentSoft else Color.Transparent)
            .clickable(enabled = enabled, onClick = onClick),
        contentAlignment = Alignment.Center
    ) {
        Icon(icon, contentDescription = label, tint = tint, modifier = Modifier.size(19.dp))
    }
}

@Composable
private fun PaintToolPickerIconBtn(
    icon: ImageVector,
    label: String,
    active: Boolean,
    onClick: () -> Unit
) {
    Row(
        modifier = Modifier
            .height(34.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(if (active) StudioDesignTokens.AccentSoft else StudioDesignTokens.Surface2)
            .border(1.dp, if (active) StudioDesignTokens.AccentBorder else StudioDesignTokens.HairlineBorder, RoundedCornerShape(10.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 6.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Icon(
            icon,
            contentDescription = label,
            tint = if (active) StudioDesignTokens.Accent else StudioDesignTokens.TextPrimary,
            modifier = Modifier.size(17.dp)
        )
        Icon(
            Icons.Default.KeyboardArrowDown,
            contentDescription = null,
            tint = if (active) StudioDesignTokens.Accent else StudioDesignTokens.TextMuted,
            modifier = Modifier.size(13.dp)
        )
    }
}

@Composable
private fun PaintLayersIconBtn(active: Boolean, alphaLocked: Boolean, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .size(34.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(if (active) StudioDesignTokens.AccentSoft else Color.Transparent)
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center
    ) {
        Icon(
            Icons.Default.Layers,
            contentDescription = "Katmanlar",
            tint = if (active) StudioDesignTokens.Accent else StudioDesignTokens.TextPrimary,
            modifier = Modifier.size(19.dp)
        )
        if (alphaLocked) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(top = 5.dp, end = 5.dp)
                    .size(6.dp)
                    .clip(CircleShape)
                    .background(StudioDesignTokens.Accent)
            )
        }
    }
}

@Composable
private fun PaintAssistIconBtn(icon: ImageVector, label: String, active: Boolean, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .size(28.dp)
            .clip(RoundedCornerShape(8.dp))
            .background(if (active) StudioDesignTokens.AccentSoft else Color.Transparent)
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center
    ) {
        Icon(
            icon,
            contentDescription = label,
            tint = if (active) StudioDesignTokens.Accent else StudioDesignTokens.TextSecondary,
            modifier = Modifier.size(16.dp)
        )
    }
}
