package com.kastamonushop.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.addLayerMask
import com.kastamonushop.app.viewmodel.applyActiveLayerMask
import com.kastamonushop.app.viewmodel.applyGrowOrSimilarSelection
import com.kastamonushop.app.viewmodel.applyLayerMaskProps
import com.kastamonushop.app.viewmodel.applyModifySelection
import com.kastamonushop.app.viewmodel.clearSelection
import com.kastamonushop.app.viewmodel.copyMergedToNewLayerPro
import com.kastamonushop.app.viewmodel.deleteActiveLayerMask
import com.kastamonushop.app.viewmodel.deleteVectorMaskPro
import com.kastamonushop.app.viewmodel.deselect
import com.kastamonushop.app.viewmodel.editVectorMaskPropsPro
import com.kastamonushop.app.viewmodel.enterMaskPaintMode
import com.kastamonushop.app.viewmodel.featherSelection
import com.kastamonushop.app.viewmodel.fillSelectionWithColor
import com.kastamonushop.app.viewmodel.invertActiveLayerMask
import com.kastamonushop.app.viewmodel.layerViaCopy
import com.kastamonushop.app.viewmodel.layerViaCutPro
import com.kastamonushop.app.viewmodel.maskAllObjects
import com.kastamonushop.app.viewmodel.maskFromTransparency
import com.kastamonushop.app.viewmodel.maskHideSelection
import com.kastamonushop.app.viewmodel.rasterizeVectorMaskPro
import com.kastamonushop.app.viewmodel.reselectPro
import com.kastamonushop.app.viewmodel.selectInverse
import com.kastamonushop.app.viewmodel.selectionToShapeLayerPro
import com.kastamonushop.app.viewmodel.selectionToWorkPathPro
import com.kastamonushop.app.viewmodel.setMaskViewMode
import com.kastamonushop.app.viewmodel.toggleClippingMask
import com.kastamonushop.app.viewmodel.toggleLayerMaskEnabled
import com.kastamonushop.app.viewmodel.toggleLayerMaskLinkedPro
import com.kastamonushop.app.viewmodel.toggleQuickMaskMode
import com.kastamonushop.app.viewmodel.updateProxyMaskProps
import com.kastamonushop.app.viewmodel.vectorMaskActionPro
import com.kastamonushop.app.viewmodel.vectorPathSelectionPro
import uniffi.kastamonushop_ffi.LayerSummary
import kotlin.math.roundToInt

