package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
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
    s: StudioSessionState,
    onPickVpPasteImage: () -> Unit = {}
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
        BottomPanel.REMOVE_BG_PRO_EDIT -> RemoveBackgroundProPanel(vm, state, s, closeToDock, commitToDock)
        BottomPanel.PERSPECTIVE_CROP_PRO_EDIT -> PerspectiveCropProPanel(vm, state, s, closeToDock, commitToDock)
        BottomPanel.VANISHING_POINT_EDIT -> VanishingPointProPanel(vm, state, s, onPickVpPasteImage, closeToDock, commitToDock)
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
            .heightIn(max = 260.dp)
            .imePadding()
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
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Perspektif Kırpma Pro",
            subtitle = "4 köşeyi sürükle · 2 parmakla yakınlaştır",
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
// 3. 3D VANISHING POINT PRO — LIVE PROXY PREVIEW + GALLERY IMPORT + DRAG CLONE
// =========================================================================
@Composable
private fun VanishingPointProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onPickVpPasteImage: () -> Unit,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    val docW = (state.docInfo?.width ?: 2048u).toFloat()
    val docH = (state.docInfo?.height ?: 2048u).toFloat()
    val rasterLayers = remember(state.layers) { state.layers.filter { !it.isGroup } }

    // Ironclad safety net: ALWAYS end proxy preview whenever VanishingPointProPanel leaves composition
    DisposableEffect(Unit) {
        onDispose {
            vm.endProxyPreview()
        }
    }

    // Smart non-empty default layer selection + auto-select newly imported gallery layer!
    var prevRasterIds by remember { mutableStateOf(rasterLayers.map { it.id }.toSet()) }
    LaunchedEffect(state.layers) {
        if (s.perspCorners.size != 4) {
            s.resetPerspCorners(docW, docH)
        }
        val curIds = rasterLayers.map { it.id }.toSet()
        val newlyAdded = rasterLayers.firstOrNull { it.id !in prevRasterIds && !it.name.startsWith("Vanishing Point", ignoreCase = true) }
        prevRasterIds = curIds
        if (newlyAdded != null) {
            s.vpPasteLayerId = newlyAdded.id
            s.vpMode = "paste"
        } else {
            val curValid = rasterLayers.any { it.id == s.vpPasteLayerId && !it.name.startsWith("Vanishing Point", ignoreCase = true) }
            if (!curValid) {
                s.vpPasteLayerId = rasterLayers.firstOrNull { !it.name.startsWith("Vanishing Point", ignoreCase = true) && !it.isBackground }?.id
                    ?: rasterLayers.firstOrNull { !it.name.startsWith("Vanishing Point", ignoreCase = true) }?.id
                    ?: rasterLayers.firstOrNull()?.id
            }
        }
    }

    // Live 3D Proxy Preview whenever ANY Vanishing Point parameter changes!
    LaunchedEffect(
        s.perspCorners,
        s.vpTearOffEnabled,
        s.vpTearOffEdge,
        s.vpTearOffAngle,
        s.vpTearOffDepth,
        s.vpMode,
        s.vpPasteLayerId,
        s.vpPasteOnSecondPlane,
        s.vpPasteU,
        s.vpPasteV,
        s.vpPasteWidth,
        s.vpCloneSource,
        s.vpCloneStrokes,
        s.vpCloneSize,
        s.vpCloneHardness,
        s.vpCloneOpacity,
        s.vpNewLayer
    ) {
        if (s.perspCorners.size == 4) {
            val readyPaste = s.vpMode == "paste" && s.vpPasteLayerId != null
            val readyClone = s.vpMode == "clone" && s.vpCloneSource != null && s.vpCloneStrokes.isNotEmpty()
            if (readyPaste || readyClone) {
                vm.updateProxyVanishingPointPro(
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
                    cloneStrokes = s.vpCloneStrokes,
                    cloneSize = s.vpCloneSize,
                    cloneHardness = s.vpCloneHardness,
                    cloneOpacity = s.vpCloneOpacity,
                    newLayer = s.vpNewLayer
                )
            }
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
            title = "3D Perspektif (Vanishing Point)",
            subtitle = "Canlı 3D önizleme · 4 köşe + 2 parmak zoom",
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
                    cloneStrokes = s.vpCloneStrokes,
                    cloneSize = s.vpCloneSize,
                    cloneHardness = s.vpCloneHardness,
                    cloneOpacity = s.vpCloneOpacity,
                    newLayer = s.vpNewLayer,
                    onSuccess = {
                        s.vpCloneStrokes = emptyList()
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
                onClick = {
                    s.vpMode = "clone"
                    if (s.vpCloneSource == null && s.perspCorners.size == 4) {
                        val cx = s.perspCorners.map { it.first }.average().toFloat()
                        val cy = s.perspCorners.map { it.second }.average().toFloat()
                        s.vpCloneSource = cx to cy
                        s.vpPickingCloneSource = false
                    }
                },
                label = { Text("3D Klonla (${s.vpCloneStrokes.size})", fontSize = 10.5.sp) }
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
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Text("Yapıştırılacak Görsel / Katman", color = StudioDesignTokens.TextSecondary, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                Surface(
                    modifier = Modifier
                        .clip(RoundedCornerShape(StudioDesignTokens.RadiusPill))
                        .clickable(onClick = onPickVpPasteImage),
                    shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
                    color = StudioDesignTokens.AccentSoft,
                    border = BorderStroke(1.dp, StudioDesignTokens.AccentBorder)
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        Icon(Icons.Default.AddPhotoAlternate, contentDescription = null, tint = StudioDesignTokens.Accent, modifier = Modifier.size(14.dp))
                        Text("Galeriden Seç", color = StudioDesignTokens.Accent, fontSize = 10.5.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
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
                    label = { Text(if (s.vpPickingCloneSource) "Kaynak Seç (Düzleme Dokun)" else "Kaynak Değiştir", fontSize = 10.5.sp) }
                )
                ProPill(
                    selected = false,
                    onClick = {
                        s.vpCloneStrokes = emptyList()
                        vm.resetProxyPreview()
                    },
                    label = { Text("Temizle", fontSize = 10.5.sp, color = StudioDesignTokens.Danger) }
                )
            }
            CompactSliderRow("Boyut", "${s.vpCloneSize.roundToInt()}px", s.vpCloneSize, range = 6f..220f, defaultValue = 44f, onChange = { s.vpCloneSize = it })
            CompactSliderRow("Sertlik", "${s.vpCloneHardness.roundToInt()}%", s.vpCloneHardness, range = 0f..100f, defaultValue = 50f, onChange = { s.vpCloneHardness = it })
            CompactSliderRow("Opaklık", "${s.vpCloneOpacity.roundToInt()}%", s.vpCloneOpacity, range = 5f..100f, defaultValue = 100f, onChange = { s.vpCloneOpacity = it })
            Text("Düzlem içine parmağını sürükleyerek 3D perspektifle boya. Yeşil halka kaynak noktasıdır.", color = StudioDesignTokens.TextMuted, fontSize = 10.5.sp)
        }
    }
}

private fun isPointInQuad(px: Float, py: Float, quad: List<Pair<Float, Float>>): Boolean {
    if (quad.size != 4) return false
    var pos = 0
    var neg = 0
    for (i in 0..3) {
        val (x1, y1) = quad[i]
        val (x2, y2) = quad[(i + 1) % 4]
        val cross = (x2 - x1) * (py - y1) - (y2 - y1) * (px - x1)
        if (cross > 0f) pos++ else if (cross < 0f) neg++
    }
    return pos == 0 || neg == 0
}

// =========================================================================
// 4. UNIFIED 4-CORNER PERSPECTIVE OVERLAY (2-FINGER ZOOM + DRAG-TO-CLONE + 48dp HANDLES)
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
    vpCloneStrokes: List<List<Pair<Float, Float>>>,
    onCornerMove: (Int, Float, Float) -> Unit,
    onVpSetSource: (Float, Float) -> Unit,
    onVpCloneStrokeStart: (Float, Float) -> Unit,
    onVpCloneStrokeAppend: (Float, Float) -> Unit
) {
    if (canvasView == null || corners.size != 4) return
    val currentCorners by rememberUpdatedState(corners)
    val currentCloneMode by rememberUpdatedState(isVpCloneMode)
    val currentPickingSource by rememberUpdatedState(vpPickingSource)

    Box(
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(canvasView) {
                awaitEachGesture {
                    val firstDown = awaitFirstDown(requireUnconsumed = false)
                    val hitRadiusPx = 44.dp.toPx()
                    var activeHandle = -1
                    var bestDist = hitRadiusPx
                    currentCorners.forEachIndexed { idx, (dx, dy) ->
                        val (sx, sy) = canvasView.docToScreen(dx, dy)
                        val d = hypot((firstDown.position.x - sx).toDouble(), (firstDown.position.y - sy).toDouble()).toFloat()
                        if (d < bestDist) {
                            bestDist = d
                            activeHandle = idx
                        }
                    }

                    var isMultiTouch = false
                    var lastCloneScreenX = firstDown.position.x
                    var lastCloneScreenY = firstDown.position.y
                    val minCloneStepPx = 10.dp.toPx()

                    // Single-finger immediate action in 3D Clone mode if not grabbing a corner
                    if (activeHandle == -1 && currentCloneMode) {
                        val (docX, docY) = canvasView.screenToDoc(firstDown.position.x, firstDown.position.y)
                        if (currentPickingSource) {
                            if (isPointInQuad(docX, docY, currentCorners)) {
                                onVpSetSource(docX, docY)
                            } else {
                                // Clamp source cleanly to center of quad if tapped outside
                                val cx = currentCorners.map { it.first }.average().toFloat()
                                val cy = currentCorners.map { it.second }.average().toFloat()
                                onVpSetSource(cx, cy)
                            }
                        } else if (isPointInQuad(docX, docY, currentCorners)) {
                            onVpCloneStrokeStart(docX, docY)
                        }
                    }

                    while (true) {
                        val event = awaitPointerEvent()
                        val pressed = event.changes.filter { it.pressed }
                        if (pressed.isEmpty()) break

                        // 2-finger pinch zoom & pan passthrough to VulkanCanvasView!
                        if (pressed.size >= 2) {
                            isMultiTouch = true
                            activeHandle = -1
                            val zoom = event.calculateZoom()
                            val pan = event.calculatePan()
                            val centroid = event.calculateCentroid(useCurrent = true)
                            if (centroid != Offset.Unspecified) {
                                canvasView.applyExternalPinchPan(zoom, pan.x, pan.y, centroid.x, centroid.y)
                            }
                            event.changes.forEach { it.consume() }
                            continue
                        }

                        if (isMultiTouch) continue
                        val ch = pressed.first()
                        val pos = ch.position

                        if (activeHandle in 0..3) {
                            ch.consume()
                            val (docX, docY) = canvasView.screenToDoc(pos.x, pos.y)
                            onCornerMove(activeHandle, docX, docY)
                        } else if (currentCloneMode && !currentPickingSource) {
                            val dist = hypot((pos.x - lastCloneScreenX).toDouble(), (pos.y - lastCloneScreenY).toDouble()).toFloat()
                            if (dist >= minCloneStepPx) {
                                ch.consume()
                                lastCloneScreenX = pos.x
                                lastCloneScreenY = pos.y
                                val (docX, docY) = canvasView.screenToDoc(pos.x, pos.y)
                                if (isPointInQuad(docX, docY, currentCorners)) {
                                    onVpCloneStrokeAppend(docX, docY)
                                }
                            }
                        }
                    }
                }
            }
    ) {
        val quadPath = remember { Path() }
    val strokePath = remember { Path() }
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
            quadPath.reset()
            val path = quadPath.apply {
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

            // VP 3D clone source crosshair & live stroke trail
            if (isVpCloneMode) {
                vpCloneSource?.let { (sxDoc, syDoc) ->
                    val (sx, sy) = canvasView.docToScreen(sxDoc, syDoc)
                    val c = Offset(sx, sy)
                    drawCircle(Color(0xFF22C55E), radius = 14f, center = c, style = Stroke(width = 3f))
                    drawLine(Color(0xFF22C55E), Offset(sx - 18f, sy), Offset(sx + 18f, sy), strokeWidth = 2f)
                    drawLine(Color(0xFF22C55E), Offset(sx, sy - 18f), Offset(sx, sy + 18f), strokeWidth = 2f)
                }
                vpCloneStrokes.forEach { stroke ->
                    if (stroke.size >= 2) {
                        strokePath.reset()
                    val p = strokePath
                        stroke.forEachIndexed { i, (pxDoc, pyDoc) ->
                            val (px, py) = canvasView.docToScreen(pxDoc, pyDoc)
                            if (i == 0) p.moveTo(px, py) else p.lineTo(px, py)
                        }
                        drawPath(p, StudioDesignTokens.Accent.copy(alpha = 0.85f), style = Stroke(width = 3f))
                    } else if (stroke.size == 1) {
                        val (px, py) = canvasView.docToScreen(stroke[0].first, stroke[0].second)
                        drawCircle(StudioDesignTokens.Accent, radius = 7f, center = Offset(px, py))
                    }
                }
            }
        }
    }
}
