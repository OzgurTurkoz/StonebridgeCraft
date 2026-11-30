package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.ui.canvas.VulkanCanvasView
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import kotlin.math.hypot
import kotlin.math.roundToInt

/**
 * Isolated host for Parça 9 panels so StudioBottomPanelHost stays well below JVM 64KB bytecode limit.
 */
@Composable
internal fun Parca9ExtendedPanelHost(
    panel: BottomPanel,
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState
) {
    val closeToDock: () -> Unit = {
        vm.endProxyPreview()
        s.singleFingerPanMode = false
        s.activePanel = BottomPanel.DOCK
        s.activeWorkspaceV2 = s.lastWorkspaceV2
    }
    val commitToDock: () -> Unit = {
        s.singleFingerPanMode = false
        s.activePanel = BottomPanel.DOCK
        s.activeWorkspaceV2 = null
    }
    when (panel) {
        BottomPanel.REMOVE_BG_PRO_EDIT -> RemoveBackgroundProPanel(vm, state, s, closeToDock, commitToDock)
        BottomPanel.PERSPECTIVE_CROP_PRO_EDIT -> PerspectiveCropProPanel(vm, state, s, closeToDock, commitToDock)
        BottomPanel.VANISHING_POINT_EDIT -> VanishingPointProPanel(vm, state, s, closeToDock, commitToDock)
        else -> Unit
    }
}

// =========================================================================
// 1. ONE-TAP REMOVE BACKGROUND PRO (layer.removeBackground)
// =========================================================================
@Composable
private fun RemoveBackgroundProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        BottomEditorHeader(
            title = "Arka Planı Kaldır (Offline)",
            subtitle = "Tahribatsız katman maskesi · Saç & kenar iyileştirme",
            applyLabel = "Kaldır",
            onClose = onClose,
            onApply = {
                vm.removeBackgroundPro(
                    refine = s.removeBgRefine,
                    sampleAllLayers = s.removeBgSampleAll,
                    onSuccess = onCommitted
                )
            }
        )

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            ProPill(
                selected = s.removeBgRefine,
                onClick = { s.removeBgRefine = !s.removeBgRefine },
                label = { Text(if (s.removeBgRefine) "Kenar İyileştirme: AÇIK" else "Kenar İyileştirme: Kapalı", fontSize = 11.sp) }
            )
            ProPill(
                selected = s.removeBgSampleAll,
                onClick = { s.removeBgSampleAll = !s.removeBgSampleAll },
                label = { Text(if (s.removeBgSampleAll) "Tüm Katmanlar: AÇIK" else "Sadece Aktif Katman", fontSize = 11.sp) }
            )
        }

        Text(
            text = "İnternetsiz çalışır. Özneyi seçer, kilitli arka planı otomatik katmana çevirir ve pikselleri silmeden maske ekler.",
            color = StudioDesignTokens.TextMuted,
            fontSize = 11.sp
        )
    }
}

// =========================================================================
// 2. PERSPECTIVE CROP PRO (image.perspectiveCrop — 4 draggable corners)
// =========================================================================
@Composable
private fun PerspectiveCropProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    val docW = (state.docInfo?.width ?: 2048u).toFloat()
    val docH = (state.docInfo?.height ?: 2048u).toFloat()

    LaunchedEffect(Unit) {
        if (s.perspCorners.size != 4) {
            s.resetPerspCorners(docW, docH)
        }
    }

    var customWText by remember { mutableStateOf("") }
    var customHText by remember { mutableStateOf("") }
    var flattenIfNeeded by remember { mutableStateOf(false) }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Perspektif Kırpma Pro",
            subtitle = "4 köşeyi (1–4) sürükle · Eğik belge/afiş düzelt",
            applyLabel = "Düzelt",
            onClose = onClose,
            onApply = {
                val wOpt = customWText.toIntOrNull()?.takeIf { it in 16..8192 }
                val hOpt = customHText.toIntOrNull()?.takeIf { it in 16..8192 }
                vm.applyPerspectiveCropPro(
                    corners = s.perspCorners,
                    width = wOpt,
                    height = hOpt,
                    interpolation = s.perspInterp,
                    flattenUnsupported = flattenIfNeeded,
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
                    selected = s.perspInterp == id,
                    onClick = { s.perspInterp = id },
                    label = { Text(lbl, fontSize = 10.5.sp) }
                )
            }
            ProPill(
                selected = flattenIfNeeded,
                onClick = { flattenIfNeeded = !flattenIfNeeded },
                label = { Text(if (flattenIfNeeded) "Metin/SO Birleştir: AÇIK" else "Metin/SO Birleştir", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = false,
                onClick = { s.resetPerspCorners(docW, docH) },
                label = { Text("Köşeleri Sıfırla", fontSize = 10.5.sp) }
            )
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            OutlinedTextField(
                value = customWText,
                onValueChange = { customWText = it.filter(Char::isDigit).take(4) },
                label = { Text("Hedef Genişlik (Oto)", fontSize = 10.sp) },
                singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                modifier = Modifier.weight(1f)
            )
            OutlinedTextField(
                value = customHText,
                onValueChange = { customHText = it.filter(Char::isDigit).take(4) },
                label = { Text("Hedef Yükseklik (Oto)", fontSize = 10.sp) },
                singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                modifier = Modifier.weight(1f)
            )
        }
    }
}

