package com.kastamonushop.app

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.ui.canvas.VulkanCanvasView
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * Isolated host for v2.9.10 (1. Parça — Manuel Bükme, 4 Köşe Çarpıtma, Renkten Şeffaflığa,
 * Zemin Gölgesi / Işık Sarma ve Tuval Tutamaçlı Tilt-Shift / İris Bulanıklığı).
 */
@Composable
internal fun Parca11ExtendedPanelHost(
    panel: BottomPanel,
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState
) {
    val closeToDock: () -> Unit = {
        s.requestCloseActivePanelAction?.invoke() ?: run {
            vm.endProxyPreview()
            s.singleFingerPanMode = false
            s.activePanel = BottomPanel.DOCK
            s.activeWorkspaceV2 = s.lastWorkspaceV2
        }
    }
    val commitToDock: () -> Unit = {
        vm.endProxyPreview()
        s.singleFingerPanMode = false
        s.activePanel = BottomPanel.DOCK
        s.activeWorkspaceV2 = null
    }
    when (panel) {
        BottomPanel.MESH_WARP_PRO_EDIT -> MeshWarpProPanel(vm, state, s, closeToDock, commitToDock)
        BottomPanel.FREE_DISTORT_PRO_EDIT -> FreeDistortProPanel(vm, state, s, closeToDock, commitToDock)
        BottomPanel.COLOR_TO_ALPHA_PRO_EDIT -> ColorToAlphaProPanel(vm, s, closeToDock, commitToDock)
        BottomPanel.CAST_SHADOW_WRAP_PRO_EDIT -> CastShadowWrapProPanel(vm, state, s, closeToDock, commitToDock)
        BottomPanel.TILT_IRIS_PRO_EDIT -> TiltIrisProPanel(vm, state, s, closeToDock, commitToDock)
        else -> Unit
    }
}

// =========================================================================
// 1. INTERACTIVE MESH WARP PRO (edit.transform.warp custom Bézier grid)
// =========================================================================
@Composable
private fun MeshWarpProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    val docW = (state.docInfo?.width ?: 2048u).toFloat()
    val docH = (state.docInfo?.height ?: 2048u).toFloat()

    DisposableEffect(Unit) {
        vm.loadActiveLayerPreview(hideOriginal = true)
        onDispose {
            vm.clearActiveLayerPreview()
            vm.endProxyPreview()
        }
    }

    LaunchedEffect(Unit) {
        if (s.meshWarpPoints.size != s.meshWarpCols * s.meshWarpRows) {
            vm.loadActiveLayerBoundsAsync { bounds -> s.resetMeshWarpGrid(docW, docH, s.meshWarpCols, s.meshWarpRows, bounds) }
        }
    }

    val hasGpuPreview = vm.activeLayerPreview.collectAsState().value?.second != null
    LaunchedEffect(s.meshWarpPoints, s.meshWarpCols, s.meshWarpRows, s.meshWarpInterp, hasGpuPreview) {
        if (!hasGpuPreview && s.meshWarpPoints.size == s.meshWarpCols * s.meshWarpRows && s.meshWarpRect.size == 4) {
            vm.updateProxyMeshWarpPro(
                rect = s.meshWarpRect,
                cols = s.meshWarpCols,
                rows = s.meshWarpRows,
                points = s.meshWarpPoints,
                interpolation = s.meshWarpInterp
            )
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 240.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Kafes Bükme (Mesh Warp)",
            subtitle = "Tuvaldeki noktaları parmakla çek · 2 parmak zoom",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.clearActiveLayerPreview()
                vm.applyMeshWarpPro(
                    rect = s.meshWarpRect,
                    cols = s.meshWarpCols,
                    rows = s.meshWarpRows,
                    points = s.meshWarpPoints,
                    interpolation = s.meshWarpInterp,
                    onSuccess = onCommitted
                )
            }
        )

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            listOf(
                Triple(4, 4, "4×4 Standart"),
                Triple(3, 3, "3×3 Hızlı"),
                Triple(5, 5, "5×5 Detaylı")
            ).forEach { (c, r, lbl) ->
                ProPill(
                    selected = s.meshWarpCols == c && s.meshWarpRows == r,
                    onClick = { s.resetMeshWarpGrid(docW, docH, c, r) },
                    label = { Text(lbl, fontSize = 10.5.sp) }
                )
            }
            ProPill(
                selected = false,
                onClick = { vm.loadActiveLayerBoundsAsync { bounds -> s.resetMeshWarpGrid(docW, docH, s.meshWarpCols, s.meshWarpRows, bounds) } },
                label = { Text("Ağı Sıfırla", fontSize = 10.5.sp) }
            )
        }

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            listOf("bicubic" to "Bicubic (Keskin)", "bilinear" to "Bilinear", "nearest" to "Piksel").forEach { (id, lbl) ->
                ProPill(
                    selected = s.meshWarpInterp == id,
                    onClick = { s.meshWarpInterp = id },
                    label = { Text(lbl, fontSize = 10.5.sp) }
                )
            }
        }
    }
}

