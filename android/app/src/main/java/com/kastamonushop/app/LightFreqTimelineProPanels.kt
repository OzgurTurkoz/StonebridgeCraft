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
import androidx.compose.foundation.gestures.calculateRotation
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.ui.canvas.VulkanCanvasView
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyFrequencySeparationPro
import com.kastamonushop.app.viewmodel.applyLocalLightMaskPro
import com.kastamonushop.app.viewmodel.applyPatternFillPro
import com.kastamonushop.app.viewmodel.definePatternPro
import com.kastamonushop.app.viewmodel.deletePatternPro
import com.kastamonushop.app.viewmodel.renamePatternPro
import com.kastamonushop.app.viewmodel.timelineAddFrameLayerPro
import com.kastamonushop.app.viewmodel.timelineCreateOrUpdatePro
import com.kastamonushop.app.viewmodel.timelineRestoreLayerVisibilitiesPro
import com.kastamonushop.app.viewmodel.timelineSetFramePro
import com.kastamonushop.app.viewmodel.updateProxyFrequencySeparationPro
import com.kastamonushop.app.viewmodel.updateProxyLocalLightMaskPro
import com.kastamonushop.app.viewmodel.updateProxyPatternFillPro
import com.kastamonushop.app.viewmodel.listPatternsAsync
import com.kastamonushop.app.viewmodel.timelineInfoAsync
import kotlinx.coroutines.delay
import kotlin.math.hypot
import kotlin.math.roundToInt

/**
 * Parça 12 (v2.9.12 — 2. Parça):
 *  1. Bölgesel Işık Maskesi (Doğrusal & Radyal — Tahribatsız Katman + Maske)
 *  2. Frekans Ayrıştırma (Canlı Yarıçap Önizlemeli 2 Katmanlı Rötuş)
 *  3. Desen Tanımla & Desen Dolgu Katmanı (pattern_cmds / pattern_fill_cmds)
 *  4. Kare Animasyon Zaman Çizelgesi & Offline GIF Dışa Aktarma (timeline_cmds + GIF89a)
 */
@Composable
internal fun LightFreqTimelinePanelHost(
    panel: BottomPanel,
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onExportGifRequest: () -> Unit,
    onImportPat: () -> Unit = {},
    onExportPat: () -> Unit = {}
) {
    val closeToDock = {
        s.requestCloseActivePanelAction?.invoke() ?: run {
            s.tlPlaying = false
            vm.endProxyPreview()
            s.activePanel = BottomPanel.DOCK
            s.activeWorkspaceV2 = s.lastWorkspaceV2
        }
    }
    val commitToDock = {
        s.tlPlaying = false
        s.activePanel = BottomPanel.DOCK
        s.activeWorkspaceV2 = null
    }
    when (panel) {
        BottomPanel.LOCAL_LIGHT_MASK_PRO_EDIT -> LocalLightMaskProPanel(vm, s, closeToDock, commitToDock)
        BottomPanel.FREQ_SEP_PRO_EDIT -> FrequencySeparationProPanel(vm, s, closeToDock, commitToDock)
        BottomPanel.PATTERN_FILL_PRO_EDIT -> PatternFillProPanel(vm, s, onImportPat, onExportPat, closeToDock, commitToDock)
        BottomPanel.TIMELINE_ANIM_PRO_EDIT -> TimelineAnimProPanel(vm, state, s, closeToDock, onExportGifRequest)
        else -> Unit
    }
}

