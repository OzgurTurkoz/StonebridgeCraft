package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Redo
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.Brush
import androidx.compose.material.icons.filled.CleaningServices
import androidx.compose.material.icons.filled.Flip
import androidx.compose.material.icons.filled.Fullscreen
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
    val symOrder = remember { listOf("off", "vertical", "horizontal", "dual", "radial") }

    Surface(
        modifier = modifier.fillMaxWidth().height(48.dp),
        shape = RoundedCornerShape(16.dp),
        color = StudioV2Colors.GlassBar,
        border = BorderStroke(1.dp, StudioV2Colors.GlassBorder),
        tonalElevation = 8.dp
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            PaintTopIconBtn(Icons.AutoMirrored.Filled.ArrowBack, "Çık", false) { onClose() }
            PaintTopChipBtn(toolIcon, toolLabel, showToolGrid) { onToggleToolGrid() }
            PaintTopIconBtn(Icons.Default.Brush, "Fırçalar", showBrushSheet) { onToggleBrushSheet() }
            PaintTopIconBtn(Icons.Default.CleaningServices, "Silgi", isEraser) {
                vm.setTool(if (isEraser) lastPaintTool else ActiveTool.ERASER)
            }
            PaintAlphaLockChip(locked = alphaLocked) {
                val layer = activeLayer ?: return@PaintAlphaLockChip
                vm.setLayerLock(layer.id, "transparency", !layer.lockTransparency)
            }
            PaintTopIconBtn(Icons.Default.Flip, "Simetri", s.symMode != "off") {
                val idx = symOrder.indexOf(s.symMode).coerceAtLeast(0)
                val next = symOrder[(idx + 1) % symOrder.size]
                s.symMode = next
                val docW = state.docInfo?.width?.toFloat() ?: 1080f
                val docH = state.docInfo?.height?.toFloat() ?: 1080f
                vm.applySymmetryPro(next, s.symCenterXNorm * docW, s.symCenterYNorm * docH, s.symRotationDeg, s.symSegments)
            }
            PaintTopIconBtn(Icons.Default.Straighten, "Cetvel", state.rulerEnabled) {
                vm.toggleRuler()
            }
            PaintTopIconBtn(Icons.AutoMirrored.Filled.Undo, "Geri Al", false, enabled = state.docInfo?.canUndo == true) {
                vm.undo()
            }
            PaintTopIconBtn(Icons.AutoMirrored.Filled.Redo, "İleri Al", false, enabled = state.docInfo?.canRedo == true) {
                vm.redo()
            }
            PaintTopIconBtn(Icons.Default.Layers, "Katmanlar", s.showLayers) {
                s.showLayers = !s.showLayers
            }
            Box(
                modifier = Modifier
                    .size(32.dp)
                    .clip(CircleShape)
                    .background(activeColor)
                    .border(2.dp, StudioDesignTokens.TextPrimary, CircleShape)
                    .clickable { onOpenColorWheel() }
            )
            Spacer(modifier = Modifier.width(2.dp))
            PaintTopIconBtn(Icons.Default.Fullscreen, "Tam Ekran", false) {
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
        !enabled -> StudioDesignTokens.TextMuted.copy(alpha = 0.4f)
        active -> StudioDesignTokens.Accent
        else -> StudioDesignTokens.TextPrimary
    }
    Box(
        modifier = Modifier
            .size(36.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(if (active) StudioDesignTokens.AccentSoft else Color.Transparent)
            .clickable(enabled = enabled, onClick = onClick),
        contentAlignment = Alignment.Center
    ) {
        Icon(icon, contentDescription = label, tint = tint, modifier = Modifier.size(19.dp))
    }
}

@Composable
private fun PaintTopChipBtn(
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
            .border(
                1.dp,
                if (active) StudioDesignTokens.AccentBorder else StudioDesignTokens.HairlineBorder,
                RoundedCornerShape(10.dp)
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp)
    ) {
        Icon(
            icon,
            contentDescription = label,
            tint = if (active) StudioDesignTokens.Accent else StudioDesignTokens.TextPrimary,
            modifier = Modifier.size(16.dp)
        )
        Text(
            text = label,
            color = if (active) StudioDesignTokens.Accent else StudioDesignTokens.TextPrimary,
            fontSize = 11.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1
        )
    }
}

@Composable
private fun PaintAlphaLockChip(locked: Boolean, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .size(34.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(if (locked) StudioDesignTokens.AccentSoft else Color.Transparent)
            .border(
                1.dp,
                if (locked) StudioDesignTokens.AccentBorder else Color.Transparent,
                RoundedCornerShape(10.dp)
            )
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center
    ) {
        Text(
            text = "α",
            style = MaterialTheme.typography.labelLarge,
            fontSize = 15.sp,
            fontWeight = FontWeight.Bold,
            color = if (locked) StudioDesignTokens.Accent else StudioDesignTokens.TextSecondary
        )
    }
}
