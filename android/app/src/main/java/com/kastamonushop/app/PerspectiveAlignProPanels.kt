package com.kastamonushop.app

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyPerspectiveWarpPro
import com.kastamonushop.app.viewmodel.autoAlignLayersPro
import com.kastamonushop.app.viewmodel.autoBlendLayersPro
import com.kastamonushop.app.viewmodel.resetProxyPreview
import com.kastamonushop.app.viewmodel.updateProxyPerspectiveWarpPro
import com.kastamonushop.app.viewmodel.updateSmartFilterPro
import uniffi.kastamonushop_ffi.SmartFilterItem
import kotlin.math.abs
import kotlin.math.roundToInt

private val ALIGN_PROJECTIONS = listOf(
    "auto" to "Otomatik",
    "perspective" to "Perspektif",
    "cylindrical" to "Silindirik",
    "spherical" to "Küresel",
    "collage" to "Kolaj",
    "reposition" to "Konumlandır"
)

private val PW_STRAIGHTEN_MODES = listOf(
    "none" to "Yok",
    "horizontal" to "Yatay",
    "vertical" to "Dikey",
    "auto" to "Otomatik"
)

internal val SMART_OBJECT_STACK_MODES = listOf(
    "none" to "Yok",
    "median" to "Medyan (Kalabalık Sil)",
    "mean" to "Ortalama (Uzun Pozlama)",
    "maximum" to "Maksimum (Yıldız İzi)",
    "minimum" to "Minimum",
    "range" to "Aralık",
    "standardDeviation" to "Std Sapma",
    "variance" to "Varyans",
    "summation" to "Toplam",
    "entropy" to "Entropi",
    "kurtosis" to "Basıklık",
    "skewness" to "Çarpıklık"
)

private val SMART_FILTER_BLEND_MODES = listOf(
    "Normal" to "Normal",
    "Multiply" to "Çarp",
    "Screen" to "Ekran",
    "Overlay" to "Kaplama",
    "SoftLight" to "Yumuşak Işık",
    "HardLight" to "Sert Işık",
    "Darken" to "Koyulaştır",
    "Lighten" to "Aydınlat",
    "ColorDodge" to "Renk Soldur",
    "ColorBurn" to "Renk Yak",
    "Difference" to "Fark",
    "Exclusion" to "Dışlama",
    "Hue" to "Renk Tonu",
    "Saturation" to "Doygunluk",
    "Color" to "Renk",
    "Luminosity" to "Parlaklık"
)

internal fun isConvexPerspectiveQuad(corners: List<Pair<Float, Float>>): Boolean {
    if (corners.size != 4) return false
    var sign = 0f
    for (i in 0..3) {
        val a = corners[i]
        val b = corners[(i + 1) % 4]
        val c = corners[(i + 2) % 4]
        if (!a.first.isFinite() || !a.second.isFinite()) return false
        val cross = (b.first - a.first) * (c.second - b.second) -
            (b.second - a.second) * (c.first - b.first)
        if (!cross.isFinite() || abs(cross) < 32f) return false
        val curSign = if (cross > 0f) 1f else -1f
        if (sign == 0f) sign = curSign else if (sign != curSign) return false
    }
    return true
}

@Composable
internal fun PerspectiveAlignPanelHost(
    panel: BottomPanel,
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState
) {
    val closePanel: () -> Unit = {
        s.requestCloseActivePanelAction?.invoke() ?: run {
            vm.endProxyPreview()
            s.singleFingerPanMode = false
            s.activePanel = BottomPanel.DOCK
            s.activeWorkspaceV2 = s.lastWorkspaceV2
        }
    }
    val commitDone: () -> Unit = {
        s.singleFingerPanMode = false
        s.panelHasUnsavedEdits = false
        s.activePanel = BottomPanel.DOCK
        s.activeWorkspaceV2 = null
    }
    when (panel) {
        BottomPanel.AUTO_ALIGN_BLEND_EDIT -> AutoAlignBlendProPanel(
            vm = vm,
            s = s,
            onClose = closePanel
        )
        BottomPanel.PERSPECTIVE_WARP_EDIT -> PerspectiveWarpProPanel(
            vm = vm,
            state = state,
            s = s,
            onClose = closePanel,
            onCommitted = commitDone
        )
        else -> Unit
    }
}