// =========================================================================
// 2. 4-CORNER FREE DISTORT PRO (edit.transform quad projective homography)
// =========================================================================
@Composable
private fun FreeDistortProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    val docW = (state.docInfo?.width ?: 2048u).toFloat()
    val docH = (state.docInfo?.height ?: 2048u).toFloat()

    DisposableEffect(Unit) {
        vm.loadActiveLayerPreview(hideOriginal = true)
        onDispose {
            vm.clearActiveLayerPreview()
            vm.endProxyPreview()
        }
    }

    LaunchedEffect(Unit) {
        if (s.freeDistortQuad.size != 4) {
            vm.loadActiveLayerBoundsAsync { bounds -> s.resetFreeDistortQuad(docW, docH, bounds) }
        }
    }

    val hasGpuPreview = vm.activeLayerPreview.collectAsState().value?.second != null
    LaunchedEffect(s.freeDistortQuad, s.freeDistortInterp, hasGpuPreview) {
        if (!hasGpuPreview && s.freeDistortQuad.size == 4 && s.freeDistortRect.size == 4) {
            vm.updateProxyFreeDistortPro(
                rect = s.freeDistortRect,
                quad = s.freeDistortQuad,
                interpolation = s.freeDistortInterp
            )
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 220.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "4 Köşe Serbest Çarpıtma",
            subtitle = "4 köşeyi bağımsız sürükle · Ekran/tabela perspektifi",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.clearActiveLayerPreview()
                vm.applyFreeDistortPro(
                    rect = s.freeDistortRect,
                    quad = s.freeDistortQuad,
                    interpolation = s.freeDistortInterp,
                    onSuccess = onCommitted
                )
            }
        )

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            listOf("bicubic" to "Bicubic (Keskin)", "bilinear" to "Bilinear", "nearest" to "Piksel").forEach { (id, lbl) ->
                ProPill(
                    selected = s.freeDistortInterp == id,
                    onClick = { s.freeDistortInterp = id },
                    label = { Text(lbl, fontSize = 10.5.sp) }
                )
            }
            ProPill(
                selected = false,
                onClick = { vm.loadActiveLayerBoundsAsync { bounds -> s.resetFreeDistortQuad(docW, docH, bounds) } },
                label = { Text("Köşeleri Sıfırla", fontSize = 10.5.sp) }
            )
        }
    }
}