// =============================================================================
// 1. BÖLGESEL IŞIK MASKESİ PRO (Doğrusal & Radyal, Tahribatsız Katman + Maske)
// =============================================================================
@Composable
private fun LocalLightMaskProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    DisposableEffect(Unit) {
        onDispose { vm.endProxyPreview() }
    }

    LaunchedEffect(
        s.llmMode, s.llmX0, s.llmY0, s.llmX1, s.llmY1,
        s.llmFeather, s.llmInvert,
        s.llmExposure, s.llmContrast, s.llmWarmth, s.llmSaturation, s.llmClarity
    ) {
        vm.updateProxyLocalLightMaskPro(
            mode = s.llmMode,
            x0 = s.llmX0, y0 = s.llmY0, x1 = s.llmX1, y1 = s.llmY1,
            feather = s.llmFeather, invert = s.llmInvert,
            exposure = s.llmExposure, contrast = s.llmContrast,
            warmth = s.llmWarmth, saturation = s.llmSaturation, clarity = s.llmClarity
        )
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 250.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        BottomEditorHeader(
            title = "Bölgesel Işık Maskesi",
            subtitle = "Tuvaldeki 2 tutamacı sürükle · Tahribatsız katman + maske ekler",
            applyLabel = "Katman Ekle",
            onClose = onClose,
            onApply = {
                vm.applyLocalLightMaskPro(
                    mode = s.llmMode,
                    x0 = s.llmX0, y0 = s.llmY0, x1 = s.llmX1, y1 = s.llmY1,
                    feather = s.llmFeather, invert = s.llmInvert,
                    exposure = s.llmExposure, contrast = s.llmContrast,
                    warmth = s.llmWarmth, saturation = s.llmSaturation, clarity = s.llmClarity,
                    onSuccess = onCommitted
                )
            }
        )

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(
                selected = s.llmMode == "linear",
                onClick = { s.llmMode = "linear" },
                label = { Text("Doğrusal", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = s.llmMode == "radial",
                onClick = { s.llmMode = "radial" },
                label = { Text("Radyal", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = s.llmInvert,
                onClick = { s.llmInvert = !s.llmInvert },
                label = { Text(if (s.llmInvert) "Ters: Açık" else "Ters Çevir", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = s.llmTab == 0,
                onClick = { s.llmTab = 0 },
                label = { Text("Işık", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = s.llmTab == 1,
                onClick = { s.llmTab = 1 },
                label = { Text("Detay & Geçiş", fontSize = 10.5.sp) }
            )
        }

        if (s.llmTab == 0) {
            CompactSliderRow(
                label = "Pozlama (EV)",
                value = s.llmExposure,
                range = -2.5f..2.5f,
                defaultValue = 0f,
                valueText = String.format("%+.2f", s.llmExposure),
                onChange = { s.llmExposure = it }
            )
            CompactSliderRow(
                label = "Kontrast",
                value = s.llmContrast,
                range = -1f..1f,
                defaultValue = 0f,
                valueText = "${(s.llmContrast * 100).roundToInt()}%",
                onChange = { s.llmContrast = it }
            )
            CompactSliderRow(
                label = "Sıcaklık",
                value = s.llmWarmth,
                range = -1f..1f,
                defaultValue = 0f,
                valueText = "${(s.llmWarmth * 100).roundToInt()}",
                onChange = { s.llmWarmth = it }
            )
        } else {
            CompactSliderRow(
                label = "Doygunluk",
                value = s.llmSaturation,
                range = -1f..1f,
                defaultValue = 0f,
                valueText = "${(s.llmSaturation * 100).roundToInt()}%",
                onChange = { s.llmSaturation = it }
            )
            CompactSliderRow(
                label = "Netlik (Clarity)",
                value = s.llmClarity,
                range = -1f..1f,
                defaultValue = 0f,
                valueText = "${(s.llmClarity * 100).roundToInt()}%",
                onChange = { s.llmClarity = it }
            )
            CompactSliderRow(
                label = "Geçiş Yumuşaklığı",
                value = s.llmFeather,
                range = 0.05f..1f,
                defaultValue = 0.45f,
                valueText = "${(s.llmFeather * 100).roundToInt()}%",
                onChange = { s.llmFeather = it }
            )
        }
    }
}

// =============================================================================
// 2. FREKANS AYRIŞTIRMA PRO (Frequency Separation)
// =============================================================================
@Composable
private fun FrequencySeparationProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    DisposableEffect(Unit) {
        onDispose { vm.endProxyPreview() }
    }

    LaunchedEffect(s.fsRadiusPx, s.fsPreviewMode) {
        vm.updateProxyFrequencySeparationPro(s.fsRadiusPx, s.fsPreviewMode)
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
            title = "Frekans Ayrıştırma",
            subtitle = "Onaylayınca Düşük (Renk) + Yüksek (Doku · Linear Light) katmanları açılır",
            applyLabel = "Katmanları Oluştur",
            onClose = onClose,
            onApply = {
                vm.applyFrequencySeparationPro(s.fsRadiusPx, onSuccess = onCommitted)
            }
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            listOf("combined" to "Birleşik", "low" to "Düşük (Renk/Ton)", "high" to "Yüksek (Doku)").forEach { (id, lbl) ->
                ProPill(
                    selected = s.fsPreviewMode == id,
                    onClick = { s.fsPreviewMode = id },
                    label = { Text(lbl, fontSize = 10.5.sp) }
                )
            }
        }

        CompactSliderRow(
            label = "Bulanıklık Yarıçapı (px)",
            value = s.fsRadiusPx,
            range = 1f..24f,
            defaultValue = 4f,
            valueText = "${s.fsRadiusPx.roundToInt()} px",
            onChange = { s.fsRadiusPx = it }
        )
    }
}

// =============================================================================
// 3. DESEN TANIMLA & DESEN DOLGU KATMANI (pattern_cmds / pattern_fill_cmds)
// =============================================================================
@Composable
private fun PatternFillProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onImportPat: () -> Unit,
    onExportPat: () -> Unit,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    DisposableEffect(Unit) {
        onDispose { vm.endProxyPreview() }
    }

    val pushPatPreview: () -> Unit = {
        if (s.patSelectedId.isNotBlank()) {
            vm.updateProxyPatternFillPro(
                patternId = s.patSelectedId,
                scalePct = s.patScalePct,
                angleDeg = s.patAngleDeg,
                phaseX = s.patPhaseX,
                phaseY = s.patPhaseY,
                opacity = s.patOpacity
            )
        }
    }

    LaunchedEffect(Unit) {
        vm.listPatternsAsync { items ->
            s.patList = items
            if (items.isNotEmpty() && items.none { it.first == s.patSelectedId || it.second == s.patSelectedId }) {
                s.patSelectedId = items.first().first
            }
            pushPatPreview()
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        BottomEditorHeader(
            title = "Desen Dolgu & Tanımla",
            subtitle = "Kendi desenini kaydet veya tahribatsız Desen Dolgu katmanı ekle",
            applyLabel = "Katman Ekle",
            onClose = onClose,
            onApply = {
                vm.applyPatternFillPro(
                    patternId = s.patSelectedId,
                    scalePct = s.patScalePct,
                    angleDeg = s.patAngleDeg,
                    phaseX = s.patPhaseX,
                    phaseY = s.patPhaseY,
                    opacity = s.patOpacity,
                    onSuccess = onCommitted
                )
            }
        )

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(
                selected = true,
                onClick = {
                    val nm = "Özel Desen ${s.patList.size + 1}"
                    vm.definePatternPro(nm) { newId ->
                        vm.listPatternsAsync { items ->
                            s.patList = items
                            if (!newId.isNullOrBlank()) s.patSelectedId = newId
                            pushPatPreview()
                        }
                    }
                },
                label = { Text("+ Tanımla", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = false,
                onClick = onImportPat,
                label = { Text(".pat Yükle", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = false,
                onClick = onExportPat,
                label = { Text(".pat Aktar", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = true,
                onClick = {
                    val chosen = s.patSelectedId.ifBlank { s.patList.firstOrNull()?.first.orEmpty() }
                    if (chosen.isBlank()) {
                        vm.showStatus("Önce '+ Tanımla' veya '.pat Yükle' ile bir desen ekle", 3000L)
                    } else {
                        s.patSelectedId = chosen
                        vm.setTool(com.kastamonushop.app.viewmodel.ActiveTool.PATTERN_STAMP)
                        vm.showStatus("Desen Damgası Fırçası aktif — tuvalde seçili desenle boyayabilirsin", 2600L)
                        onClose()
                    }
                },
                label = { Text("Desen Damgası Fırçası", fontSize = 10.5.sp, fontWeight = FontWeight.Bold) }
            )
            ProPill(
                selected = s.patStampAligned,
                onClick = { s.patStampAligned = !s.patStampAligned },
                label = { Text(if (s.patStampAligned) "Hizalı ✓" else "Hizalı", fontSize = 10.sp) }
            )
            ProPill(
                selected = s.patStampImpressionist,
                onClick = { s.patStampImpressionist = !s.patStampImpressionist },
                label = { Text(if (s.patStampImpressionist) "Empresyonist ✓" else "Empresyonist", fontSize = 10.sp) }
            )
            if (s.patSelectedId.isNotBlank()) {
                ProPill(
                    selected = false,
                    onClick = {
                        val curName = s.patList.firstOrNull { it.first == s.patSelectedId }?.second ?: "Desen"
                        val nextName = if (curName.endsWith(" ★")) curName.removeSuffix(" ★") else "$curName ★"
                        vm.renamePatternPro(s.patSelectedId, nextName) {
                            vm.listPatternsAsync { items -> s.patList = items }
                        }
                    },
                    label = { Text("★ İşaretle", fontSize = 10.sp) }
                )
                ProPill(
                    selected = false,
                    onClick = {
                        vm.deletePatternPro(s.patSelectedId) {
                            vm.listPatternsAsync { items ->
                                s.patList = items
                                if (items.isNotEmpty()) s.patSelectedId = items.first().first
                                pushPatPreview()
                            }
                        }
                    },
                    label = { Text("Seçiliyi Sil", fontSize = 10.5.sp) }
                )
            }
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            val shown = if (s.patList.isNotEmpty()) s.patList else listOf(
                "Checkerboard" to "Dama",
                "Diagonal Lines" to "Çapraz Çizgi",
                "Dots" to "Nokta",
                "Grid" to "Izgara",
                "Bricks" to "Tuğla",
                "Weave" to "Dokuma",
                "Paper Noise" to "Kağıt Dokusu"
            )
            shown.forEach { (id, name) ->
                ProPill(
                    selected = s.patSelectedId == id || s.patSelectedId == name,
                    onClick = { s.patSelectedId = id; pushPatPreview() },
                    label = { Text(name, fontSize = 10.5.sp) }
                )
            }
        }

        CompactSliderRow(
            label = "Ölçek (%)",
            value = s.patScalePct,
            range = 10f..400f,
            defaultValue = 100f,
            valueText = "${s.patScalePct.roundToInt()}%",
            onChange = { s.patScalePct = it; pushPatPreview() }
        )
        CompactSliderRow(
            label = "Açı (°)",
            value = s.patAngleDeg,
            range = -180f..180f,
            defaultValue = 0f,
            valueText = "${s.patAngleDeg.roundToInt()}°",
            onChange = { s.patAngleDeg = it; pushPatPreview() }
        )
        CompactSliderRow(
            label = "Opaklık",
            value = s.patOpacity,
            range = 0.05f..1f,
            defaultValue = 0.85f,
            valueText = "${(s.patOpacity * 100).roundToInt()}%",
            onChange = { s.patOpacity = it; pushPatPreview() }
        )
        CompactSliderRow(
            label = "Yatay Kaydır (X)",
            value = s.patPhaseX,
            range = -200f..200f,
            defaultValue = 0f,
            valueText = "${s.patPhaseX.roundToInt()} px",
            onChange = { s.patPhaseX = it; pushPatPreview() }
        )
        CompactSliderRow(
            label = "Dikey Kaydır (Y)",
            value = s.patPhaseY,
            range = -200f..200f,
            defaultValue = 0f,
            valueText = "${s.patPhaseY.roundToInt()} px",
            onChange = { s.patPhaseY = it; pushPatPreview() }
        )
    }
}

// =============================================================================
// 4. KARE ANİMASYON ZAMAN ÇİZELGESİ & OFFLINE GIF DIŞA AKTARMA
// =============================================================================
@Composable
private fun TimelineAnimProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit,
    onExportGifRequest: () -> Unit
) {
    val initialVisibleLayerIds = remember {
        state.layers.filter { it.visible }.map { it.id }
    }
    val initialAllLayerIds = remember {
        state.layers.map { it.id }.toSet()
    }
    var userExplicitlyShowedAll by remember { mutableStateOf(false) }
    val latestLayers by rememberUpdatedState(state.layers)

    DisposableEffect(Unit) {
        onDispose {
            s.tlPlaying = false
            if (!userExplicitlyShowedAll) {
                val newlyAddedIds = latestLayers.filter { it.id !in initialAllLayerIds }.map { it.id }
                val toRestore = (initialVisibleLayerIds + newlyAddedIds).distinct()
                if (toRestore.isNotEmpty()) {
                    vm.timelineRestoreLayerVisibilitiesPro(toRestore, showAll = false)
                }
            }
        }
    }

    LaunchedEffect(Unit) {
        vm.timelineInfoAsync { active, fps, cur, dur ->
            s.tlActive = active
            s.tlFps = fps.coerceIn(1f, 30f)
            s.tlCurrentFrame = cur
            s.tlDuration = dur.coerceAtLeast(state.layers.size.coerceAtLeast(1))
            if (!active) {
                vm.timelineCreateOrUpdatePro(s.tlDuration, s.tlFps, exists = false) {
                    s.tlActive = true
                }
            }
        }
    }

    val totalFrames = if (s.tlUseLayersAsFrames) state.layers.size.coerceAtLeast(1) else s.tlDuration.coerceAtLeast(1)

    LaunchedEffect(s.tlPlaying, s.tlFps, totalFrames, s.tlLoop, s.tlUseLayersAsFrames) {
        while (s.tlPlaying && totalFrames > 0) {
            val delayMs = (1000f / s.tlFps.coerceIn(1f, 30f)).toLong().coerceAtLeast(33L)
            delay(delayMs)
            val next = s.tlCurrentFrame + 1
            if (next >= totalFrames) {
                if (s.tlLoop) {
                    s.tlCurrentFrame = 0
                } else {
                    s.tlPlaying = false
                    break
                }
            } else {
                s.tlCurrentFrame = next
            }
            vm.timelineSetFramePro(s.tlCurrentFrame, s.tlUseLayersAsFrames)
        }
    }

    Column(
        modifier = Modifier.heightIn(max = 280.dp)
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        BottomEditorHeader(
            title = "Kare Animasyon & GIF",
            subtitle = "Kare ${s.tlCurrentFrame + 1}/$totalFrames · ${s.tlFps.roundToInt()} FPS · Offline GIF89a",
            applyLabel = "GIF Kaydet",
            onClose = onClose,
            onApply = {
                s.tlPlaying = false
                onExportGifRequest()
            }
        )

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(
                selected = s.tlPlaying,
                onClick = { s.tlPlaying = !s.tlPlaying },
                label = { Text(if (s.tlPlaying) "Durdur" else "Oynat", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = false,
                onClick = {
                    s.tlPlaying = false
                    vm.timelineAddFrameLayerPro(duplicateCurrent = true) { newCount ->
                        s.tlDuration = newCount
                        s.tlCurrentFrame = (newCount - 1).coerceAtLeast(0)
                    }
                },
                label = { Text("+ Kare Çoğalt", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = false,
                onClick = {
                    s.tlPlaying = false
                    vm.timelineAddFrameLayerPro(duplicateCurrent = false) { newCount ->
                        s.tlDuration = newCount
                        s.tlCurrentFrame = (newCount - 1).coerceAtLeast(0)
                    }
                },
                label = { Text("+ Boş Kare", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = s.tlLoop,
                onClick = { s.tlLoop = !s.tlLoop },
                label = { Text(if (s.tlLoop) "Döngü: Açık" else "Döngü: Kapalı", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = false,
                onClick = {
                    s.tlPlaying = false
                    userExplicitlyShowedAll = true
                    vm.timelineRestoreLayerVisibilitiesPro(emptyList(), showAll = true)
                },
                label = { Text("Tüm Katmanları Göster", fontSize = 10.5.sp) }
            )
        }

        // GIF export resolution selector (360px / 512px / 720px)
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("GIF Boyutu:", color = Color(0xFF9CA3AF), fontSize = 10.5.sp)
            listOf(360, 512, 720).forEach { dim ->
                ProPill(
                    selected = s.tlExportMaxDim == dim,
                    onClick = { s.tlExportMaxDim = dim },
                    label = { Text("${dim}px", fontSize = 10.5.sp) }
                )
            }
        }

        // Frame filmstrip
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            for (f in 0 until totalFrames) {
                val active = f == s.tlCurrentFrame
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .background(if (active) Color(0xFF2563EB) else Color(0xFF1F2937))
                        .border(1.dp, if (active) Color(0xFF93C5FD) else Color(0xFF374151), RoundedCornerShape(8.dp))
                        .clickable {
                            s.tlPlaying = false
                            s.tlCurrentFrame = f
                            vm.timelineSetFramePro(f, s.tlUseLayersAsFrames)
                        }
                        .padding(horizontal = 12.dp, vertical = 7.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = "K${f + 1}",
                        color = Color.White,
                        fontSize = 11.sp,
                        fontWeight = if (active) FontWeight.Bold else FontWeight.Normal
                    )
                }
            }
        }

        CompactSliderRow(
            label = "Hız (FPS)",
            value = s.tlFps,
            range = 1f..24f,
            defaultValue = 6f,
            valueText = "${s.tlFps.roundToInt()} FPS",
            onChange = {
                s.tlFps = it
                vm.timelineCreateOrUpdatePro(totalFrames, it, exists = s.tlActive)
            }
        )
    }
}

// =============================================================================
// ON-CANVAS OVERLAY: LocalLightMaskOverlay (2-Handle Drag + 2-Finger Zoom/Pan)
// =============================================================================
@Composable
internal fun LocalLightMaskOverlay(
    canvasView: VulkanCanvasView?,
    cameraTick: Int,
    docW: Float,
    docH: Float,
    mode: String,
    x0Norm: Float,
    y0Norm: Float,
    x1Norm: Float,
    y1Norm: Float,
    onHandlesChanged: (Float, Float, Float, Float) -> Unit
) {
    val curX0 by rememberUpdatedState(x0Norm)
    val curY0 by rememberUpdatedState(y0Norm)
    val curX1 by rememberUpdatedState(x1Norm)
    val curY1 by rememberUpdatedState(y1Norm)

    Canvas(
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(canvasView, docW, docH) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    val cv = canvasView ?: return@awaitEachGesture
                    val p0 = cv.docToScreen(curX0 * docW, curY0 * docH)
                    val p1 = cv.docToScreen(curX1 * docW, curY1 * docH)
                    val d0 = hypot(down.position.x - p0.first, down.position.y - p0.second)
                    val d1 = hypot(down.position.x - p1.first, down.position.y - p1.second)
                    val hitRadius = 64f
                    val dragIdx = when {
                        d0 <= hitRadius && d0 <= d1 -> 0
                        d1 <= hitRadius -> 1
                        else -> -1
                    }
                    while (true) {
                        val ev = awaitPointerEvent()
                        val pressed = ev.changes.filter { it.pressed }
                        if (pressed.isEmpty()) break
                        if (pressed.size >= 2) {
                            val zoom = ev.calculateZoom()
                            val pan = ev.calculatePan()
                            val centroid = ev.calculateCentroid(useCurrent = true)
                            val rotRad = Math.toRadians(ev.calculateRotation().toDouble()).toFloat()
                            cv.applyExternalPinchPan(zoom, pan.x, pan.y, centroid.x, centroid.y, rotRad)
                            ev.changes.forEach { it.consume() }
                        } else if (dragIdx >= 0) {
                            val ch = pressed.first()
                            val docPt = cv.screenToDoc(ch.position.x, ch.position.y)
                            val nx = (docPt.first / docW.coerceAtLeast(1f)).coerceIn(0f, 1f)
                            val ny = (docPt.second / docH.coerceAtLeast(1f)).coerceIn(0f, 1f)
                            if (dragIdx == 0) {
                                onHandlesChanged(nx, ny, curX1, curY1)
                            } else {
                                onHandlesChanged(curX0, curY0, nx, ny)
                            }
                            ch.consume()
                        }
                    }
                }
            }
    ) {
        @Suppress("UNUSED_VARIABLE")
        val tick = cameraTick
        val cv = canvasView ?: return@Canvas
        val p0 = cv.docToScreen(x0Norm * docW, y0Norm * docH)
        val p1 = cv.docToScreen(x1Norm * docW, y1Norm * docH)
        val s0 = Offset(p0.first, p0.second)
        val s1 = Offset(p1.first, p1.second)

        if (mode == "radial") {
            val r = hypot(s1.x - s0.x, s1.y - s0.y).coerceAtLeast(12f)
            drawCircle(
                color = Color(0xCC38BDF8),
                radius = r,
                center = s0,
                style = Stroke(width = 2.5f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(12f, 8f)))
            )
            drawLine(color = Color(0x99FFFFFF), start = s0, end = s1, strokeWidth = 2f)
        } else {
            drawLine(
                color = Color(0xEE38BDF8),
                start = s0,
                end = s1,
                strokeWidth = 3f,
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(14f, 8f))
            )
        }
        // Start handle (amber) & End handle (cyan)
        drawCircle(color = Color(0xFFF59E0B), radius = 15f, center = s0)
        drawCircle(color = Color.White, radius = 15f, center = s0, style = Stroke(width = 3f))
        drawCircle(color = Color(0xFF38BDF8), radius = 15f, center = s1)
        drawCircle(color = Color.White, radius = 15f, center = s1, style = Stroke(width = 3f))
    }
}
