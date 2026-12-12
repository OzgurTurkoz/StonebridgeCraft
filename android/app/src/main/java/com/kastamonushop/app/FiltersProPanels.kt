package com.kastamonushop.app

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyAdaptiveWideAngle
import com.kastamonushop.app.viewmodel.applyCustomKernel
import com.kastamonushop.app.viewmodel.applyDeinterlace
import com.kastamonushop.app.viewmodel.applyDisplace
import com.kastamonushop.app.viewmodel.applyHsbHsl
import com.kastamonushop.app.viewmodel.applyMezzotint
import com.kastamonushop.app.viewmodel.applyMorphFilter
import com.kastamonushop.app.viewmodel.applyQuickFilterV2
import com.kastamonushop.app.viewmodel.applySmartBlur
import com.kastamonushop.app.viewmodel.updateProxyAdaptiveWideAngle
import com.kastamonushop.app.viewmodel.updateProxyCustomKernel
import com.kastamonushop.app.viewmodel.updateProxyDeInterlace
import com.kastamonushop.app.viewmodel.updateProxyDisplace
import com.kastamonushop.app.viewmodel.updateProxyHsbHsl
import com.kastamonushop.app.viewmodel.updateProxyMezzotint
import com.kastamonushop.app.viewmodel.updateProxyMorphFilter
import com.kastamonushop.app.viewmodel.loadQuickEffectThumbs
import com.kastamonushop.app.viewmodel.updateProxyQuickFilterV2
import com.kastamonushop.app.viewmodel.updateProxySmartBlur
import kotlin.math.roundToInt

@Composable
private fun FilterSliderRow(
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
internal fun SmartBlurProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    fun pushProxy(markDirty: Boolean = true) {
        vm.updateProxySmartBlur(
            s.smartBlurRadius, s.smartBlurThreshold, s.smartBlurQuality, s.smartBlurMode,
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
            title = "Akıllı Bulanıklık",
            subtitle = "Kenarları koruyarak düz alanları yumuşat",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.applySmartBlur(
                    s.smartBlurRadius, s.smartBlurThreshold, s.smartBlurQuality, s.smartBlurMode
                ) {
                    s.resetSmartBlur()
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            }
        )
        FilterSliderRow(
            "Yarıçap", s.smartBlurRadius, 0.1f..50f, 3f,
            String.format(java.util.Locale.US, "%.1f px", s.smartBlurRadius)
        ) { s.smartBlurRadius = it; pushProxy() }
        FilterSliderRow(
            "Eşik (Threshold)", s.smartBlurThreshold, 0.1f..100f, 25f,
            String.format(java.util.Locale.US, "%.1f", s.smartBlurThreshold)
        ) { s.smartBlurThreshold = it; pushProxy() }

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("Kalite:", color = Color(0xFF9EA6B8), fontSize = 11.sp)
            listOf("low" to "Düşük", "medium" to "Orta", "high" to "Yüksek").forEach { (id, lbl) ->
                ProPill(
                    selected = s.smartBlurQuality == id,
                    onClick = { s.smartBlurQuality = id; pushProxy() },
                    label = { Text(lbl, fontSize = 11.sp) }
                )
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("Mod:", color = Color(0xFF9EA6B8), fontSize = 11.sp)
            listOf("normal" to "Normal", "edgeOnly" to "Sadece Kenar", "overlayEdge" to "Kenar Kaplama").forEach { (id, lbl) ->
                ProPill(
                    selected = s.smartBlurMode == id,
                    onClick = { s.smartBlurMode = id; pushProxy() },
                    label = { Text(lbl, fontSize = 11.sp) }
                )
            }
            TextButton(onClick = { s.resetSmartBlur(); pushProxy() }) {
                Text("Sıfırla", fontSize = 11.sp, color = Color(0xFFFFB74D))
            }
        }
    }
}

