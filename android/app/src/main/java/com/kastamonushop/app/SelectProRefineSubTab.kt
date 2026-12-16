package com.kastamonushop.app

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.AutoFixHigh
import androidx.compose.material.icons.filled.AutoFixNormal
import androidx.compose.material.icons.filled.BlurOn
import androidx.compose.material.icons.filled.BorderOuter
import androidx.compose.material.icons.filled.Category
import androidx.compose.material.icons.filled.CleaningServices
import androidx.compose.material.icons.filled.Colorize
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.ContentCut
import androidx.compose.material.icons.filled.DeleteOutline
import androidx.compose.material.icons.filled.FormatColorFill
import androidx.compose.material.icons.filled.Gesture
import androidx.compose.material.icons.filled.Layers
import androidx.compose.material.icons.filled.OpenInFull
import androidx.compose.material.icons.filled.OpenWith
import androidx.compose.material.icons.filled.Replay
import androidx.compose.material.icons.filled.SwapHoriz
import androidx.compose.material.icons.filled.Transform
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material.icons.filled.UnfoldLess
import androidx.compose.material.icons.filled.UnfoldMore
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyGrowOrSimilarSelection
import com.kastamonushop.app.viewmodel.applyModifySelection
import com.kastamonushop.app.viewmodel.clearSelection
import com.kastamonushop.app.viewmodel.copyMergedToNewLayerPro
import com.kastamonushop.app.viewmodel.featherSelection
import com.kastamonushop.app.viewmodel.fillSelectionWithColor
import com.kastamonushop.app.viewmodel.layerViaCopy
import com.kastamonushop.app.viewmodel.layerViaCutPro
import com.kastamonushop.app.viewmodel.reselectPro
import com.kastamonushop.app.viewmodel.selectInverse
import com.kastamonushop.app.viewmodel.selectionToShapeLayerPro
import com.kastamonushop.app.viewmodel.selectionToWorkPathPro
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
        0 -> SelectRefineOpsStrip(
            vm = vm,
            colorHex = state.colorHex,
            hasSelection = hasSelection,
            onOpenContentAwareFill = onOpenContentAwareFill,
            onOpenContentAwareMove = onOpenContentAwareMove
        )
        1 -> SelectRefineBasicStrip(
            vm = vm,
            hasSelection = hasSelection,
            onOpenSelectModify = onOpenSelectModify,
            onOpenRefineEdge = onOpenRefineEdge,
            onOpenTransformSelection = onOpenTransformSelection
        )
        2 -> SelectRefineEdgeStrip(
            vm = vm,
            hasSelection = hasSelection,
            onOpenRefineEdge = onOpenRefineEdge,
            onOpenLayerMatting = onOpenLayerMatting
        )
        else -> SelectRefineSimilarPanel(
            vm = vm,
            hasSelection = hasSelection,
            growTol = growTol,
            onChangeGrowTol = onChangeGrowTol,
            sampleAll = sampleAll,
            onChangeSampleAll = onChangeSampleAll
        )
    }
}

@Composable
private fun SelectRefineOpsStrip(
    vm: EditorViewModel,
    colorHex: String,
    hasSelection: Boolean,
    onOpenContentAwareFill: () -> Unit,
    onOpenContentAwareMove: () -> Unit
) {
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
            onClick = { vm.fillSelectionWithColor(colorHex) }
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

@Composable
private fun SelectRefineBasicStrip(
    vm: EditorViewModel,
    hasSelection: Boolean,
    onOpenSelectModify: () -> Unit,
    onOpenRefineEdge: () -> Unit,
    onOpenTransformSelection: () -> Unit
) {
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

@Composable
private fun SelectRefineEdgeStrip(
    vm: EditorViewModel,
    hasSelection: Boolean,
    onOpenRefineEdge: () -> Unit,
    onOpenLayerMatting: () -> Unit
) {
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

@Composable
private fun SelectRefineSimilarPanel(
    vm: EditorViewModel,
    hasSelection: Boolean,
    growTol: Float,
    onChangeGrowTol: (Float) -> Unit,
    sampleAll: Boolean,
    onChangeSampleAll: (Boolean) -> Unit
) {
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