@Composable
internal fun SelectProRefineSubTab(
    vm: EditorViewModel,
    state: EditorUiState,
    hasSelection: Boolean,
    refineSub: Int,
    onSelectRefineSub: (Int) -> Unit,
    growTol: Float,
    onChangeGrowTol: (Float) -> Unit,
    sampleAll: Boolean,
    onChangeSampleAll: (Boolean) -> Unit,
    onOpenSelectModify: () -> Unit,
    onOpenRefineEdge: () -> Unit,
    onOpenTransformSelection: () -> Unit,
    onOpenContentAwareFill: () -> Unit,
    onOpenContentAwareMove: () -> Unit,
    onOpenLayerMatting: () -> Unit
) {
    SelectInlineSubTabs(
        labels = listOf("İşlem", "Temel", "Kenar", "Benzer"),
        selectedIndex = refineSub,
        onSelect = onSelectRefineSub
    )

    when (refineSub) {
        0 -> {
            FadedIconToolStrip {
                StudioIconToolItem(
                    icon = Icons.Default.DeleteOutline,
                    label = "Sil",
                    enabledLook = hasSelection,
                    destructive = true,
                    onClick = { vm.clearSelection() }
                )
                StudioIconToolItem(
                    icon = Icons.Default.FormatColorFill,
                    label = "Doldur",
                    enabledLook = hasSelection,
                    onClick = { vm.fillSelectionWithColor(state.colorHex) }
                )
                StudioIconToolItem(
                    icon = Icons.Default.AutoFixHigh,
                    label = "İçeriğe Dolgu",
                    enabledLook = hasSelection,
                    onClick = onOpenContentAwareFill
                )
                StudioIconToolItem(
                    icon = Icons.Default.OpenWith,
                    label = "İçeriğe Taşı",
                    enabledLook = hasSelection,
                    onClick = onOpenContentAwareMove
                )
                StudioIconToolItem(
                    icon = Icons.Default.ContentCopy,
                    label = "Katmana Kopyala",
                    enabledLook = hasSelection,
                    onClick = { vm.layerViaCopy() }
                )
                StudioIconToolItem(
                    icon = Icons.Default.ContentCut,
                    label = "Katmana Kes",
                    enabledLook = hasSelection,
                    onClick = { vm.layerViaCutPro() }
                )
                StudioIconToolItem(
                    icon = Icons.Default.Layers,
                    label = "Birleştirip Kopyala",
                    onClick = { vm.copyMergedToNewLayerPro() }
                )
            }
        }
        1 -> {
            FadedIconToolStrip {
                StudioIconToolItem(
                    icon = Icons.Default.Tune,
                    label = "İncelt",
                    enabledLook = hasSelection,
                    onClick = onOpenSelectModify
                )
                StudioIconToolItem(
                    icon = Icons.Default.AutoAwesome,
                    label = "Seç&Maskele",
                    enabledLook = hasSelection,
                    onClick = onOpenRefineEdge
                )
                StudioIconToolItem(
                    icon = Icons.Default.SwapHoriz,
                    label = "Ters Çevir",
                    enabledLook = hasSelection,
                    onClick = { vm.selectInverse() }
                )
                StudioIconToolItem(
                    icon = Icons.Default.Transform,
                    label = "Dönüştür",
                    enabledLook = hasSelection,
                    onClick = onOpenTransformSelection
                )
                StudioIconToolItem(
                    icon = Icons.Default.Gesture,
                    label = "Yola Çevir",
                    enabledLook = hasSelection,
                    onClick = { vm.selectionToWorkPathPro(2f) }
                )
                StudioIconToolItem(
                    icon = Icons.Default.Category,
                    label = "Şekle Çevir",
                    enabledLook = hasSelection,
                    onClick = { vm.selectionToShapeLayerPro(2f) }
                )
                StudioIconToolItem(
                    icon = Icons.Default.Replay,
                    label = "Son Seçim",
                    onClick = { vm.reselectPro() }
                )
            }
        }
        2 -> {
            FadedIconToolStrip {
                StudioIconToolItem(
                    icon = Icons.Default.BlurOn,
                    label = "Yumuşat",
                    enabledLook = hasSelection,
                    onClick = { vm.featherSelection(6f) }
                )
                StudioIconToolItem(
                    icon = Icons.Default.UnfoldMore,
                    label = "Genişlet",
                    enabledLook = hasSelection,
                    onClick = { vm.applyModifySelection("expand", 4f) }
                )
                StudioIconToolItem(
                    icon = Icons.Default.UnfoldLess,
                    label = "Daralt",
                    enabledLook = hasSelection,
                    onClick = { vm.applyModifySelection("contract", 4f) }
                )
                StudioIconToolItem(
                    icon = Icons.Default.AutoFixNormal,
                    label = "Pürüzsüz",
                    enabledLook = hasSelection,
                    onClick = { vm.applyModifySelection("smooth", 4f) }
                )
                StudioIconToolItem(
                    icon = Icons.Default.BorderOuter,
                    label = "Kenarlık",
                    enabledLook = hasSelection,
                    onClick = { vm.applyModifySelection("border", 4f) }
                )
                StudioIconToolItem(
                    icon = Icons.Default.AutoAwesome,
                    label = "Kenar Editör",
                    enabledLook = hasSelection,
                    onClick = onOpenRefineEdge
                )
                StudioIconToolItem(
                    icon = Icons.Default.CleaningServices,
                    label = "Kenar Temizle",
                    onClick = onOpenLayerMatting
                )
            }
        }
        else -> {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                CompactSliderRow(
                    label = "Tolerans",
                    valueText = "${growTol.roundToInt()}",
                    value = growTol,
                    range = 0f..100f,
                    defaultValue = 32f,
                    onChange = onChangeGrowTol
                )
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 44.dp)
                        .padding(horizontal = 4.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = "Tüm Katmanlar",
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Medium,
                        color = StudioV2Colors.TextPrimary
                    )
                    Switch(
                        checked = sampleAll,
                        onCheckedChange = onChangeSampleAll,
                        colors = SwitchDefaults.colors(
                            checkedThumbColor = Color(0xFF111318),
                            checkedTrackColor = StudioV2Colors.Amber
                        )
                    )
                }
                FadedIconToolStrip {
                    StudioIconToolItem(
                        icon = Icons.Default.OpenInFull,
                        label = "Bitişik Büyüt",
                        enabledLook = hasSelection,
                        onClick = {
                            vm.applyGrowOrSimilarSelection(
                                similar = false,
                                tolerance = growTol,
                                sampleAllLayers = sampleAll
                            )
                        }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.Colorize,
                        label = "Benzer Renkler",
                        enabledLook = hasSelection,
                        onClick = {
                            vm.applyGrowOrSimilarSelection(
                                similar = true,
                                tolerance = growTol,
                                sampleAllLayers = sampleAll
                            )
                        }
                    )
                }
            }
        }
    }
}

