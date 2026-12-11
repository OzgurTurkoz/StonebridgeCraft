package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.ExportPresetItem
import com.kastamonushop.app.viewmodel.applyFadeLastEdit
import com.kastamonushop.app.viewmodel.applyFilterPro
import com.kastamonushop.app.viewmodel.applyGradientFillLayerPro
import com.kastamonushop.app.viewmodel.applyGradientPro
import com.kastamonushop.app.viewmodel.applyStrokePro
import com.kastamonushop.app.viewmodel.canvasSizePro
import com.kastamonushop.app.viewmodel.clearHistoryStatesPro
import com.kastamonushop.app.viewmodel.createHistorySnapshot
import com.kastamonushop.app.viewmodel.deleteExportPresetPro
import com.kastamonushop.app.viewmodel.deleteHistorySnapshot
import com.kastamonushop.app.viewmodel.deleteHistoryStatePro
import com.kastamonushop.app.viewmodel.estimateExportSizeBytes
import com.kastamonushop.app.viewmodel.newDocumentFromHistoryPro
import com.kastamonushop.app.viewmodel.renameExportPresetPro
import com.kastamonushop.app.viewmodel.renameHistorySnapshotPro
import com.kastamonushop.app.viewmodel.resetProxyPreview
import com.kastamonushop.app.viewmodel.revealAllCanvas
import com.kastamonushop.app.viewmodel.rotateCanvasArbitrary
import com.kastamonushop.app.viewmodel.saveExportPresetPro
import com.kastamonushop.app.viewmodel.saveGradientPresetPro
import com.kastamonushop.app.viewmodel.selectHistorySnapshot
import com.kastamonushop.app.viewmodel.selectHistoryState
import com.kastamonushop.app.viewmodel.trimCanvas
import com.kastamonushop.app.viewmodel.updateProxyCanvasSize
import com.kastamonushop.app.viewmodel.updateProxyFadeLastEdit
import com.kastamonushop.app.viewmodel.updateProxyFilterPro
import com.kastamonushop.app.viewmodel.updateProxyGradientPro
import com.kastamonushop.app.viewmodel.updateProxyRotateArbitrary
import com.kastamonushop.app.viewmodel.updateProxyStrokePro
import com.kastamonushop.app.viewmodel.listExportPresetsAsync
import com.kastamonushop.app.viewmodel.listGradientPresetsAsync
import com.kastamonushop.app.viewmodel.resetGradientPresetsPro
import java.util.Locale
import kotlin.math.roundToInt

private fun parca5ParseHex(hex: String, fallback: Color = Color.White): Color =
    runCatching { Color(android.graphics.Color.parseColor(if (hex.startsWith("#")) hex else "#$hex")) }
        .getOrDefault(fallback)

/**
 * Isolated host for Parça 5 panels so StudioBottomPanelHost stays well below JVM 64KB bytecode limit.
 */
@Composable
internal fun Parca5ExtendedPanelHost(
    panel: BottomPanel,
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState
) {
    when (panel) {
        BottomPanel.CANVAS_SIZE_EDIT -> CanvasSizeProPanel(
            vm = vm,
            state = state,
            s = s,
            onClose = {
                s.requestCloseActivePanelAction?.invoke() ?: run {
                    vm.endProxyPreview()
                    s.singleFingerPanMode = false
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            },
            onCommitted = {
                s.singleFingerPanMode = false
                s.activePanel = BottomPanel.DOCK
                s.activeWorkspaceV2 = null
            }
        )
        BottomPanel.STROKE_PRO_EDIT -> StrokeProPanel(
            vm = vm,
            s = s,
            onClose = {
                s.requestCloseActivePanelAction?.invoke() ?: run {
                    vm.endProxyPreview()
                    s.singleFingerPanMode = false
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            },
            onCommitted = {
                s.singleFingerPanMode = false
                s.activePanel = BottomPanel.DOCK
                s.activeWorkspaceV2 = null
            }
        )
        BottomPanel.FADE_PRO_EDIT -> FadeLastEditPanel(
            vm = vm,
            s = s,
            onClose = {
                s.requestCloseActivePanelAction?.invoke() ?: run {
                    vm.endProxyPreview()
                    s.singleFingerPanMode = false
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            },
            onCommitted = {
                s.singleFingerPanMode = false
                s.activePanel = BottomPanel.DOCK
                s.activeWorkspaceV2 = null
            }
        )
        BottomPanel.FILTER_STUDIO_PRO_EDIT -> FilterStudioProPanel(
            vm = vm,
            s = s,
            onClose = {
                s.requestCloseActivePanelAction?.invoke() ?: run {
                    vm.endProxyPreview()
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            },
            onCommitted = {
                s.activePanel = BottomPanel.DOCK
                s.activeWorkspaceV2 = null
            }
        )
        else -> Unit
    }
}

// =========================================================================
// 1. CANVAS SIZE, TRIM, REVEAL ALL & ARBITRARY ROTATE PRO
// =========================================================================
@Composable
internal fun CanvasSizeProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    DisposableEffect(Unit) { onDispose { vm.endProxyPreview() } }

    val docW = state.docInfo?.width?.toInt() ?: 2048
    val docH = state.docInfo?.height?.toInt() ?: 2048
    var subTab by remember { mutableIntStateOf(0) } // 0: Tuval Boyutu, 1: Hızlı Tuval & Döndür
    val anchors = listOf(
        "topLeft" to "↖", "top" to "↑", "topRight" to "↗",
        "left" to "←", "center" to "●", "right" to "→",
        "bottomLeft" to "↙", "bottom" to "↓", "bottomRight" to "↘"
    )
    val extOptions = listOf(
        "transparent" to "Şeffaf",
        "white" to "Beyaz",
        "black" to "Siyah",
        "color" to "Özel Renk"
    )
    val triggerCanvasPreview: () -> Unit = {
        vm.updateProxyCanvasSize(s.canvasSizeW, s.canvasSizeH, s.canvasSizeAnchor, s.canvasSizeExt, s.canvasSizeColorHex)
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
            title = "Tuval & Geometri Pro",
            subtitle = "Mevcut: ${docW}×${docH} px",
            applyLabel = if (subTab == 0) "Uygula" else "Döndür",
            onClose = onClose,
            onApply = {
                if (subTab == 0) {
                    vm.canvasSizePro(
                        width = s.canvasSizeW,
                        height = s.canvasSizeH,
                        anchor = s.canvasSizeAnchor,
                        extension = s.canvasSizeExt,
                        colorHex = s.canvasSizeColorHex,
                        onSuccess = onCommitted
                    )
                } else {
                    vm.rotateCanvasArbitrary(s.canvasRotateDeg, onSuccess = onCommitted)
                }
            }
        )

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ProPill(selected = subTab == 0, onClick = { subTab = 0 }, label = { Text("Tuval Boyutu", fontSize = 11.sp) })
            ProPill(selected = subTab == 1, onClick = { subTab = 1 }, label = { Text("Trim / Aç / Döndür", fontSize = 11.sp) })
        }

        if (subTab == 0) {
            CompactSliderRow(
                label = "Genişlik",
                valueText = "${s.canvasSizeW} px",
                value = s.canvasSizeW.toFloat(),
                range = 64f..(docW * 2.5f).coerceAtLeast(4096f),
                defaultValue = docW.toFloat(),
                onChange = { s.canvasSizeW = it.roundToInt(); triggerCanvasPreview() }
            )
            CompactSliderRow(
                label = "Yükseklik",
                valueText = "${s.canvasSizeH} px",
                value = s.canvasSizeH.toFloat(),
                range = 64f..(docH * 2.5f).coerceAtLeast(4096f),
                defaultValue = docH.toFloat(),
                onChange = { s.canvasSizeH = it.roundToInt(); triggerCanvasPreview() }
            )

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text("Çapa Noktası", color = Color(0xFFB4BCD0), fontSize = 11.sp, fontWeight = FontWeight.Medium)
                    Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        for (rowIdx in 0..2) {
                            Row(horizontalArrangement = Arrangement.spacedBy(3.dp)) {
                                for (colIdx in 0..2) {
                                    val (aId, glyph) = anchors[rowIdx * 3 + colIdx]
                                    val sel = s.canvasSizeAnchor == aId
                                    Box(
                                        modifier = Modifier
                                            .size(28.dp)
                                            .clip(RoundedCornerShape(6.dp))
                                            .background(if (sel) Color(0xFF4F9CFF) else Color(0xFF232836))
                                            .border(1.dp, if (sel) Color.White else Color(0x33FFFFFF), RoundedCornerShape(6.dp))
                                            .clickable { s.canvasSizeAnchor = aId; triggerCanvasPreview() },
                                        contentAlignment = Alignment.Center
                                    ) {
                                        Text(glyph, color = Color.White, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                                    }
                                }
                            }
                        }
                    }
                }

                Column(
                    modifier = Modifier.weight(1f).padding(start = 14.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Text("Genişleme Rengi", color = Color(0xFFB4BCD0), fontSize = 11.sp, fontWeight = FontWeight.Medium)
                    Row(
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        extOptions.forEach { (id, lbl) ->
                            ProPill(
                                selected = s.canvasSizeExt == id,
                                onClick = { s.canvasSizeExt = id; triggerCanvasPreview() },
                                label = { Text(lbl, fontSize = 10.sp) }
                            )
                        }
                    }
                    if (s.canvasSizeExt == "color") {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            RainbowColorWheelTrigger(
                                currentHex = s.canvasSizeColorHex,
                                sizeDp = 28.dp,
                                onPickHex = { s.canvasSizeColorHex = it; triggerCanvasPreview() }
                            )
                            Text(s.canvasSizeColorHex.uppercase(), color = Color.White, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        ProPill(
                            selected = false,
                            onClick = {
                                val m = maxOf(docW, docH)
                                s.canvasSizeW = m
                                s.canvasSizeH = m
                                triggerCanvasPreview()
                            },
                            label = { Text("1:1 Kare Yap", fontSize = 10.sp) }
                        )
                        ProPill(
                            selected = false,
                            onClick = {
                                s.canvasSizeW = docW + 200
                                s.canvasSizeH = docH + 200
                                triggerCanvasPreview()
                            },
                            label = { Text("+200px Çerçeve", fontSize = 10.sp) }
                        )
                    }
                }
            }
        } else {
            CompactSliderRow(
                label = "Serbest Döndür",
                valueText = "${s.canvasRotateDeg.roundToInt()}°",
                value = s.canvasRotateDeg,
                range = -180f..180f,
                defaultValue = 0f,
                onChange = { s.canvasRotateDeg = it; vm.updateProxyRotateArbitrary(it) }
            )
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                ProPill(
                    selected = false,
                    onClick = { vm.trimCanvas("transparent", onSuccess = onCommitted) },
                    label = { Text("Şeffaf Boşluğu Kırp (Trim)", fontSize = 11.sp) }
                )
                ProPill(
                    selected = false,
                    onClick = { vm.trimCanvas("topLeft", onSuccess = onCommitted) },
                    label = { Text("Kenar Rengini Kırp", fontSize = 11.sp) }
                )
                ProPill(
                    selected = false,
                    onClick = { vm.revealAllCanvas(onSuccess = onCommitted) },
                    label = { Text("Tümünü Göster (Reveal All)", fontSize = 11.sp) }
                )
            }
        }
    }
}