// =========================================================================
// 3. COLOR TO ALPHA PRO (filter.other.colorToAlpha + Eyedropper)
// =========================================================================
@Composable
private fun ColorToAlphaProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    DisposableEffect(Unit) {
        onDispose {
            s.c2aPickingColor = false
            vm.endProxyPreview()
        }
    }

    val pushC2aPreview: () -> Unit = {
        vm.updateProxyColorToAlphaPro(s.c2aColorHex, s.c2aTransThresh, s.c2aOpacThresh)
    }
    LaunchedEffect(s.c2aColorHex) {
        pushC2aPreview()
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Renkten Şeffaflığa (Color to Alpha)",
            subtitle = "Seçilen arka plan rengini pürüzsüz şeffaflığa çevirir",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.applyColorToAlphaPro(
                    colorHex = s.c2aColorHex,
                    transThresh = s.c2aTransThresh,
                    opacThresh = s.c2aOpacThresh,
                    onSuccess = onCommitted
                )
            }
        )

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            listOf(
                "#FFFFFF" to "Beyaz",
                "#000000" to "Siyah",
                "#00FF00" to "Yeşil",
                "#0000FF" to "Mavi"
            ).forEach { (hex, lbl) ->
                val col = Color(android.graphics.Color.parseColor(hex))
                ProPill(
                    selected = s.c2aColorHex.equals(hex, ignoreCase = true) && !s.c2aPickingColor,
                    onClick = {
                        s.c2aPickingColor = false
                        s.c2aColorHex = hex
                    },
                    label = {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                            Box(
                                modifier = Modifier
                                    .size(11.dp)
                                    .clip(CircleShape)
                                    .background(col)
                                    .border(1.dp, Color.White.copy(alpha = 0.6f), CircleShape)
                            )
                            Text(lbl, fontSize = 10.5.sp)
                        }
                    }
                )
            }
            ProPill(
                selected = s.c2aPickingColor,
                onClick = { s.c2aPickingColor = !s.c2aPickingColor },
                label = { Text(if (s.c2aPickingColor) "Tuvale Dokun..." else "Tuvalden Seç (${s.c2aColorHex})", fontSize = 10.5.sp) }
            )
        }

        CompactSliderRow(
            label = "Şeffaflık Eşiği",
            valueText = "${(s.c2aTransThresh * 100f).roundToInt()}%",
            value = s.c2aTransThresh,
            range = 0f..0.95f,
            defaultValue = 0f,
            onChange = { s.c2aTransThresh = it.coerceAtMost(s.c2aOpacThresh - 0.02f).coerceAtLeast(0f); pushC2aPreview() },
            onReset = { s.c2aTransThresh = 0f; pushC2aPreview() }
        )
        CompactSliderRow(
            label = "Opaklık Eşiği",
            valueText = "${(s.c2aOpacThresh * 100f).roundToInt()}%",
            value = s.c2aOpacThresh,
            range = 0.05f..1f,
            defaultValue = 1f,
            onChange = { s.c2aOpacThresh = it.coerceAtLeast(s.c2aTransThresh + 0.02f).coerceAtMost(1f); pushC2aPreview() },
            onReset = { s.c2aOpacThresh = 1f; pushC2aPreview() }
        )
    }
}

