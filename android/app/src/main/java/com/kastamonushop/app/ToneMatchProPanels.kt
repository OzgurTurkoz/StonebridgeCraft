package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyMatchColor
import com.kastamonushop.app.viewmodel.applyReplaceColor
import com.kastamonushop.app.viewmodel.applyShadowsHighlights
import com.kastamonushop.app.viewmodel.exportColorLookupCube
import com.kastamonushop.app.viewmodel.updateProxyMatchColor
import com.kastamonushop.app.viewmodel.updateProxyReplaceColor
import com.kastamonushop.app.viewmodel.updateProxyShadowsHighlights
import kotlin.math.roundToInt

@Composable
private fun ToneMatchSliderRow(
    label: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    defaultValue: Float,
    valueText: String,
    onChange: (Float) -> Unit
) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(label, color = Color(0xFFD8DCE8), fontSize = 11.sp, fontWeight = FontWeight.Medium)
            Text(valueText, color = Color(0xFF93C5FD), fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
        }
        ProSleekTrackSlider(
            value = value,
            range = range,
            defaultValue = defaultValue,
            onChange = onChange,
            modifier = Modifier.fillMaxWidth()
        )
    }
}

@Composable
internal fun ShadowsHighlightsProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    var tab by remember { mutableIntStateOf(0) } // 0: Gölgeler, 1: Parlaklıklar, 2: İnce Ayar

    fun pushProxy(markDirty: Boolean = true) {
        vm.updateProxyShadowsHighlights(
            s.shShadowAmount, s.shShadowTone, s.shShadowRadius,
            s.shHighlightAmount, s.shHighlightTone, s.shHighlightRadius,
            s.shColor, s.shMidtone, s.shBlackClip, s.shWhiteClip,
            markDirty = markDirty
        )
    }

    LaunchedEffect(Unit) { pushProxy(markDirty = false) }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Gölgeler & Parlaklıklar",
            subtitle = "Gölge ve parlak bölgeleri bağımsız kurtar",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.applyShadowsHighlights(
                    s.shShadowAmount, s.shShadowTone, s.shShadowRadius,
                    s.shHighlightAmount, s.shHighlightTone, s.shHighlightRadius,
                    s.shColor, s.shMidtone, s.shBlackClip, s.shWhiteClip
                ) {
                    s.resetShadowsHighlights()
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            }
        )
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(selected = tab == 0, onClick = { tab = 0 }, label = { Text("Gölgeler", fontSize = 11.sp) })
            ProPill(selected = tab == 1, onClick = { tab = 1 }, label = { Text("Parlaklıklar", fontSize = 11.sp) })
            ProPill(selected = tab == 2, onClick = { tab = 2 }, label = { Text("İnce Ayar", fontSize = 11.sp) })
            TextButton(
                onClick = {
                    s.resetShadowsHighlights()
                    pushProxy()
                }
            ) {
                Text("Sıfırla", fontSize = 11.sp, color = Color(0xFFFFB74D))
            }
        }
        when (tab) {
            0 -> {
                ToneMatchSliderRow("Gölge Miktarı", s.shShadowAmount, 0f..100f, 35f, "${s.shShadowAmount.roundToInt()}%") {
                    s.shShadowAmount = it; pushProxy()
                }
                ToneMatchSliderRow("Ton Genişliği", s.shShadowTone, 0f..100f, 50f, "${s.shShadowTone.roundToInt()}%") {
                    s.shShadowTone = it; pushProxy()
                }
                ToneMatchSliderRow("Yarıçap", s.shShadowRadius, 0f..400f, 30f, "${s.shShadowRadius.roundToInt()} px") {
                    s.shShadowRadius = it; pushProxy()
                }
            }
            1 -> {
                ToneMatchSliderRow("Parlaklık Miktarı", s.shHighlightAmount, 0f..100f, 0f, "${s.shHighlightAmount.roundToInt()}%") {
                    s.shHighlightAmount = it; pushProxy()
                }
                ToneMatchSliderRow("Ton Genişliği", s.shHighlightTone, 0f..100f, 50f, "${s.shHighlightTone.roundToInt()}%") {
                    s.shHighlightTone = it; pushProxy()
                }
                ToneMatchSliderRow("Yarıçap", s.shHighlightRadius, 0f..400f, 30f, "${s.shHighlightRadius.roundToInt()} px") {
                    s.shHighlightRadius = it; pushProxy()
                }
            }
            else -> {
                ToneMatchSliderRow("Renk Düzeltme", s.shColor, -100f..100f, 20f, "${s.shColor.roundToInt()}") {
                    s.shColor = it; pushProxy()
                }
                ToneMatchSliderRow("Orta Ton Kontrastı", s.shMidtone, -100f..100f, 0f, "${s.shMidtone.roundToInt()}") {
                    s.shMidtone = it; pushProxy()
                }
                ToneMatchSliderRow("Siyah Kırpma", s.shBlackClip, 0f..25f, 0.01f, String.format("%.2f%%", s.shBlackClip)) {
                    s.shBlackClip = it; pushProxy()
                }
                ToneMatchSliderRow("Beyaz Kırpma", s.shWhiteClip, 0f..25f, 0.01f, String.format("%.2f%%", s.shWhiteClip)) {
                    s.shWhiteClip = it; pushProxy()
                }
            }
        }
    }
}