@Composable
internal fun MorphMinMaxProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    fun pushProxy(markDirty: Boolean = true) {
        vm.updateProxyMorphFilter(s.morphKind, s.morphRadius, s.morphPreserve, markDirty = markDirty)
    }

    LaunchedEffect(Unit) { pushProxy(markDirty = false) }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = if (s.morphKind == "maximum") "Maksimum (Genişlet)" else "Minimum (Aşındır)",
            subtitle = "Morfolojik maske ve kenar daraltma / genişletme",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.applyMorphFilter(s.morphKind, s.morphRadius, s.morphPreserve) {
                    s.resetMorphFilter()
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            }
        )
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(
                selected = s.morphKind == "minimum",
                onClick = { s.morphKind = "minimum"; pushProxy() },
                label = { Text("Minimum (Aşındır)", fontSize = 11.sp) }
            )
            ProPill(
                selected = s.morphKind == "maximum",
                onClick = { s.morphKind = "maximum"; pushProxy() },
                label = { Text("Maksimum (Genişlet)", fontSize = 11.sp) }
            )
        }
        FilterSliderRow(
            "Yarıçap", s.morphRadius, 0.2f..100f, 2f,
            String.format(java.util.Locale.US, "%.1f px", s.morphRadius)
        ) { s.morphRadius = it; pushProxy() }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("Koruma:", color = Color(0xFF9EA6B8), fontSize = 11.sp)
            ProPill(
                selected = s.morphPreserve == "roundness",
                onClick = { s.morphPreserve = "roundness"; pushProxy() },
                label = { Text("Yuvarlaklık", fontSize = 11.sp) }
            )
            ProPill(
                selected = s.morphPreserve == "squareness",
                onClick = { s.morphPreserve = "squareness"; pushProxy() },
                label = { Text("Karelik", fontSize = 11.sp) }
            )
            TextButton(onClick = { s.resetMorphFilter(s.morphKind); pushProxy() }) {
                Text("Sıfırla", fontSize = 11.sp, color = Color(0xFFFFB74D))
            }
        }
    }
}

private data class KernelPreset(val label: String, val kernel: List<Float>, val scale: Float, val offset: Float)

private val CUSTOM_KERNEL_PRESETS = listOf(
    KernelPreset(
        "Birim",
        List(25) { if (it == 12) 1f else 0f },
        1f, 0f
    ),
    KernelPreset(
        "Keskinleştir",
        listOf(
            0f, 0f, 0f, 0f, 0f,
            0f, 0f, -1f, 0f, 0f,
            0f, -1f, 5f, -1f, 0f,
            0f, 0f, -1f, 0f, 0f,
            0f, 0f, 0f, 0f, 0f
        ),
        1f, 0f
    ),
    KernelPreset(
        "Kabartma",
        listOf(
            0f, 0f, 0f, 0f, 0f,
            0f, -2f, -1f, 0f, 0f,
            0f, -1f, 1f, 1f, 0f,
            0f, 0f, 1f, 2f, 0f,
            0f, 0f, 0f, 0f, 0f
        ),
        1f, 128f
    ),
    KernelPreset(
        "Kenar Bul",
        listOf(
            0f, 0f, 0f, 0f, 0f,
            0f, -1f, -1f, -1f, 0f,
            0f, -1f, 8f, -1f, 0f,
            0f, -1f, -1f, -1f, 0f,
            0f, 0f, 0f, 0f, 0f
        ),
        1f, 0f
    ),
    KernelPreset(
        "Kutu Bulanık",
        listOf(
            0f, 0f, 0f, 0f, 0f,
            0f, 1f, 1f, 1f, 0f,
            0f, 1f, 1f, 1f, 0f,
            0f, 1f, 1f, 1f, 0f,
            0f, 0f, 0f, 0f, 0f
        ),
        9f, 0f
    )
)