// =========================================================================
// 2. MULTI-STOP GRADIENT PRO PANEL (2-5 STOPS, PRESETS, REVERSE, DITHER)
// =========================================================================
@Composable
internal fun GradientProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onImportGrd: () -> Unit = {},
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    DisposableEffect(Unit) { onDispose { vm.endProxyPreview() } }

    val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
    val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()

    val triggerPreview: () -> Unit = {
        vm.updateProxyGradientPro(
            fromX = docW * s.gradFromNormX,
            fromY = docH * s.gradFromNormY,
            toX = docW * s.gradToNormX,
            toY = docH * s.gradToNormY,
            style = s.gradStyle,
            stopsHex = s.gradStops,
            reverse = s.gradReverse,
            dither = s.gradDither,
            opacity = s.gradOpacity
        )
    }

    var engineGradPresets by remember { mutableStateOf<List<Pair<String, List<String>>>>(emptyList()) }
    LaunchedEffect(Unit) {
        triggerPreview()
    }
    LaunchedEffect(s.gradRefreshTick) {
        vm.listGradientPresetsAsync { engineGradPresets = it }
    }

    val presets = remember {
        listOf(
            "Okyanus" to listOf("#0F172A", "#2563EB", "#38BDF8"),
            "Gün Batımı" to listOf("#FF512F", "#DD2476", "#F59E0B"),
            "Aurora" to listOf("#06B6D4", "#8B5CF6", "#EC4899"),
            "Altın" to listOf("#451A03", "#D97706", "#FDE68A"),
            "Neon" to listOf("#00F5A0", "#00D9F5"),
            "Sinema" to listOf("#0F2027", "#203A43", "#2C5364"),
            "Pastel" to listOf("#FBCFE8", "#C7D2FE", "#A7F3D0"),
            "Gökkuşağı" to listOf("#EF4444", "#F59E0B", "#10B981", "#3B82F6", "#A855F7")
        )
    }
    val styles = listOf(
        "linear" to "Doğrusal",
        "radial" to "Radyal",
        "angle" to "Açısal",
        "reflected" to "Yansımalı",
        "diamond" to "Elmas"
    )
    val safeIdx = s.gradActiveStopIdx.coerceIn(0, (s.gradStops.size - 1).coerceAtLeast(0))
    val previewColors = remember(s.gradStops, s.gradReverse) {
        val raw = s.gradStops.map { parca5ParseHex(it) }
        val ordered = if (s.gradReverse) raw.reversed() else raw
        if (ordered.size >= 2) ordered else listOf(Color(0xFF4F9CFF), Color(0xFFA855F7))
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
            title = "Degrade Pro (${s.gradStops.size} Durak)",
            subtitle = "Tuvalde sürükleyerek yön ver, duraklara dokunup renk seç",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.applyGradientPro(
                    fromX = docW * s.gradFromNormX,
                    fromY = docH * s.gradFromNormY,
                    toX = docW * s.gradToNormX,
                    toY = docH * s.gradToNormY,
                    style = s.gradStyle,
                    stopsHex = s.gradStops,
                    reverse = s.gradReverse,
                    dither = s.gradDither,
                    opacity = s.gradOpacity,
                    onSuccess = onCommitted
                )
            }
        )

        // Live multi-stop gradient bar
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(22.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(Brush.horizontalGradient(previewColors))
                .border(1.dp, Color(0x44FFFFFF), RoundedCornerShape(8.dp))
        )

        // Interactive stop editor row
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            s.gradStops.forEachIndexed { idx, hex ->
                val active = idx == safeIdx
                Box(
                    modifier = Modifier
                        .size(if (active) 32.dp else 26.dp)
                        .clip(CircleShape)
                        .background(parca5ParseHex(hex))
                        .border(if (active) 2.5.dp else 1.dp, if (active) Color.White else Color(0x66FFFFFF), CircleShape)
                        .clickable { s.gradActiveStopIdx = idx },
                    contentAlignment = Alignment.Center
                ) {
                    Text("${idx + 1}", color = Color.White, fontSize = 10.sp, fontWeight = FontWeight.Bold)
                }
            }
            RainbowColorWheelTrigger(
                currentHex = s.gradStops.getOrElse(safeIdx) { "#FFFFFF" },
                sizeDp = 28.dp,
                onPickHex = { newHex ->
                    val list = s.gradStops.toMutableList()
                    if (safeIdx in list.indices) {
                        list[safeIdx] = newHex
                        s.gradStops = list
                        triggerPreview()
                    }
                }
            )
            if (s.gradStops.size < 5) {
                ProPill(
                    selected = false,
                    onClick = {
                        val list = s.gradStops.toMutableList()
                        list.add("#F59E0B")
                        s.gradStops = list
                        s.gradActiveStopIdx = list.lastIndex
                        triggerPreview()
                    },
                    label = { Text("+ Durak", fontSize = 10.sp) }
                )
            }
            if (s.gradStops.size > 2) {
                ProPill(
                    selected = false,
                    onClick = {
                        val list = s.gradStops.toMutableList()
                        list.removeAt(safeIdx)
                        s.gradStops = list
                        s.gradActiveStopIdx = (safeIdx - 1).coerceAtLeast(0)
                        triggerPreview()
                    },
                    label = { Text("Sil", fontSize = 10.sp, color = Color(0xFFFF8A8A)) }
                )
            }
        }

        // Pro presets
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(
                selected = false,
                onClick = onImportGrd,
                label = { Text("+ .grd Yükle", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = {
                    vm.saveGradientPresetPro("Özel Degrade ${engineGradPresets.size + 1}", s.gradStops) {
                        s.gradRefreshTick++
                    }
                },
                label = { Text("+ Şablon Kaydet", fontSize = 10.sp) }
            )
            ProPill(
                selected = true,
                onClick = {
                    val deg = Math.toDegrees(
                        kotlin.math.atan2(
                            ((s.gradFromNormY - s.gradToNormY) * docH).toDouble(),
                            ((s.gradToNormX - s.gradFromNormX) * docW).toDouble()
                        )
                    ).toFloat()
                    vm.applyGradientFillLayerPro(s.gradStops, s.gradStyle, deg, 100f, s.gradReverse) {
                        onCommitted()
                    }
                },
                label = { Text("+ Dolgu Katmanı", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = {
                    s.confirmDestructiveAction = "Özel degrade şablonları varsayılana sıfırlansın mı?" to {
                        vm.resetGradientPresetsPro { s.gradRefreshTick++ }
                    }
                },
                label = { Text("Sıfırla", fontSize = 10.sp, color = Color(0xFFFF8A8A)) }
            )
            engineGradPresets.forEach { (name, colors) ->
                ProPill(
                    selected = s.gradStops == colors,
                    onClick = {
                        s.gradStops = colors.take(5)
                        s.gradActiveStopIdx = 0
                        triggerPreview()
                    },
                    label = { Text(name, fontSize = 10.sp) }
                )
            }
            presets.forEach { (name, colors) ->
                ProPill(
                    selected = s.gradStops == colors,
                    onClick = {
                        s.gradStops = colors
                        s.gradActiveStopIdx = 0
                        triggerPreview()
                    },
                    label = { Text(name, fontSize = 10.sp) }
                )
            }
        }

        // Style + Reverse + Dither
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            styles.forEach { (id, lbl) ->
                ProPill(
                    selected = s.gradStyle == id,
                    onClick = { s.gradStyle = id; triggerPreview() },
                    label = { Text(lbl, fontSize = 10.sp) }
                )
            }
            ProPill(
                selected = s.gradReverse,
                onClick = { s.gradReverse = !s.gradReverse; triggerPreview() },
                label = { Text("Ters Çevir", fontSize = 10.sp) }
            )
            ProPill(
                selected = s.gradDither,
                onClick = { s.gradDither = !s.gradDither; triggerPreview() },
                label = { Text("Dither", fontSize = 10.sp) }
            )
        }

        CompactSliderRow(
            label = "Opaklık",
            valueText = "%${s.gradOpacity.roundToInt()}",
            value = s.gradOpacity,
            range = 5f..100f,
            defaultValue = 100f,
            onChange = { s.gradOpacity = it; triggerPreview() }
        )
    }
}