// =========================================================================
// 4. CAST SHADOW & LIGHT WRAP PRO (2-Tab Compositing Studio)
// =========================================================================
@Composable
private fun CastShadowWrapProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    LaunchedEffect(state.layers, state.docInfo) {
        vm.refreshActiveLayerTransparencyAsync()
    }
    val activeLayerHasAlpha = state.activeLayerHasTransparency

    DisposableEffect(Unit) {
        onDispose { vm.endProxyPreview() }
    }

    LaunchedEffect(
        s.csWrapTab,
        s.csAngleDeg, s.csLengthPct, s.csBlurPx, s.csOpacity, s.csOffsetYPx,
        s.lwRadiusPx, s.lwStrength
    ) {
        if (s.csWrapTab == 0) {
            vm.updateProxyCastShadowPro(
                angleDeg = s.csAngleDeg,
                lengthPct = s.csLengthPct,
                blurPx = s.csBlurPx,
                opacity = s.csOpacity,
                offsetYPx = s.csOffsetYPx
            )
        } else {
            vm.updateProxyLightWrapPro(
                radiusPx = s.lwRadiusPx,
                strength = s.lwStrength
            )
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = if (s.csWrapTab == 0) "Yere Düşen Gölge (Cast Shadow)" else "Işık Sarma (Light Wrap)",
            subtitle = if (s.csWrapTab == 0) "Şeffaf katmanın altına perspektif zemin gölgesi ekler" else "Arka plan ışığını katman kenarlarına yedirir",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                if (s.csWrapTab == 0) {
                    vm.applyCastShadowPro(
                        angleDeg = s.csAngleDeg,
                        lengthPct = s.csLengthPct,
                        blurPx = s.csBlurPx,
                        opacity = s.csOpacity,
                        offsetYPx = s.csOffsetYPx,
                        onSuccess = onCommitted
                    )
                } else {
                    vm.applyLightWrapPro(
                        radiusPx = s.lwRadiusPx,
                        strength = s.lwStrength,
                        onSuccess = onCommitted
                    )
                }
            }
        )

        if (!activeLayerHasAlpha) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(8.dp))
                    .background(Color(0x33F59E0B))
                    .border(1.dp, Color(0x88F59E0B), RoundedCornerShape(8.dp))
                    .padding(horizontal = 10.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "Bu araç arka planı kaldırılmış şeffaf katmanlarda çalışır; önce 'Arka Planı Kaldır' kullanın.",
                    color = Color(0xFFFDE68A),
                    fontSize = 10.5.sp,
                    lineHeight = 14.sp
                )
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(
                selected = s.csWrapTab == 0,
                onClick = { s.csWrapTab = 0 },
                label = { Text("Zemin Gölgesi", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = s.csWrapTab == 1,
                onClick = { s.csWrapTab = 1 },
                label = { Text("Işık Sarma (Light Wrap)", fontSize = 10.5.sp) }
            )
        }

        if (s.csWrapTab == 0) {
            CompactSliderRow(
                label = "Gölge Açısı",
                valueText = "${s.csAngleDeg.roundToInt()}°",
                value = s.csAngleDeg,
                range = -65f..65f,
                defaultValue = 0f,
                onChange = { s.csAngleDeg = it },
                onReset = { s.csAngleDeg = 0f }
            )
            CompactSliderRow(
                label = "Uzunluk",
                valueText = "${s.csLengthPct.roundToInt()}%",
                value = s.csLengthPct,
                range = 15f..150f,
                defaultValue = 55f,
                onChange = { s.csLengthPct = it },
                onReset = { s.csLengthPct = 55f }
            )
            CompactSliderRow(
                label = "Yumuşaklık",
                valueText = "${s.csBlurPx.roundToInt()} px",
                value = s.csBlurPx,
                range = 0f..60f,
                defaultValue = 0f,
                onChange = { s.csBlurPx = it },
                onReset = { s.csBlurPx = 0f }
            )
            CompactSliderRow(
                label = "Opaklık",
                valueText = "${(s.csOpacity * 100f).roundToInt()}%",
                value = s.csOpacity,
                range = 0.05f..1f,
                defaultValue = 0.55f,
                onChange = { s.csOpacity = it },
                onReset = { s.csOpacity = 0.55f }
            )
        } else {
            CompactSliderRow(
                label = "Yayılma",
                valueText = "${s.lwRadiusPx.roundToInt()} px",
                value = s.lwRadiusPx,
                range = 2f..60f,
                defaultValue = 18f,
                onChange = { s.lwRadiusPx = it },
                onReset = { s.lwRadiusPx = 18f }
            )
            CompactSliderRow(
                label = "Yoğunluk",
                valueText = "${(s.lwStrength * 100f).roundToInt()}%",
                value = s.lwStrength,
                range = 0.05f..1f,
                defaultValue = 0.45f,
                onChange = { s.lwStrength = it },
                onReset = { s.lwStrength = 0.45f }
            )
        }
    }
}