@Composable
internal fun CustomKernelProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    fun pushProxy(markDirty: Boolean = true) {
        vm.updateProxyCustomKernel(s.customKernel, s.customKernelScale, s.customKernelOffset, markDirty = markDirty)
    }

    var presetVersion by remember { mutableIntStateOf(0) }

    LaunchedEffect(Unit) { pushProxy(markDirty = false) }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Özel 5×5 Konvolüsyon",
            subtitle = "5×5 çekirdek matrisi, ölçek ve ofset",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.applyCustomKernel(s.customKernel, s.customKernelScale, s.customKernelOffset) {
                    s.resetCustomKernel()
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            }
        )
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            CUSTOM_KERNEL_PRESETS.forEach { preset ->
                ProPill(
                    selected = s.customKernel == preset.kernel && s.customKernelScale == preset.scale && s.customKernelOffset == preset.offset,
                    onClick = {
                        s.customKernel = preset.kernel
                        s.customKernelScale = preset.scale
                        s.customKernelOffset = preset.offset
                        presetVersion++
                        pushProxy()
                    },
                    label = { Text(preset.label, fontSize = 11.sp) }
                )
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            for (row in 0 until 5) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    for (col in 0 until 5) {
                        val idx = row * 5 + col
                        var text by remember(idx, presetVersion) {
                            val initVal = s.customKernel.getOrElse(idx) { 0f }
                            mutableStateOf(
                                if (initVal == initVal.roundToInt().toFloat()) initVal.roundToInt().toString()
                                else String.format(java.util.Locale.US, "%.1f", initVal)
                            )
                        }
                        val isCenter = idx == 12
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .height(30.dp)
                                .clip(RoundedCornerShape(6.dp))
                                .background(if (isCenter) Color(0xFF23324D) else Color(0xFF171C28))
                                .border(
                                    1.dp,
                                    if (isCenter) Color(0xFF4F9CFF) else Color(0xFF2B3245),
                                    RoundedCornerShape(6.dp)
                                ),
                            contentAlignment = Alignment.Center
                        ) {
                            BasicTextField(
                                value = text,
                                onValueChange = { raw ->
                                    val filtered = raw.filter { it in "-0123456789.," }.take(7)
                                    text = filtered
                                    val parsed = filtered.replace(',', '.').toFloatOrNull()
                                    if (parsed != null) {
                                        val next = s.customKernel.toMutableList()
                                        while (next.size < 25) next.add(0f)
                                        next[idx] = parsed.coerceIn(-999f, 999f)
                                        s.customKernel = next
                                        pushProxy()
                                    }
                                },
                                singleLine = true,
                                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Ascii),
                                cursorBrush = SolidColor(Color(0xFF93C5FD)),
                                textStyle = TextStyle(
                                    color = Color(0xFFE8ECF5),
                                    fontSize = 11.sp,
                                    textAlign = TextAlign.Center,
                                    fontWeight = if (isCenter) FontWeight.Bold else FontWeight.Normal
                                ),
                                modifier = Modifier.fillMaxWidth().padding(horizontal = 2.dp)
                            )
                        }
                    }
                }
            }
        }
        FilterSliderRow(
            "Ölçek (Bölen)", s.customKernelScale, 1f..50f, 1f,
            String.format(java.util.Locale.US, "%.1f", s.customKernelScale)
        ) { s.customKernelScale = it; pushProxy() }
        FilterSliderRow(
            "Ofset", s.customKernelOffset, -255f..255f, 0f,
            "${s.customKernelOffset.roundToInt()}"
        ) { s.customKernelOffset = it; pushProxy() }
    }
}

