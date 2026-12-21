package com.kastamonushop.app

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyAdjustmentOnce
import com.kastamonushop.app.viewmodel.clearHistogram
import com.kastamonushop.app.viewmodel.loadActiveLayerBoundsAsync
import com.kastamonushop.app.viewmodel.refreshHistogram
import com.kastamonushop.app.viewmodel.resetProxyPreview
import com.kastamonushop.app.viewmodel.updateProxyAdjustment
import uniffi.kastamonushop_ffi.LayerSummary

@Composable
internal fun CurvesProBottomPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    ctx: BottomPanelHostContext
) {
    val density = LocalDensity.current
    val layout = rememberStudioLayoutInfo()
    val topInsetPx = with(density) { if (layout.isLandscape) 56.dp.toPx() else 68.dp.toPx() }
    val bottomInsetPx = if (layout.isLandscape) {
        with(density) { 16.dp.toPx() }
    } else if (s.measuredBottomBarPx > 10f) {
        s.measuredBottomBarPx + with(density) { 42.dp.toPx() }
    } else {
        with(density) { 150.dp.toPx() }
    }
    var focusedLayerId by remember { mutableStateOf<ULong?>(null) }
    val activeLayer = state.layers.firstOrNull { it.isActive }
    fun exitCurveFocus(targetPanel: BottomPanel = BottomPanel.CURVES_LIVE) {
        focusedLayerId = null
        if (s.curveFocusActiveLayer || s.curveFocusBounds != null) {
            s.curveFocusActiveLayer = false
            s.curveFocusBounds = null
            ctx.actions.onFitToSafeArea(s.pendingQuarterTurns, targetPanel)
        }
    }
    LaunchedEffect(state.effectTargetAllLayers, activeLayer?.id) {
        val focusOpen = s.curveFocusActiveLayer || s.curveFocusBounds != null
        val layerChanged = focusedLayerId != null && activeLayer?.id != focusedLayerId
        if (focusOpen && (state.effectTargetAllLayers || layerChanged)) {
            exitCurveFocus(BottomPanel.CURVES_LIVE)
        }
    }
    val activeNodes = s.activeCurveNodes()
    val canDeleteNode = s.curveSelectedNodeIdx in 1 until (activeNodes.size - 1) && activeNodes.size > 2
    Column(
        modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        BottomEditorHeader(
            title = "Eğriler Pro (Curves)",
            subtitle = when (s.curveEyedropperMode) {
                1 -> "Siyah nokta için fotoğrafta en koyu alana dokun"
                2 -> "Gri denge için fotoğrafta nötr alana dokun"
                3 -> "Beyaz nokta için fotoğrafta en parlak alana dokun"
                else -> "Noktaları sürükle veya boşluğa dokunarak yeni nokta ekle"
            },
            applyLabel = "Uygula",
            onClose = {
                s.requestCloseActivePanelAction?.invoke() ?: run {
                    val hadFocus = s.curveFocusActiveLayer || s.curveFocusBounds != null
                    focusedLayerId = null
                    s.curveFocusActiveLayer = false
                    s.curveFocusBounds = null
                    s.curveOverlayExpanded = false
                    s.curveEyedropperMode = 0
                    vm.clearHistogram()
                    ctx.actions.onClearAdjustGpuPreviewOnly()
                    vm.endProxyPreview()
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                    if (hadFocus) ctx.actions.onFitToSafeArea(s.pendingQuarterTurns, BottomPanel.DOCK)
                }
            },
            onApply = {
                val hadFocus = s.curveFocusActiveLayer || s.curveFocusBounds != null
                focusedLayerId = null
                s.curveEyedropperMode = 0
                vm.applyAdjustmentOnce("curves", s.buildCurvesProJson(), "Eğriler")
                s.resetAllCurves()
                if (hadFocus) ctx.actions.onFitToSafeArea(s.pendingQuarterTurns, BottomPanel.CURVES_LIVE)
                s.curveUndoStack = emptyList()
                s.curveRedoStack = emptyList()
                s.curveOverlayExpanded = true
                vm.beginProxyPreview()
                vm.refreshHistogram(force = true)
            }
        )
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf("RGB", "Kırmızı", "Yeşil", "Mavi").forEachIndexed { idx, lbl ->
                ProPill(
                    selected = s.curveChannelIdx == idx,
                    minHeight = 44.dp,
                    onClick = {
                        s.curveChannelIdx = idx
                        s.curveSelectedNodeIdx = -1
                    },
                    label = { Text(lbl, fontSize = 11.5.sp) },
                    modifier = Modifier.weight(1f).heightIn(min = 44.dp)
                )
            }
        }
        CurvesProActionsRow(
            vm = vm,
            state = state,
            s = s,
            ctx = ctx,
            activeLayer = activeLayer,
            canDeleteNode = canDeleteNode,
            activeNodes = activeNodes,
            onToggleFocus = {
                val layer = activeLayer ?: return@CurvesProActionsRow
                if (s.curveFocusActiveLayer) {
                    exitCurveFocus(BottomPanel.CURVES_LIVE)
                } else {
                    val targetLayerId = layer.id
                    val applyBounds: (FloatArray?) -> Unit = { arr ->
                        if (arr != null && arr.size == 4 && (arr[2] - arr[0]) >= 8f && (arr[3] - arr[1]) >= 8f) {
                            focusedLayerId = targetLayerId
                            s.curveFocusBounds = floatArrayOf(arr[0], arr[1], arr[2], arr[3])
                            s.curveFocusActiveLayer = true
                            s.canvasViewRef?.fitToDocRect(arr[0], arr[1], arr[2], arr[3], topInsetPx, bottomInsetPx, s.measuredLeftRailPx, s.measuredRightPanelPx)
                            s.cameraTick++
                        } else {
                            vm.showActionHud("Seçili katmanda odaklanacak içerik yok")
                        }
                    }
                    val cached = state.allLayerBounds.firstOrNull { it.layerId == targetLayerId }
                    if (cached != null) {
                        applyBounds(floatArrayOf(cached.x0.toFloat(), cached.y0.toFloat(), cached.x1.toFloat(), cached.y1.toFloat()))
                    } else {
                        vm.loadActiveLayerBoundsAsync { arr ->
                            val live = vm.uiState.value
                            if (s.activePanel != BottomPanel.CURVES_LIVE || live.effectTargetAllLayers || live.layers.firstOrNull { it.isActive }?.id != targetLayerId) {
                                return@loadActiveLayerBoundsAsync
                            }
                            applyBounds(arr)
                        }
                    }
                }
            }
        )
    }
}