// =========================================================================
// 3. 3D VANISHING POINT PRO (filter.vanishingPoint — Planes + Paste + 3D Clone)
// =========================================================================
@Composable
private fun VanishingPointProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    val docW = (state.docInfo?.width ?: 2048u).toFloat()
    val docH = (state.docInfo?.height ?: 2048u).toFloat()

    LaunchedEffect(Unit) {
        if (s.perspCorners.size != 4) {
            s.resetPerspCorners(docW, docH)
        }
        if (s.vpPasteLayerId == null) {
            s.vpPasteLayerId = state.layers.firstOrNull { !it.isActive && !it.isGroup }?.id
                ?: state.layers.firstOrNull { !it.isGroup }?.id
        }
    }

    val rasterLayers = remember(state.layers) { state.layers.filter { !it.isGroup } }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "3D Perspektif (Vanishing Point)",
            subtitle = "4 köşeli 3D düzlem · Yapıştırma & 3D Klonlama",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.applyVanishingPointPro(
                    corners = s.perspCorners,
                    tearOffEnabled = s.vpTearOffEnabled,
                    tearOffEdge = s.vpTearOffEdge,
                    tearOffAngle = s.vpTearOffAngle,
                    tearOffDepth = s.vpTearOffDepth,
                    mode = s.vpMode,
                    pasteLayerId = s.vpPasteLayerId,
                    pastePlane = if (s.vpTearOffEnabled && s.vpPasteOnSecondPlane) 1 else 0,
                    pasteU = s.vpPasteU,
                    pasteV = s.vpPasteV,
                    pasteWidth = s.vpPasteWidth,
                    cloneSource = s.vpCloneSource,
                    clonePoints = s.vpClonePoints,
                    cloneSize = s.vpCloneSize,
                    cloneHardness = s.vpCloneHardness,
                    cloneOpacity = s.vpCloneOpacity,
                    newLayer = s.vpNewLayer,
                    onSuccess = {
                        s.vpClonePoints = emptyList()
                        onCommitted()
                    }
                )
            }
        )

        // Mode & Tear-off Plane & New Layer switches
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(
                selected = s.vpMode == "paste",
                onClick = { s.vpMode = "paste" },
                label = { Text("Katman Yapıştır", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = s.vpMode == "clone",
                onClick = { s.vpMode = "clone" },
                label = { Text("3D Klonla (${s.vpClonePoints.size})", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = s.vpNewLayer,
                onClick = { s.vpNewLayer = !s.vpNewLayer },
                label = { Text(if (s.vpNewLayer) "Yeni Katman: AÇIK" else "Aktif Katman", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = s.vpTearOffEnabled,
                onClick = { s.vpTearOffEnabled = !s.vpTearOffEnabled },
                label = { Text(if (s.vpTearOffEnabled) "2. Düzlem: AÇIK" else "+ 2. Düzlem", fontSize = 10.5.sp) }
            )
        }

        // Tear-off 2nd plane controls
        if (s.vpTearOffEnabled) {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                listOf("top" to "Üst", "right" to "Sağ", "bottom" to "Alt", "left" to "Sol").forEach { (e, lbl) ->
                    ProPill(
                        selected = s.vpTearOffEdge == e,
                        onClick = { s.vpTearOffEdge = e },
                        label = { Text("Kenar: $lbl", fontSize = 10.sp) }
                    )
                }
                ProPill(
                    selected = s.vpPasteOnSecondPlane,
                    onClick = { s.vpPasteOnSecondPlane = !s.vpPasteOnSecondPlane },
                    label = { Text(if (s.vpPasteOnSecondPlane) "Hedef: Düzlem 2" else "Hedef: Düzlem 1", fontSize = 10.sp) }
                )
            }
            CompactSliderRow("Açı", "${s.vpTearOffAngle.roundToInt()}°", s.vpTearOffAngle, range = 30f..150f, defaultValue = 90f, onChange = { s.vpTearOffAngle = it })
            CompactSliderRow("Derinlik", String.format("%.1f", s.vpTearOffDepth), s.vpTearOffDepth, range = 0.3f..2.5f, defaultValue = 1.0f, onChange = { s.vpTearOffDepth = it })
        }

        if (s.vpMode == "paste") {
            Text("3D Düzleme Yapıştırılacak Katman", color = StudioDesignTokens.TextSecondary, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                rasterLayers.forEach { layer ->
                    ProPill(
                        selected = s.vpPasteLayerId == layer.id,
                        onClick = { s.vpPasteLayerId = layer.id },
                        label = { Text(layer.name, fontSize = 10.5.sp) }
                    )
                }
            }
            CompactSliderRow("Konum X", "${(s.vpPasteU * 100).roundToInt()}%", s.vpPasteU, range = 0f..1f, defaultValue = 0.25f, onChange = { s.vpPasteU = it })
            CompactSliderRow("Konum Y", "${(s.vpPasteV * 100).roundToInt()}%", s.vpPasteV, range = 0f..1f, defaultValue = 0.25f, onChange = { s.vpPasteV = it })
            CompactSliderRow("Ölçek", "${(s.vpPasteWidth * 100).roundToInt()}%", s.vpPasteWidth, range = 0.1f..1.5f, defaultValue = 0.55f, onChange = { s.vpPasteWidth = it })
        } else {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                ProPill(
                    selected = s.vpPickingCloneSource,
                    onClick = { s.vpPickingCloneSource = !s.vpPickingCloneSource },
                    label = { Text(if (s.vpPickingCloneSource) "Kaynak Seçiliyor (Dokun)" else "Kaynak Noktası Seç", fontSize = 10.5.sp) }
                )
                ProPill(
                    selected = false,
                    onClick = { s.vpClonePoints = emptyList() },
                    label = { Text("Klon Noktalarını Temizle", fontSize = 10.5.sp, color = StudioDesignTokens.Danger) }
                )
            }
            CompactSliderRow("Boyut", "${s.vpCloneSize.roundToInt()}px", s.vpCloneSize, range = 6f..220f, defaultValue = 44f, onChange = { s.vpCloneSize = it })
            CompactSliderRow("Sertlik", "${s.vpCloneHardness.roundToInt()}%", s.vpCloneHardness, range = 0f..100f, defaultValue = 50f, onChange = { s.vpCloneHardness = it })
            CompactSliderRow("Opaklık", "${s.vpCloneOpacity.roundToInt()}%", s.vpCloneOpacity, range = 5f..100f, defaultValue = 100f, onChange = { s.vpCloneOpacity = it })
            Text("Önce kaynak noktası seç, sonra düzlemde kopyalamak istediğin yerlere dokun ve Uygula'ya bas.", color = StudioDesignTokens.TextMuted, fontSize = 10.5.sp)
        }
    }
}

// =========================================================================
// 4. INTERACTIVE 4-CORNER PERSPECTIVE QUAD OVERLAY (48dp touch targets)
// =========================================================================
@Composable
internal fun QuadPerspectiveOverlay(
    canvasView: VulkanCanvasView?,
    cameraTick: Int,
    corners: List<Pair<Float, Float>>,
    accentColor: Color,
    isVpCloneMode: Boolean,
    vpPickingSource: Boolean,
    vpCloneSource: Pair<Float, Float>?,
    vpClonePoints: List<Pair<Float, Float>>,
    onCornerMove: (Int, Float, Float) -> Unit,
    onVpTap: (Float, Float) -> Unit
) {
    if (canvasView == null || corners.size != 4) return
    val currentCorners by rememberUpdatedState(corners)
    val currentCloneMode by rememberUpdatedState(isVpCloneMode)

    Box(
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(canvasView) {
                var activeHandle = -1
                detectDragGestures(
                    onDragStart = { down ->
                        activeHandle = -1
                        val hitRadiusPx = 48.dp.toPx()
                        var bestDist = hitRadiusPx
                        currentCorners.forEachIndexed { idx, (dx, dy) ->
                            val (sx, sy) = canvasView.docToScreen(dx, dy)
                            val d = hypot((down.x - sx).toDouble(), (down.y - sy).toDouble()).toFloat()
                            if (d < bestDist) {
                                bestDist = d
                                activeHandle = idx
                            }
                        }
                    },
                    onDrag = { change, _ ->
                        if (activeHandle in 0..3) {
                            change.consume()
                            val (docX, docY) = canvasView.screenToDoc(change.position.x, change.position.y)
                            onCornerMove(activeHandle, docX, docY)
                        }
                    },
                    onDragEnd = { activeHandle = -1 },
                    onDragCancel = { activeHandle = -1 }
                )
            }
            .pointerInput(canvasView, isVpCloneMode) {
                if (isVpCloneMode) {
                    detectTapGestures { pos ->
                        val (docX, docY) = canvasView.screenToDoc(pos.x, pos.y)
                        onVpTap(docX, docY)
                    }
                }
            }
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            if (cameraTick < 0) return@Canvas
            val pts = corners.map { (dx, dy) ->
                val (sx, sy) = canvasView.docToScreen(dx, dy)
                Offset(sx, sy)
            }
            val tl = pts[0]; val tr = pts[1]; val br = pts[2]; val bl = pts[3]

            // 4x4 perspective bilinear grid inside quad
            val gridColor = accentColor.copy(alpha = 0.45f)
            for (i in 1..3) {
                val t = i / 4f
                val top = Offset(tl.x + (tr.x - tl.x) * t, tl.y + (tr.y - tl.y) * t)
                val bot = Offset(bl.x + (br.x - bl.x) * t, bl.y + (br.y - bl.y) * t)
                drawLine(gridColor, top, bot, strokeWidth = 1.4f)

                val left = Offset(tl.x + (bl.x - tl.x) * t, tl.y + (bl.y - tl.y) * t)
                val right = Offset(tr.x + (br.x - tr.x) * t, tr.y + (br.y - tr.y) * t)
                drawLine(gridColor, left, right, strokeWidth = 1.4f)
            }

            // Outer quad outline
            val path = Path().apply {
                moveTo(tl.x, tl.y)
                lineTo(tr.x, tr.y)
                lineTo(br.x, br.y)
                lineTo(bl.x, bl.y)
                close()
            }
            drawPath(path, Color(0x88000000), style = Stroke(width = 4.5f))
            drawPath(path, accentColor, style = Stroke(width = 2.4f))

            // 4 crisp corner handles
            pts.forEach { c ->
                drawCircle(Color(0x55000000), radius = 18f, center = c)
                drawCircle(Color.White, radius = 12f, center = c)
                drawCircle(accentColor, radius = 7f, center = c)
            }

            // VP 3D clone source & target markers
            if (isVpCloneMode) {
                vpCloneSource?.let { (sxDoc, syDoc) ->
                    val (sx, sy) = canvasView.docToScreen(sxDoc, syDoc)
                    drawCircle(Color(0xFF22C55E), radius = 12f, center = Offset(sx, sy), style = Stroke(width = 3f))
                }
                vpClonePoints.forEach { (pxDoc, pyDoc) ->
                    val (px, py) = canvasView.docToScreen(pxDoc, pyDoc)
                    drawCircle(StudioDesignTokens.Accent, radius = 7f, center = Offset(px, py))
                }
            }
        }
    }
}