@Composable
internal fun DisplaceProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    fun pushProxy(markDirty: Boolean = true) {
        vm.updateProxyDisplace(
            s.displaceH, s.displaceV, s.displaceFit, s.displaceUndefined, s.displaceMapLayerId,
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
            title = "Yer Değiştir (Displace)",
            subtitle = "Katman haritasına göre piksel kaydırma",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.applyDisplace(
                    s.displaceH, s.displaceV, s.displaceFit, s.displaceUndefined, s.displaceMapLayerId
                ) {
                    s.resetDisplace()
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            }
        )
        FilterSliderRow(
            "Yatay Ölçek", s.displaceH, -200f..200f, 10f,
            "${s.displaceH.roundToInt()} px"
        ) { s.displaceH = it; pushProxy() }
        FilterSliderRow(
            "Dikey Ölçek", s.displaceV, -200f..200f, 10f,
            "${s.displaceV.roundToInt()} px"
        ) { s.displaceV = it; pushProxy() }

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("Harita:", color = Color(0xFF9EA6B8), fontSize = 11.sp)
            ProPill(
                selected = s.displaceMapLayerId == -1L,
                onClick = { s.displaceMapLayerId = -1L; pushProxy() },
                label = { Text("Birleşik", fontSize = 11.sp) }
            )
            state.layers.filter { !it.isGroup && it.visible }.forEach { layer ->
                val lid = layer.id.toLong()
                ProPill(
                    selected = s.displaceMapLayerId == lid,
                    onClick = { s.displaceMapLayerId = lid; pushProxy() },
                    label = { Text(layer.name.take(14), fontSize = 11.sp) }
                )
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("Sığdır:", color = Color(0xFF9EA6B8), fontSize = 11.sp)
            ProPill(
                selected = s.displaceFit == "stretch",
                onClick = { s.displaceFit = "stretch"; pushProxy() },
                label = { Text("Esnet", fontSize = 11.sp) }
            )
            ProPill(
                selected = s.displaceFit == "tile",
                onClick = { s.displaceFit = "tile"; pushProxy() },
                label = { Text("Döşe", fontSize = 11.sp) }
            )
            Text("Kenar:", color = Color(0xFF9EA6B8), fontSize = 11.sp)
            listOf("repeat" to "Tekrar", "wrap" to "Sar").forEach { (id, lbl) ->
                ProPill(
                    selected = s.displaceUndefined == id,
                    onClick = { s.displaceUndefined = id; pushProxy() },
                    label = { Text(lbl, fontSize = 11.sp) }
                )
            }
            TextButton(onClick = { s.resetDisplace(); pushProxy() }) {
                Text("Sıfırla", fontSize = 11.sp, color = Color(0xFFFFB74D))
            }
        }
    }
}

@Composable
internal fun AdaptiveWideAngleProPanel(
    vm: EditorViewModel,
    @Suppress("UNUSED_PARAMETER") state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    fun pushProxy(markDirty: Boolean = true) {
        vm.updateProxyAdaptiveWideAngle(
            s.awaModel, s.awaFocalLength, s.awaCropFactor, s.awaScale,
            s.awaConstraintsXy, s.awaConstraintOrientations,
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
            title = "Geniş Açı Düzeltme",
            subtitle = "Tuvalde çizgi sürükleyerek kısıt ekle",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.applyAdaptiveWideAngle(
                    s.awaModel, s.awaFocalLength, s.awaCropFactor, s.awaScale,
                    s.awaConstraintsXy, s.awaConstraintOrientations
                ) {
                    s.resetAdaptiveWideAngle()
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            }
        )
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            listOf(
                "auto" to "Otomatik",
                "fisheye" to "Balık Gözü",
                "perspective" to "Perspektif",
                "fullSpherical" to "Küresel"
            ).forEach { (id, lbl) ->
                ProPill(
                    selected = s.awaModel == id,
                    onClick = { s.awaModel = id; pushProxy() },
                    label = { Text(lbl, fontSize = 11.sp) }
                )
            }
        }
        FilterSliderRow(
            "Odak Uzaklığı", s.awaFocalLength, 0f..200f, 16f,
            "${s.awaFocalLength.roundToInt()} mm"
        ) { s.awaFocalLength = it; pushProxy() }
        FilterSliderRow(
            "Kırpma Faktörü", s.awaCropFactor, 0.5f..4f, 1f,
            String.format(java.util.Locale.US, "%.2fx", s.awaCropFactor)
        ) { s.awaCropFactor = it; pushProxy() }
        FilterSliderRow(
            "Ölçek", s.awaScale, 50f..150f, 100f,
            "${s.awaScale.roundToInt()}%"
        ) { s.awaScale = it; pushProxy() }

        Text(
            "Tuvalde çizgi sürükleyerek kısıt ekle (${s.awaConstraintsXy.size / 4} çizgi)",
            color = Color(0xFF9EA6B8),
            fontSize = 11.sp
        )
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("Çizgi Modu:", color = Color(0xFF9EA6B8), fontSize = 11.sp)
            listOf("free" to "Serbest", "horizontal" to "Yatay", "vertical" to "Dikey").forEach { (id, lbl) ->
                ProPill(
                    selected = s.awaActiveOrientation == id,
                    onClick = { s.awaActiveOrientation = id },
                    label = { Text(lbl, fontSize = 11.sp) }
                )
            }
            OutlinedButton(
                enabled = s.awaConstraintsXy.size >= 4,
                onClick = {
                    if (s.awaConstraintsXy.size >= 4) {
                        s.awaConstraintsXy = s.awaConstraintsXy.dropLast(4)
                        if (s.awaConstraintOrientations.isNotEmpty()) {
                            s.awaConstraintOrientations = s.awaConstraintOrientations.dropLast(1)
                        }
                        pushProxy()
                    }
                }
            ) { Text("Son Çizgiyi Sil", fontSize = 10.sp) }
            TextButton(onClick = { s.resetAdaptiveWideAngle(); pushProxy() }) {
                Text("Temizle / Sıfırla", fontSize = 11.sp, color = Color(0xFFFFB74D))
            }
        }
    }
}