@Composable
internal fun ReplaceColorProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    fun flattenPts(pts: List<Pair<Float, Float>>): List<Float> =
        pts.flatMap { listOf(it.first, it.second) }

    fun pushProxy() {
        vm.updateProxyReplaceColor(
            s.rcColorHex, s.rcFuzziness, s.rcHue, s.rcSaturation, s.rcLightness,
            s.rcLocalized, s.rcRange, s.rcSampleX, s.rcSampleY,
            flattenPts(s.rcAddPoints), flattenPts(s.rcSubtractPoints), s.rcSampleOrder
        )
    }

    val targetColor = remember(s.rcColorHex) { parseSafeColorHex(s.rcColorHex, Color.Red) }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Renk Değiştir",
            subtitle = "Tuvale dokunarak tekli veya çoklu (+/-) örnek seç",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.applyReplaceColor(
                    s.rcColorHex, s.rcFuzziness, s.rcHue, s.rcSaturation, s.rcLightness,
                    s.rcLocalized, s.rcRange, s.rcSampleX, s.rcSampleY,
                    flattenPts(s.rcAddPoints), flattenPts(s.rcSubtractPoints), s.rcSampleOrder
                ) {
                    s.resetReplaceColor(state.colorHex)
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            }
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(selected = s.rcSampleMode == 0, onClick = { s.rcSampleMode = 0 }, label = { Text("Tekli", fontSize = 11.sp) })
            ProPill(selected = s.rcSampleMode == 1, onClick = { s.rcSampleMode = 1 }, label = { Text("+ Ekle", fontSize = 11.sp) })
            ProPill(selected = s.rcSampleMode == 2, onClick = { s.rcSampleMode = 2 }, label = { Text("- Çıkar", fontSize = 11.sp) })
            if (s.rcAddPoints.isNotEmpty() || s.rcSubtractPoints.isNotEmpty()) {
                Text(
                    "+${s.rcAddPoints.size} / -${s.rcSubtractPoints.size}",
                    color = Color(0xFF93C5FD),
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold
                )
                TextButton(
                    onClick = {
                        s.rcAddPoints = emptyList()
                        s.rcSubtractPoints = emptyList()
                        s.rcSampleOrder = emptyList()
                        pushProxy()
                    }
                ) {
                    Text("Örnekleri Temizle", fontSize = 11.sp, color = Color(0xFFFCA5A5))
                }
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Box(
                modifier = Modifier
                    .size(28.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(targetColor)
                    .border(BorderStroke(1.dp, Color.White.copy(alpha = 0.7f)), RoundedCornerShape(8.dp))
            )
            Text(s.rcColorHex.uppercase(), color = Color.White, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
            if (s.rcSampleX >= 0f && s.rcSampleY >= 0f) {
                Text(
                    "(${s.rcSampleX.roundToInt()}, ${s.rcSampleY.roundToInt()})",
                    color = Color(0xFF93C5FD),
                    fontSize = 10.sp
                )
            }
            OutlinedButton(
                onClick = {
                    s.rcColorHex = state.colorHex
                    pushProxy()
                },
                shape = RoundedCornerShape(10.dp)
            ) {
                Text("Aktif Rengi Al", fontSize = 11.sp)
            }
            TextButton(
                onClick = {
                    s.resetReplaceColor(state.colorHex)
                    pushProxy()
                }
            ) {
                Text("Sıfırla", fontSize = 11.sp, color = Color(0xFFFFB74D))
            }
        }
        ToneMatchSliderRow("Bulanıklık (Tolerans)", s.rcFuzziness, 0f..200f, 40f, "${s.rcFuzziness.roundToInt()}") {
            s.rcFuzziness = it; pushProxy()
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("Yerelleştirilmiş Renk Kümeleri", color = Color(0xFFD8DCE8), fontSize = 11.sp)
            Switch(
                checked = s.rcLocalized,
                onCheckedChange = { checked ->
                    s.rcLocalized = checked
                    if (checked && (s.rcSampleX < 0f || s.rcSampleY < 0f)) {
                        s.rcSampleX = (state.docInfo?.width?.toFloat() ?: 1000f) * 0.5f
                        s.rcSampleY = (state.docInfo?.height?.toFloat() ?: 1000f) * 0.5f
                    }
                    pushProxy()
                }
            )
        }
        if (s.rcLocalized) {
            ToneMatchSliderRow("Küme Mesafesi", s.rcRange, 0f..100f, 50f, "${s.rcRange.roundToInt()}%") {
                s.rcRange = it; pushProxy()
            }
        }
        ToneMatchSliderRow("Ton (Hue)", s.rcHue, -180f..180f, 0f, "${s.rcHue.roundToInt()}°") {
            s.rcHue = it; pushProxy()
        }
        ToneMatchSliderRow("Doygunluk", s.rcSaturation, -100f..100f, 0f, "${s.rcSaturation.roundToInt()}%") {
            s.rcSaturation = it; pushProxy()
        }
        ToneMatchSliderRow("Açıklık", s.rcLightness, -100f..100f, 0f, "${s.rcLightness.roundToInt()}%") {
            s.rcLightness = it; pushProxy()
        }
    }
}