// =========================================================================
// 5. INTERACTIVE TILT-SHIFT & IRIS BLUR PRO (On-Canvas Focus Handles!)
// =========================================================================
@Composable
private fun TiltIrisProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    val docW = (state.docInfo?.width ?: 2048u).toFloat()
    val docH = (state.docInfo?.height ?: 2048u).toFloat()

    DisposableEffect(Unit) {
        onDispose { vm.endProxyPreview() }
    }

    val pushTiPreview: () -> Unit = {
        if (s.tiBlurPx <= 0.1f) {
            vm.resetProxyPreview()
        } else {
        vm.updateProxyTiltIrisPro(
            mode = s.tiMode,
            cx = s.tiCenterXNorm * docW,
            cy = s.tiCenterYNorm * docH,
            radiusX = s.tiRadiusNorm * docW,
            radiusY = s.tiRadiusNorm * docH,
            angleDeg = s.tiAngleDeg,
            blurPx = s.tiBlurPx,
            feather = s.tiFeather
        )
        }
    }
    LaunchedEffect(s.tiMode, s.tiCenterXNorm, s.tiCenterYNorm, s.tiRadiusNorm) {
        pushTiPreview()
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 250.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Optik Alan Derinliği (Tilt-Shift / İris)",
            subtitle = "Tuvaldeki odak halkasını parmakla taşı ve boyutlandır",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                if (s.tiBlurPx <= 0.1f) {
                    vm.showStatus("Önce bulanıklık değerini artırın", 2000L)
                    return@BottomEditorHeader
                }
                vm.applyTiltIrisPro(
                    mode = s.tiMode,
                    cx = s.tiCenterXNorm * docW,
                    cy = s.tiCenterYNorm * docH,
                    radiusX = s.tiRadiusNorm * docW,
                    radiusY = s.tiRadiusNorm * docH,
                    angleDeg = s.tiAngleDeg,
                    blurPx = s.tiBlurPx,
                    feather = s.tiFeather,
                    onSuccess = onCommitted
                )
            }
        )

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(
                selected = s.tiMode == "tiltShift",
                onClick = { s.tiMode = "tiltShift" },
                label = { Text("Tilt-Shift (Doğrusal)", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = s.tiMode == "irisBlur",
                onClick = { s.tiMode = "irisBlur" },
                label = { Text("İris (Dairesel Odak)", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = false,
                onClick = {
                    s.tiCenterXNorm = 0.5f; s.tiCenterYNorm = 0.5f
                    s.tiRadiusNorm = 0.22f; s.tiAngleDeg = 0f
                },
                label = { Text("Ortala", fontSize = 10.5.sp) }
            )
        }

        CompactSliderRow(
            label = "Bulanıklık",
            valueText = "${s.tiBlurPx.roundToInt()} px",
            value = s.tiBlurPx,
            range = 0f..80f,
            defaultValue = 0f,
            onChange = { s.tiBlurPx = it; pushTiPreview() },
            onReset = { s.tiBlurPx = 0f; pushTiPreview() }
        )
        CompactSliderRow(
            label = "Geçiş (Feather)",
            valueText = "${(s.tiFeather * 100f).roundToInt()}%",
            value = s.tiFeather,
            range = 0.05f..1f,
            defaultValue = 0.4f,
            onChange = { s.tiFeather = it; pushTiPreview() },
            onReset = { s.tiFeather = 0.4f; pushTiPreview() }
        )
        CompactSliderRow(
            label = "Odak Açısı",
            valueText = "${s.tiAngleDeg.roundToInt()}°",
            value = s.tiAngleDeg,
            range = -90f..90f,
            defaultValue = 0f,
            onChange = { s.tiAngleDeg = it; pushTiPreview() },
            onReset = { s.tiAngleDeg = 0f; pushTiPreview() }
        )
    }
}

// =========================================================================
// ON-CANVAS INTERACTIVE OVERLAYS (Mesh Warp, Free Distort, C2A Picker, Tilt/Iris)
// =========================================================================
@Composable
internal fun MeshWarpGridOverlay(
    canvasView: VulkanCanvasView?,
    cameraTick: Int,
    cols: Int,
    rows: Int,
    points: List<Pair<Float, Float>>,
    onPointDragged: (Int, Float, Float) -> Unit
) {
    if (canvasView == null || points.size != cols * rows) return
    val currentPoints by rememberUpdatedState(points)
    val currentOnDrag by rememberUpdatedState(onPointDragged)
    var activeIdx by remember { mutableIntStateOf(-1) }

    val gridPath = remember { Path() }
    Canvas(
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(canvasView, cols, rows) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    var grabbed = -1
                    var bestDist = 82.0
                    currentPoints.forEachIndexed { idx, (dx, dy) ->
                        val (sx, sy) = canvasView.docToScreen(dx, dy)
                        val d = hypot((down.position.x - sx).toDouble(), (down.position.y - sy).toDouble())
                        if (d < bestDist) {
                            bestDist = d
                            grabbed = idx
                        }
                    }
                    activeIdx = grabbed
                    while (true) {
                        val ev = awaitPointerEvent()
                        val pressed = ev.changes.filter { it.pressed }
                        if (pressed.isEmpty()) break
                        if (pressed.size >= 2) {
                            val z = ev.calculateZoom()
                            val pan = ev.calculatePan()
                            val c = ev.calculateCentroid()
                            canvasView.applyExternalPinchPan(z, pan.x, pan.y, c.x, c.y)
                            ev.changes.forEach { it.consume() }
                        } else if (grabbed >= 0) {
                            val ch = pressed.first()
                            ch.consume()
                            val (nx, ny) = canvasView.screenToDoc(ch.position.x, ch.position.y)
                            currentOnDrag(grabbed, nx, ny)
                        }
                    }
                    activeIdx = -1
                }
            }
    ) {
        if (cameraTick < 0) return@Canvas
        val screenPts = points.map { (x, y) ->
            val (sx, sy) = canvasView.docToScreen(x, y)
            Offset(sx, sy)
        }
        // Horizontal grid lines
        for (r in 0 until rows) {
            gridPath.reset()
            val p = gridPath
            for (c in 0 until cols) {
                val pt = screenPts[r * cols + c]
                if (c == 0) p.moveTo(pt.x, pt.y) else p.lineTo(pt.x, pt.y)
            }
            drawPath(p, color = Color(0xFF38BDF8).copy(alpha = 0.85f), style = Stroke(width = 2.2f))
        }
        // Vertical grid lines
        for (c in 0 until cols) {
            gridPath.reset()
            val p = gridPath
            for (r in 0 until rows) {
                val pt = screenPts[r * cols + c]
                if (r == 0) p.moveTo(pt.x, pt.y) else p.lineTo(pt.x, pt.y)
            }
            drawPath(p, color = Color(0xFF38BDF8).copy(alpha = 0.85f), style = Stroke(width = 2.2f))
        }
        // Draggable control knots
        screenPts.forEachIndexed { idx, pt ->
            val isCorner = (idx == 0 || idx == cols - 1 || idx == (rows - 1) * cols || idx == rows * cols - 1)
            val isSel = idx == activeIdx
            val rad = if (isSel) 14f else if (isCorner) 11f else 8.5f
            drawCircle(Color.Black.copy(alpha = 0.65f), radius = rad + 2.5f, center = pt)
            drawCircle(if (isSel) Color(0xFFF59E0B) else if (isCorner) Color(0xFF38BDF8) else Color.White, radius = rad, center = pt)
        }
    }
}