private val MEZZOTINT_TYPES = listOf(
    "fineDots" to "İnce Nokta",
    "mediumDots" to "Orta Nokta",
    "grainyDots" to "Grenli Nokta",
    "coarseDots" to "Kaba Nokta",
    "shortLines" to "Kısa Çizgi",
    "mediumLines" to "Orta Çizgi",
    "longLines" to "Uzun Çizgi",
    "shortStrokes" to "Kısa Darbe",
    "mediumStrokes" to "Orta Darbe",
    "longStrokes" to "Uzun Darbe"
)

@Composable
internal fun MezzotintVideoProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    fun pushMezzotintProxy(markDirty: Boolean = true) {
        vm.updateProxyMezzotint(s.mezzotintType, s.mezzotintSeed, markDirty = markDirty)
    }

    fun pushHsbProxy(markDirty: Boolean = true) {
        vm.updateProxyHsbHsl(s.hsbInputMode, s.hsbRowOrder, markDirty = markDirty)
    }

    fun pushDeinterlaceProxy(markDirty: Boolean = true) {
        vm.updateProxyDeInterlace(s.deinterlaceEliminate, s.deinterlaceCreateBy, markDirty = markDirty)
    }

    LaunchedEffect(s.mezzoVideoTab) {
        when (s.mezzoVideoTab) {
            0 -> pushMezzotintProxy(markDirty = false)
            1 -> pushHsbProxy(markDirty = false)
            else -> pushDeinterlaceProxy(markDirty = false)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = when (s.mezzoVideoTab) {
                0 -> "Mezzotint"
                1 -> "HSB / HSL Dönüşüm"
                else -> "Video & De-Interlace"
            },
            subtitle = when (s.mezzoVideoTab) {
                0 -> "Nokta, çizgi ve gravür desen efektleri"
                1 -> "RGB / HSB / HSL renk uzayı kanal dönüşümü"
                else -> "Tarama satırı temizleme ve NTSC renk güvenliği"
            },
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                when (s.mezzoVideoTab) {
                    0 -> vm.applyMezzotint(s.mezzotintType, s.mezzotintSeed) {
                        s.resetMezzotintVideo()
                        s.activePanel = BottomPanel.DOCK
                        s.activeWorkspaceV2 = s.lastWorkspaceV2
                    }
                    1 -> vm.applyHsbHsl(s.hsbInputMode, s.hsbRowOrder) {
                        s.resetMezzotintVideo()
                        s.activePanel = BottomPanel.DOCK
                        s.activeWorkspaceV2 = s.lastWorkspaceV2
                    }
                    else -> vm.applyDeinterlace(s.deinterlaceEliminate, s.deinterlaceCreateBy) {
                        s.resetMezzotintVideo()
                        s.activePanel = BottomPanel.DOCK
                        s.activeWorkspaceV2 = s.lastWorkspaceV2
                    }
                }
            }
        )
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(selected = s.mezzoVideoTab == 0, onClick = { s.mezzoVideoTab = 0 }, label = { Text("Mezzotint", fontSize = 11.sp) })
            ProPill(selected = s.mezzoVideoTab == 1, onClick = { s.mezzoVideoTab = 1 }, label = { Text("HSB / HSL", fontSize = 11.sp) })
            ProPill(selected = s.mezzoVideoTab == 2, onClick = { s.mezzoVideoTab = 2 }, label = { Text("Video", fontSize = 11.sp) })
        }
        when (s.mezzoVideoTab) {
            0 -> {
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    MEZZOTINT_TYPES.forEach { (id, lbl) ->
                        ProPill(
                            selected = s.mezzotintType == id,
                            onClick = { s.mezzotintType = id; pushMezzotintProxy() },
                            label = { Text(lbl, fontSize = 11.sp) }
                        )
                    }
                }
                FilterSliderRow(
                    "Desen Tohumu (Seed)", s.mezzotintSeed.toFloat(), 0f..999f, 1f,
                    "#${s.mezzotintSeed}"
                ) { s.mezzotintSeed = it.roundToInt(); pushMezzotintProxy() }
            }
            1 -> {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Giriş:", color = Color(0xFF9EA6B8), fontSize = 11.sp)
                    listOf("rgb" to "RGB", "hsb" to "HSB", "hsl" to "HSL").forEach { (id, lbl) ->
                        ProPill(
                            selected = s.hsbInputMode == id,
                            onClick = { s.hsbInputMode = id; pushHsbProxy() },
                            label = { Text(lbl, fontSize = 11.sp) }
                        )
                    }
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Çıkış:", color = Color(0xFF9EA6B8), fontSize = 11.sp)
                    listOf("rgb" to "RGB", "hsb" to "HSB", "hsl" to "HSL").forEach { (id, lbl) ->
                        ProPill(
                            selected = s.hsbRowOrder == id,
                            onClick = { s.hsbRowOrder = id; pushHsbProxy() },
                            label = { Text(lbl, fontSize = 11.sp) }
                        )
                    }
                }
            }
            else -> {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Kaldır:", color = Color(0xFF9EA6B8), fontSize = 11.sp)
                    ProPill(
                        selected = s.deinterlaceEliminate == "evenFields",
                        onClick = { s.deinterlaceEliminate = "evenFields"; pushDeinterlaceProxy() },
                        label = { Text("Çift Satırlar", fontSize = 11.sp) }
                    )
                    ProPill(
                        selected = s.deinterlaceEliminate == "oddFields",
                        onClick = { s.deinterlaceEliminate = "oddFields"; pushDeinterlaceProxy() },
                        label = { Text("Tek Satırlar", fontSize = 11.sp) }
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Oluştur:", color = Color(0xFF9EA6B8), fontSize = 11.sp)
                    ProPill(
                        selected = s.deinterlaceCreateBy == "interpolation",
                        onClick = { s.deinterlaceCreateBy = "interpolation"; pushDeinterlaceProxy() },
                        label = { Text("Enterpolasyon", fontSize = 11.sp) }
                    )
                    ProPill(
                        selected = s.deinterlaceCreateBy == "duplication",
                        onClick = { s.deinterlaceCreateBy = "duplication"; pushDeinterlaceProxy() },
                        label = { Text("Çoğaltma", fontSize = 11.sp) }
                    )
                    OutlinedButton(
                        onClick = {
                            vm.applyQuickFilterV2("filter.video.ntscColors", "NTSC Renkleri") {
                                s.activePanel = BottomPanel.DOCK
                                s.activeWorkspaceV2 = s.lastWorkspaceV2
                            }
                        }
                    ) { Text("NTSC Renkleri", fontSize = 10.sp) }
                }
            }
        }
    }
}