@Composable
internal fun MatchColorProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    fun pushProxy() {
        vm.updateProxyMatchColor(
            s.mcSourceLayerId, s.mcLuminance, s.mcIntensity, s.mcFade, s.mcNeutralize,
            s.mcUseSelectionInSource, s.mcUseSelectionInTarget
        )
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Renk Eşleştir",
            subtitle = "Kaynak katmanın renk atmosferini aktar",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.applyMatchColor(
                    s.mcSourceLayerId, s.mcLuminance, s.mcIntensity, s.mcFade, s.mcNeutralize,
                    s.mcUseSelectionInSource, s.mcUseSelectionInTarget
                ) {
                    s.resetMatchColor()
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            }
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(
                selected = s.mcSourceLayerId == -1L,
                onClick = { s.mcSourceLayerId = -1L; pushProxy() },
                label = { Text("Kendi / Nötrle", fontSize = 11.sp) }
            )
            ProPill(
                selected = s.mcSourceLayerId == -2L,
                onClick = { s.mcSourceLayerId = -2L; pushProxy() },
                label = { Text("Birleşik Belge", fontSize = 11.sp) }
            )
            state.layers.filter { !it.isGroup && it.visible }.forEach { layer ->
                val lid = layer.id.toLong()
                ProPill(
                    selected = s.mcSourceLayerId == lid,
                    onClick = { s.mcSourceLayerId = lid; pushProxy() },
                    label = { Text(layer.name.take(14), fontSize = 11.sp) }
                )
            }
            TextButton(
                onClick = {
                    s.resetMatchColor()
                    pushProxy()
                }
            ) {
                Text("Sıfırla", fontSize = 11.sp, color = Color(0xFFFFB74D))
            }
        }
        ToneMatchSliderRow("Parlaklık", s.mcLuminance, 1f..200f, 100f, "${s.mcLuminance.roundToInt()}%") {
            s.mcLuminance = it; pushProxy()
        }
        ToneMatchSliderRow("Renk Yoğunluğu", s.mcIntensity, 1f..200f, 100f, "${s.mcIntensity.roundToInt()}%") {
            s.mcIntensity = it; pushProxy()
        }
        ToneMatchSliderRow("Solma (Fade)", s.mcFade, 0f..100f, 0f, "${s.mcFade.roundToInt()}%") {
            s.mcFade = it; pushProxy()
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("Renk Sapmasını Nötrleştir", color = Color(0xFFD8DCE8), fontSize = 11.sp)
            Switch(
                checked = s.mcNeutralize,
                onCheckedChange = {
                    s.mcNeutralize = it
                    pushProxy()
                }
            )
        }
        if (state.selectionBounds != null) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Kaynakta Seçimi Kullan", color = Color(0xFFD8DCE8), fontSize = 11.sp)
                Switch(
                    checked = s.mcUseSelectionInSource,
                    onCheckedChange = { s.mcUseSelectionInSource = it; pushProxy() }
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Hedefte Seçimi Kullan", color = Color(0xFFD8DCE8), fontSize = 11.sp)
                Switch(
                    checked = s.mcUseSelectionInTarget,
                    onCheckedChange = { s.mcUseSelectionInTarget = it; pushProxy() }
                )
            }
        }
    }
}