@Composable
internal fun BlurFocusHandleOverlay(
    canvasView: VulkanCanvasView?,
    cameraTick: Int,
    docW: Float,
    docH: Float,
    mode: String,
    centerXNorm: Float,
    centerYNorm: Float,
    radiusNorm: Float,
    angleDeg: Float,
    onUpdate: (cxNorm: Float, cyNorm: Float, radNorm: Float, angle: Float) -> Unit
) {
    if (canvasView == null) return
    val curCx by rememberUpdatedState(centerXNorm)
    val curCy by rememberUpdatedState(centerYNorm)
    val curRad by rememberUpdatedState(radiusNorm)
    val curAng by rememberUpdatedState(angleDeg)
    val curOnUpd by rememberUpdatedState(onUpdate)

    val dash = remember { PathEffect.dashPathEffect(floatArrayOf(12f, 8f), 0f) }
    Canvas(
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(canvasView, docW, docH) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    val (scx, scy) = canvasView.docToScreen(curCx * docW, curCy * docH)
                    val (srx, sry) = canvasView.docToScreen(curCx * docW, (curCy + curRad) * docH)
                    val screenRad = hypot((srx - scx).toDouble(), (sry - scy).toDouble()).toFloat().coerceAtLeast(36f)
                    val rad = Math.toRadians(curAng.toDouble())
                    val handlePos = Offset(scx - sin(rad).toFloat() * screenRad, scy + cos(rad).toFloat() * screenRad)
                    val dCenter = hypot((down.position.x - scx).toDouble(), (down.position.y - scy).toDouble())
                    val dEdge = hypot((down.position.x - handlePos.x).toDouble(), (down.position.y - handlePos.y).toDouble())
                    val grabMode = when {
                        dEdge < 72.0 -> 2 // resize + rotate
                        dCenter < 90.0 -> 1 // move center
                        else -> 0
                    }
                    while (true) {
                        val ev = awaitPointerEvent()
                        val pressed = ev.changes.filter { it.pressed }
                        if (pressed.isEmpty()) break
                        if (pressed.size >= 2) {
                            val z = ev.calculateZoom()
                            val pan = ev.calculatePan()
                            val c = ev.calculateCentroid()
                            canvasView.applyExternalPinchPan(z, pan.x, pan.y, c.x, c.y)
                            ev.changes.forEach { it.consume() }
                        } else if (grabMode == 1) {
                            val ch = pressed.first(); ch.consume()
                            val (nx, ny) = canvasView.screenToDoc(ch.position.x, ch.position.y)
                            curOnUpd((nx / docW).coerceIn(0.05f, 0.95f), (ny / docH).coerceIn(0.05f, 0.95f), curRad, curAng)
                        } else if (grabMode == 2) {
                            val ch = pressed.first(); ch.consume()
                            val (nx, ny) = canvasView.screenToDoc(ch.position.x, ch.position.y)
                            val dx = nx - curCx * docW
                            val dy = ny - curCy * docH
                            val newRad = (hypot(dx.toDouble(), dy.toDouble()).toFloat() / docH.coerceAtLeast(1f)).coerceIn(0.05f, 0.75f)
                            val newAng = Math.toDegrees(atan2(-dx.toDouble(), dy.toDouble())).toFloat().coerceIn(-90f, 90f)
                            curOnUpd(curCx, curCy, newRad, newAng)
                        }
                    }
                }
            }
    ) {
        if (cameraTick < 0) return@Canvas
        val (scx, scy) = canvasView.docToScreen(centerXNorm * docW, centerYNorm * docH)
        val (srx, sry) = canvasView.docToScreen(centerXNorm * docW, (centerYNorm + radiusNorm) * docH)
        val screenRad = hypot((srx - scx).toDouble(), (sry - scy).toDouble()).toFloat().coerceAtLeast(36f)
        val rad = Math.toRadians(angleDeg.toDouble())
        val cosA = cos(rad).toFloat()
        val sinA = sin(rad).toFloat()

        if (mode == "tiltShift") {
            val len = hypot(size.width.toDouble(), size.height.toDouble()).toFloat()
            for (sign in listOf(-1f, 1f)) {
                val ox = -sinA * screenRad * sign
                val oy = cosA * screenRad * sign
                drawLine(
                    color = Color(0xFF38BDF8).copy(alpha = 0.9f),
                    start = Offset(scx + ox - cosA * len, scy + oy - sinA * len),
                    end = Offset(scx + ox + cosA * len, scy + oy + sinA * len),
                    strokeWidth = 2.4f
                )
                val ox2 = -sinA * screenRad * 1.6f * sign
                val oy2 = cosA * screenRad * 1.6f * sign
                drawLine(
                    color = Color(0xFF38BDF8).copy(alpha = 0.45f),
                    start = Offset(scx + ox2 - cosA * len, scy + oy2 - sinA * len),
                    end = Offset(scx + ox2 + cosA * len, scy + oy2 + sinA * len),
                    strokeWidth = 1.6f,
                    pathEffect = dash
                )
            }
        } else {
            drawCircle(
                color = Color(0xFF38BDF8).copy(alpha = 0.9f),
                radius = screenRad,
                center = Offset(scx, scy),
                style = Stroke(width = 2.4f)
            )
            drawCircle(
                color = Color(0xFF38BDF8).copy(alpha = 0.45f),
                radius = screenRad * 1.45f,
                center = Offset(scx, scy),
                style = Stroke(width = 1.6f, pathEffect = dash)
            )
        }
        // Center drag hub + edge resize/rotate handle
        drawCircle(Color.Black.copy(alpha = 0.6f), radius = 14f, center = Offset(scx, scy))
        drawCircle(Color(0xFFF59E0B), radius = 9.5f, center = Offset(scx, scy))
        val edgePt = Offset(scx - sinA * screenRad, scy + cosA * screenRad)
        drawCircle(Color.Black.copy(alpha = 0.6f), radius = 12f, center = edgePt)
        drawCircle(Color(0xFF38BDF8), radius = 8f, center = edgePt)
    }
}


