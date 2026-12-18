package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.addLayerMask
import com.kastamonushop.app.viewmodel.addSolidColorLayer
import com.kastamonushop.app.viewmodel.alignActiveLayer
import com.kastamonushop.app.viewmodel.applyActiveLayerMask
import com.kastamonushop.app.viewmodel.applyAdjustmentOnce
import com.kastamonushop.app.viewmodel.applyLayerMaskProps
import com.kastamonushop.app.viewmodel.applyRefineEdgePro
import com.kastamonushop.app.viewmodel.applySmartWarpPro
import com.kastamonushop.app.viewmodel.applyTransformPro
import com.kastamonushop.app.viewmodel.applyTransformSelection
import com.kastamonushop.app.viewmodel.applyWarpPro
import com.kastamonushop.app.viewmodel.arrangeLayerExtreme
import com.kastamonushop.app.viewmodel.clearActiveLayerPreview
import com.kastamonushop.app.viewmodel.defaultDualColorsPro
import com.kastamonushop.app.viewmodel.deleteActiveLayerMask
import com.kastamonushop.app.viewmodel.deleteHiddenLayersPro
import com.kastamonushop.app.viewmodel.mergeVisibleLayersPro
import com.kastamonushop.app.viewmodel.setSmartObjectStackModePro
import com.kastamonushop.app.viewmodel.distributeLayersPro
import com.kastamonushop.app.viewmodel.enterMaskPaintMode
import com.kastamonushop.app.viewmodel.flattenImage
import com.kastamonushop.app.viewmodel.invertActiveLayerMask
import com.kastamonushop.app.viewmodel.layerMattingAction
import com.kastamonushop.app.viewmodel.layerStyleProAction
import com.kastamonushop.app.viewmodel.maskAllObjects
import com.kastamonushop.app.viewmodel.maskFromTransparency
import com.kastamonushop.app.viewmodel.maskHideSelection
import com.kastamonushop.app.viewmodel.mergeGroupLayer
import com.kastamonushop.app.viewmodel.quickFillPro
import com.kastamonushop.app.viewmodel.resetProxyPreview
import androidx.compose.ui.platform.LocalContext
import com.kastamonushop.app.viewmodel.selectSubjectAi
import com.kastamonushop.app.viewmodel.setLayerFillOpacity
import com.kastamonushop.app.viewmodel.setLayerLabelColor
import com.kastamonushop.app.viewmodel.setLayerLock
import com.kastamonushop.app.viewmodel.setMaskViewMode
import com.kastamonushop.app.viewmodel.setWarpGridSizePro
import com.kastamonushop.app.viewmodel.smartObjectAction
import com.kastamonushop.app.viewmodel.splitWarpGridPro
import com.kastamonushop.app.viewmodel.stampDownPro
import com.kastamonushop.app.viewmodel.stampVisiblePro
import com.kastamonushop.app.viewmodel.swapDualColorsPro
import com.kastamonushop.app.viewmodel.toggleIsolateActiveLayer
import com.kastamonushop.app.viewmodel.toggleLayerMaskEnabled
import com.kastamonushop.app.viewmodel.updateProxyAdjustment
import com.kastamonushop.app.viewmodel.updateProxyMaskProps
import com.kastamonushop.app.viewmodel.updateProxyRefineEdge
import com.kastamonushop.app.viewmodel.updateProxyTransformPro
import com.kastamonushop.app.viewmodel.updateProxyTransformSelection
import com.kastamonushop.app.viewmodel.updateProxyWarpPro
import com.kastamonushop.app.viewmodel.blackWhiteAutoAsync
import uniffi.kastamonushop_ffi.LayerSummary
import kotlin.math.roundToInt

// ==================== LAYER LABEL COLORS ====================

private val LAYER_LABEL_COLORS: List<Pair<String, Color>> = listOf(
    "none" to Color(0xFF4B5563),
    "red" to Color(0xFFEF4444),
    "orange" to Color(0xFFF97316),
    "yellow" to Color(0xFFEAB308),
    "green" to Color(0xFF22C55E),
    "seafoam" to Color(0xFF14B8A6),
    "blue" to Color(0xFF3B82F6),
    "indigo" to Color(0xFF6366F1),
    "magenta" to Color(0xFFD946EF),
    "violet" to Color(0xFF8B5CF6),
    "gray" to Color(0xFF9CA3AF)
)

internal fun labelColorToCompose(id: String): Color? =
    if (id == "none" || id.isBlank()) null
    else LAYER_LABEL_COLORS.firstOrNull { it.first == id }?.second

// ==================== 1. LAYER PRO CONTROLS (INSIDE LAYERS DRAWER) ====================

