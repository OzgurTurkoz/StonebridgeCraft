package com.kastamonushop.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.Brush
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.CheckBoxOutlineBlank
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.CropFree
import androidx.compose.material.icons.filled.DeleteOutline
import androidx.compose.material.icons.filled.DriveFileMove
import androidx.compose.material.icons.filled.FilterFrames
import androidx.compose.material.icons.filled.Gesture
import androidx.compose.material.icons.filled.GridOn
import androidx.compose.material.icons.filled.IndeterminateCheckBox
import androidx.compose.material.icons.filled.InvertColors
import androidx.compose.material.icons.filled.Link
import androidx.compose.material.icons.filled.Masks
import androidx.compose.material.icons.filled.Opacity
import androidx.compose.material.icons.filled.SubdirectoryArrowRight
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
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
import com.kastamonushop.app.viewmodel.applyLayerMaskProps
import com.kastamonushop.app.viewmodel.deleteActiveLayerMask
import com.kastamonushop.app.viewmodel.deleteVectorMaskPro
import com.kastamonushop.app.viewmodel.deselect
import com.kastamonushop.app.viewmodel.editVectorMaskPropsPro
import com.kastamonushop.app.viewmodel.enterMaskPaintMode
import com.kastamonushop.app.viewmodel.invertActiveLayerMask
import com.kastamonushop.app.viewmodel.maskAllObjects
import com.kastamonushop.app.viewmodel.maskFromTransparency
import com.kastamonushop.app.viewmodel.maskHideSelection
import com.kastamonushop.app.viewmodel.rasterizeVectorMaskPro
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

    SelectInlineSubTabs(
        labels = listOf("Katman", "Özellik", "Vektör"),
        selectedIndex = maskSub,
        onSelect = onSelectMaskSub
    )

    when (maskSub) {
        0 -> SelectMaskToolsStrip(
            vm = vm,
            state = state,
            activeLayer = activeLayer,
            hasMask = hasMask,
            hasSelection = hasSelection,
            onShowMoveMaskDialog = onShowMoveMaskDialog
        )
        1 -> SelectMaskPropsPanel(
            vm = vm,
            state = state,
            s = s,
            hasMask = hasMask,
            hasSelection = hasSelection,
            inMaskPropsTab = inMaskPropsTab,
            onSetMaskProxyActive = onSetMaskProxyActive
        )
        else -> SelectVectorMaskPanel(
            vm = vm,
            s = s,
            vmEnabled = vmEnabled,
            vmLinked = vmLinked,
            vmExists = vmExists,
            onReloadVectorMaskInfo = onReloadVectorMaskInfo,
            onOpenVectorMask = onOpenVectorMask
        )
    }
}

@Composable
private fun SelectMaskToolsStrip(
    vm: EditorViewModel,
    state: EditorUiState,
    activeLayer: LayerSummary?,
    hasMask: Boolean,
    hasSelection: Boolean,
    onShowMoveMaskDialog: () -> Unit
) {
    val noMaskMsg = "Önce bu katmana bir maske ekleyin"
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
        StudioIconToolItem(Icons.Default.FilterFrames, "Maskele", enabledLook = hasSelection, onClick = { vm.addLayerMask("revealSelection") })
        StudioIconToolItem(Icons.Default.VisibilityOff, "Seçimi Gizle", enabledLook = hasSelection, onClick = { vm.maskHideSelection() })
        StudioIconToolItem(Icons.Default.CheckBoxOutlineBlank, "Beyaz Maske", onClick = { vm.addLayerMask("revealAll") })
        StudioIconToolItem(Icons.Default.IndeterminateCheckBox, "Siyah Maske", onClick = { vm.addLayerMask("hideAll") })
        StudioIconToolItem(Icons.Default.Opacity, "Şeffaflık", onClick = { vm.maskFromTransparency() })
        StudioIconToolItem(Icons.Default.AutoAwesome, "Tüm Nesneler", onClick = { vm.maskAllObjects() })
        StudioIconToolItem(
            icon = if (activeLayer?.maskEnabled == true) Icons.Default.Visibility else Icons.Default.VisibilityOff,
            label = "Aç/Kapa",
            selected = hasMask && activeLayer?.maskEnabled == true,
            enabledLook = hasMask,
            onClick = {
                if (hasMask && activeLayer != null) vm.toggleLayerMaskEnabled(activeLayer.id, !activeLayer.maskEnabled)
                else vm.showStatus(noMaskMsg, 2000L)
            }
        )
        StudioIconToolItem(
            icon = Icons.Default.InvertColors,
            label = "Ters Çevir",
            enabledLook = hasMask,
            onClick = { if (hasMask) vm.invertActiveLayerMask() else vm.showStatus(noMaskMsg, 2000L) }
        )
        StudioIconToolItem(
            icon = Icons.Default.Link,
            label = "Zincir",
            enabledLook = hasMask,
            onClick = { if (hasMask) vm.toggleLayerMaskLinkedPro() else vm.showStatus(noMaskMsg, 2000L) }
        )
        StudioIconToolItem(
            icon = Icons.Default.DriveFileMove,
            label = "Aktar",
            enabledLook = hasMask && activeLayer != null && state.layers.count { it.id != activeLayer.id && !it.isGroup } > 0,
            onClick = {
                if (!hasMask || activeLayer == null) vm.showStatus(noMaskMsg, 2000L)
                else if (state.layers.any { it.id != activeLayer.id && !it.isGroup }) onShowMoveMaskDialog()
                else vm.showActionHud("Maskeyi aktaracak başka katman yok")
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

@Composable
private fun SelectMaskPropsPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    hasMask: Boolean,
    hasSelection: Boolean,
    inMaskPropsTab: Boolean,
    onSetMaskProxyActive: (Boolean) -> Unit
) {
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
                    Box(modifier = Modifier.padding(horizontal = 10.dp), contentAlignment = Alignment.Center) {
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

@Composable
private fun SelectVectorMaskPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    vmEnabled: Boolean,
    vmLinked: Boolean,
    vmExists: Boolean,
    onReloadVectorMaskInfo: () -> Unit,
    onOpenVectorMask: () -> Unit
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 220.dp)
            .verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        FadedIconToolStrip {
            StudioIconToolItem(Icons.Default.CropFree, "Vektör Pro", onClick = onOpenVectorMask)
            StudioIconToolItem(Icons.Default.Visibility, "Tümünü Göster", onClick = { vm.vectorMaskActionPro("revealAll") { onReloadVectorMaskInfo() } })
            StudioIconToolItem(Icons.Default.VisibilityOff, "Tümünü Gizle", onClick = { vm.vectorMaskActionPro("hideAll") { onReloadVectorMaskInfo() } })
            StudioIconToolItem(Icons.Default.Gesture, "Yoldan Maske", onClick = { vm.vectorMaskActionPro("currentPath") { onReloadVectorMaskInfo() } })
            StudioIconToolItem(Icons.Default.InvertColors, "Ters Çevir", onClick = { vm.vectorMaskActionPro("invert") { onReloadVectorMaskInfo() } })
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
            StudioIconToolItem(Icons.Default.AutoAwesome, "Yoldan Seçim", onClick = { vm.vectorPathSelectionPro("replace") })
            StudioIconToolItem(Icons.Default.FilterFrames, "Maskeyi Ters", onClick = { vm.invertActiveLayerMask() })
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
                .clickable { vm.editVectorMaskPropsPro(s.vectorMaskDensity, s.vectorMaskFeather) }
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