@Composable
private fun AutoAlignBlendProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Hizala & Harmanla",
            subtitle = "Çoklu piksel katmanı",
            applyLabel = "Kapat",
            onClose = onClose,
            onApply = onClose
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ALIGN_PROJECTIONS.forEach { (id, label) ->
                ProPill(
                    selected = s.autoAlignProjection == id,
                    onClick = { s.autoAlignProjection = id },
                    label = { Text(label, fontSize = 10.sp) }
                )
            }
        }
        Button(
            onClick = { vm.autoAlignLayersPro(emptyList(), s.autoAlignProjection) },
            modifier = Modifier.fillMaxWidth()
        ) {
            Text("Katmanları Hizala", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(
                selected = s.autoBlendMethod == "stack",
                onClick = { s.autoBlendMethod = "stack" },
                label = { Text("Odak Yığınlama (Stack)", fontSize = 10.sp) }
            )
            ProPill(
                selected = s.autoBlendMethod == "panorama",
                onClick = { s.autoBlendMethod = "panorama" },
                label = { Text("Panorama", fontSize = 10.sp) }
            )
            Spacer(modifier = Modifier.weight(1f))
            Text("Dikişsiz Tonlar", color = Color(0xFFD0D6E6), fontSize = 10.sp)
            Switch(
                checked = s.autoBlendSeamlessTones,
                onCheckedChange = { s.autoBlendSeamlessTones = it }
            )
        }
        CompactSliderRow(
            label = "Halo Kontrolü",
            valueText = "${(s.autoBlendHaloControl * 100f).roundToInt()}%",
            value = s.autoBlendHaloControl,
            range = 0f..1f,
            defaultValue = 0f,
            onChange = { s.autoBlendHaloControl = it }
        )
        Button(
            onClick = {
                vm.autoBlendLayersPro(
                    layerIds = emptyList(),
                    method = s.autoBlendMethod,
                    seamlessTones = s.autoBlendSeamlessTones,
                    haloControl = s.autoBlendHaloControl
                )
            },
            modifier = Modifier.fillMaxWidth()
        ) {
            Text("Katmanları Harmanla", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        }
    }
}

@Composable
private fun PerspectiveWarpProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    val docW = (state.docInfo?.width ?: 2048u).toFloat().coerceAtLeast(16f)
    val docH = (state.docInfo?.height ?: 2048u).toFloat().coerceAtLeast(16f)

    DisposableEffect(Unit) {
        onDispose { vm.endProxyPreview() }
    }

    LaunchedEffect(s.pwSrcQuad, s.pwDstQuad, s.pwStraighten, s.pwPhase) {
        if (s.pwPhase == "warp" &&
            s.pwSrcQuad.size == 4 &&
            s.pwDstQuad.size == 4 &&
            isConvexPerspectiveQuad(s.pwSrcQuad) &&
            isConvexPerspectiveQuad(s.pwDstQuad)
        ) {
            val dirty = s.pwSrcQuad != s.pwDstQuad || s.pwStraighten != "none"
            vm.updateProxyPerspectiveWarpPro(
                srcFlat = s.pwSrcQuadFlat(),
                dstFlat = s.pwDstQuadFlat(),
                straighten = s.pwStraighten,
                markDirty = dirty
            )
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Perspektif Bükme",
            subtitle = if (s.pwPhase == "layout") "Yerleşim (Kaynak)" else "Bükme (Hedef)",
            applyLabel = if (s.pwPhase == "layout") "Bükmeye Geç" else "Uygula",
            onClose = onClose,
            onApply = {
                if (s.pwPhase == "layout") {
                    s.pwPhase = "warp"
                } else if (s.pwSrcQuad == s.pwDstQuad && s.pwStraighten == "none") {
                    vm.showActionHud("Önce köşeleri sürükleyerek bükme ver")
                } else {
                    vm.applyPerspectiveWarpPro(
                        srcFlat = s.pwSrcQuadFlat(),
                        dstFlat = s.pwDstQuadFlat(),
                        straighten = s.pwStraighten,
                        onSuccess = onCommitted
                    )
                }
            }
        )
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(
                selected = s.pwPhase == "layout",
                onClick = { s.pwPhase = "layout" },
                label = { Text("Yerleşim (Kaynak)", fontSize = 10.sp) }
            )
            ProPill(
                selected = s.pwPhase == "warp",
                onClick = { s.pwPhase = "warp" },
                label = { Text("Bükme (Hedef)", fontSize = 10.sp) }
            )
            Spacer(modifier = Modifier.weight(1f))
            ProPill(
                selected = false,
                onClick = {
                    s.resetPerspectiveWarpQuads(docW, docH)
                    s.panelHasUnsavedEdits = false
                    vm.resetProxyPreview()
                },
                label = { Text("Sıfırla", fontSize = 10.sp) }
            )
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("Hizalama:", color = Color(0xFF9AA4BD), fontSize = 10.sp)
            PW_STRAIGHTEN_MODES.forEach { (id, label) ->
                ProPill(
                    selected = s.pwStraighten == id,
                    onClick = {
                        s.pwStraighten = id
                        if (id != "none") {
                            s.pwPhase = "warp"
                            s.panelHasUnsavedEdits = true
                        }
                    },
                    label = { Text(label, fontSize = 10.sp) }
                )
            }
        }
    }
}