private val QUICK_EFFECTS_SHARPEN_BLUR = listOf(
    "filter.sharpen.sharpen" to "Keskinleştir",
    "filter.sharpen.sharpenMore" to "Daha Keskin",
    "filter.sharpen.sharpenEdges" to "Kenar Keskin",
    "filter.blur.blur" to "Bulanıklaştır",
    "filter.blur.blurMore" to "Daha Bulanık",
    "filter.blur.average" to "Ortalama"
)

private val QUICK_EFFECTS_STYLIZE_VIDEO = listOf(
    "filter.pixelate.facet" to "Faset",
    "filter.pixelate.fragment" to "Parçala",
    "filter.noise.despeckle" to "Leke Gider",
    "filter.video.ntscColors" to "NTSC"
)

@Composable
internal fun QuickEffectsProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    var categoryTab by remember { mutableIntStateOf(0) }
    val thumbs by vm.quickEffectThumbs.collectAsState()

    LaunchedEffect(Unit) {
        vm.loadQuickEffectThumbs()
    }

    val visibleItems = remember(categoryTab) {
        val base = listOf("original" to "Orijinal")
        when (categoryTab) {
            1 -> base + QUICK_EFFECTS_SHARPEN_BLUR
            2 -> base + QUICK_EFFECTS_STYLIZE_VIDEO
            else -> base + QUICK_EFFECTS_SHARPEN_BLUR + QUICK_EFFECTS_STYLIZE_VIDEO
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Hızlı Efektler",
            subtitle = "Keskinleştir, Bulanıklaştır, Faset, Parçala, Leke Gider, NTSC",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                if (s.quickEffectSelectedId == "original") {
                    vm.endProxyPreview()
                    s.panelHasUnsavedEdits = false
                    s.resetQuickEffects()
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                } else {
                    vm.applyQuickFilterV2(s.quickEffectSelectedId, s.quickEffectSelectedLabel) {
                        s.resetQuickEffects()
                        s.activePanel = BottomPanel.DOCK
                        s.activeWorkspaceV2 = s.lastWorkspaceV2
                    }
                }
            }
        )
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            listOf(
                0 to "Tümü",
                1 to "Keskin & Bulanık",
                2 to "Stilize & Video"
            ).forEach { (idx, lbl) ->
                ProPill(
                    selected = categoryTab == idx,
                    onClick = { categoryTab = idx },
                    label = { Text(lbl, fontSize = 11.sp) }
                )
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            visibleItems.forEach { (id, lbl) ->
                val isSel = s.quickEffectSelectedId == id
                val selGold = Color(0xFFF5B700)
                Column(
                    modifier = Modifier
                        .width(64.dp)
                        .clickable {
                            s.quickEffectSelectedId = id
                            s.quickEffectSelectedLabel = lbl
                            if (id == "original") {
                                s.panelHasUnsavedEdits = false
                            }
                            vm.updateProxyQuickFilterV2(id, markDirty = id != "original")
                        },
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Box(
                        modifier = Modifier
                            .size(56.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .background(Color(0xFF2A2C36))
                            .border(
                                width = if (isSel) 2.dp else 1.dp,
                                color = if (isSel) selGold else Color(0xFF3E4150),
                                shape = RoundedCornerShape(10.dp)
                            ),
                        contentAlignment = Alignment.Center
                    ) {
                        val bmp = thumbs[id]
                        if (bmp != null) {
                            Image(
                                bitmap = bmp,
                                contentDescription = lbl,
                                contentScale = ContentScale.Crop,
                                modifier = Modifier.fillMaxSize()
                            )
                        } else {
                            Text(lbl.take(2), color = Color.White, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                    Spacer(modifier = Modifier.height(3.dp))
                    Text(
                        text = lbl,
                        color = if (isSel) selGold else Color(0xFFD0D4E0),
                        fontSize = 10.sp,
                        fontWeight = if (isSel) FontWeight.Bold else FontWeight.Medium,
                        maxLines = 1
                    )
                }
            }
        }
    }
}
