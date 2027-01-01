package com.kastamonushop.app.paintstudio

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.displayCutoutPadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.FullscreenExit
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.StudioDesignTokens
import com.kastamonushop.app.StudioSessionState
import com.kastamonushop.app.StudioV2Colors
import com.kastamonushop.app.rememberStudioLayoutInfo
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel

@Composable
internal fun BoxScope.PaintStudioHost(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    initialTab: Int,
    callbacks: PaintStudioCallbacks
) {
    val layout = rememberStudioLayoutInfo()
    val p4 = s.paintPhase4
    var lastPaintTool by remember { mutableStateOf(ActiveTool.BRUSH) }
    var showBrushSheet by remember { mutableStateOf(false) }
    var showStrokeFeelSheet by remember { mutableStateOf(false) }

    LaunchedEffect(state.activeTool) {
        if (state.activeTool != ActiveTool.ERASER &&
            state.activeTool != ActiveTool.PAINT_ERASER &&
            state.activeTool != ActiveTool.NONE
        ) {
            lastPaintTool = state.activeTool
        }
    }

    LaunchedEffect(state.colorHex) {
        val hex = state.colorHex.uppercase()
        val alreadyExists = s.paintRecentColors.any { it.equals(hex, ignoreCase = true) }
        if (hex.startsWith("#") && !alreadyExists) {
            s.paintRecentColors = (s.paintRecentColors.take(7) + hex).take(8)
        }
    }

    LaunchedEffect(s.isActivelyStroking) {
        if (s.isActivelyStroking) {
            s.showToolPopover = false
            showBrushSheet = false
            showStrokeFeelSheet = false
        }
    }

    if (s.paintFullScreenUiHidden) {
        PaintRestoreStudioPill(
            onRestore = { s.paintFullScreenUiHidden = false },
            modifier = Modifier.align(Alignment.TopEnd).statusBarsPadding().padding(top = 10.dp, end = 10.dp)
        )
        return
    }

    val hudAlpha by animateFloatAsState(
        targetValue = if (s.isActivelyStroking) 0.18f else 1f,
        animationSpec = tween(durationMillis = 120),
        label = "paint_hud_alpha"
    )

    PaintStudioV466HostEffects(vm = vm, state = state, s = s)

    PaintTopBar(
        vm = vm, state = state, s = s, lastPaintTool = lastPaintTool,
        showToolGrid = s.showToolPopover, showBrushSheet = showBrushSheet,
        onToggleToolGrid = { showBrushSheet = false; s.showToolPopover = !s.showToolPopover },
        onToggleBrushSheet = { s.showToolPopover = false; showBrushSheet = !showBrushSheet },
        onOpenColorWheel = callbacks.onOpenColorWheel, onClose = callbacks.onClose,
        modifier = Modifier
            .align(Alignment.TopCenter)
            .then(if (layout.isLandscape) Modifier.displayCutoutPadding() else Modifier)
            .statusBarsPadding()
            .padding(horizontal = 8.dp, vertical = 6.dp)
            .alpha(hudAlpha)
    )

    PaintQuickAssistsBar(
        vm = vm, state = state, s = s,
        modifier = Modifier
            .align(Alignment.TopEnd)
            .then(if (layout.isLandscape) Modifier.displayCutoutPadding() else Modifier)
            .statusBarsPadding()
            .padding(top = 58.dp, end = 8.dp)
            .alpha(hudAlpha)
    )

    PaintSideRail(
        vm = vm, state = state, s = s,
        modifier = Modifier
            .align(if (s.paintRailOnRight) Alignment.CenterEnd else Alignment.CenterStart)
            .then(if (layout.isLandscape) Modifier.displayCutoutPadding() else Modifier)
            .padding(horizontal = 6.dp)
            .alpha(hudAlpha)
    )

    PaintContextPill(
        vm = vm, state = state, s = s, onOpenColorWheel = callbacks.onOpenColorWheel,
        onOpenStrokeFeel = { s.showToolPopover = false; showBrushSheet = false; showStrokeFeelSheet = !showStrokeFeelSheet },
        modifier = Modifier
            .align(Alignment.BottomCenter)
            .navigationBarsPadding()
            .padding(horizontal = 10.dp, vertical = 8.dp)
            .alpha(hudAlpha)
    )

    if (s.showToolPopover) {
        PaintToolGridSheet(
            vm = vm, state = state, initialTab = initialTab, callbacks = callbacks,
            onDismiss = { s.showToolPopover = false },
            modifier = Modifier.align(Alignment.TopCenter).statusBarsPadding().padding(top = 96.dp, start = 10.dp, end = 10.dp)
        )
    }

    if (showBrushSheet) {
        PaintBrushLibrarySheet(
            vm = vm, state = state, onOpenBrushPro = callbacks.onOpenBrushPro,
            onDismiss = { showBrushSheet = false },
            modifier = Modifier.align(Alignment.TopCenter).statusBarsPadding().padding(top = 96.dp, start = 10.dp, end = 10.dp)
        )
    }

    if (showStrokeFeelSheet) {
        PaintStrokeFeelSheet(
            vm = vm,
            showTelemetryHud = p4.showTelemetryHud,
            onToggleTelemetryHud = { p4.showTelemetryHud = it },
            onDismiss = { showStrokeFeelSheet = false },
            modifier = Modifier.align(Alignment.BottomCenter).navigationBarsPadding().padding(bottom = 86.dp, start = 10.dp, end = 10.dp)
        )
    }
}

@Composable
private fun PaintRestoreStudioPill(onRestore: () -> Unit, modifier: Modifier = Modifier) {
    Surface(
        modifier = modifier.clickable(onClick = onRestore),
        shape = RoundedCornerShape(14.dp),
        color = StudioV2Colors.GlassBar,
        border = BorderStroke(1.dp, StudioDesignTokens.AccentBorder),
        tonalElevation = 8.dp
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Icon(Icons.Default.FullscreenExit, contentDescription = "Arayüzü Göster", tint = StudioDesignTokens.Accent, modifier = Modifier.size(16.dp))
            Text(" Stüdyo", color = StudioDesignTokens.TextPrimary, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
        }
    }
}
