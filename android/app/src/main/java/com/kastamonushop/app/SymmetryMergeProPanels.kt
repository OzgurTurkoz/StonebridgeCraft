package com.kastamonushop.app

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.ui.canvas.VulkanCanvasView
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applySymmetryFromPath
import com.kastamonushop.app.viewmodel.applySymmetryPro
import com.kastamonushop.app.viewmodel.runCropAndStraightenPro
import com.kastamonushop.app.viewmodel.runMergeToHdrPro
import com.kastamonushop.app.viewmodel.runPhotomergePro
import com.kastamonushop.app.viewmodel.listSavedPathsAsync
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * Isolated host for Parça 10 panels (Photomerge Panorama, Merge to HDR Pro, Auto Crop & Straighten, Symmetry & Mandala Pro).
 */
@Composable
internal fun SymmetryMergePanelHost(
    panel: BottomPanel,
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onPickPanoPhotos: () -> Unit = {},
    onPickHdrPhotos: () -> Unit = {}
) {
    val closeToDock: () -> Unit = {
        s.requestCloseActivePanelAction?.invoke() ?: run {
            s.singleFingerPanMode = false
            s.activePanel = BottomPanel.DOCK
            s.activeWorkspaceV2 = s.lastWorkspaceV2
        }
    }
    val commitToDock: () -> Unit = {
        s.singleFingerPanMode = false
        s.activePanel = BottomPanel.DOCK
        s.activeWorkspaceV2 = null
    }
    when (panel) {
        BottomPanel.PHOTOMERGE_PRO_EDIT -> PhotomergeProPanel(vm, s, onPickPanoPhotos, closeToDock, commitToDock)
        BottomPanel.HDR_PRO_EDIT -> MergeToHdrProPanel(vm, s, onPickHdrPhotos, closeToDock, commitToDock)
        BottomPanel.CROP_STRAIGHTEN_PRO_EDIT -> CropStraightenProPanel(vm, closeToDock, commitToDock)
        BottomPanel.SYMMETRY_PRO_EDIT -> SymmetryProPanel(vm, state, s, closeToDock, commitToDock)
        else -> Unit
    }
}