@Composable
internal fun LayerProControlsSection(
    activeLayer: LayerSummary,
    state: EditorUiState,
    vm: EditorViewModel,
    onOpenMatting: () -> Unit,
    onOpenWarp: () -> Unit,
    onOpenTransform: () -> Unit
,
    onPickReplaceSmartObject: () -> Unit = {}
) {
    var showAlignMenu by remember { mutableStateOf(false) }
    var showDistributeMenu by remember { mutableStateOf(false) }
    var showSmartMenu by remember { mutableStateOf(false) }
    var showStackModeDialog by remember { mutableStateOf(false) }
    var showMoreLayerMenu by remember { mutableStateOf(false) }

    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        // Fill Opacity (keeps Layer Styles visible while fading content)
        CompactSliderRow(
            label = "Dolgu (Fill)",
            valueText = "${(activeLayer.fillOpacity * 100).roundToInt()}%",
            value = activeLayer.fillOpacity,
            range = 0f..1f,
            defaultValue = 1f
        ) {
            vm.setLayerFillOpacity(activeLayer.id, it)
        }

        // Locks Row: Alpha Lock, Pixel Lock, Position Lock, Isolate
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(5.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(
                selected = activeLayer.lockTransparency,
                onClick = { vm.setLayerLock(activeLayer.id, "transparency", !activeLayer.lockTransparency) },
                label = { Text("Alfa Kilidi", fontSize = 10.sp) }
            )
            ProPill(
                selected = activeLayer.lockPixels,
                onClick = { vm.setLayerLock(activeLayer.id, "pixels", !activeLayer.lockPixels) },
                label = { Text("Piksel Kilit", fontSize = 10.sp) }
            )
            ProPill(
                selected = activeLayer.lockPosition,
                onClick = { vm.setLayerLock(activeLayer.id, "position", !activeLayer.lockPosition) },
                label = { Text("Konum Kilit", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = { vm.stampVisiblePro() },
                label = { Text("Görünürleri Damgala", fontSize = 10.sp, color = StudioDesignTokens.Accent) }
            )
            ProPill(
                selected = false,
                onClick = { vm.mergeVisibleLayersPro() },
                label = { Text("Görünürleri Birleştir", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = { vm.deleteHiddenLayersPro() },
                label = { Text("Gizlileri Sil", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = { vm.stampDownPro() },
                label = { Text("Alta Damgala", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = { vm.swapDualColorsPro() },
                label = { Text("Ön↔Arka (X)", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = { vm.defaultDualColorsPro() },
                label = { Text("S/B (D)", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = { vm.quickFillPro("fg_preserve") },
                label = { Text("Ön Doldur (Şef. Korumalı)", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = { vm.quickFillPro("fg") },
                label = { Text("Ön Doldur", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = { vm.quickFillPro("bg_preserve") },
                label = { Text("Arka (Şef. Korumalı)", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = { vm.quickFillPro("history") },
                label = { Text("Geçmişten Doldur", fontSize = 10.sp) }
            )
            ProPill(
                selected = state.layersIsolated,
                onClick = { vm.toggleIsolateActiveLayer() },
                label = { Text(if (state.layersIsolated) "İzole ✓" else "İzole Et", fontSize = 10.sp) }
            )
        }

        // Pro Layer Actions Row: Smart Object, Matting, Warp, Align, More
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(5.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Box {
                ProPill(
                    selected = activeLayer.isSmartObject,
                    onClick = { showSmartMenu = true },
                    label = { Text(if (activeLayer.isSmartObject) "Akıllı Nesne ✓" else "Akıllı Nesne", fontSize = 10.sp) }
                )
                DropdownMenu(expanded = showSmartMenu, onDismissRequest = { showSmartMenu = false }) {
                    if (!activeLayer.isSmartObject) {
                        DropdownMenuItem(
                            text = { Text("Akıllı Nesneye Dönüştür", fontSize = 12.sp) },
                            onClick = { showSmartMenu = false; vm.smartObjectAction("convert") }
                        )
                    } else {
                        DropdownMenuItem(
                            text = { Text("Dönüşümü Sıfırla", fontSize = 12.sp) },
                            onClick = { showSmartMenu = false; vm.smartObjectAction("resetTransform") }
                        )
                        DropdownMenuItem(
                            text = { Text("Katmanlara Aç", fontSize = 12.sp) },
                            onClick = { showSmartMenu = false; vm.smartObjectAction("toLayers") }
                        )
                        DropdownMenuItem(
                            text = { Text("Rasterleştir", fontSize = 12.sp) },
                            onClick = { showSmartMenu = false; vm.smartObjectAction("rasterize") }
                        )
                        DropdownMenuItem(
                            text = { Text(if (activeLayer.smartFiltersEnabled) "Akıllı Filtreleri Kapat" else "Akıllı Filtreleri Aç", fontSize = 12.sp) },
                            onClick = { showSmartMenu = false; vm.smartObjectAction("toggleFilters") }
                        )
                        DropdownMenuItem(
                            text = { Text("Yığın Modu (Stack Mode)...", fontSize = 12.sp) },
                            onClick = { showSmartMenu = false; showStackModeDialog = true }
                        )
                    }
                }
            }
            if (showStackModeDialog) {
                SmartObjectStackModeDialog(
                    onSelect = { mode ->
                        showStackModeDialog = false
                        vm.setSmartObjectStackModePro(mode)
                    },
                    onDismiss = { showStackModeDialog = false }
                )
            }

            ProPill(selected = false, onClick = onOpenMatting, label = { Text("Kenar Temizle", fontSize = 10.sp) })
            ProPill(selected = false, onClick = onOpenTransform, label = { Text("Dönüştür Pro", fontSize = 10.sp) })
            ProPill(selected = false, onClick = onOpenWarp, label = { Text("Bükme (Warp)", fontSize = 10.sp) })

            Box {
                ProPill(selected = false, onClick = { showAlignMenu = true }, label = { Text("Hizala ▾", fontSize = 10.sp) })
                DropdownMenu(expanded = showAlignMenu, onDismissRequest = { showAlignMenu = false }) {
                    val items = listOf(
                        "leftEdges" to "Sola Hizala",
                        "horizontalCenters" to "Yatay Ortala",
                        "rightEdges" to "Sağa Hizala",
                        "topEdges" to "Üste Hizala",
                        "verticalCenters" to "Dikey Ortala",
                        "bottomEdges" to "Alta Hizala"
                    )
                    items.forEach { (edge, title) ->
                        DropdownMenuItem(
                            text = { Text(title, fontSize = 12.sp) },
                            onClick = { showAlignMenu = false; vm.alignActiveLayer(edge, "auto") }
                        )
                    }
                }
            }

            Box {
                ProPill(selected = false, onClick = { showDistributeMenu = true }, label = { Text("Dağıt ▾", fontSize = 10.sp) })
                DropdownMenu(expanded = showDistributeMenu, onDismissRequest = { showDistributeMenu = false }) {
                    val distItems = listOf(
                        "horizontalCenters" to "Yatay Merkezleri Dağıt",
                        "verticalCenters" to "Dikey Merkezleri Dağıt",
                        "horizontally" to "Yatay Boşlukları Eşitle",
                        "vertically" to "Dikey Boşlukları Eşitle",
                        "leftEdges" to "Sol Kenarları Dağıt",
                        "rightEdges" to "Sağ Kenarları Dağıt",
                        "topEdges" to "Üst Kenarları Dağıt",
                        "bottomEdges" to "Alt Kenarları Dağıt"
                    )
                    distItems.forEach { (op, lbl) ->
                        DropdownMenuItem(
                            text = { Text(lbl, fontSize = 12.sp) },
                            onClick = { showDistributeMenu = false; vm.distributeLayersPro(op) }
                        )
                    }
                }
            }

            Box {
                ProPill(selected = false, onClick = { showMoreLayerMenu = true }, label = { Text("Daha ▾", fontSize = 10.sp) })
                DropdownMenu(expanded = showMoreLayerMenu, onDismissRequest = { showMoreLayerMenu = false }) {
                    DropdownMenuItem(
                        text = { Text("En Üste Taşı", fontSize = 12.sp) },
                        onClick = { showMoreLayerMenu = false; vm.arrangeLayerExtreme(activeLayer.id, true) }
                    )
                    DropdownMenuItem(
                        text = { Text("En Alta Taşı", fontSize = 12.sp) },
                        onClick = { showMoreLayerMenu = false; vm.arrangeLayerExtreme(activeLayer.id, false) }
                    )
                    DropdownMenuItem(
                        text = { Text("Düz Renk Katmanı Ekle", fontSize = 12.sp) },
                        onClick = { showMoreLayerMenu = false; vm.addSolidColorLayer(state.colorHex) }
                    )
                    if (activeLayer.isGroup) {
                        DropdownMenuItem(
                            text = { Text("Grubu Birleştir", fontSize = 12.sp) },
                            onClick = { showMoreLayerMenu = false; vm.mergeGroupLayer() }
                        )
                    }
                    if (activeLayer.fxBadges.isNotEmpty()) {
                        DropdownMenuItem(
                            text = { Text("Efekti Ayrı Katmana Çıkar", fontSize = 12.sp) },
                            onClick = { showMoreLayerMenu = false; vm.layerStyleProAction("createLayer") }
                        )
                        DropdownMenuItem(
                            text = { Text("Efektleri %150 Ölçekle", fontSize = 12.sp) },
                            onClick = { showMoreLayerMenu = false; vm.layerStyleProAction("scaleEffects", 150f) }
                        )
                    }
                    DropdownMenuItem(
                        text = { Text("Tüm Resmi Düzleştir", fontSize = 12.sp, color = Color(0xFFFF8A80)) },
                        onClick = { showMoreLayerMenu = false; vm.flattenImage() }
                    )
                }
            }
        }

        // 11-Color Label Dots
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("Etiket:", color = Color(0xFF9CA3AF), fontSize = 10.sp)
            LAYER_LABEL_COLORS.forEach { (id, col) ->
                val sel = activeLayer.labelColor == id
                Box(
                    modifier = Modifier
                        .size(if (sel) 18.dp else 14.dp)
                        .clip(CircleShape)
                        .background(col)
                        .border(if (sel) 2.dp else 1.dp, if (sel) Color.White else Color(0x55FFFFFF), CircleShape)
                        .clickable { vm.setLayerLabelColor(activeLayer.id, id) }
                )
            }
        }

        SmartObjectProStrip(
            vm = vm,
            state = state,
            onPickReplaceContent = onPickReplaceSmartObject
        )
    }
}

// ==================== 2. LAYER MASK PRO PANEL ====================

@Composable
private fun LayerMaskProPanel(
    layerName: String,
    hasMask: Boolean,
    maskEnabled: Boolean,
    hasSelection: Boolean,
    maskPaintMode: Boolean,
    maskViewMode: String,
    density: Float,
    feather: Float,
    onDensity: (Float) -> Unit,
    onFeather: (Float) -> Unit,
    onApplyProps: () -> Unit,
    onSetViewMode: (String) -> Unit,
    onAddRevealAll: () -> Unit,
    onAddHideAll: () -> Unit,
    onAddFromSelection: () -> Unit,
    onAddHideSelection: () -> Unit,
    onAddFromTransparency: () -> Unit,
    onMaskAllObjects: () -> Unit,
    onPaintHide: () -> Unit,
    onPaintReveal: () -> Unit,
    onToggleEnabled: () -> Unit,
    onInvert: () -> Unit,
    onApplyMask: () -> Unit,
    onDeleteMask: () -> Unit,
    onClose: () -> Unit
) {
    Column(
        modifier = Modifier.heightIn(max = 280.dp).verticalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 9.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        BottomEditorHeader(
            title = "Maske Pro: $layerName",
            subtitle = if (hasMask) "Yoğunluk, Yumuşatma ve Rubylith görünümü" else "Tahribatsız katman maskesi oluştur",
            applyLabel = if (hasMask) "Uygula" else "Tamam",
            onClose = onClose,
            onApply = { if (hasMask) onApplyProps() else onClose() }
        )

        if (!hasMask) {
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                SelectActionTile(Icons.Default.Visibility, "Beyaz (Göster)", Modifier.weight(1f), onClick = onAddRevealAll)
                SelectActionTile(Icons.Default.VisibilityOff, "Siyah (Gizle)", Modifier.weight(1f), onClick = onAddHideAll)
            }
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                SelectActionTile(Icons.Default.Gradient, "Şeffaflıktan", Modifier.weight(1f), onClick = onAddFromTransparency)
                SelectActionTile(Icons.Default.AutoAwesome, "Tüm Nesneleri Maskele", Modifier.weight(1f), onClick = onMaskAllObjects)
            }
            if (hasSelection) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    SelectActionTile(Icons.Default.SelectAll, "Seçimi Göster", Modifier.weight(1f), onClick = onAddFromSelection)
                    SelectActionTile(Icons.Default.FlipToBack, "Seçimi Gizle", Modifier.weight(1f), onClick = onAddHideSelection)
                }
            }
        } else {
            // Live Non-Destructive Mask Sliders
            CompactSliderRow("Yoğunluk", "%${density.roundToInt()}", density, 0f..100f, 100f, onChange = onDensity)
            CompactSliderRow("Yumuşatma", "${feather.roundToInt()} px", feather, 0f..120f, 0f, onChange = onFeather)

            // Mask View Modes: Normal / Rubylith Red / Grayscale
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                ProPill(
                    selected = maskViewMode == "off",
                    onClick = { onSetViewMode("off") },
                    label = { Text("Normal", fontSize = 10.sp) }
                )
                ProPill(
                    selected = maskViewMode == "overlay",
                    onClick = { onSetViewMode("toggleOverlay") },
                    label = { Text("Kırmızı Kaplama", fontSize = 10.sp) }
                )
                ProPill(
                    selected = maskViewMode == "gray",
                    onClick = { onSetViewMode("toggleGray") },
                    label = { Text("Siyah-Beyaz Maske", fontSize = 10.sp) }
                )
            }

            // Fixed 2-Row Action Grid (zero scroll)
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                SelectActionTile(Icons.Default.Brush, "Siyah (Gizle)", Modifier.weight(1f), accent = if (maskPaintMode) StudioV2Colors.Amber else Color.White, onClick = onPaintHide)
                SelectActionTile(Icons.Default.AutoFixNormal, "Beyaz (Göster)", Modifier.weight(1f), accent = Color.White, onClick = onPaintReveal)
                SelectActionTile(Icons.Default.Visibility, if (maskEnabled) "Kapat" else "Aç", Modifier.weight(1f), onClick = onToggleEnabled)
            }
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                SelectActionTile(Icons.Default.InvertColors, "Ters Çevir", Modifier.weight(1f), onClick = onInvert)
                SelectActionTile(Icons.Default.Check, "Kalıcı Yap", Modifier.weight(1f), onClick = onApplyMask)
                SelectActionTile(Icons.Default.Delete, "Maskeyi Sil", Modifier.weight(1f), accent = Color(0xFFFF6B6B), onClick = onDeleteMask)
            }
        }
    }
}

// ==================== 3. LAYER MATTING PANEL ====================

@Composable
private fun LayerMattingPanel(
    radius: Float,
    amount: Float,
    onRadius: (Float) -> Unit,
    onAmount: (Float) -> Unit,
    onDefringe: () -> Unit,
    onRemoveBlackMatte: () -> Unit,
    onRemoveWhiteMatte: () -> Unit,
    onDecontaminate: () -> Unit,
    onClose: () -> Unit
) {
    Column(
        modifier = Modifier.heightIn(max = 280.dp).verticalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 9.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        BottomEditorHeader(
            title = "Kenar Temizleme (Matting)",
            subtitle = "Arka plan silme sonrası kenar halelerini ve renk sızıntısını temizle",
            applyLabel = "Kapat",
            onClose = onClose,
            onApply = onClose
        )
        CompactSliderRow("Genişlik / Yarıçap", "${radius.roundToInt()} px", radius, 1f..25f, 2f, onChange = onRadius)
        CompactSliderRow("Dekontaminasyon", "%${amount.roundToInt()}", amount, 10f..100f, 80f, onChange = onAmount)
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            SelectActionTile(Icons.Default.AutoFixHigh, "Defringe (Saçak)", Modifier.weight(1f), onClick = onDefringe)
            SelectActionTile(Icons.Default.ColorLens, "Renk Temizle", Modifier.weight(1f), onClick = onDecontaminate)
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            SelectActionTile(Icons.Default.DarkMode, "Siyah Matı Sil", Modifier.weight(1f), onClick = onRemoveBlackMatte)
            SelectActionTile(Icons.Default.LightMode, "Beyaz Matı Sil", Modifier.weight(1f), onClick = onRemoveWhiteMatte)
        }
    }
}

// ==================== 4. TRANSFORM PRO PANEL (SKEW + PERSPECTIVE + 9-POINT PIVOT) ====================

@Composable
private fun TransformProPanel(
    title: String,
    dx: Float, onDx: (Float) -> Unit,
    dy: Float, onDy: (Float) -> Unit,
    scaleX: Float, onScaleX: (Float) -> Unit,
    scaleY: Float, onScaleY: (Float) -> Unit,
    rotate: Float, onRotate: (Float) -> Unit,
    skewX: Float, onSkewX: (Float) -> Unit,
    skewY: Float, onSkewY: (Float) -> Unit,
    perspX: Float, onPerspX: (Float) -> Unit,
    perspY: Float, onPerspY: (Float) -> Unit,
    flipH: Boolean, onFlipH: () -> Unit,
    flipV: Boolean, onFlipV: () -> Unit,
    pivot: String, onPivot: (String) -> Unit,
    interp: String?, onInterp: ((String) -> Unit)?,
    onReset: () -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit
) {
    var tab by remember { mutableIntStateOf(0) } // 0: Temel, 1: Eğme/Persp, 2: Pivot

    Column(
        modifier = Modifier.heightIn(max = 280.dp).verticalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        BottomEditorHeader(
            title = title,
            subtitle = "Ölçek, açı, eğme, perspektif ve pivot noktası",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = onApply
        )

        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            ProPill(selected = tab == 0, onClick = { tab = 0 }, label = { Text("Temel", fontSize = 10.5.sp) })
            ProPill(selected = tab == 1, onClick = { tab = 1 }, label = { Text("Eğme & Persp", fontSize = 10.5.sp) })
            ProPill(selected = tab == 2, onClick = { tab = 2 }, label = { Text("Pivot", fontSize = 10.5.sp) })
            Spacer(Modifier.weight(1f))
            ProPill(selected = false, onClick = onReset, label = { Text("Sıfırla", fontSize = 10.5.sp) })
        }

        when (tab) {
            0 -> {
                CompactSliderRow("Ölçek X", "%${scaleX.roundToInt()}", scaleX, 10f..250f, 100f, onChange = onScaleX)
                CompactSliderRow("Ölçek Y", "%${scaleY.roundToInt()}", scaleY, 10f..250f, 100f, onChange = onScaleY)
                CompactSliderRow("Döndür", "${rotate.roundToInt()}°", rotate, -180f..180f, 0f, onChange = onRotate)
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    ProPill(selected = flipH, onClick = onFlipH, label = { Text("Yatay Çevir", fontSize = 10.5.sp) })
                    ProPill(selected = flipV, onClick = onFlipV, label = { Text("Dikey Çevir", fontSize = 10.5.sp) })
                }
            }
            1 -> {
                CompactSliderRow("Eğme X (Skew)", "${skewX.roundToInt()}°", skewX, -45f..45f, 0f, onChange = onSkewX)
                CompactSliderRow("Eğme Y (Skew)", "${skewY.roundToInt()}°", skewY, -45f..45f, 0f, onChange = onSkewY)
                CompactSliderRow("Perspektif X", "%${perspX.roundToInt()}", perspX, -40f..40f, 0f, onChange = onPerspX)
                CompactSliderRow("Perspektif Y", "%${perspY.roundToInt()}", perspY, -40f..40f, 0f, onChange = onPerspY)
            }
            else -> {
                CompactSliderRow("Kaydır X", "${dx.roundToInt()} px", dx, -500f..500f, 0f, onChange = onDx)
                CompactSliderRow("Kaydır Y", "${dy.roundToInt()} px", dy, -500f..500f, 0f, onChange = onDy)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    // 3x3 Visual Pivot Selector
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text("Pivot Noktası", color = Color(0xFFB4BCCE), fontSize = 10.sp)
                        val rows = listOf(
                            listOf("topLeft", "top", "topRight"),
                            listOf("left", "center", "right"),
                            listOf("bottomLeft", "bottom", "bottomRight")
                        )
                        rows.forEach { r ->
                            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                r.forEach { key ->
                                    val active = pivot == key
                                    Box(
                                        modifier = Modifier
                                            .size(18.dp)
                                            .clip(RoundedCornerShape(4.dp))
                                            .background(if (active) StudioV2Colors.Amber else Color(0xFF2B3040))
                                            .clickable { onPivot(key) }
                                    )
                                }
                            }
                        }
                    }
                    if (interp != null && onInterp != null) {
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Text("Kalite", color = Color(0xFFB4BCCE), fontSize = 10.sp)
                            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                listOf("bicubic" to "Bicubic", "bilinear" to "Bilinear", "nearest" to "Piksel").forEach { (k, lbl) ->
                                    ProPill(selected = interp == k, onClick = { onInterp(k) }, label = { Text(lbl, fontSize = 10.sp) })
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ==================== 5. MESH WARP PRO PANEL (16 PHOTOCRAFT STYLES) ====================

private val WARP_STYLES_TR = listOf(
    "arc" to "Yay",
    "arcUpper" to "Üst Yay",
    "arcLower" to "Alt Yay",
    "arch" to "Kemer",
    "bulge" to "Şişir",
    "flag" to "Bayrak",
    "wave" to "Dalga",
    "fish" to "Balık",
    "rise" to "Yüksel",
    "fisheye" to "Balıkgözü",
    "inflate" to "Kabart",
    "squeeze" to "Sıkıştır",
    "twist" to "Büküm",
    "cylinder" to "Silindir",
    "shellUpper" to "Üst Kabuk",
    "shellLower" to "Alt Kabuk"
)

@Composable
private fun WarpProPanel(
    style: String, onStyle: (String) -> Unit,
    bend: Float, onBend: (Float) -> Unit,
    hDist: Float, onHDist: (Float) -> Unit,
    vDist: Float, onVDist: (Float) -> Unit,
    vertical: Boolean, onVertical: (Boolean) -> Unit,
    onSmartWarp: (() -> Unit)? = null,
    onWarpGridSize: ((Int) -> Unit)? = null,
    onSplitWarp: ((String) -> Unit)? = null,
    onReset: () -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit
) {
    Column(
        modifier = Modifier.heightIn(max = 280.dp).verticalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        BottomEditorHeader(
            title = "Bükme (Mesh Warp Pro)",
            subtitle = "16 Photoshop bükme stili — canlı 512px önizleme",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = onApply
        )
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(5.dp)
        ) {
            WARP_STYLES_TR.forEach { (id, lbl) ->
                ProPill(
                    selected = style == id,
                    onClick = { onStyle(id) },
                    label = { Text(lbl, fontSize = 10.5.sp) }
                )
            }
        }
        CompactSliderRow("Eğim (Bend)", "%${bend.roundToInt()}", bend, -100f..100f, 0f, onChange = onBend)
        CompactSliderRow("Yatay Distort", "%${hDist.roundToInt()}", hDist, -100f..100f, 0f, onChange = onHDist)
        CompactSliderRow("Dikey Distort", "%${vDist.roundToInt()}", vDist, -100f..100f, 0f, onChange = onVDist)
        Row(modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            ProPill(selected = !vertical, onClick = { onVertical(false) }, label = { Text("Yatay", fontSize = 10.5.sp) })
            ProPill(selected = vertical, onClick = { onVertical(true) }, label = { Text("Dikey", fontSize = 10.5.sp) })
            if (onSmartWarp != null) {
                ProPill(selected = true, onClick = onSmartWarp, label = { Text("Akıllı Nesne Bük", fontSize = 10.sp) })
            }
            // Non-interactive mesh grid/split buttons removed in v2.9.33; interactive mesh lives in Kafes Bükme (Mesh)
            ProPill(selected = false, onClick = onReset, label = { Text("Sıfırla", fontSize = 10.5.sp) })
        }
    }
}

// ==================== 6. REFINE EDGE PRO PANEL (SELECT & MASK) ====================

@Composable
private fun RefineEdgeProPanel(
    hasSelectionOrMask: Boolean,
    viewMode: String, onViewMode: (String) -> Unit,
    onQuickSelectSubject: () -> Unit,
    onQuickSelectBrush: () -> Unit,
    radius: Float, onRadius: (Float) -> Unit,
    smartRadius: Boolean, onSmartRadius: (Boolean) -> Unit,
    smooth: Float, onSmooth: (Float) -> Unit,
    feather: Float, onFeather: (Float) -> Unit,
    contrast: Float, onContrast: (Float) -> Unit,
    shiftEdge: Float, onShiftEdge: (Float) -> Unit,
    decontaminate: Boolean, onDecontaminate: (Boolean) -> Unit,
    decontamAmount: Float, onDecontamAmount: (Float) -> Unit,
    output: String, onOutput: (String) -> Unit,
    onReset: () -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit
) {
    var tab by remember { mutableIntStateOf(0) } // 0: Kenar Algılama, 1: İnce Ayar & Çıktı

    Column(
        modifier = Modifier.heightIn(max = 280.dp).verticalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        BottomEditorHeader(
            title = "Seç ve Maskele (Refine Edge)",
            subtitle = if (hasSelectionOrMask) "Canlı maske önizlemesi ile saç ve kenar inceltme" else "Önce bir alan seçin veya maske ekleyin",
            applyLabel = if (hasSelectionOrMask) "Uygula" else "Kapat",
            onClose = onClose,
            onApply = { if (hasSelectionOrMask) onApply() else onClose() }
        )

        if (!hasSelectionOrMask) {
            Surface(
                shape = RoundedCornerShape(12.dp),
                color = StudioV2Colors.AmberSoft,
                border = BorderStroke(1.dp, StudioV2Colors.Amber.copy(alpha = 0.6f)),
                modifier = Modifier.fillMaxWidth()
            ) {
                Text(
                    "Bu araç mevcut bir seçimin veya maskenin kenarlarını inceltir. Hızlıca başlamak için aşağıdan bir seçim yap:",
                    color = Color.White,
                    fontSize = 11.5.sp,
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp)
                )
            }
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                SelectActionTile(Icons.Default.PersonSearch, "Konuyu Seç", Modifier.weight(1f), onClick = onQuickSelectSubject)
                SelectActionTile(Icons.Default.AutoFixHigh, "Hızlı Seçim Fırçası", Modifier.weight(1f), onClick = onQuickSelectBrush)
            }
        } else {
            // Live Preview View Mode Selector (Photoshop Select & Mask style)
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(5.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Görünüm:", color = Color(0xFF9CA3AF), fontSize = 10.sp)
                listOf(
                    "overlay" to "Kırmızı",
                    "transparent" to "Şeffaf",
                    "gray" to "Siyah-Beyaz",
                    "outline" to "Çizgi"
                ).forEach { (id, lbl) ->
                    ProPill(selected = viewMode == id, onClick = { onViewMode(id) }, label = { Text(lbl, fontSize = 10.sp) })
                }
            }

            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                ProPill(selected = tab == 0, onClick = { tab = 0 }, label = { Text("Kenar Algılama", fontSize = 10.5.sp) })
                ProPill(selected = tab == 1, onClick = { tab = 1 }, label = { Text("İnce Ayar & Çıktı", fontSize = 10.5.sp) })
                Spacer(Modifier.weight(1f))
                ProPill(selected = false, onClick = onReset, label = { Text("Sıfırla", fontSize = 10.5.sp) })
            }

            if (tab == 0) {
                Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                    Text("Akıllı Yarıçap (Smart Radius)", color = Color.White, fontSize = 11.5.sp)
                    Switch(checked = smartRadius, onCheckedChange = onSmartRadius)
                }
                CompactSliderRow("Yarıçap", "${radius.roundToInt()} px", radius, 0f..80f, 2f, onChange = onRadius)
                CompactSliderRow("Pürüzsüzleştir", "${smooth.roundToInt()}", smooth, 0f..100f, 0f, onChange = onSmooth)
                CompactSliderRow("Yumuşat (Feather)", "${feather.roundToInt()} px", feather, 0f..80f, 0f, onChange = onFeather)
            } else {
                CompactSliderRow("Kontrast", "%${contrast.roundToInt()}", contrast, 0f..100f, 0f, onChange = onContrast)
                CompactSliderRow("Kenar Kaydır", "%${shiftEdge.roundToInt()}", shiftEdge, -100f..100f, 0f, onChange = onShiftEdge)
                Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                    Text("Renk Dekontaminasyonu", color = Color.White, fontSize = 11.5.sp)
                    Switch(checked = decontaminate, onCheckedChange = onDecontaminate)
                }
                if (decontaminate) {
                    CompactSliderRow("Dekont. Gücü", "%${decontamAmount.roundToInt()}", decontamAmount, 0f..100f, 50f, onChange = onDecontamAmount)
                }
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(5.dp)
                ) {
                    listOf(
                        "selection" to "Seçim",
                        "layerMask" to "Katman Maskesi",
                        "newLayer" to "Yeni Katman",
                        "newLayerWithMask" to "Maskeli Katman"
                    ).forEach { (id, lbl) ->
                        ProPill(selected = output == id, onClick = { onOutput(id) }, label = { Text(lbl, fontSize = 10.sp) })
                    }
                }
            }
        }
    }
}


// ==================== 7. EXTENDED PANEL HOST (KEEPS StudioBottomPanelHost UNDER JVM 64KB LIMIT) ====================

@Composable
internal fun LayerMattingWarpPanelHost(
    panel: BottomPanel,
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClearAdjustGpuPreviewOnly: () -> Unit
) {
    when (panel) {
                BottomPanel.LAYER_TRANSFORM -> {
                    val activeName = state.layers.firstOrNull { it.isActive }?.name ?: "Aktif Katman"
                    val pushTx: () -> Unit = {
                        vm.updateProxyTransformPro(
                            s.layerDx, s.layerDy, s.layerScaleXPct, s.layerScaleYPct,
                            s.layerRotDeg, s.layerSkewX, s.layerSkewY,
                            s.layerPerspX, s.layerPerspY, s.layerFlipH, s.layerFlipV,
                            s.layerPivot, s.layerInterp
                        )
                    }
                    TransformProPanel(
                        title = "Dönüştür Pro: $activeName",
                        dx = s.layerDx, onDx = { s.layerDx = it; pushTx() },
                        dy = s.layerDy, onDy = { s.layerDy = it; pushTx() },
                        scaleX = s.layerScaleXPct, onScaleX = { s.layerScaleXPct = it; pushTx() },
                        scaleY = s.layerScaleYPct, onScaleY = { s.layerScaleYPct = it; pushTx() },
                        rotate = s.layerRotDeg, onRotate = { s.layerRotDeg = it; pushTx() },
                        skewX = s.layerSkewX, onSkewX = { s.layerSkewX = it; pushTx() },
                        skewY = s.layerSkewY, onSkewY = { s.layerSkewY = it; pushTx() },
                        perspX = s.layerPerspX, onPerspX = { s.layerPerspX = it; pushTx() },
                        perspY = s.layerPerspY, onPerspY = { s.layerPerspY = it; pushTx() },
                        flipH = s.layerFlipH, onFlipH = { s.layerFlipH = !s.layerFlipH; pushTx() },
                        flipV = s.layerFlipV, onFlipV = { s.layerFlipV = !s.layerFlipV; pushTx() },
                        pivot = s.layerPivot, onPivot = { s.layerPivot = it; pushTx() },
                        interp = s.layerInterp, onInterp = { s.layerInterp = it; pushTx() },
                        onReset = { s.resetTransformPro(); vm.resetProxyPreview() },
                        onClose = {
                            s.requestCloseActivePanelAction?.invoke() ?: run {
                                vm.clearActiveLayerPreview()
                                vm.endProxyPreview()
                                s.activePanel = BottomPanel.DOCK
                                s.activeWorkspaceV2 = s.lastWorkspaceV2
                            }
                        },
                        onApply = {
                            vm.applyTransformPro(
                                s.layerDx, s.layerDy, s.layerScaleXPct, s.layerScaleYPct,
                                s.layerRotDeg, s.layerSkewX, s.layerSkewY,
                                s.layerPerspX, s.layerPerspY, s.layerFlipH, s.layerFlipV,
                                s.layerPivot, s.layerInterp,
                                onSuccess = { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = null }
                            )
                        }
                    )
                }

                BottomPanel.LAYER_MASK_EDIT -> {
                    val activeL = state.layers.firstOrNull { it.isActive }
                    LaunchedEffect(activeL?.id, activeL?.hasMask) {
                        if (activeL?.hasMask == true) {
                            s.maskDensity = activeL.maskDensity
                            s.maskFeather = activeL.maskFeather
                        }
                    }
                    LayerMaskProPanel(
                        layerName = activeL?.name ?: "Katman",
                        hasMask = activeL?.hasMask == true,
                        maskEnabled = activeL?.maskEnabled == true,
                        hasSelection = state.selectionBounds != null,
                        maskPaintMode = state.maskPaintMode,
                        maskViewMode = state.maskViewMode,
                        density = s.maskDensity,
                        feather = s.maskFeather,
                        onDensity = { s.maskDensity = it; vm.updateProxyMaskProps(s.maskDensity, s.maskFeather) },
                        onFeather = { s.maskFeather = it; vm.updateProxyMaskProps(s.maskDensity, s.maskFeather) },
                        onApplyProps = {
                            vm.applyLayerMaskProps(s.maskDensity, s.maskFeather)
                            s.activePanel = BottomPanel.DOCK
                            s.activeWorkspaceV2 = null
                        },
                        onSetViewMode = { vm.setMaskViewMode(it) },
                        onAddRevealAll = { vm.addLayerMask("revealAll") },
                        onAddHideAll = { vm.addLayerMask("hideAll") },
                        onAddFromSelection = { vm.addLayerMask("revealSelection") },
                        onAddHideSelection = { vm.maskHideSelection() },
                        onAddFromTransparency = { vm.maskFromTransparency() },
                        onMaskAllObjects = { vm.maskAllObjects(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = null },
                        onPaintHide = {
                            vm.enterMaskPaintMode(hideWithBlack = true)
                            s.activePanel = BottomPanel.DOCK
                        },
                        onPaintReveal = {
                            vm.enterMaskPaintMode(hideWithBlack = false)
                            s.activePanel = BottomPanel.DOCK
                        },
                        onToggleEnabled = {
                            if (activeL != null) vm.toggleLayerMaskEnabled(activeL.id, !activeL.maskEnabled)
                        },
                        onInvert = { vm.invertActiveLayerMask() },
                        onApplyMask = {
                            if (state.maskViewMode != "off") vm.setMaskViewMode("off")
                            vm.applyActiveLayerMask()
                            s.activePanel = BottomPanel.DOCK
                            s.activeWorkspaceV2 = null
                        },
                        onDeleteMask = {
                            if (state.maskViewMode != "off") vm.setMaskViewMode("off")
                            vm.deleteActiveLayerMask()
                        },
                        onClose = {
                            if (state.maskViewMode != "off") vm.setMaskViewMode("off")
                            vm.endProxyPreview()
                            vm.setTool(ActiveTool.NONE)
                            s.activePanel = BottomPanel.DOCK
                            s.activeWorkspaceV2 = s.lastWorkspaceV2
                        }
                    )
                }
                BottomPanel.BW_PRO_EDIT -> BlackWhiteProPanel(
                    s = s,
                    onPreview = { vm.updateProxyAdjustment("blackWhite", s.buildBwProJson()) },
                    onAutoMix = {
                        vm.blackWhiteAutoAsync { vals ->
                            if (vals.size >= 6) {
                                s.bwWeights = vals
                                vm.updateProxyAdjustment("blackWhite", s.buildBwProJson())
                            }
                        }
                    },
                    onReset = {
                        s.resetBwPro()
                        vm.updateProxyAdjustment("blackWhite", s.buildBwProJson())
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { onClearAdjustGpuPreviewOnly(); vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = { vm.applyAdjustmentOnce("blackWhite", s.buildBwProJson(), "Siyah-Beyaz Pro"); s.resetBwPro(); vm.beginProxyPreview() }
                )
                BottomPanel.PHOTO_FILTER_EDIT -> PhotoFilterProPanel(
                    s = s,
                    onPreview = { vm.updateProxyAdjustment("photoFilter", s.buildPhotoFilterJson()) },
                    onReset = {
                        s.resetPhotoFilterPro()
                        vm.updateProxyAdjustment("photoFilter", s.buildPhotoFilterJson())
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { onClearAdjustGpuPreviewOnly(); vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = { vm.applyAdjustmentOnce("photoFilter", s.buildPhotoFilterJson(), "Fotoğraf Filtresi"); s.resetPhotoFilterPro(); vm.beginProxyPreview() }
                )
                BottomPanel.SELECTIVE_COLOR_EDIT -> SelectiveColorProPanel(
                    s = s,
                    onPreview = { vm.updateProxyAdjustment("selectiveColor", s.buildSelectiveColorJson()) },
                    onReset = {
                        s.resetSelectiveColorPro()
                        vm.resetProxyPreview()
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { onClearAdjustGpuPreviewOnly(); vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = { vm.applyAdjustmentOnce("selectiveColor", s.buildSelectiveColorJson(), "Seçici Renk"); s.resetSelectiveColorPro(); vm.beginProxyPreview() }
                )
                BottomPanel.CHANNEL_MIXER_EDIT -> ChannelMixerProPanel(
                    s = s,
                    onPreview = { vm.updateProxyAdjustment("channelMixer", s.buildChannelMixerJson()) },
                    onReset = {
                        s.resetChannelMixerPro()
                        vm.resetProxyPreview()
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { onClearAdjustGpuPreviewOnly(); vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = { vm.applyAdjustmentOnce("channelMixer", s.buildChannelMixerJson(), "Kanal Karıştırıcı"); s.resetChannelMixerPro(); vm.beginProxyPreview() }
                )
                BottomPanel.GRADIENT_MAP_EDIT -> GradientMapProPanel(
                    s = s,
                    onPreview = { vm.updateProxyAdjustment("gradientMap", s.buildGradientMapJson()) },
                    onReset = {
                        s.resetGradientMapPro()
                        vm.updateProxyAdjustment("gradientMap", s.buildGradientMapJson())
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { onClearAdjustGpuPreviewOnly(); vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = { vm.applyAdjustmentOnce("gradientMap", s.buildGradientMapJson(), "Degrade Eşleme"); s.resetGradientMapPro(); vm.beginProxyPreview() }
                )
                BottomPanel.WARP_PRO_EDIT -> {
                    val pushWarp: () -> Unit = {
                        if (kotlin.math.abs(s.warpBend) < 0.01f && kotlin.math.abs(s.warpHDist) < 0.01f && kotlin.math.abs(s.warpVDist) < 0.01f) {
                            vm.resetProxyPreview()
                        } else {
                            vm.updateProxyWarpPro(s.warpStyle, s.warpBend, s.warpHDist, s.warpVDist, s.warpVertical, s.warpInterp)
                        }
                    }
                    WarpProPanel(
                        style = s.warpStyle, onStyle = { s.warpStyle = it; pushWarp() },
                        bend = s.warpBend, onBend = { s.warpBend = it; pushWarp() },
                        hDist = s.warpHDist, onHDist = { s.warpHDist = it; pushWarp() },
                        vDist = s.warpVDist, onVDist = { s.warpVDist = it; pushWarp() },
                        vertical = s.warpVertical, onVertical = { s.warpVertical = it; pushWarp() },
                        onSmartWarp = { vm.applySmartWarpPro(s.warpStyle, s.warpBend, s.warpHDist, s.warpVDist, s.warpVertical, s.warpInterp) },
                        onWarpGridSize = { sz -> vm.setWarpGridSizePro(sz) },
                        onSplitWarp = { mode -> vm.splitWarpGridPro(mode) },
                        onReset = { s.resetWarpPro(); pushWarp() },
                        onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                        onApply = {
                            vm.applyWarpPro(
                                s.warpStyle, s.warpBend, s.warpHDist, s.warpVDist, s.warpVertical, s.warpInterp,
                                onSuccess = { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = null }
                            )
                        }
                    )
                }
                BottomPanel.REFINE_EDGE_EDIT -> {
                    val context = LocalContext.current
                    val hasSelOrMask = state.selectionBounds != null || state.layers.firstOrNull { it.isActive }?.hasMask == true
                    val pushRe: () -> Unit = {
                        vm.updateProxyRefineEdge(
                            s.reRadius, s.reSmartRadius, s.reSmooth, s.reFeather,
                            s.reContrast, s.reShiftEdge, s.reDecontaminate, s.reDecontamAmount, s.reOutput, s.reViewMode
                        )
                    }
                    LaunchedEffect(hasSelOrMask) {
                        if (hasSelOrMask) {
                            vm.endProxyPreview()
                            vm.beginProxyPreview()
                            pushRe()
                        }
                    }
                    RefineEdgeProPanel(
                        hasSelectionOrMask = hasSelOrMask,
                        viewMode = s.reViewMode, onViewMode = { s.reViewMode = it; pushRe() },
                        onQuickSelectSubject = { vm.selectSubjectAi(context) },
                        onQuickSelectBrush = {
                            vm.endProxyPreview()
                            vm.setTool(ActiveTool.SELECT_QUICK)
                            s.activePanel = BottomPanel.SELECT_MENU
                        },
                        radius = s.reRadius, onRadius = { s.reRadius = it; pushRe() },
                        smartRadius = s.reSmartRadius, onSmartRadius = { s.reSmartRadius = it; pushRe() },
                        smooth = s.reSmooth, onSmooth = { s.reSmooth = it; pushRe() },
                        feather = s.reFeather, onFeather = { s.reFeather = it; pushRe() },
                        contrast = s.reContrast, onContrast = { s.reContrast = it; pushRe() },
                        shiftEdge = s.reShiftEdge, onShiftEdge = { s.reShiftEdge = it; pushRe() },
                        decontaminate = s.reDecontaminate, onDecontaminate = { s.reDecontaminate = it; pushRe() },
                        decontamAmount = s.reDecontamAmount, onDecontamAmount = { s.reDecontamAmount = it; pushRe() },
                        output = s.reOutput, onOutput = { s.reOutput = it; pushRe() },
                        onReset = { s.resetRefineEdgePro(); pushRe() },
                        onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                        onApply = {
                            vm.applyRefineEdgePro(
                                s.reRadius, s.reSmartRadius, s.reSmooth, s.reFeather,
                                s.reContrast, s.reShiftEdge, s.reDecontaminate, s.reDecontamAmount, s.reOutput,
                                onSuccess = { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = null }
                            )
                        }
                    )
                }
                BottomPanel.TRANSFORM_SELECTION_EDIT -> {
                    val pushSelTx: () -> Unit = {
                        vm.updateProxyTransformSelection(
                            s.selTxDx, s.selTxDy, s.selTxScaleX, s.selTxScaleY,
                            s.selTxRot, s.selTxSkewX, s.selTxSkewY,
                            s.selTxPerspX, s.selTxPerspY, s.selTxFlipH, s.selTxFlipV, s.selTxPivot
                        )
                    }
                    TransformProPanel(
                        title = "Seçimi Dönüştür",
                        dx = s.selTxDx, onDx = { s.selTxDx = it; pushSelTx() },
                        dy = s.selTxDy, onDy = { s.selTxDy = it; pushSelTx() },
                        scaleX = s.selTxScaleX, onScaleX = { s.selTxScaleX = it; pushSelTx() },
                        scaleY = s.selTxScaleY, onScaleY = { s.selTxScaleY = it; pushSelTx() },
                        rotate = s.selTxRot, onRotate = { s.selTxRot = it; pushSelTx() },
                        skewX = s.selTxSkewX, onSkewX = { s.selTxSkewX = it; pushSelTx() },
                        skewY = s.selTxSkewY, onSkewY = { s.selTxSkewY = it; pushSelTx() },
                        perspX = s.selTxPerspX, onPerspX = { s.selTxPerspX = it; pushSelTx() },
                        perspY = s.selTxPerspY, onPerspY = { s.selTxPerspY = it; pushSelTx() },
                        flipH = s.selTxFlipH, onFlipH = { s.selTxFlipH = !s.selTxFlipH; pushSelTx() },
                        flipV = s.selTxFlipV, onFlipV = { s.selTxFlipV = !s.selTxFlipV; pushSelTx() },
                        pivot = s.selTxPivot, onPivot = { s.selTxPivot = it; pushSelTx() },
                        interp = null, onInterp = null,
                        onReset = { s.resetTransformSelectionPro(); vm.resetProxyPreview() },
                        onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                        onApply = {
                            vm.applyTransformSelection(
                                s.selTxDx, s.selTxDy, s.selTxScaleX, s.selTxScaleY,
                                s.selTxRot, s.selTxSkewX, s.selTxSkewY,
                                s.selTxPerspX, s.selTxPerspY, s.selTxFlipH, s.selTxFlipV, s.selTxPivot,
                                onSuccess = { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = null }
                            )
                        }
                    )
                }
                BottomPanel.LAYER_MATTING_EDIT -> LayerMattingPanel(
                    radius = s.mattingRadius, onRadius = { s.mattingRadius = it },
                    amount = s.mattingAmount, onAmount = { s.mattingAmount = it },
                    onDefringe = { vm.layerMattingAction("defringe", s.mattingAmount, s.mattingRadius) { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = null } },
                    onRemoveBlackMatte = { vm.layerMattingAction("removeBlackMatte") { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = null } },
                    onRemoveWhiteMatte = { vm.layerMattingAction("removeWhiteMatte") { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = null } },
                    onDecontaminate = { vm.layerMattingAction("colorDecontaminate", s.mattingAmount, s.mattingRadius) { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = null } },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } }
                )

        else -> Unit
    }
}