@Composable
internal fun SmartObjectStackModeDialog(
    onSelect: (String) -> Unit,
    onDismiss: () -> Unit
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Color(0xFF232530),
        titleContentColor = Color.White,
        textContentColor = Color(0xFFD8DCE8),
        title = { Text("Yığın Modu (Stack Mode)", fontWeight = FontWeight.SemiBold, fontSize = 15.sp) },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 320.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                SMART_OBJECT_STACK_MODES.forEach { (mode, label) ->
                    OutlinedButton(
                        onClick = { onSelect(mode) },
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Text(label, color = Color.White, fontSize = 12.sp)
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("Kapat") }
        }
    )
}

@Composable
internal fun SmartFilterEditDialog(
    item: SmartFilterItem,
    vm: EditorViewModel,
    onDismiss: () -> Unit
) {
    var opacityPct by remember(item.index) { mutableFloatStateOf((if (item.opacity <= 1.0f) item.opacity * 100f else item.opacity).coerceIn(0f, 100f)) }
    var blendMode by remember(item.index) {
        mutableStateOf(
            if (item.blendMode.equals("PassThrough", ignoreCase = true) || item.blendMode.isBlank()) "Normal"
            else item.blendMode
        )
    }
    var paramsText by remember(item.index) { mutableStateOf(item.paramsJson.ifBlank { "{}" }) }
    var replaceParams by remember(item.index) { mutableStateOf(false) }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Color(0xFF232530),
        titleContentColor = Color.White,
        textContentColor = Color(0xFFD8DCE8),
        title = {
            Text(
                "Akıllı Filtre: ${localizeSmartFilterCommandTr(item.command)}",
                fontWeight = FontWeight.SemiBold,
                fontSize = 14.sp
            )
        },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                CompactSliderRow(
                    label = "Opaklık",
                    valueText = "%${opacityPct.roundToInt()}",
                    value = opacityPct,
                    range = 0f..100f,
                    defaultValue = 100f,
                    onChange = { opacityPct = it }
                )
                Text("Karışım Modu", color = Color(0xFF9AA4BD), fontSize = 10.sp)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    SMART_FILTER_BLEND_MODES.forEach { (id, label) ->
                        ProPill(
                            selected = blendMode.equals(id, ignoreCase = true),
                            onClick = { blendMode = id },
                            label = { Text(label, fontSize = 10.sp) }
                        )
                    }
                }
                OutlinedTextField(
                    value = paramsText,
                    onValueChange = { paramsText = it },
                    label = { Text("Parametreler (JSON)", fontSize = 11.sp) },
                    singleLine = false,
                    maxLines = 4,
                    modifier = Modifier.fillMaxWidth()
                )
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Checkbox(checked = replaceParams, onCheckedChange = { replaceParams = it })
                    Spacer(modifier = Modifier.width(4.dp))
                    Text("Mevcut parametrelerin tamamını değiştir", fontSize = 11.sp, color = Color(0xFFD8DCE8))
                }
            }
        },
        confirmButton = {
            Button(
                onClick = {
                    vm.updateSmartFilterPro(
                        index = item.index,
                        blendMode = blendMode,
                        opacityPct = opacityPct,
                        paramsJson = paramsText.trim(),
                        replace = replaceParams
                    ) {
                        onDismiss()
                    }
                }
            ) {
                Text("Kaydet")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("İptal") }
        }
    )
}