// =========================================================================
// 1. PHOTOMERGE PANORAMA PRO (file.automate.photomerge)
// =========================================================================
@Composable
private fun PhotomergeProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onPickPanoPhotos: () -> Unit,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    val context = LocalContext.current
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Panorama Birleştirme",
            subtitle = "Yan yana örtüşen en az 2 fotoğraf seçin",
            applyLabel = "Birleştir",
            onClose = onClose,
            onApply = {
                if (s.panoUris.size < 2) {
                    vm.showActionHud("En az 2 örtüşen fotoğraf seçmelisiniz", 2600L)
                } else {
                    vm.runPhotomergePro(
                        context = context,
                        uris = s.panoUris,
                        layout = s.panoLayout,
                        blend = s.panoBlend,
                        vignetteRemoval = s.panoVignette,
                        geometricCorrection = s.panoGeoCorrect,
                        contentAwareFill = s.panoContentFill,
                        focalLengthMm = s.panoFocalMm,
                        onSuccess = onCommitted
                    )
                }
            }
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(10.dp))
                    .background(StudioDesignTokens.Accent.copy(alpha = 0.22f))
                    .border(1.dp, StudioDesignTokens.Accent.copy(alpha = 0.65f), RoundedCornerShape(10.dp))
                    .clickable(onClick = onPickPanoPhotos)
                    .padding(horizontal = 12.dp, vertical = 7.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Icon(Icons.Default.PhotoLibrary, contentDescription = null, tint = StudioDesignTokens.Accent, modifier = Modifier.size(16.dp))
                Text("Fotoğraf Seç (${s.panoUris.size})", color = StudioDesignTokens.TextPrimary, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
            }
            if (s.panoUris.isNotEmpty()) {
                ProPill(
                    selected = false,
                    onClick = { s.panoUris = emptyList() },
                    label = { Text("Temizle", fontSize = 10.5.sp) }
                )
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            listOf(
                "auto" to "Otomatik",
                "perspective" to "Perspektif",
                "cylindrical" to "Silindirik",
                "spherical" to "Küresel",
                "collage" to "Kolaj",
                "reposition" to "Konumla"
            ).forEach { (id, lbl) ->
                ProPill(
                    selected = s.panoLayout == id,
                    onClick = { s.panoLayout = id },
                    label = { Text(lbl, fontSize = 10.5.sp) }
                )
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(
                selected = s.panoBlend,
                onClick = { s.panoBlend = !s.panoBlend },
                label = { Text(if (s.panoBlend) "Harmanla: AÇIK" else "Harmanla", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = s.panoVignette,
                onClick = { s.panoVignette = !s.panoVignette },
                label = { Text(if (s.panoVignette) "Vinyet Kaldır: AÇIK" else "Vinyet Kaldır", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = s.panoGeoCorrect,
                onClick = { s.panoGeoCorrect = !s.panoGeoCorrect },
                label = { Text(if (s.panoGeoCorrect) "Geometrik Düzelt: AÇIK" else "Geometrik Düzelt", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = s.panoContentFill,
                onClick = { s.panoContentFill = !s.panoContentFill },
                label = { Text(if (s.panoContentFill) "Kenar Doldur: AÇIK" else "Kenar Doldur", fontSize = 10.5.sp) }
            )
        }

        CompactSliderRow(
            label = "Odak (35mm)",
            valueText = if (s.panoFocalMm <= 1f) "Oto" else "${s.panoFocalMm.roundToInt()} mm",
            value = s.panoFocalMm,
            range = 0f..200f,
            defaultValue = 0f,
            onChange = { s.panoFocalMm = it },
            onReset = { s.panoFocalMm = 0f }
        )
    }
}

// =========================================================================
// 2. MERGE TO HDR PRO — COMPACT 3-TAB STUDIO LAYOUT (Temel | Ton | Renk)
// =========================================================================
@Composable
private fun MergeToHdrProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onPickHdrPhotos: () -> Unit,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    val context = LocalContext.current
    var hdrTab by remember { mutableIntStateOf(0) } // 0=Temel, 1=Ton, 2=Renk

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "HDR Pro Birleştirme",
            subtitle = "Farklı pozlamada 2+ fotoğraf seçin (boyut otomatik eşitlenir)",
            applyLabel = "Birleştir",
            onClose = onClose,
            onApply = {
                if (s.hdrUris.size < 2) {
                    vm.showActionHud("Önce 'Pozlama Seç' ile en az 2 fotoğraf seçin", 2600L)
                } else {
                    vm.runMergeToHdrPro(
                        context = context,
                        uris = s.hdrUris,
                        align = s.hdrAlign,
                        removeGhosts = s.hdrRemoveGhosts,
                        mode = s.hdrMode,
                        method = s.hdrMethod,
                        radius = s.hdrRadius,
                        strength = s.hdrStrength,
                        gamma = s.hdrGamma,
                        exposure = s.hdrExposure,
                        detail = s.hdrDetail,
                        shadow = s.hdrShadow,
                        highlight = s.hdrHighlight,
                        vibrance = s.hdrVibrance,
                        saturation = s.hdrSaturation,
                        onSuccess = onCommitted
                    )
                }
            }
        )

        // Compact picker + 3-tab switcher in a single sleek row
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(9.dp))
                    .background(StudioDesignTokens.Accent.copy(alpha = 0.22f))
                    .border(1.dp, StudioDesignTokens.Accent.copy(alpha = 0.65f), RoundedCornerShape(9.dp))
                    .clickable(onClick = onPickHdrPhotos)
                    .padding(horizontal = 10.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp)
            ) {
                Icon(Icons.Default.HdrOn, contentDescription = null, tint = StudioDesignTokens.Accent, modifier = Modifier.size(15.dp))
                Text("Pozlama Seç (${s.hdrUris.size})", color = StudioDesignTokens.TextPrimary, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
            }
            if (s.hdrUris.isNotEmpty()) {
                ProPill(selected = false, onClick = { s.hdrUris = emptyList() }, label = { Text("Temizle", fontSize = 10.sp) })
            }
            listOf(0 to "Temel", 1 to "Ton", 2 to "Renk").forEach { (idx, lbl) ->
                ProPill(
                    selected = hdrTab == idx,
                    onClick = { hdrTab = idx },
                    label = { Text(lbl, fontSize = 10.5.sp) }
                )
            }
        }

        when (hdrTab) {
            0 -> {
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    ProPill(
                        selected = s.hdrAlign,
                        onClick = { s.hdrAlign = !s.hdrAlign },
                        label = { Text(if (s.hdrAlign) "Hizala: AÇIK" else "Hizala", fontSize = 10.5.sp) }
                    )
                    ProPill(
                        selected = s.hdrRemoveGhosts,
                        onClick = { s.hdrRemoveGhosts = !s.hdrRemoveGhosts },
                        label = { Text(if (s.hdrRemoveGhosts) "Hayalet Kaldır: AÇIK" else "Hayalet Kaldır", fontSize = 10.5.sp) }
                    )
                    listOf("8" to "8-bit", "16" to "16-bit", "32" to "32-bit").forEach { (m, lbl) ->
                        ProPill(
                            selected = s.hdrMode == m,
                            onClick = { s.hdrMode = m },
                            label = { Text(lbl, fontSize = 10.5.sp) }
                        )
                    }
                }
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    listOf(
                        "localAdaptation" to "Yerel Uyum",
                        "exposureGamma" to "Pozlama/Gama",
                        "highlightCompression" to "Parlaklık Sıkıştır",
                        "equalizeHistogram" to "Histogram"
                    ).forEach { (id, lbl) ->
                        ProPill(
                            selected = s.hdrMethod == id,
                            onClick = { s.hdrMethod = id },
                            label = { Text(lbl, fontSize = 10.5.sp) }
                        )
                    }
                }
                Text(
                    text = "Ayarları seçip 'Birleştir'e dokunun. Sonuç tek adımda Geri tuşuyla geri alınabilir.",
                    color = StudioDesignTokens.TextMuted,
                    fontSize = 10.5.sp
                )
            }
            1 -> {
                CompactSliderRow(
                    label = "Detay",
                    valueText = "${s.hdrDetail.roundToInt()}%",
                    value = s.hdrDetail,
                    range = -100f..300f,
                    defaultValue = 0f,
                    onChange = { s.hdrDetail = it },
                    onReset = { s.hdrDetail = 0f }
                )
                CompactSliderRow(
                    label = "Güç",
                    valueText = "%.2f".format(s.hdrStrength),
                    value = s.hdrStrength,
                    range = 0.1f..4.0f,
                    defaultValue = 0.52f,
                    onChange = { s.hdrStrength = it },
                    onReset = { s.hdrStrength = 0.52f }
                )
                CompactSliderRow(
                    label = "Pozlama",
                    valueText = "%+.2f".format(s.hdrExposure),
                    value = s.hdrExposure,
                    range = -5f..5f,
                    defaultValue = 0f,
                    onChange = { s.hdrExposure = it },
                    onReset = { s.hdrExposure = 0f }
                )
                CompactSliderRow(
                    label = "Gama",
                    valueText = "%.2f".format(s.hdrGamma),
                    value = s.hdrGamma,
                    range = 0.1f..2.0f,
                    defaultValue = 1.0f,
                    onChange = { s.hdrGamma = it },
                    onReset = { s.hdrGamma = 1.0f }
                )
                CompactSliderRow(
                    label = "Yarıçap",
                    valueText = "${s.hdrRadius.roundToInt()} px",
                    value = s.hdrRadius,
                    range = 1f..150f,
                    defaultValue = 7f,
                    onChange = { s.hdrRadius = it },
                    onReset = { s.hdrRadius = 7f }
                )
            }
            else -> {
                CompactSliderRow(
                    label = "Gölge",
                    valueText = "${s.hdrShadow.roundToInt()}",
                    value = s.hdrShadow,
                    range = -100f..100f,
                    defaultValue = 0f,
                    onChange = { s.hdrShadow = it },
                    onReset = { s.hdrShadow = 0f }
                )
                CompactSliderRow(
                    label = "Parlaklık",
                    valueText = "${s.hdrHighlight.roundToInt()}",
                    value = s.hdrHighlight,
                    range = -100f..100f,
                    defaultValue = 0f,
                    onChange = { s.hdrHighlight = it },
                    onReset = { s.hdrHighlight = 0f }
                )
                CompactSliderRow(
                    label = "Canlılık",
                    valueText = "${s.hdrVibrance.roundToInt()}",
                    value = s.hdrVibrance,
                    range = -100f..100f,
                    defaultValue = 0f,
                    onChange = { s.hdrVibrance = it },
                    onReset = { s.hdrVibrance = 0f }
                )
                CompactSliderRow(
                    label = "Doygunluk",
                    valueText = "${s.hdrSaturation.roundToInt()}",
                    value = s.hdrSaturation,
                    range = -100f..100f,
                    defaultValue = 0f,
                    onChange = { s.hdrSaturation = it },
                    onReset = { s.hdrSaturation = 0f }
                )
            }
        }
    }
}