// =========================================================================
// 3. STROKE PRO PANEL (edit.stroke)
// =========================================================================
@Composable
internal fun StrokeProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    DisposableEffect(Unit) { onDispose { vm.endProxyPreview() } }

    val locs = listOf("inside" to "İç", "center" to "Orta", "outside" to "Dış")
    val quickColors = listOf("#FFFFFF", "#000000", "#EF4444", "#F59E0B", "#10B981", "#3B82F6", "#A855F7")
    val modes = listOf("normal" to "Normal", "multiply" to "Çarp", "screen" to "Ekran", "overlay" to "Kaplama")
    val triggerStrokePreview: () -> Unit = {
        vm.updateProxyStrokePro(s.strokeWidthPx, s.strokeColorHex, s.strokeLocation, s.strokeOpacityPct, s.strokeBlendMode)
    }
    LaunchedEffect(Unit) { triggerStrokePreview() }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Kontur (Stroke) Pro",
            subtitle = "Seçim çerçevesine veya tuval kenarına kontur çizer",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.applyStrokePro(
                    widthPx = s.strokeWidthPx,
                    colorHex = s.strokeColorHex,
                    location = s.strokeLocation,
                    opacityPct = s.strokeOpacityPct,
                    blendMode = s.strokeBlendMode,
                    onSuccess = onCommitted
                )
            }
        )

        CompactSliderRow(
            label = "Kalınlık",
            valueText = "${s.strokeWidthPx.roundToInt()} px",
            value = s.strokeWidthPx,
            range = 1f..100f,
            defaultValue = 6f,
            onChange = { s.strokeWidthPx = it; triggerStrokePreview() }
        )
        CompactSliderRow(
            label = "Opaklık",
            valueText = "%${s.strokeOpacityPct.roundToInt()}",
            value = s.strokeOpacityPct,
            range = 5f..100f,
            defaultValue = 100f,
            onChange = { s.strokeOpacityPct = it; triggerStrokePreview() }
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            RainbowColorWheelTrigger(
                currentHex = s.strokeColorHex,
                sizeDp = 28.dp,
                onPickHex = { s.strokeColorHex = it; triggerStrokePreview() }
            )
            quickColors.forEach { hex ->
                val sel = s.strokeColorHex.equals(hex, ignoreCase = true)
                Box(
                    modifier = Modifier
                        .size(24.dp)
                        .clip(CircleShape)
                        .background(parca5ParseHex(hex))
                        .border(if (sel) 2.5.dp else 1.dp, if (sel) Color(0xFF4F9CFF) else Color(0x55FFFFFF), CircleShape)
                        .clickable { s.strokeColorHex = hex; triggerStrokePreview() }
                )
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            locs.forEach { (id, lbl) ->
                ProPill(
                    selected = s.strokeLocation == id,
                    onClick = { s.strokeLocation = id; triggerStrokePreview() },
                    label = { Text("Konum: $lbl", fontSize = 10.sp) }
                )
            }
            modes.forEach { (id, lbl) ->
                ProPill(
                    selected = s.strokeBlendMode == id,
                    onClick = { s.strokeBlendMode = id; triggerStrokePreview() },
                    label = { Text(lbl, fontSize = 10.sp) }
                )
            }
        }
    }
}

// =========================================================================
// 4. FADE LAST EDIT PANEL (edit.fade)
// =========================================================================
@Composable
internal fun FadeLastEditPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    DisposableEffect(Unit) { onDispose { vm.endProxyPreview() } }

    val modes = listOf(
        "normal" to "Normal",
        "multiply" to "Çarp",
        "screen" to "Ekran",
        "overlay" to "Kaplama",
        "softLight" to "Yumuşak Işık",
        "luminosity" to "Parlaklık",
        "color" to "Renk"
    )
    val triggerFadePreview: () -> Unit = {
        vm.updateProxyFadeLastEdit(s.fadeOpacityPct, s.fadeBlendMode)
    }
    LaunchedEffect(Unit) { triggerFadePreview() }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Son İşlemi Yumuşat (Fade)",
            subtitle = "Son uygulanan filtre veya boyama etkisini harmanla",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.applyFadeLastEdit(
                    opacityPct = s.fadeOpacityPct,
                    blendMode = s.fadeBlendMode,
                    onSuccess = onCommitted
                )
            }
        )
        CompactSliderRow(
            label = "Yoğunluk",
            valueText = "%${s.fadeOpacityPct.roundToInt()}",
            value = s.fadeOpacityPct,
            range = 0f..100f,
            defaultValue = 100f,
            onChange = { s.fadeOpacityPct = it; triggerFadePreview() }
        )
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            modes.forEach { (id, lbl) ->
                ProPill(
                    selected = s.fadeBlendMode == id,
                    onClick = { s.fadeBlendMode = id; triggerFadePreview() },
                    label = { Text(lbl, fontSize = 10.sp) }
                )
            }
        }
    }
}

// =========================================================================
// 5. FILTER STUDIO PRO PANEL (19 FILTERS WITH LIVE 512PX PROXY)
// =========================================================================
private data class FilterProSpec(
    val cmdId: String,
    val labelTr: String,
    val tab: Int, // 0: Bulanıklık, 1: Keskinleştir, 2: Kumlama, 3: Stilize & Özel
    val d1: Float = 0f,
    val d2: Float = 0f,
    val d3: Float = 0f,
    val dMode: String = "gaussian"
)

private val FILTER_PRO_SPECS = listOf(
    // Tab 0: Bulanıklık
    FilterProSpec("filter.blur.surfaceBlur", "Yüzey Bulanıklığı", 0, d1 = 0f, d2 = 0f),
    FilterProSpec("filter.blur.boxBlur", "Kutu Bulanıklığı", 0, d1 = 0f),
    FilterProSpec("filter.blur.smartBlur", "Akıllı Bulanıklık", 0, d1 = 0f, d2 = 0f),
    FilterProSpec("filter.blurGallery.fieldBlur", "Alan Bulanıklığı", 0, d1 = 0f, d2 = 50f, d3 = 50f),
    FilterProSpec("filter.blurGallery.spinBlur", "Döndürme Bulanıklığı", 0, d1 = 0f, d2 = 35f, d3 = 50f),
    FilterProSpec("filter.blurGallery.pathBlur", "Yol Bulanıklığı", 0, d1 = 0f, d2 = 0f, d3 = 0f),
    FilterProSpec("filter.blur.shapeBlur", "Şekil Bulanıklığı", 0, d1 = 0f, dMode = "circle"),
    // Tab 1: Keskinleştir
    FilterProSpec("filter.sharpen.unsharpMask", "Keskinlik Maskesi", 1, d1 = 0f, d2 = 0f, d3 = 0f),
    FilterProSpec("filter.sharpen.smartSharpen", "Akıllı Keskinleştir", 1, d1 = 0f, d2 = 0f, d3 = 0f),
    FilterProSpec("filter.other.highPass", "Yüksek Geçiş", 1, d1 = 0f),
    // Tab 2: Kumlama & Temizleme
    FilterProSpec("filter.noise.addNoise", "Kumlama Ekle", 2, d1 = 0f, dMode = "gaussian"),
    FilterProSpec("filter.noise.reduceNoise", "Gürültü Azalt", 2, d1 = 0f, d2 = 0f),
    FilterProSpec("filter.noise.dustAndScratches", "Toz & Çizik", 2, d1 = 0f, d2 = 0f),
    FilterProSpec("filter.noise.median", "Medyan", 2, d1 = 0f),
    // Tab 3: Stilize & Özel
    FilterProSpec("image.adjustments.hdrToning", "HDR Tonlama", 3, d1 = 0f, d2 = 0f, d3 = 0f),
    FilterProSpec("filter.stylize.wind", "Rüzgar", 3, dMode = "wind"),
    FilterProSpec("filter.stylize.findEdges", "Kenarları Bul", 3),
    FilterProSpec("filter.stylize.solarize", "Solarize", 3),
    FilterProSpec("filter.render.clouds", "Bulutlar", 3),
    FilterProSpec("filter.other.offset", "Dikişsiz Kaydır (Offset)", 3, d1 = 0f, d2 = 0f, dMode = "wrap"),
    // Tab 4: Distorsiyon & Stilize (Parça 7)
    FilterProSpec("filter.distort.pinch", "Kıstır (Pinch)", 4, d1 = 0f),
    FilterProSpec("filter.distort.ripple", "Dalgalanma (Ripple)", 4, d1 = 0f, dMode = "medium"),
    FilterProSpec("filter.distort.polarCoordinates", "Polar Koordinat", 4, dMode = "rectangularToPolar"),
    FilterProSpec("filter.distort.zigZag", "Zikzak", 4, d1 = 0f, d2 = 5f, dMode = "pondRipples"),
    FilterProSpec("filter.distort.shear", "Kaydır / Eğ", 4, d1 = 0f, dMode = "wrap"),
    FilterProSpec("filter.stylize.extrude", "3D Kabartma", 4, d1 = 30f, d2 = 0f, dMode = "blocks"),
    FilterProSpec("filter.stylize.traceContour", "Kontur İzle", 4, d1 = 128f, dMode = "lower"),
    FilterProSpec("filter.stylize.tiles", "Döşeme (Tiles)", 4, d1 = 10f, d2 = 0f, dMode = "background"),
    FilterProSpec("filter.stylize.diffuse", "Yayılma (Diffuse)", 4, dMode = "normal")
)