// =============================================================================
// v2.9.14 — 60 FPS HARDWARE GPU WARP PREVIEW OVERLAYS (Free Distort & Mesh Warp)
// =============================================================================
@Composable
internal fun GpuFreeDistortPreviewOverlay(
    canvasView: VulkanCanvasView?,
    cameraTick: Int,
    layerBitmap: ImageBitmap?,
    srcRect: List<Float>,
    quad: List<Pair<Float, Float>>
) {
    val bmp = layerBitmap?.asAndroidBitmap() ?: return
    if (canvasView == null || quad.size != 4 || srcRect.size != 4) return
    val paint = remember {
        android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG or android.graphics.Paint.FILTER_BITMAP_FLAG)
    }
    val matrix = remember { android.graphics.Matrix() }
    val src = remember { FloatArray(8) }
    val dst = remember { FloatArray(8) }

    Canvas(modifier = Modifier.fillMaxSize()) {
        @Suppress("UNUSED_VARIABLE")
        val tick = cameraTick
        val bw = bmp.width.toFloat().coerceAtLeast(1f)
        val bh = bmp.height.toFloat().coerceAtLeast(1f)
        src[0] = 0f; src[1] = 0f
        src[2] = bw; src[3] = 0f
        src[4] = bw; src[5] = bh
        src[6] = 0f; src[7] = bh
        val p0 = canvasView.docToScreen(quad[0].first, quad[0].second)
        val p1 = canvasView.docToScreen(quad[1].first, quad[1].second)
        val p2 = canvasView.docToScreen(quad[2].first, quad[2].second)
        val p3 = canvasView.docToScreen(quad[3].first, quad[3].second)
        dst[0] = p0.first; dst[1] = p0.second
        dst[2] = p1.first; dst[3] = p1.second
        dst[4] = p2.first; dst[5] = p2.second
        dst[6] = p3.first; dst[7] = p3.second
        matrix.reset()
        if (matrix.setPolyToPoly(src, 0, dst, 0, 4)) {
            drawIntoCanvas { canvas ->
                canvas.nativeCanvas.drawBitmap(bmp, matrix, paint)
            }
        }
    }
}

@Composable
internal fun GpuMeshWarpPreviewOverlay(
    canvasView: VulkanCanvasView?,
    cameraTick: Int,
    layerBitmap: ImageBitmap?,
    cols: Int,
    rows: Int,
    points: List<Pair<Float, Float>>
) {
    val bmp = layerBitmap?.asAndroidBitmap() ?: return
    if (canvasView == null || cols < 2 || rows < 2 || points.size != cols * rows) return
    val paint = remember {
        android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG or android.graphics.Paint.FILTER_BITMAP_FLAG)
    }
    val verts = remember(cols, rows) { FloatArray(cols * rows * 2) }

    Canvas(modifier = Modifier.fillMaxSize()) {
        @Suppress("UNUSED_VARIABLE")
        val tick = cameraTick
        for (i in points.indices) {
            val sp = canvasView.docToScreen(points[i].first, points[i].second)
            verts[i * 2] = sp.first
            verts[i * 2 + 1] = sp.second
        }
        drawIntoCanvas { canvas ->
            canvas.nativeCanvas.drawBitmapMesh(
                bmp,
                cols - 1,
                rows - 1,
                verts,
                0,
                null,
                0,
                paint
            )
        }
    }
}
