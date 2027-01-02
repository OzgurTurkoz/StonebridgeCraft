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
    var showLooksSheet by remember { mutableStateOf(false) }
    var showArtworkReadySheet by remember { mutableStateOf(false) }

    fun closeAllSheets() {
        s.showToolPopover = false
        showBrushSheet = false
        showStrokeFeelSheet = false
        showLooksSheet = false
        showArtworkReadySheet = false
    }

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
        if (hex.startsWith("#") && s.paintRecentColors.none { it.equals(hex, ignoreCase = true) }) {
            s.paintRecentColors = (s.paintRecentColors.take(7) + hex).take(8)
        }
    }

    LaunchedEffect(s.isActivelyStroking) {
        if (s.isActivelyStroking) closeAllSheets()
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
        onToggleToolGrid = { val next = !s.showToolPopover; closeAllSheets(); s.showToolPopover = next },
        onToggleBrushSheet = { val next = !showBrushSheet; closeAllSheets(); showBrushSheet = next },
        onOpenColorWheel = callbacks.onOpenColorWheel, onClose = callbacks.onClose,
        modifier = Modifier
            .align(Alignment.TopCenter)
            .then(if (layout.isLandscape) Modifier.displayCutoutPadding() else Modifier)
            .statusBarsPadding().padding(horizontal = 8.dp, vertical = 6.dp).alpha(hudAlpha)
    )

    PaintQuickAssistsBar(
        vm = vm, state = state, s = s,
        showLooksSheet = showLooksSheet,
        showArtworkReadySheet = showArtworkReadySheet,
        onToggleLooksSheet = { val next = !showLooksSheet; closeAllSheets(); showLooksSheet = next },
        onToggleArtworkReady = { val next = !showArtworkReadySheet; closeAllSheets(); showArtworkReadySheet = next },
        modifier = Modifier
            .align(Alignment.TopEnd)
            .then(if (layout.isLandscape) Modifier.displayCutoutPadding() else Modifier)
            .statusBarsPadding().padding(top = 58.dp, end = 8.dp).alpha(hudAlpha)
    )

    PaintSideRail(
        vm = vm, state = state, s = s,
        modifier = Modifier
            .align(if (s.paintRailOnRight) Alignment.CenterEnd else Alignment.CenterStart)
            .then(if (layout.isLandscape) Modifier.displayCutoutPadding() else Modifier)
            .padding(horizontal = 6.dp).alpha(hudAlpha)
    )

    PaintContextPill(
        vm = vm, state = state, s = s, onOpenColorWheel = callbacks.onOpenColorWheel,
        onOpenStrokeFeel = { val next = !showStrokeFeelSheet; closeAllSheets(); showStrokeFeelSheet = next },
        modifier = Modifier
            .align(Alignment.BottomCenter).navigationBarsPadding()
            .padding(horizontal = 10.dp, vertical = 8.dp).alpha(hudAlpha)
    )

    PaintStudioSheetsLayer(
        vm = vm, state = state, s = s, initialTab = initialTab, callbacks = callbacks,
        showBrushSheet = showBrushSheet, showStrokeFeelSheet = showStrokeFeelSheet,
        showLooksSheet = showLooksSheet, showArtworkReadySheet = showArtworkReadySheet,
        onDismissAll = { closeAllSheets() }
    )
}

@Composable
private fun BoxScope.PaintStudioSheetsLayer(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    initialTab: Int,
    callbacks: PaintStudioCallbacks,
    showBrushSheet: Boolean,
    showStrokeFeelSheet: Boolean,
    showLooksSheet: Boolean,
    showArtworkReadySheet: Boolean,
    onDismissAll: () -> Unit
) {
    val p4 = s.paintPhase4
    val topMod = Modifier.align(Alignment.TopCenter).statusBarsPadding().padding(top = 96.dp, start = 10.dp, end = 10.dp)
    if (s.showToolPopover) {
        PaintToolGridSheet(vm = vm, state = state, initialTab = initialTab, callbacks = callbacks, onDismiss = onDismissAll, modifier = topMod)
    }
    if (showBrushSheet) {
        PaintBrushLibrarySheet(vm = vm, state = state, onOpenBrushPro = callbacks.onOpenBrushPro, onDismiss = onDismissAll, modifier = topMod)
    }
    if (showLooksSheet) {
        PaintLooksAndRecipesSheet(vm = vm, state = state, onDismiss = onDismissAll, modifier = topMod)
    }
    if (showArtworkReadySheet) {
        PaintArtworkReadySheet(
            vm = vm,
            beforeBitmap = p4.beforeArtworkBitmap,
            timelapseEnabled = p4.timelapseEnabled,
            onToggleTimelapse = { p4.timelapseEnabled = it },
            onDismiss = onDismissAll,
            modifier = topMod
        )
    }
    if (showStrokeFeelSheet) {
        PaintStrokeFeelSheet(
            vm = vm, state = state, p4 = p4, onDismiss = onDismissAll,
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
        Row(modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Default.FullscreenExit, contentDescription = "Arayüzü Göster", tint = StudioDesignTokens.Accent, modifier = Modifier.size(16.dp))
            Text(" Stüdyo", color = StudioDesignTokens.TextPrimary, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
        }
    }
}