private fun buildFilterProJson(s: StudioSessionState): String {
    val loc = Locale.US
    return when (s.filterProCmd) {
        "filter.blur.surfaceBlur" -> String.format(loc, """{"radius":%.1f,"threshold":%d}""", s.filterProP1.coerceIn(1f, 100f), s.filterProP2.roundToInt().coerceIn(2, 255))
        "filter.blur.boxBlur" -> String.format(loc, """{"radius":%.1f}""", s.filterProP1.coerceIn(1f, 200f))
        "filter.blur.smartBlur" -> String.format(loc, """{"radius":%.1f,"threshold":%.1f}""", s.filterProP1.coerceIn(0.5f, 100f), s.filterProP2.coerceIn(1f, 100f))
        "filter.sharpen.unsharpMask" -> String.format(loc, """{"amount":%.1f,"radius":%.2f,"threshold":%d}""", s.filterProP1.coerceIn(1f, 500f), s.filterProP2.coerceIn(0.1f, 64f), s.filterProP3.roundToInt().coerceIn(0, 255))
        "filter.sharpen.smartSharpen" -> String.format(loc, """{"amount":%.1f,"radius":%.2f,"reduceNoise":%.1f}""", s.filterProP1.coerceIn(1f, 500f), s.filterProP2.coerceIn(0.1f, 64f), s.filterProP3.coerceIn(0f, 100f))
        "filter.other.highPass" -> String.format(loc, """{"radius":%.2f}""", s.filterProP1.coerceIn(0.1f, 250f))
        "filter.noise.addNoise" -> String.format(loc, """{"amount":%.1f,"distribution":"%s","monochromatic":%s}""", s.filterProP1.coerceIn(0.5f, 200f), if (s.filterProMode == "uniform") "uniform" else "gaussian", if (s.filterProFlag) "true" else "false")
        "filter.noise.reduceNoise" -> String.format(loc, """{"strength":%.1f,"preserveDetails":%.1f}""", s.filterProP1.coerceIn(0f, 10f), s.filterProP2.coerceIn(0f, 100f))
        "filter.noise.dustAndScratches" -> String.format(loc, """{"radius":%d,"threshold":%d}""", s.filterProP1.roundToInt().coerceIn(1, 50), s.filterProP2.roundToInt().coerceIn(0, 255))
        "filter.noise.median" -> String.format(loc, """{"radius":%d}""", s.filterProP1.roundToInt().coerceIn(1, 50))
        "image.adjustments.hdrToning" -> String.format(loc, """{"strength":%.2f,"detail":%.1f,"saturation":%.1f}""", s.filterProP1.coerceIn(0.1f, 4.0f), s.filterProP2.coerceIn(-100f, 300f), s.filterProP3.coerceIn(-100f, 100f))
        "filter.stylize.wind" -> String.format(loc, """{"method":"%s","direction":"%s"}""", if (s.filterProMode in listOf("wind", "blast", "stagger")) s.filterProMode else "wind", if (s.filterProFlag) "fromLeft" else "fromRight")
        "filter.other.offset" -> String.format(loc, """{"horizontal":%d,"vertical":%d,"undefinedAreas":"%s"}""", s.filterProP1.roundToInt(), s.filterProP2.roundToInt(), if (s.filterProMode in listOf("wrap", "repeat", "transparent")) s.filterProMode else "wrap")
        "filter.distort.pinch" -> String.format(loc, """{"amount":%.1f}""", s.filterProP1.coerceIn(-100f, 100f))
        "filter.distort.ripple" -> String.format(loc, """{"amount":%.1f,"size":"%s"}""", s.filterProP1.coerceIn(-500f, 500f), if (s.filterProMode in listOf("small", "medium", "large")) s.filterProMode else "medium")
        "filter.distort.polarCoordinates" -> String.format(loc, """{"mode":"%s"}""", if (s.filterProMode == "polarToRectangular") "polarToRectangular" else "rectangularToPolar")
        "filter.blurGallery.fieldBlur" -> String.format(
            loc,
            """{"blur":%.1f,"centerX":%.3f,"centerY":%.3f}""",
            s.filterProP1.coerceIn(0f, 500f),
            (s.filterProP2 / 100f).coerceIn(0f, 1f),
            (s.filterProP3 / 100f).coerceIn(0f, 1f)
        )
        "filter.blurGallery.spinBlur" -> {
            val r = (s.filterProP2 / 100f).coerceIn(0.05f, 1f)
            String.format(
                loc,
                """{"blurAngle":%.1f,"centerX":%.3f,"centerY":0.5,"radiusX":%.3f,"radiusY":%.3f}""",
                s.filterProP1.coerceIn(0f, 360f),
                (s.filterProP3 / 100f).coerceIn(0f, 1f),
                r,
                r
            )
        }
        "filter.blurGallery.pathBlur" -> {
            val rad = Math.toRadians(s.filterProP3.toDouble())
            val dx = (0.3 * kotlin.math.cos(rad)).toFloat()
            val dy = (0.3 * kotlin.math.sin(rad)).toFloat()
            String.format(
                loc,
                """{"speed":%.1f,"taper":%.1f,"startX":%.3f,"startY":%.3f,"endX":%.3f,"endY":%.3f}""",
                s.filterProP1.coerceIn(0f, 500f),
                s.filterProP2.coerceIn(0f, 100f),
                (0.5f - dx).coerceIn(0f, 1f),
                (0.5f - dy).coerceIn(0f, 1f),
                (0.5f + dx).coerceIn(0f, 1f),
                (0.5f + dy).coerceIn(0f, 1f)
            )
        }
        "filter.blur.shapeBlur" -> {
            val shapes = listOf("circle", "ring", "square", "diamond", "triangle", "hexagon", "star", "heart", "cross")
            String.format(
                loc,
                """{"radius":%.1f,"shape":"%s"}""",
                s.filterProP1.coerceIn(5f, 1000f),
                if (s.filterProMode in shapes) s.filterProMode else "circle"
            )
        }
        "filter.distort.zigZag" -> String.format(
            loc,
            """{"amount":%.1f,"ridges":%d,"style":"%s"}""",
            s.filterProP1.coerceIn(-100f, 100f),
            s.filterProP2.roundToInt().coerceIn(0, 20),
            if (s.filterProMode in listOf("pondRipples", "outFromCenter", "aroundCenter")) s.filterProMode else "pondRipples"
        )
        "filter.distort.shear" -> String.format(
            loc,
            """{"amount":%.1f,"undefinedAreas":"%s"}""",
            s.filterProP1.coerceIn(-100f, 100f),
            if (s.filterProMode == "repeat") "repeat" else "wrap"
        )
        "filter.stylize.extrude" -> String.format(
            loc,
            """{"type":"%s","size":%d,"depth":%d,"depthMode":"%s"}""",
            if (s.filterProMode == "pyramids") "pyramids" else "blocks",
            s.filterProP1.roundToInt().coerceIn(2, 255),
            s.filterProP2.roundToInt().coerceIn(1, 255),
            if (s.filterProFlag) "levelBased" else "random"
        )
        "filter.stylize.traceContour" -> String.format(
            loc,
            """{"level":%d,"edge":"%s"}""",
            s.filterProP1.roundToInt().coerceIn(0, 255),
            if (s.filterProMode == "upper") "upper" else "lower"
        )
        "filter.stylize.tiles" -> String.format(
            loc,
            """{"count":%d,"maxOffset":%d,"fill":"%s"}""",
            s.filterProP1.roundToInt().coerceIn(1, 99),
            s.filterProP2.roundToInt().coerceIn(1, 99),
            if (s.filterProMode in listOf("background", "foreground", "inverse", "unaltered")) s.filterProMode else "background"
        )
        "filter.stylize.diffuse" -> String.format(
            loc,
            """{"mode":"%s"}""",
            if (s.filterProMode in listOf("normal", "darkenOnly", "lightenOnly", "anisotropic")) s.filterProMode else "normal"
        )
        else -> "{}"
    }
}