@Composable
internal fun SelectProMaskSubTab(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    activeLayer: LayerSummary?,
    hasSelection: Boolean,
    maskSub: Int,
    onSelectMaskSub: (Int) -> Unit,
    inMaskPropsTab: Boolean,
    onSetMaskProxyActive: (Boolean) -> Unit,
    onShowMoveMaskDialog: () -> Unit,
    vmEnabled: Boolean,
    vmLinked: Boolean,
    vmExists: Boolean,
    onReloadVectorMaskInfo: () -> Unit,
    onOpenVectorMask: () -> Unit
) {
    val hasMask = activeLayer?.hasMask == true
    val noMaskMsg = "Önce bu katmana bir maske ekleyin"

    SelectInlineSubTabs(
        labels = listOf("Katman", "Özellik", "Vektör"),
        selectedIndex = maskSub,
        onSelect = onSelectMaskSub
    )

    when (maskSub) {
        0 -> {
            FadedIconToolStrip {
                StudioIconToolItem(
                    icon = Icons.Default.Masks,
                    label = "Hızlı Maske",
                    selected = state.quickMaskMode,
                    onClick = { vm.toggleQuickMaskMode(!state.quickMaskMode) }
                )
                StudioIconToolItem(
                    icon = Icons.Default.Brush,
                    label = "Maskeyi Boya",
                    selected = state.maskPaintMode,
                    onClick = { vm.enterMaskPaintMode() }
                )
                StudioIconToolItem(
                    icon = Icons.Default.SubdirectoryArrowRight,
                    label = "Kırpma Maskesi",
                    selected = activeLayer?.clipped == true,
                    onClick = { vm.toggleClippingMask() }
                )
                StudioIconToolItem(
                    icon = Icons.Default.FilterFrames,
                    label = "Maskele",
                    enabledLook = hasSelection,
                    onClick = { vm.addLayerMask("revealSelection") }
                )
                StudioIconToolItem(
                    icon = Icons.Default.VisibilityOff,
                    label = "Seçimi Gizle",
                    enabledLook = hasSelection,
                    onClick = { vm.maskHideSelection() }
                )
                StudioIconToolItem(
                    icon = Icons.Default.CheckBoxOutlineBlank,
                    label = "Beyaz Maske",
                    onClick = { vm.addLayerMask("revealAll") }
                )
                StudioIconToolItem(
                    icon = Icons.Default.IndeterminateCheckBox,
                    label = "Siyah Maske",
                    onClick = { vm.addLayerMask("hideAll") }
                )
                StudioIconToolItem(
                    icon = Icons.Default.Opacity,
                    label = "Şeffaflık",
                    onClick = { vm.maskFromTransparency() }
                )
                StudioIconToolItem(
                    icon = Icons.Default.AutoAwesome,
                    label = "Tüm Nesneler",
                    onClick = { vm.maskAllObjects() }
                )
                StudioIconToolItem(
                    icon = if (activeLayer?.maskEnabled == true) Icons.Default.Visibility else Icons.Default.VisibilityOff,
                    label = "Aç/Kapa",
                    selected = hasMask && activeLayer?.maskEnabled == true,
                    enabledLook = hasMask,
                    onClick = {
                        if (hasMask && activeLayer != null) {
                            vm.toggleLayerMaskEnabled(activeLayer.id, !activeLayer.maskEnabled)
                        } else {
                            vm.showStatus(noMaskMsg, 2000L)
                        }
                    }
                )
                StudioIconToolItem(
                    icon = Icons.Default.InvertColors,
                    label = "Ters Çevir",
                    enabledLook = hasMask,
                    onClick = {
                        if (hasMask) vm.invertActiveLayerMask()
                        else vm.showStatus(noMaskMsg, 2000L)
                    }
                )
                StudioIconToolItem(
                    icon = Icons.Default.Link,
                    label = "Zincir",
                    enabledLook = hasMask,
                    onClick = {
                        if (hasMask) vm.toggleLayerMaskLinkedPro()
                        else vm.showStatus(noMaskMsg, 2000L)
                    }
                )
                StudioIconToolItem(
                    icon = Icons.Default.DriveFileMove,
                    label = "Aktar",
                    enabledLook = hasMask && activeLayer != null && state.layers.count { it.id != activeLayer.id && !it.isGroup } > 0,
                    onClick = {
                        if (!hasMask || activeLayer == null) {
                            vm.showStatus(noMaskMsg, 2000L)
                        } else if (state.layers.any { it.id != activeLayer.id && !it.isGroup }) {
                            onShowMoveMaskDialog()
                        } else {
                            vm.showActionHud("Maskeyi aktaracak başka katman yok")
                        }
                    }
                )
                StudioIconToolItem(
                    icon = Icons.Default.Check,
                    label = "Uygula",
                    enabledLook = hasMask,
                    onClick = {
                        if (hasMask) {
                            if (state.maskViewMode != "off") vm.setMaskViewMode("off")
                            vm.applyActiveLayerMask()
                        } else {
                            vm.showStatus(noMaskMsg, 2000L)
                        }
                    }
                )
                StudioIconToolItem(
                    icon = Icons.Default.DeleteOutline,
                    label = "Maskeyi Sil",
                    enabledLook = hasMask,
                    destructive = true,
                    onClick = {
                        if (hasMask) {
                            if (state.maskViewMode != "off") vm.setMaskViewMode("off")
                            vm.deleteActiveLayerMask()
                        } else {
                            vm.showStatus(noMaskMsg, 2000L)
                        }
                    }
                )
                StudioIconToolItem(
                    icon = Icons.Default.Close,
                    label = "Bırak",
                    enabledLook = hasSelection,
                    destructive = true,
                    onClick = { vm.deselect() }
                )
            }
        }
        1 -> {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 220.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                if (!hasMask) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(min = 44.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .background(StudioV2Colors.AmberSoft)
                            .padding(horizontal = 10.dp, vertical = 3.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Text(
                            text = "Aktif katmanda maske yok",
                            fontSize = 11.sp,
                            color = StudioV2Colors.Amber,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f).padding(end = 8.dp)
                        )
                        Surface(
                            shape = RoundedCornerShape(8.dp),
                            color = StudioV2Colors.Amber,
                            modifier = Modifier
                                .heightIn(min = 44.dp)
                                .clickable {
                                    vm.addLayerMask(if (hasSelection) "revealSelection" else "revealAll")
                                }
                        ) {
                            Box(
                                modifier = Modifier.padding(horizontal = 10.dp),
                                contentAlignment = Alignment.Center
                            ) {
                                Text("Maske Ekle", fontSize = 11.sp, fontWeight = FontWeight.Bold, color = Color(0xFF111318))
                            }
                        }
                    }
                }

                val viewIdx = when (state.maskViewMode) {
                    "overlay", "rubylith" -> 1
                    "gray", "maskOnly" -> 2
                    else -> 0
                }
                SelectInlineSubTabs(
                    labels = listOf("Normal", "Kırmızı", "Siyah/Beyaz"),
                    selectedIndex = viewIdx,
                    onSelect = { idx ->
                        if (idx == viewIdx) return@SelectInlineSubTabs
                        when (idx) {
                            0 -> vm.setMaskViewMode("off")
                            1 -> vm.setMaskViewMode("toggleOverlay")
                            else -> vm.setMaskViewMode("toggleGray")
                        }
                    }
                )
                CompactSliderRow(
                    label = "Yoğunluk",
                    valueText = "${s.maskDensity.roundToInt()}%",
                    value = s.maskDensity,
                    range = 0f..100f,
                    defaultValue = 100f,
                    onChange = {
                        s.maskDensity = it
                        vm.updateProxyMaskProps(s.maskDensity, s.maskFeather)
                    }
                )
                CompactSliderRow(
                    label = "Yumuşatma",
                    valueText = "${s.maskFeather.roundToInt()}px",
                    value = s.maskFeather,
                    range = 0f..100f,
                    defaultValue = 0f,
                    onChange = {
                        s.maskFeather = it
                        vm.updateProxyMaskProps(s.maskDensity, s.maskFeather)
                    }
                )
                Surface(
                    shape = RoundedCornerShape(10.dp),
                    color = StudioV2Colors.Amber,
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 44.dp)
                        .alpha(if (hasMask) 1f else 0.5f)
                        .clickable {
                            vm.applyLayerMaskProps(s.maskDensity, s.maskFeather) {
                                if (inMaskPropsTab && hasMask) {
                                    vm.beginProxyPreview()
                                    onSetMaskProxyActive(true)
                                }
                            }
                        }
                ) {
                    Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(horizontal = 12.dp)) {
                        Text(
                            text = "Özellikleri Uygula",
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Bold,
                            color = Color(0xFF111318)
                        )
                    }
                }
            }
        }
        else -> {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 220.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                FadedIconToolStrip {
                    StudioIconToolItem(
                        icon = Icons.Default.CropFree,
                        label = "Vektör Pro",
                        onClick = onOpenVectorMask
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.Visibility,
                        label = "Tümünü Göster",
                        onClick = { vm.vectorMaskActionPro("revealAll") { onReloadVectorMaskInfo() } }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.VisibilityOff,
                        label = "Tümünü Gizle",
                        onClick = { vm.vectorMaskActionPro("hideAll") { onReloadVectorMaskInfo() } }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.Gesture,
                        label = "Yoldan Maske",
                        onClick = { vm.vectorMaskActionPro("currentPath") { onReloadVectorMaskInfo() } }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.InvertColors,
                        label = "Ters Çevir",
                        onClick = { vm.vectorMaskActionPro("invert") { onReloadVectorMaskInfo() } }
                    )
                    StudioIconToolItem(
                        icon = if (vmEnabled) Icons.Default.Visibility else Icons.Default.VisibilityOff,
                        label = "Aç/Kapa",
                        selected = vmExists && vmEnabled,
                        onClick = { vm.vectorMaskActionPro("toggleEnabled") { onReloadVectorMaskInfo() } }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.Link,
                        label = "Zincir",
                        selected = vmExists && vmLinked,
                        onClick = { vm.vectorMaskActionPro("toggleLinked") { onReloadVectorMaskInfo() } }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.AutoAwesome,
                        label = "Yoldan Seçim",
                        onClick = { vm.vectorPathSelectionPro("replace") }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.FilterFrames,
                        label = "Maskeyi Ters",
                        onClick = { vm.invertActiveLayerMask() }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.GridOn,
                        label = "Rasterleştir",
                        enabledLook = vmExists,
                        onClick = { vm.rasterizeVectorMaskPro(onSuccess = { onReloadVectorMaskInfo() }) }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.DeleteOutline,
                        label = "Vektör Sil",
                        destructive = true,
                        enabledLook = vmExists,
                        onClick = { vm.deleteVectorMaskPro(onSuccess = { onReloadVectorMaskInfo() }) }
                    )
                }
                CompactSliderRow(
                    label = "Vektör Yoğunluk",
                    valueText = "${s.vectorMaskDensity.roundToInt()}%",
                    value = s.vectorMaskDensity,
                    range = 0f..100f,
                    defaultValue = 100f,
                    onChange = { s.vectorMaskDensity = it }
                )
                CompactSliderRow(
                    label = "Vektör Yumuşatma",
                    valueText = "${s.vectorMaskFeather.roundToInt()}px",
                    value = s.vectorMaskFeather,
                    range = 0f..100f,
                    defaultValue = 0f,
                    onChange = { s.vectorMaskFeather = it }
                )
                Surface(
                    shape = RoundedCornerShape(10.dp),
                    color = StudioV2Colors.Amber,
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 44.dp)
                        .alpha(if (vmExists) 1f else 0.5f)
                        .clickable {
                            vm.editVectorMaskPropsPro(s.vectorMaskDensity, s.vectorMaskFeather)
                        }
                ) {
                    Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(horizontal = 12.dp)) {
                        Text(
                            text = "Vektör Ayarını Uygula",
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Bold,
                            color = Color(0xFF111318)
                        )
                    }
                }
            }
        }
    }
}