@Composable
private fun CurvesProActionsRow(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    ctx: BottomPanelHostContext,
    activeLayer: LayerSummary?,
    canDeleteNode: Boolean,
    activeNodes: List<Pair<Float, Float>>,
    onToggleFocus: () -> Unit
) {
    val pillMod = Modifier.heightIn(min = 44.dp)
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        if (!state.effectTargetAllLayers && activeLayer != null) {
            ProPill(
                selected = s.curveFocusActiveLayer,
                minHeight = 44.dp,
                modifier = pillMod,
                onClick = onToggleFocus,
                label = { Text(if (s.curveFocusActiveLayer) "Detaylı Eğriler ✓" else "Detaylı Eğriler", fontSize = 11.sp) }
            )
        }
        if (canDeleteNode) {
            ProPill(
                selected = false,
                minHeight = 44.dp,
                modifier = pillMod,
                onClick = {
                    s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                    s.curveRedoStack = emptyList()
                    val updated = activeNodes.toMutableList().apply { removeAt(s.curveSelectedNodeIdx) }
                    s.setActiveCurveNodes(updated)
                    s.curveSelectedNodeIdx = -1
                    if (s.isCurvesIdentity()) vm.resetProxyPreview() else vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                    vm.refreshHistogram()
                },
                label = { Text("Nokta Sil", fontSize = 11.sp, color = Color(0xFFFF8A8A)) }
            )
        }
        listOf(1 to "Siyah Damla", 2 to "Gri Damla", 3 to "Beyaz Damla").forEach { (mode, lbl) ->
            ProPill(
                selected = s.curveEyedropperMode == mode,
                minHeight = 44.dp,
                modifier = pillMod,
                onClick = { s.curveEyedropperMode = if (s.curveEyedropperMode == mode) 0 else mode },
                label = { Text(lbl, fontSize = 10.5.sp) }
            )
        }
        listOf(
            "S-Kontrast" to listOf(0f to 0f, 0.25f to 0.18f, 0.50f to 0.50f, 0.75f to 0.82f, 1f to 1f),
            "Mat Film" to listOf(0f to 0.08f, 0.25f to 0.28f, 0.50f to 0.52f, 0.75f to 0.78f, 1f to 0.94f),
            "Aydınlık" to listOf(0f to 0f, 0.25f to 0.34f, 0.50f to 0.62f, 0.75f to 0.85f, 1f to 1f)
        ).forEach { (lbl, pts) ->
            ProPill(
                selected = false,
                minHeight = 44.dp,
                modifier = pillMod,
                onClick = {
                    s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                    s.curveRedoStack = emptyList()
                    s.curveRgbNodes = pts
                    s.curveChannelIdx = 0
                    vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                    vm.refreshHistogram()
                },
                label = { Text(lbl, fontSize = 11.sp) }
            )
        }
        ProPill(
            selected = false,
            minHeight = 44.dp,
            modifier = pillMod,
            onClick = {
                s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                s.curveRedoStack = emptyList()
                s.resetActiveCurveChannel()
                s.curveOverlayExpanded = true
                if (s.isCurvesIdentity()) vm.resetProxyPreview() else vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                vm.refreshHistogram(force = true)
            },
            label = { Text("Kanal Sıfırla", fontSize = 11.sp, color = Color(0xFFFFB74D)) }
        )
        ProPill(
            selected = false,
            minHeight = 44.dp,
            modifier = pillMod,
            onClick = {
                s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                s.curveRedoStack = emptyList()
                val hadFocus = s.curveFocusActiveLayer || s.curveFocusBounds != null
                s.resetAllCurves()
                if (hadFocus) ctx.actions.onFitToSafeArea(s.pendingQuarterTurns, BottomPanel.CURVES_LIVE)
                s.curveOverlayExpanded = true
                vm.resetProxyPreview()
                vm.refreshHistogram(force = true)
            },
            label = { Text("Tümü Sıfırla", fontSize = 11.sp, color = Color(0xFFFF8A8A)) }
        )
    }
}