@Composable
internal fun FilterStudioProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    DisposableEffect(Unit) { onDispose { vm.endProxyPreview() } }

    val tabLabels = listOf("Bulanıklık", "Keskinleştir", "Kumlama", "Stilize & Özel", "Distorsiyon")
    val currentSpec = FILTER_PRO_SPECS.find { it.cmdId == s.filterProCmd } ?: FILTER_PRO_SPECS.first()
    val tabItems = remember(s.filterProTab) { FILTER_PRO_SPECS.filter { it.tab == s.filterProTab } }

    val isNeutralZeroFilter: () -> Boolean = {
        when (s.filterProCmd) {
            "filter.blur.surfaceBlur", "filter.blur.boxBlur", "filter.blur.smartBlur",
            "filter.sharpen.unsharpMask", "filter.sharpen.smartSharpen", "filter.other.highPass",
            "filter.noise.addNoise", "filter.noise.reduceNoise", "filter.noise.dustAndScratches",
            "filter.noise.median", "filter.distort.pinch", "filter.distort.ripple",
            "filter.blurGallery.fieldBlur", "filter.blurGallery.spinBlur", "filter.blurGallery.pathBlur",
            "filter.blur.shapeBlur", "filter.distort.zigZag", "filter.distort.shear" ->
                kotlin.math.abs(s.filterProP1) < 0.05f
            "filter.stylize.extrude", "filter.stylize.tiles" ->
                kotlin.math.abs(s.filterProP2) < 0.5f
            "filter.other.offset" ->
                kotlin.math.abs(s.filterProP1) < 0.5f && kotlin.math.abs(s.filterProP2) < 0.5f
            "image.adjustments.hdrToning" ->
                kotlin.math.abs(s.filterProP1) < 0.05f && kotlin.math.abs(s.filterProP2) < 0.5f && kotlin.math.abs(s.filterProP3) < 0.5f
            else -> false
        }
    }
    val triggerPreview: () -> Unit = {
        if (isNeutralZeroFilter()) vm.resetProxyPreview()
        else vm.updateProxyFilterPro(s.filterProCmd, buildFilterProJson(s))
    }

    LaunchedEffect(Unit) {
        triggerPreview()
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
            title = "Filtre Stüdyosu Pro",
            subtitle = currentSpec.labelTr,
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                if (isNeutralZeroFilter()) {
                    vm.showStatus("Önce efekt değerini artırın", 2000L)
                    return@BottomEditorHeader
                }
                vm.applyFilterPro(
                    cmdId = s.filterProCmd,
                    paramsJson = buildFilterProJson(s),
                    labelTr = currentSpec.labelTr,
                    onSuccess = onCommitted
                )
            }
        )

        // Category tabs
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            tabLabels.forEachIndexed { idx, lbl ->
                ProPill(
                    selected = s.filterProTab == idx,
                    onClick = {
                        s.filterProTab = idx
                        val first = FILTER_PRO_SPECS.firstOrNull { it.tab == idx }
                        if (first != null) {
                            s.filterProCmd = first.cmdId
                            s.filterProP1 = first.d1
                            s.filterProP2 = first.d2
                            s.filterProP3 = first.d3
                            s.filterProMode = first.dMode
                            s.filterProFlag = false
                            triggerPreview()
                        }
                    },
                    label = { Text(lbl, fontSize = 11.sp) }
                )
            }
        }

        // Filter selector pills inside current tab
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            tabItems.forEach { spec ->
                ProPill(
                    selected = s.filterProCmd == spec.cmdId,
                    onClick = {
                        s.filterProCmd = spec.cmdId
                        s.filterProP1 = spec.d1
                        s.filterProP2 = spec.d2
                        s.filterProP3 = spec.d3
                        s.filterProMode = spec.dMode
                        s.filterProFlag = false
                        triggerPreview()
                    },
                    label = { Text(spec.labelTr, fontSize = 10.sp) }
                )
            }
        }

        // Filter-specific parameter sliders
        when (s.filterProCmd) {
            "filter.blur.surfaceBlur", "filter.blur.smartBlur" -> {
                CompactSliderRow("Yarıçap", "${s.filterProP1.roundToInt()} px", s.filterProP1, 0f..60f, defaultValue = currentSpec.d1, onChange = { s.filterProP1 = it; triggerPreview() })
                CompactSliderRow("Eşik", "${s.filterProP2.roundToInt()}", s.filterProP2, 0f..100f, defaultValue = currentSpec.d2, onChange = { s.filterProP2 = it; triggerPreview() })
            }
            "filter.blur.boxBlur" -> {
                CompactSliderRow("Yarıçap", "${s.filterProP1.roundToInt()} px", s.filterProP1, 0f..100f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
            }
            "filter.blurGallery.tiltShift", "filter.blurGallery.irisBlur" -> {
                CompactSliderRow("Bulanıklık", "${s.filterProP1.roundToInt()} px", s.filterProP1, 0f..60f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
                CompactSliderRow("Alan / Bozulma", "${s.filterProP2.roundToInt()}", s.filterProP2, 0f..100f, defaultValue = 0f, onChange = { s.filterProP2 = it; triggerPreview() })
            }
            "filter.sharpen.unsharpMask" -> {
                CompactSliderRow("Miktar", "%${s.filterProP1.roundToInt()}", s.filterProP1, 0f..400f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
                CompactSliderRow("Yarıçap", String.format(Locale.US, "%.1f px", s.filterProP2), s.filterProP2, 0.0f..20f, defaultValue = 0f, onChange = { s.filterProP2 = it; triggerPreview() })
                CompactSliderRow("Eşik", "${s.filterProP3.roundToInt()}", s.filterProP3, 0f..100f, defaultValue = 0f, onChange = { s.filterProP3 = it; triggerPreview() })
            }
            "filter.sharpen.smartSharpen" -> {
                CompactSliderRow("Miktar", "%${s.filterProP1.roundToInt()}", s.filterProP1, 0f..400f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
                CompactSliderRow("Yarıçap", String.format(Locale.US, "%.1f px", s.filterProP2), s.filterProP2, 0.0f..20f, defaultValue = 0f, onChange = { s.filterProP2 = it; triggerPreview() })
                CompactSliderRow("Gürültü Azalt", "%${s.filterProP3.roundToInt()}", s.filterProP3, 0f..100f, defaultValue = 0f, onChange = { s.filterProP3 = it; triggerPreview() })
            }
            "filter.other.highPass" -> {
                CompactSliderRow("Yarıçap", String.format(Locale.US, "%.1f px", s.filterProP1), s.filterProP1, 0.0f..60f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
            }
            "filter.noise.addNoise" -> {
                CompactSliderRow("Miktar", "%${s.filterProP1.roundToInt()}", s.filterProP1, 0f..150f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    ProPill(selected = s.filterProMode != "uniform", onClick = { s.filterProMode = "gaussian"; triggerPreview() }, label = { Text("Gauss", fontSize = 10.sp) })
                    ProPill(selected = s.filterProMode == "uniform", onClick = { s.filterProMode = "uniform"; triggerPreview() }, label = { Text("Tekdüze", fontSize = 10.sp) })
                    ProPill(selected = s.filterProFlag, onClick = { s.filterProFlag = !s.filterProFlag; triggerPreview() }, label = { Text("Monokromatik", fontSize = 10.sp) })
                }
            }
            "filter.noise.reduceNoise" -> {
                CompactSliderRow("Güç", "${s.filterProP1.roundToInt()}", s.filterProP1, 0f..10f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
                CompactSliderRow("Detay Koru", "%${s.filterProP2.roundToInt()}", s.filterProP2, 0f..100f, defaultValue = 0f, onChange = { s.filterProP2 = it; triggerPreview() })
            }
            "filter.noise.dustAndScratches" -> {
                CompactSliderRow("Yarıçap", "${s.filterProP1.roundToInt()} px", s.filterProP1, 0f..20f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
                CompactSliderRow("Eşik", "${s.filterProP2.roundToInt()}", s.filterProP2, 0f..100f, defaultValue = 0f, onChange = { s.filterProP2 = it; triggerPreview() })
            }
            "filter.noise.median" -> {
                CompactSliderRow("Yarıçap", "${s.filterProP1.roundToInt()} px", s.filterProP1, 0f..20f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
            }
            "image.adjustments.hdrToning" -> {
                CompactSliderRow("Güç", String.format(Locale.US, "%.1f", s.filterProP1), s.filterProP1, 0f..4.0f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
                CompactSliderRow("Detay", "%${s.filterProP2.roundToInt()}", s.filterProP2, 0f..100f, defaultValue = 0f, onChange = { s.filterProP2 = it; triggerPreview() })
                CompactSliderRow("Doygunluk", "${s.filterProP3.roundToInt()}", s.filterProP3, -50f..80f, defaultValue = 0f, onChange = { s.filterProP3 = it; triggerPreview() })
            }
            "filter.other.colorToAlpha" -> {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text("Hedef Renk:", color = Color(0xFFB4BCD0), fontSize = 11.sp)
                    RainbowColorWheelTrigger(
                        currentHex = s.filterProColorHex,
                        sizeDp = 28.dp,
                        onPickHex = { s.filterProColorHex = it; triggerPreview() }
                    )
                    Text(s.filterProColorHex.uppercase(), color = Color.White, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                }
                CompactSliderRow("Eşik", "%${s.filterProP1.roundToInt()}", s.filterProP1, 0f..100f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
            }
            "filter.stylize.wind" -> {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("wind" to "Rüzgar", "blast" to "Fırtına", "stagger" to "Dalgalı").forEach { (id, lbl) ->
                        ProPill(selected = s.filterProMode == id, onClick = { s.filterProMode = id; triggerPreview() }, label = { Text(lbl, fontSize = 10.sp) })
                    }
                    ProPill(selected = s.filterProFlag, onClick = { s.filterProFlag = !s.filterProFlag; triggerPreview() }, label = { Text(if (s.filterProFlag) "Soldan" else "Sağdan", fontSize = 10.sp) })
                }
            }
            "filter.other.offset" -> {
                CompactSliderRow("Yatay", "${s.filterProP1.roundToInt()} px", s.filterProP1, -512f..512f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
                CompactSliderRow("Dikey", "${s.filterProP2.roundToInt()} px", s.filterProP2, -512f..512f, defaultValue = 0f, onChange = { s.filterProP2 = it; triggerPreview() })
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("wrap" to "Dikişsiz Sar", "repeat" to "Kenar Tekrarla", "transparent" to "Şeffaf").forEach { (id, lbl) ->
                        ProPill(selected = s.filterProMode == id, onClick = { s.filterProMode = id; triggerPreview() }, label = { Text(lbl, fontSize = 10.sp) })
                    }
                }
            }
            "filter.distort.pinch" -> {
                CompactSliderRow("Miktar", "%${s.filterProP1.roundToInt()}", s.filterProP1, range = -100f..100f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
            }
            "filter.distort.ripple" -> {
                CompactSliderRow("Dalga Gücü", "%${s.filterProP1.roundToInt()}", s.filterProP1, range = -500f..500f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("small" to "Küçük", "medium" to "Orta", "large" to "Büyük").forEach { (id, lbl) ->
                        ProPill(selected = s.filterProMode == id, onClick = { s.filterProMode = id; triggerPreview() }, label = { Text(lbl, fontSize = 10.sp) })
                    }
                }
            }
            "filter.distort.polarCoordinates" -> {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    ProPill(selected = s.filterProMode != "polarToRectangular", onClick = { s.filterProMode = "rectangularToPolar"; triggerPreview() }, label = { Text("Dikdörtgen → Polar", fontSize = 10.sp) })
                    ProPill(selected = s.filterProMode == "polarToRectangular", onClick = { s.filterProMode = "polarToRectangular"; triggerPreview() }, label = { Text("Polar → Dikdörtgen", fontSize = 10.sp) })
                }
            }
            "filter.blurGallery.fieldBlur" -> {
                CompactSliderRow("Bulanıklık", "${s.filterProP1.roundToInt()} px", s.filterProP1, 0f..120f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
                CompactSliderRow("Merkez X", "%${s.filterProP2.roundToInt()}", s.filterProP2, 0f..100f, defaultValue = 50f, onChange = { s.filterProP2 = it; triggerPreview() })
                CompactSliderRow("Merkez Y", "%${s.filterProP3.roundToInt()}", s.filterProP3, 0f..100f, defaultValue = 50f, onChange = { s.filterProP3 = it; triggerPreview() })
            }
            "filter.blurGallery.spinBlur" -> {
                CompactSliderRow("Döndürme Açısı", "${s.filterProP1.roundToInt()}°", s.filterProP1, 0f..180f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
                CompactSliderRow("Yarıçap", "%${s.filterProP2.roundToInt()}", s.filterProP2, 5f..100f, defaultValue = 35f, onChange = { s.filterProP2 = it; triggerPreview() })
                CompactSliderRow("Merkez X", "%${s.filterProP3.roundToInt()}", s.filterProP3, 0f..100f, defaultValue = 50f, onChange = { s.filterProP3 = it; triggerPreview() })
            }
            "filter.blurGallery.pathBlur" -> {
                CompactSliderRow("Hız", "${s.filterProP1.roundToInt()}%", s.filterProP1, 0f..250f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
                CompactSliderRow("Sivrilme", "%${s.filterProP2.roundToInt()}", s.filterProP2, 0f..100f, defaultValue = 0f, onChange = { s.filterProP2 = it; triggerPreview() })
                CompactSliderRow("Yön Açısı", "${s.filterProP3.roundToInt()}°", s.filterProP3, -180f..180f, defaultValue = 0f, onChange = { s.filterProP3 = it; triggerPreview() })
            }
            "filter.blur.shapeBlur" -> {
                CompactSliderRow("Yarıçap", "${s.filterProP1.roundToInt()} px", s.filterProP1, 0f..80f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    listOf(
                        "circle" to "Daire", "ring" to "Halka", "square" to "Kare",
                        "diamond" to "Elmas", "triangle" to "Üçgen", "hexagon" to "Altıgen",
                        "star" to "Yıldız", "heart" to "Kalp", "cross" to "Artı"
                    ).forEach { (id, lbl) ->
                        ProPill(selected = s.filterProMode == id, onClick = { s.filterProMode = id; triggerPreview() }, label = { Text(lbl, fontSize = 10.sp) })
                    }
                }
            }
            "filter.distort.zigZag" -> {
                CompactSliderRow("Miktar", "%${s.filterProP1.roundToInt()}", s.filterProP1, -100f..100f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
                CompactSliderRow("Dalga Sayısı", "${s.filterProP2.roundToInt()}", s.filterProP2, 1f..20f, defaultValue = 5f, onChange = { s.filterProP2 = it; triggerPreview() })
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    listOf("pondRipples" to "Gölet Dalgası", "outFromCenter" to "Merkezden Dışa", "aroundCenter" to "Merkez Çevresi").forEach { (id, lbl) ->
                        ProPill(selected = s.filterProMode == id, onClick = { s.filterProMode = id; triggerPreview() }, label = { Text(lbl, fontSize = 10.sp) })
                    }
                }
            }
            "filter.distort.shear" -> {
                CompactSliderRow("Eğme Miktarı", "%${s.filterProP1.roundToInt()}", s.filterProP1, -100f..100f, defaultValue = 0f, onChange = { s.filterProP1 = it; triggerPreview() })
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    ProPill(selected = s.filterProMode != "repeat", onClick = { s.filterProMode = "wrap"; triggerPreview() }, label = { Text("Sar (Wrap)", fontSize = 10.sp) })
                    ProPill(selected = s.filterProMode == "repeat", onClick = { s.filterProMode = "repeat"; triggerPreview() }, label = { Text("Kenar Tekrarla", fontSize = 10.sp) })
                }
            }
            "filter.stylize.extrude" -> {
                CompactSliderRow("Boyut", "${s.filterProP1.roundToInt()} px", s.filterProP1, 2f..100f, defaultValue = 30f, onChange = { s.filterProP1 = it; triggerPreview() })
                CompactSliderRow("Derinlik", "${s.filterProP2.roundToInt()}", s.filterProP2, 0f..120f, defaultValue = 0f, onChange = { s.filterProP2 = it; triggerPreview() })
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    ProPill(selected = s.filterProMode != "pyramids", onClick = { s.filterProMode = "blocks"; triggerPreview() }, label = { Text("Bloklar", fontSize = 10.sp) })
                    ProPill(selected = s.filterProMode == "pyramids", onClick = { s.filterProMode = "pyramids"; triggerPreview() }, label = { Text("Piramitler", fontSize = 10.sp) })
                    ProPill(selected = s.filterProFlag, onClick = { s.filterProFlag = !s.filterProFlag; triggerPreview() }, label = { Text(if (s.filterProFlag) "Seviye Bazlı" else "Rastgele Derinlik", fontSize = 10.sp) })
                }
            }
            "filter.stylize.traceContour" -> {
                CompactSliderRow("Seviye", "${s.filterProP1.roundToInt()}", s.filterProP1, 0f..255f, defaultValue = 128f, onChange = { s.filterProP1 = it; triggerPreview() })
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    ProPill(selected = s.filterProMode != "upper", onClick = { s.filterProMode = "lower"; triggerPreview() }, label = { Text("Alt Kenar", fontSize = 10.sp) })
                    ProPill(selected = s.filterProMode == "upper", onClick = { s.filterProMode = "upper"; triggerPreview() }, label = { Text("Üst Kenar", fontSize = 10.sp) })
                }
            }
            "filter.stylize.tiles" -> {
                CompactSliderRow("Karo Sayısı", "${s.filterProP1.roundToInt()}", s.filterProP1, 2f..50f, defaultValue = 10f, onChange = { s.filterProP1 = it; triggerPreview() })
                CompactSliderRow("Maks. Kayma", "%${s.filterProP2.roundToInt()}", s.filterProP2, 0f..50f, defaultValue = 0f, onChange = { s.filterProP2 = it; triggerPreview() })
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    listOf("background" to "Arka Plan", "foreground" to "Ön Plan", "inverse" to "Ters Renk", "unaltered" to "Orijinal").forEach { (id, lbl) ->
                        ProPill(selected = s.filterProMode == id, onClick = { s.filterProMode = id; triggerPreview() }, label = { Text(lbl, fontSize = 10.sp) })
                    }
                }
            }
            "filter.stylize.diffuse" -> {
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    listOf("normal" to "Normal", "darkenOnly" to "Koyulaştır", "lightenOnly" to "Açıklaştır", "anisotropic" to "Anizotropik").forEach { (id, lbl) ->
                        ProPill(selected = s.filterProMode == id, onClick = { s.filterProMode = id; triggerPreview() }, label = { Text(lbl, fontSize = 10.sp) })
                    }
                }
            }
            else -> {
                Text("Canlı önizleme aktif — uygulamak için Uygula'ya dokun.", color = Color(0xFF9AA4BD), fontSize = 11.sp)
            }
        }
    }
}

// =========================================================================
// 6. VISUAL HISTORY & SNAPSHOTS DRAWER
// =========================================================================
@Composable
internal fun VisualHistoryDrawer(
    vm: EditorViewModel,
    state: EditorUiState,
    onOpenFade: () -> Unit,
    onDismiss: () -> Unit
) {
    var tab by remember { mutableIntStateOf(0) } // 0: Adımlar, 1: Anlık Görüntüler
    val hData = state.historyData

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color(0x88000000))
            .clickable { onDismiss() },
        contentAlignment = Alignment.CenterEnd
    ) {
        Surface(
            modifier = Modifier
                .fillMaxHeight()
                .widthIn(min = 270.dp, max = 330.dp)
                .clickable(enabled = false) {},
            color = Color(0xF5141720),
            shape = RoundedCornerShape(topStart = 20.dp, bottomStart = 20.dp),
            border = BorderStroke(1.dp, Color(0x28FFFFFF))
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .navigationBarsPadding()
                    .imePadding()
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Icon(Icons.Default.History, contentDescription = null, tint = Color(0xFF4F9CFF), modifier = Modifier.size(20.dp))
                        Text("Geçmiş & Anlık", color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                    }
                    IconButton(onClick = onDismiss, modifier = Modifier.size(44.dp)) {
                        Icon(Icons.Default.Close, contentDescription = "Kapat", tint = Color(0xFFB4BCD0), modifier = Modifier.size(18.dp))
                    }
                }

                // 2-Tab switcher
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    ProPill(
                        selected = tab == 0,
                        onClick = { tab = 0 },
                        label = { Text("Adımlar (${hData?.states?.size ?: 0})", fontSize = 11.sp) }
                    )
                    ProPill(
                        selected = tab == 1,
                        onClick = { tab = 1 },
                        label = { Text("Anlık (${hData?.snapshots?.size ?: 0})", fontSize = 11.sp) }
                    )
                }

                var editingSnapId by remember { mutableStateOf<ULong?>(null) }
                var showClearHistoryConfirm by remember { mutableStateOf(false) }
                var editingSnapName by remember { mutableStateOf("") }

                // Quick actions row
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Button(
                        onClick = { vm.createHistorySnapshot("") },
                        modifier = Modifier.heightIn(min = 44.dp),
                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 0.dp),
                        colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF2563EB))
                    ) {
                        Icon(Icons.Default.CameraAlt, contentDescription = null, modifier = Modifier.size(14.dp))
                        Spacer(Modifier.width(4.dp))
                        Text("+ Anlık", fontSize = 11.sp, maxLines = 1)
                    }
                    OutlinedButton(
                        onClick = {
                            vm.newDocumentFromHistoryPro(null, "") { onDismiss() }
                        },
                        modifier = Modifier.heightIn(min = 44.dp),
                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 0.dp),
                        border = BorderStroke(1.dp, Color(0xFF34D399))
                    ) {
                        Text("Yeni Sekme", fontSize = 11.sp, color = Color(0xFF6EE7B7), maxLines = 1)
                    }
                    if ((hData?.states?.size ?: 0) > 1) {
                        OutlinedButton(
                            onClick = { showClearHistoryConfirm = true },
                            modifier = Modifier.heightIn(min = 44.dp),
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 0.dp),
                            border = BorderStroke(1.dp, Color(0x66FF8A8A))
                        ) {
                            Text("Temizle", fontSize = 11.sp, color = Color(0xFFFF8A8A), maxLines = 1)
                        }
                    }
                    if (hData?.canFade == true) {
                        OutlinedButton(
                            onClick = {
                                onDismiss()
                                onOpenFade()
                            },
                            modifier = Modifier.heightIn(min = 44.dp),
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 0.dp),
                            border = BorderStroke(1.dp, Color(0xFF4F9CFF))
                        ) {
                            Text("Fade", fontSize = 11.sp, color = Color(0xFF93C5FD))
                        }
                    }
                }
                if (showClearHistoryConfirm) {
                    AlertDialog(
                        onDismissRequest = { showClearHistoryConfirm = false },
                        containerColor = Color(0xFF1A1E29),
                        title = { Text("Onay", color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold) },
                        text = { Text("Tüm geri alma geçmişi temizlenecek. Devam edilsin mi?", color = Color(0xFFB4BCD0), fontSize = 13.sp) },
                        dismissButton = { TextButton(onClick = { showClearHistoryConfirm = false }) { Text("İptal") } },
                        confirmButton = {
                            Button(onClick = {
                                showClearHistoryConfirm = false
                                vm.clearHistoryStatesPro()
                            }) { Text("Onayla") }
                        }
                    )
                }
                if (editingSnapId != null) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        OutlinedTextField(
                            value = editingSnapName,
                            onValueChange = { editingSnapName = it.take(32) },
                            label = { Text("Yeni anlık görüntü adı", fontSize = 10.sp) },
                            singleLine = true,
                            modifier = Modifier.imePadding().weight(1f)
                        )
                        Button(
                            onClick = {
                                val id = editingSnapId
                                val nm = editingSnapName.trim()
                                if (id != null && nm.isNotEmpty()) {
                                    vm.renameHistorySnapshotPro(id, nm)
                                }
                                editingSnapId = null
                                editingSnapName = ""
                            },
                            modifier = Modifier.heightIn(min = 44.dp)
                        ) {
                            Text("Kaydet", fontSize = 11.sp)
                        }
                    }
                }

                HorizontalDivider(color = Color(0x22FFFFFF))

                if (tab == 0) {
                    val states = hData?.states ?: emptyList()
                    if (states.isEmpty()) {
                        Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                            Text("Henüz işlem adımı yok", color = Color(0xFF8B95B0), fontSize = 12.sp)
                        }
                    } else {
                        LazyColumn(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            items(states.reversed(), key = { it.index.toInt() }) { item ->
                                val bg = when {
                                    item.isCurrent -> Color(0xFF233860)
                                    item.isRedo -> Color(0xFF1A1D26)
                                    else -> Color(0xFF1E2330)
                                }
                                Surface(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(10.dp))
                                        .clickable { vm.selectHistoryState(item.index) },
                                    color = bg,
                                    border = if (item.isCurrent) BorderStroke(1.dp, Color(0xFF4F9CFF)) else null
                                ) {
                                    Row(
                                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 9.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                                    ) {
                                        Box(
                                            modifier = Modifier
                                                .size(22.dp)
                                                .clip(CircleShape)
                                                .background(if (item.isCurrent) Color(0xFF4F9CFF) else Color(0xFF2B3142)),
                                            contentAlignment = Alignment.Center
                                        ) {
                                            Text("${item.index}", color = Color.White, fontSize = 10.sp, fontWeight = FontWeight.Bold)
                                        }
                                        Text(
                                            text = localizeEngineLabelTr(item.label),
                                            color = if (item.isRedo) Color(0xFF7D869C) else Color.White,
                                            fontSize = 12.sp,
                                            fontWeight = if (item.isCurrent) FontWeight.Bold else FontWeight.Normal,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.weight(1f)
                                        )
                                        if (item.isCurrent) {
                                            Text("Aktif", color = Color(0xFF93C5FD), fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
                                        }
                                        if (item.index > 0u) {
                                            IconButton(
                                                onClick = { vm.deleteHistoryStatePro(item.index.toInt()) },
                                                modifier = Modifier.size(44.dp)
                                            ) {
                                                Icon(Icons.Default.DeleteOutline, contentDescription = "Adımı Sil", tint = Color(0xFFFF8A8A), modifier = Modifier.size(16.dp))
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else {
                    val snaps = hData?.snapshots ?: emptyList()
                    if (snaps.isEmpty()) {
                        Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                            Text("Henüz anlık görüntü kaydedilmedi", color = Color(0xFF8B95B0), fontSize = 12.sp)
                        }
                    } else {
                        LazyColumn(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            items(snaps, key = { it.id.toLong() }) { snap ->
                                Surface(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(10.dp))
                                        .clickable { vm.selectHistorySnapshot(snap.id) },
                                    color = Color(0xFF1E2330),
                                    border = BorderStroke(1.dp, Color(0x22FFFFFF))
                                ) {
                                    Row(
                                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                                    ) {
                                        Icon(Icons.Default.PhotoCamera, contentDescription = null, tint = Color(0xFFF59E0B), modifier = Modifier.size(16.dp))
                                        Text(
                                            text = snap.name,
                                            color = Color.White,
                                            fontSize = 12.sp,
                                            fontWeight = FontWeight.Medium,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.weight(1f)
                                        )
                                        IconButton(
                                            onClick = {
                                                editingSnapId = snap.id
                                                editingSnapName = snap.name
                                            },
                                            modifier = Modifier.size(44.dp)
                                        ) {
                                            Icon(Icons.Default.Edit, contentDescription = "Yeniden Adlandır", tint = Color(0xFF93C5FD), modifier = Modifier.size(16.dp))
                                        }
                                        IconButton(
                                            onClick = { vm.deleteHistorySnapshot(snap.id) },
                                            modifier = Modifier.size(44.dp)
                                        ) {
                                            Icon(Icons.Default.Delete, contentDescription = "Sil", tint = Color(0xFFFF8A8A), modifier = Modifier.size(15.dp))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// =========================================================================
// 7. EXPORT PRO DIALOG (FORMAT, QUALITY, SCALE, LIVE SIZE ESTIMATE)
// =========================================================================
@Composable
internal fun ExportProDialog(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onDismiss: () -> Unit,
    onLaunchSavePicker: (formatExt: String) -> Unit
) {
    val docW = state.docInfo?.width?.toInt() ?: 2048
    val docH = state.docInfo?.height?.toInt() ?: 2048
    val outW = ((docW * s.exportProScalePct) / 100).coerceAtLeast(1)
    val outH = ((docH * s.exportProScalePct) / 100).coerceAtLeast(1)
    val formats = listOf(
        "jpg" to "JPEG",
        "png" to "PNG",
        "webp" to "WebP",
        "psd" to "PSD",
        "tiff" to "TIFF",
        "pdf" to "PDF",
        "pcraft" to "PCRAFT"
    )
    val scales = listOf(100, 75, 50, 25)
    val supportsQuality = s.exportProFormat == "jpg" || s.exportProFormat == "webp"

    LaunchedEffect(s.exportProFormat, s.exportProQuality, s.exportProScalePct) {
        s.exportProEstimatedBytes = -1L
        vm.estimateExportSizeBytes(s.exportProFormat, s.exportProQuality, s.exportProScalePct) { est ->
            s.exportProEstimatedBytes = est
        }
    }

    val estText = remember(s.exportProEstimatedBytes) {
        val b = s.exportProEstimatedBytes
        when {
            b < 0L -> "Hesaplanıyor..."
            b >= 1024L * 1024L -> String.format(Locale.US, "~%.2f MB", b / (1024.0 * 1024.0))
            else -> "~${(b / 1024L).coerceAtLeast(1L)} KB"
        }
    }

    Dialog(onDismissRequest = onDismiss) {
        Surface(
            modifier = Modifier.imePadding(),
            shape = RoundedCornerShape(20.dp),
            color = Color(0xFF161A24),
            border = BorderStroke(1.dp, Color(0x33FFFFFF))
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                var exportPresets by remember { mutableStateOf<List<com.kastamonushop.app.viewmodel.ExportPresetItem>>(emptyList()) }
                var showSavePresetRow by remember { mutableStateOf(false) }
                var newPresetName by remember { mutableStateOf("") }
                var renamingExportPreset by remember { mutableStateOf<String?>(null) }
                var renameExportName by remember { mutableStateOf("") }

                fun reloadExportPresets() {
                    vm.listExportPresetsAsync { exportPresets = it }
                }
                LaunchedEffect(Unit) { reloadExportPresets() }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Dışa Aktar Pro", color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.Bold)
                    IconButton(onClick = onDismiss, modifier = Modifier.size(44.dp)) {
                        Icon(Icons.Default.Close, contentDescription = "Kapat", tint = Color(0xFFB4BCD0), modifier = Modifier.size(18.dp))
                    }
                }

                // Export Presets Strip (file.export.presets.*)
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    ProPill(
                        selected = showSavePresetRow,
                        onClick = { showSavePresetRow = !showSavePresetRow },
                        label = { Text("+ Şablon Kaydet", fontSize = 10.sp) }
                    )
                    exportPresets.forEach { ep ->
                        Surface(
                            shape = RoundedCornerShape(12.dp),
                            color = Color(0xFF1F2536),
                            border = BorderStroke(1.dp, Color(0x334F9CFF))
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                modifier = Modifier.padding(start = 10.dp, end = 2.dp)
                            ) {
                                Text(
                                    text = "${ep.name} (${ep.format.uppercase()})",
                                    color = Color.White,
                                    fontSize = 10.5.sp,
                                    modifier = Modifier
                                        .clickable {
                                            s.exportProFormat = ep.format
                                            s.exportProQuality = ep.quality
                                            s.exportProScalePct = when {
                                                ep.scalePct >= 90 -> 100
                                                ep.scalePct >= 65 -> 75
                                                ep.scalePct >= 40 -> 50
                                                else -> 25
                                            }
                                            vm.showStatus("Şablon uygulandı: ${ep.name}", 1800L)
                                        }
                                        .padding(vertical = 8.dp)
                                )
                                IconButton(
                                    onClick = {
                                        renamingExportPreset = ep.name
                                        renameExportName = ep.name
                                    },
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(Icons.Default.Edit, contentDescription = "Şablonu Yeniden Adlandır", tint = Color(0xFF93C5FD), modifier = Modifier.size(15.dp))
                                }
                                IconButton(
                                    onClick = { vm.deleteExportPresetPro(ep.name) { reloadExportPresets() } },
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(Icons.Default.Close, contentDescription = "Şablonu Sil", tint = Color(0xFFFF8A8A), modifier = Modifier.size(14.dp))
                                }
                            }
                        }
                    }
                }
                if (renamingExportPreset != null) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        OutlinedTextField(
                            value = renameExportName,
                            onValueChange = { renameExportName = it.take(28) },
                            label = { Text("Yeni şablon adı", fontSize = 10.sp) },
                            singleLine = true,
                            modifier = Modifier.imePadding().weight(1f)
                        )
                        Button(
                            onClick = {
                                val old = renamingExportPreset
                                val nw = renameExportName.trim()
                                if (old != null && nw.isNotEmpty()) {
                                    vm.renameExportPresetPro(old, nw) { reloadExportPresets() }
                                }
                                renamingExportPreset = null
                                renameExportName = ""
                            },
                            modifier = Modifier.heightIn(min = 44.dp)
                        ) {
                            Text("Kaydet", fontSize = 11.sp)
                        }
                    }
                }
                if (showSavePresetRow) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        OutlinedTextField(
                            value = newPresetName,
                            onValueChange = { newPresetName = it.take(28) },
                            label = { Text("Şablon adı (ör. Web JPEG)", fontSize = 10.sp) },
                            singleLine = true,
                            modifier = Modifier.weight(1f)
                        )
                        Button(
                            onClick = {
                                val nm = newPresetName.trim().ifBlank { "${s.exportProFormat.uppercase()} %${s.exportProScalePct}" }
                                vm.saveExportPresetPro(nm, s.exportProFormat, s.exportProQuality, s.exportProScalePct) {
                                    newPresetName = ""
                                    showSavePresetRow = false
                                    reloadExportPresets()
                                }
                            },
                            modifier = Modifier.heightIn(min = 44.dp)
                        ) {
                            Text("Kaydet", fontSize = 11.sp)
                        }
                    }
                }

                Text("Format", color = Color(0xFFB4BCD0), fontSize = 12.sp, fontWeight = FontWeight.Medium)
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    formats.forEach { (ext, lbl) ->
                        ProPill(
                            selected = s.exportProFormat == ext,
                            onClick = { s.exportProFormat = ext },
                            label = { Text(lbl, fontSize = 11.sp) }
                        )
                    }
                }

                if (supportsQuality) {
                    CompactSliderRow(
                        label = "Kalite",
                        valueText = "%${s.exportProQuality}",
                        value = s.exportProQuality.toFloat(),
                        range = 10f..100f,
                        defaultValue = 92f,
                        onChange = { s.exportProQuality = it.roundToInt() }
                    )
                }

                Text("Çözünürlük Ölçeği (${outW}×${outH} px)", color = Color(0xFFB4BCD0), fontSize = 12.sp, fontWeight = FontWeight.Medium)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    scales.forEach { sc ->
                        ProPill(
                            selected = s.exportProScalePct == sc,
                            onClick = { s.exportProScalePct = sc },
                            label = { Text("%$sc", fontSize = 11.sp) }
                        )
                    }
                }

                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = Color(0xFF1F2536),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column {
                            Text("Tahmini Dosya Boyutu", color = Color(0xFF9AA4BD), fontSize = 11.sp)
                            Text("${outW}×${outH} px • ${s.exportProFormat.uppercase()}", color = Color(0xFFB4BCD0), fontSize = 11.sp)
                        }
                        Text(estText, color = Color(0xFF4F9CFF), fontSize = 15.sp, fontWeight = FontWeight.Bold)
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    OutlinedButton(
                        onClick = onDismiss,
                        modifier = Modifier.weight(1f)
                    ) {
                        Text("İptal", color = Color(0xFFB4BCD0))
                    }
                    Button(
                        onClick = {
                            onDismiss()
                            onLaunchSavePicker(s.exportProFormat)
                        },
                        modifier = Modifier.weight(1.4f),
                        colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF2563EB))
                    ) {
                        Icon(Icons.Default.Save, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Dosya Kaydet", fontWeight = FontWeight.SemiBold)
                    }
                }
            }
        }
    }
}