// =========================================================================
// 3. AUTO CROP & STRAIGHTEN PRO — CLEAR GUIDANCE BEFORE RUNNING
// =========================================================================
@Composable
private fun CropStraightenProPanel(
    vm: EditorViewModel,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 220.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Oto Kırp & Düzleştir (Tarama)",
            subtitle = "Düz zemin üzerindeki taranmış fotoğraflar için",
            applyLabel = "Tara ve Düzelt",
            onClose = onClose,
            onApply = { vm.runCropAndStraightenPro(onSuccess = onCommitted) }
        )
        Text(
            text = "Beyaz veya tekdüze arka plan üzerine taranmış/dizilmiş eğik fotoğrafı otomatik algılayıp düzeltir. Normal portre veya manzara fotoğraflarında arka planı zemin sanıp kesebilir. Beğenmezsen üstteki Geri tuşuyla anında geri alabilirsin.",
            color = StudioDesignTokens.TextMuted,
            fontSize = 11.sp,
            lineHeight = 15.sp
        )
    }
}

// =========================================================================
// 4. LIVE SYMMETRY & MANDALA PRO (paint.setSymmetry + Radial/Mandala + Path)
// =========================================================================
@Composable
private fun SymmetryProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    val docW = (state.docInfo?.width ?: 2048u).toFloat()
    val docH = (state.docInfo?.height ?: 2048u).toFloat()
    var savedPaths by remember { mutableStateOf<List<String>>(emptyList()) }
    LaunchedEffect(Unit) {
        if (s.symMode == "off") {
            s.symCenterXNorm = 0.5f
            s.symCenterYNorm = 0.5f
        }
    }
    LaunchedEffect(state.docInfo?.name, state.docInfo?.width, state.docInfo?.height, state.layers.size) {
        vm.listSavedPathsAsync { savedPaths = it }
    }

    val syncSymmetry: () -> Unit = {
        vm.applySymmetryPro(
            mode = s.symMode,
            centerX = s.symCenterXNorm * docW,
            centerY = s.symCenterYNorm * docH,
            rotationDeg = s.symRotationDeg,
            segments = s.symSegments
        )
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
            title = "Canlı Simetri & Mandala Pro",
            subtitle = "Fırça, kalem ve silgi için canlı yansıtma",
            applyLabel = "Fırçayla Çiz",
            onClose = onClose,
            onApply = {
                if (s.symMode != "path") syncSymmetry()
                vm.setTool(ActiveTool.BRUSH)
                onCommitted()
            }
        )

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            listOf(
                "off" to "Kapalı",
                "vertical" to "Dikey",
                "horizontal" to "Yatay",
                "dual" to "Çift Eksen",
                "diagonal" to "Çapraz",
                "radial" to "Radyal",
                "mandala" to "Mandala"
            ).forEach { (id, lbl) ->
                ProPill(
                    selected = s.symMode == id,
                    onClick = {
                        s.symMode = id
                        s.symPathLabel = null
                        syncSymmetry()
                    },
                    label = { Text(lbl, fontSize = 10.5.sp) }
                )
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(
                selected = s.symMode == "path" && s.symPathLabel == "work",
                onClick = {
                    vm.applySymmetryFromPath("work") { ok ->
                        if (ok) {
                            s.symMode = "path"
                            s.symPathLabel = "work"
                        }
                    }
                },
                label = { Text("Kalem Yolundan", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = s.symMode == "path" && s.symPathLabel == "layer",
                onClick = {
                    vm.applySymmetryFromPath("layer") { ok ->
                        if (ok) {
                            s.symMode = "path"
                            s.symPathLabel = "layer"
                        }
                    }
                },
                label = { Text("Şekil Katmanından", fontSize = 10.5.sp) }
            )
            savedPaths.forEach { pName ->
                ProPill(
                    selected = s.symMode == "path" && s.symPathLabel == pName,
                    onClick = {
                        vm.applySymmetryFromPath(pName) { ok ->
                            if (ok) {
                                s.symMode = "path"
                                s.symPathLabel = pName
                            }
                        }
                    },
                    label = { Text("Yol: $pName", fontSize = 10.5.sp) }
                )
            }
            ProPill(
                selected = s.symShowGuide,
                onClick = { s.symShowGuide = !s.symShowGuide },
                label = { Text(if (s.symShowGuide) "Kılavuz: AÇIK" else "Kılavuz: Kapalı", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = false,
                onClick = {
                    s.symCenterXNorm = 0.5f
                    s.symCenterYNorm = 0.5f
                    s.symRotationDeg = 0f
                    if (s.symMode != "off" && s.symMode != "path") syncSymmetry()
                },
                label = { Text("Ortala", fontSize = 10.5.sp) }
            )
        }

        if (s.symMode == "radial" || s.symMode == "mandala") {
            val maxSeg = if (s.symMode == "mandala") 12f else 16f
            CompactSliderRow(
                label = if (s.symMode == "mandala") "Mandala Kol" else "Radyal Kol",
                valueText = "${s.symSegments}",
                value = s.symSegments.toFloat(),
                range = 2f..maxSeg,
                defaultValue = 6f,
                onChange = {
                    s.symSegments = it.roundToInt().coerceIn(2, maxSeg.toInt())
                    syncSymmetry()
                },
                onReset = {
                    s.symSegments = 6
                    syncSymmetry()
                }
            )
        }

        if (s.symMode != "off" && s.symMode != "path") {
            CompactSliderRow(
                label = "Eksen Açısı",
                valueText = "${s.symRotationDeg.roundToInt()}°",
                value = s.symRotationDeg,
                range = 0f..360f,
                defaultValue = 0f,
                onChange = {
                    s.symRotationDeg = it
                    syncSymmetry()
                },
                onReset = {
                    s.symRotationDeg = 0f
                    syncSymmetry()
                }
            )
            CompactSliderRow(
                label = "Merkez X",
                valueText = "${(s.symCenterXNorm * 100f).roundToInt()}%",
                value = s.symCenterXNorm,
                range = 0.05f..0.95f,
                defaultValue = 0.5f,
                onChange = {
                    s.symCenterXNorm = it
                    syncSymmetry()
                },
                onReset = {
                    s.symCenterXNorm = 0.5f
                    syncSymmetry()
                }
            )
            CompactSliderRow(
                label = "Merkez Y",
                valueText = "${(s.symCenterYNorm * 100f).roundToInt()}%",
                value = s.symCenterYNorm,
                range = 0.05f..0.95f,
                defaultValue = 0.5f,
                onChange = {
                    s.symCenterYNorm = it
                    syncSymmetry()
                },
                onReset = {
                    s.symCenterYNorm = 0.5f
                    syncSymmetry()
                }
            )
        }
    }
}

// =========================================================================
// 5. ON-CANVAS SYMMETRY GUIDE OVERLAY (touch-transparent while painting!)
// =========================================================================
@Composable
internal fun SymmetryGuideOverlay(
    canvasView: VulkanCanvasView?,
    cameraTick: Int,
    docW: Float,
    docH: Float,
    mode: String,
    centerXNorm: Float,
    centerYNorm: Float,
    rotationDeg: Float,
    segments: Int,
    draggable: Boolean,
    onCenterDragged: (Float, Float) -> Unit
) {
    if (canvasView == null || mode == "off" || mode == "path") return
    val currentDocW by rememberUpdatedState(docW)
    val currentDocH by rememberUpdatedState(docH)
    val currentCx by rememberUpdatedState(centerXNorm)
    val currentCy by rememberUpdatedState(centerYNorm)
    val currentOnDrag by rememberUpdatedState(onCenterDragged)

    val mod = if (draggable) {
        Modifier
            .fillMaxSize()
            .pointerInput(canvasView) {
                detectDragGestures { change, dragAmount ->
                    val (sx, sy) = canvasView.docToScreen(currentCx * currentDocW, currentCy * currentDocH)
                    val hit = hypot((change.position.x - sx).toDouble(), (change.position.y - sy).toDouble())
                    if (hit < 56.0) {
                        change.consume()
                        val (nxDoc, nyDoc) = canvasView.screenToDoc(sx + dragAmount.x, sy + dragAmount.y)
                        currentOnDrag(
                            (nxDoc / currentDocW.coerceAtLeast(1f)).coerceIn(0.05f, 0.95f),
                            (nyDoc / currentDocH.coerceAtLeast(1f)).coerceIn(0.05f, 0.95f)
                        )
                    }
                }
            }
    } else {
        Modifier.fillMaxSize()
    }

    val dash = remember { PathEffect.dashPathEffect(floatArrayOf(12f, 8f), 0f) }
    Canvas(modifier = mod) {
        if (cameraTick < 0) return@Canvas
        val (cx, cy) = canvasView.docToScreen(centerXNorm * docW, centerYNorm * docH)
        val diag = hypot(size.width.toDouble(), size.height.toDouble()).toFloat().coerceAtLeast(400f)
        val lineColor = if (mode == "mandala") Color(0xFFF59E0B) else Color(0xFF38BDF8)

        fun drawAxis(angleDeg: Float, alpha: Float = 0.85f) {
            val rad = Math.toRadians(angleDeg.toDouble())
            val dx = cos(rad).toFloat() * diag
            val dy = sin(rad).toFloat() * diag
            drawLine(
                color = lineColor.copy(alpha = alpha),
                start = Offset(cx - dx, cy - dy),
                end = Offset(cx + dx, cy + dy),
                strokeWidth = 2.2f,
                pathEffect = dash
            )
        }

        when (mode) {
            "vertical" -> drawAxis(90f + rotationDeg)
            "horizontal" -> drawAxis(0f + rotationDeg)
            "diagonal" -> drawAxis(45f + rotationDeg)
            "dual" -> {
                drawAxis(90f + rotationDeg)
                drawAxis(0f + rotationDeg)
            }
            "radial", "mandala" -> {
                val n = segments.coerceIn(2, 16)
                val step = 360f / n.toFloat()
                for (k in 0 until n) {
                    val rad = Math.toRadians((rotationDeg + k * step).toDouble())
                    val dx = cos(rad).toFloat() * diag
                    val dy = sin(rad).toFloat() * diag
                    drawLine(
                        color = lineColor.copy(alpha = 0.78f),
                        start = Offset(cx, cy),
                        end = Offset(cx + dx, cy + dy),
                        strokeWidth = 2f,
                        pathEffect = dash
                    )
                }
            }
        }

        if (draggable) {
            drawCircle(color = Color.Black.copy(alpha = 0.62f), radius = 19f, center = Offset(cx, cy))
            drawCircle(
                color = lineColor,
                radius = 16f,
                center = Offset(cx, cy),
                style = androidx.compose.ui.graphics.drawscope.Stroke(width = 2.6f)
            )
            drawLine(color = Color.White, start = Offset(cx - 7f, cy), end = Offset(cx + 7f, cy), strokeWidth = 2.2f)
            drawLine(color = Color.White, start = Offset(cx, cy - 7f), end = Offset(cx, cy + 7f), strokeWidth = 2.2f)
        } else {
            drawCircle(color = Color.Black.copy(alpha = 0.55f), radius = 8f, center = Offset(cx, cy))
            drawCircle(color = lineColor, radius = 5f, center = Offset(cx, cy))
        }
    }
}