@Composable
internal fun ExportLutCubeDialog(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onDismiss: () -> Unit,
    onLaunchSavePicker: (String) -> Unit
) {
    var gridSize by remember { mutableIntStateOf(33) }
    var scope by remember { mutableStateOf("all") }
    var title by remember { mutableStateOf("StonebridgeCraft_LUT") }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    val topAdjustments = remember(state.layers) {
        state.layers.filter { it.visible && it.isAdjustment && !it.isGroup && it.depth == 0u }
    }
    var selectedIds by remember { mutableStateOf(setOf<ULong>()) }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Color(0xFF1E212B),
        titleContentColor = Color.White,
        textContentColor = Color(0xFFD8DCE8),
        title = { Text("3D LUT (.cube) Dışa Aktar", fontWeight = FontWeight.Bold, fontSize = 15.sp) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text("Izgara Boyutu", fontSize = 11.sp, color = Color(0xFF9CA3AF))
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    ProPill(selected = gridSize == 17, onClick = { gridSize = 17 }, label = { Text("17³ Hızlı", fontSize = 11.sp) })
                    ProPill(selected = gridSize == 33, onClick = { gridSize = 33 }, label = { Text("33³ Standart", fontSize = 11.sp) })
                    ProPill(selected = gridSize == 65, onClick = { gridSize = 65 }, label = { Text("65³ Sinema", fontSize = 11.sp) })
                }
                Text("Kapsam", fontSize = 11.sp, color = Color(0xFF9CA3AF))
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    ProPill(selected = scope == "all", onClick = { scope = "all" }, label = { Text("Tüm Görünür Yığın", fontSize = 11.sp) })
                    ProPill(selected = scope == "selected", onClick = { scope = "selected" }, label = { Text("Seçili Ayarlar", fontSize = 11.sp) })
                }
                if (scope == "selected") {
                    if (topAdjustments.isEmpty()) {
                        Text(
                            "Görünür üst-düzey ayarlama katmanı yok (aktif seçim kullanılır).",
                            color = Color(0xFF9CA3AF),
                            fontSize = 11.sp
                        )
                    } else {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            topAdjustments.forEach { adj ->
                                val picked = adj.id in selectedIds
                                ProPill(
                                    selected = picked,
                                    onClick = {
                                        selectedIds = if (picked) selectedIds - adj.id else selectedIds + adj.id
                                    },
                                    label = { Text(adj.name.take(16), fontSize = 11.sp) }
                                )
                            }
                        }
                    }
                }
                OutlinedTextField(
                    value = title,
                    onValueChange = { title = it },
                    label = { Text("LUT Başlığı", fontSize = 11.sp) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                errorMsg?.let { err ->
                    Text(err, color = Color(0xFFFCA5A5), fontSize = 11.sp)
                }
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("İptal") }
        },
        confirmButton = {
            Button(
                onClick = {
                    errorMsg = null
                    vm.exportColorLookupCube(
                        size = gridSize,
                        title = title,
                        scope = scope,
                        layerIds = if (scope == "selected") selectedIds.toList() else emptyList(),
                        onReady = { cubeText ->
                            s.pendingLutCubeText = cubeText
                            s.showExportLutDialog = false
                            onLaunchSavePicker(title)
                        },
                        onError = { err ->
                            errorMsg = err
                        }
                    )
                }
            ) {
                Text("Dışa Aktar (.cube)")
            }
        }
    )
}
