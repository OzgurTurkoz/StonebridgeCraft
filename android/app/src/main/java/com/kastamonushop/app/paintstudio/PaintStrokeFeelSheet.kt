package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Icon
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.StudioDesignTokens
import com.kastamonushop.app.StudioV2Colors
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.bakeLiveStrokeLayerPro
import com.kastamonushop.app.viewmodel.dryWetCanvasPro
import com.kastamonushop.app.viewmodel.getImpastoConfigAsync
import com.kastamonushop.app.viewmodel.getPaintStrokeFeelAsync
import com.kastamonushop.app.viewmodel.setImpastoConfigPro
import com.kastamonushop.app.viewmodel.setPaintStrokeFeelPro
import com.kastamonushop.app.viewmodel.setPerspectiveGuidePro
import com.kastamonushop.app.viewmodel.toggleLiveStrokeLayerAsync
import uniffi.kastamonushop_ffi.PaintStrokeFeelConfig
import kotlin.math.roundToInt

@Composable
internal fun PaintStrokeFeelSheet(
    vm: EditorViewModel,
    state: EditorUiState,
    p4: PaintPhase4State,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier
) {
    var stabilizer by remember { mutableFloatStateOf(0.20f) }
    var pullString by remember { mutableFloatStateOf(0f) }
    var taperStart by remember { mutableFloatStateOf(0f) }
    var taperEnd by remember { mutableFloatStateOf(0f) }
    var velocitySize by remember { mutableFloatStateOf(0f) }
    var tiltShading by remember { mutableStateOf(false) }
    var quickShape by remember { mutableStateOf(true) }
    var pigmentMix by remember { mutableStateOf(false) }
    var curveX1 by remember { mutableFloatStateOf(0.33f) }
    var curveY1 by remember { mutableFloatStateOf(0.33f) }
    var curveX2 by remember { mutableFloatStateOf(0.67f) }
    var curveY2 by remember { mutableFloatStateOf(0.67f) }

    LaunchedEffect(Unit) {
        vm.getPaintStrokeFeelAsync { cfg ->
            stabilizer = cfg.stabilizer
            pullString = cfg.pullStringPx
            taperStart = cfg.taperStart
            taperEnd = cfg.taperEnd
            velocitySize = cfg.velocitySize
            tiltShading = cfg.tiltShading
            quickShape = cfg.quickShapeEnabled
            pigmentMix = cfg.pigmentMixEnabled
            curveX1 = cfg.curveX1; curveY1 = cfg.curveY1
            curveX2 = cfg.curveX2; curveY2 = cfg.curveY2
        }
        vm.getImpastoConfigAsync { imp ->
            p4.impastoEnabled = imp.enabled
            p4.impastoDepth = imp.depth
        }
    }

    fun pushFeel() {
        vm.setPaintStrokeFeelPro(
            PaintStrokeFeelConfig(
                stabilizer, pullString, taperStart, taperEnd, velocitySize,
                tiltShading, quickShape, curveX1, curveY1, curveX2, curveY2, pigmentMix
            )
        )
    }

    Surface(
        modifier = modifier.widthIn(max = 360.dp).fillMaxWidth().heightIn(max = 470.dp),
        shape = RoundedCornerShape(16.dp),
        color = StudioV2Colors.GlassBar,
        border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder),
        tonalElevation = 10.dp
    ) {
        Column(
            modifier = Modifier.padding(12.dp).verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(5.dp)
        ) {
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                Text("Çizim Hissi, Pigment & Perspektif", color = StudioDesignTokens.TextPrimary, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                Icon(Icons.Default.Close, "Kapat", tint = StudioDesignTokens.TextSecondary, modifier = Modifier.size(18.dp).clickable(onClick = onDismiss))
            }
            FeelSliderRow("Stabilizer", "${(stabilizer * 100f).roundToInt()}%", stabilizer, 0f..1f) { stabilizer = it; pushFeel() }
            FeelSliderRow("İpli Çekme (Pull-String)", "${pullString.roundToInt()} px", pullString, 0f..40f) { pullString = it; pushFeel() }
            FeelSliderRow("Başlangıç İncelme", "${(taperStart * 100f).roundToInt()}%", taperStart, 0f..1f) { taperStart = it; pushFeel() }
            FeelSliderRow("Bitiş İncelme", "${(taperEnd * 100f).roundToInt()}%", taperEnd, 0f..1f) { taperEnd = it; pushFeel() }
            FeelSliderRow("Hız -> Kalınlık", "${(velocitySize * 100f).roundToInt()}%", velocitySize, -1f..1f) { velocitySize = it; pushFeel() }
            PaintPressureCurveEditor(
                x1 = curveX1, y1 = curveY1, x2 = curveX2, y2 = curveY2,
                onCurveChange = { nx1, ny1, nx2, ny2 ->
                    curveX1 = nx1; curveY1 = ny1; curveX2 = nx2; curveY2 = ny2; pushFeel()
                }
            )
            FeelToggleRow("Doğal Pigment Karışımı (Kubelka-Munk)", pigmentMix) { pigmentMix = it; pushFeel() }
            FeelToggleRow("QuickShape (Beklet -> Düzgün Şekil)", quickShape) { quickShape = it; pushFeel() }
            FeelToggleRow("Kalem Eğim Gölgeleme", tiltShading) { tiltShading = it; pushFeel() }
            Phase5EngineControls(vm = vm, state = state, p4 = p4)
            FeelToggleRow("Performans HUD", p4.showTelemetryHud) { p4.showTelemetryHud = it }
        }
    }
}

@Composable
private fun Phase5EngineControls(
    vm: EditorViewModel,
    state: EditorUiState,
    p4: PaintPhase4State
) {
    val docW = state.docInfo?.width?.toFloat() ?: 1080f
    val docH = state.docInfo?.height?.toFloat() ?: 1080f
    fun syncPersp() {
        val vps = listOf(p4.vp1.first * docW to p4.vp1.second * docH, p4.vp2.first * docW to p4.vp2.second * docH, p4.vp3.first * docW to p4.vp3.second * docH)
        vm.setPerspectiveGuidePro(p4.perspectiveMode, p4.perspectiveAssist, vps)
    }
    Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
        FeelToggleRow("Impasto (3D Boya Kabartma)", p4.impastoEnabled) {
            p4.impastoEnabled = it
            vm.setImpastoConfigPro(it, p4.impastoDepth, 0.25f)
        }
        if (p4.impastoEnabled) {
            FeelSliderRow("Impasto Derinliği", "${(p4.impastoDepth * 100f).roundToInt()}%", p4.impastoDepth, 0.05f..1f) {
                p4.impastoDepth = it
                vm.setImpastoConfigPro(true, it, 0.25f)
            }
            FeelMiniButton("Islak Tuvali Kurut") { vm.dryWetCanvasPro() }
        }
        FeelToggleRow("Canlı Fırça Katmanı (Tahribatsız)", p4.liveStrokeLayerEnabled) { enabled ->
            p4.liveStrokeLayerEnabled = enabled
            vm.toggleLiveStrokeLayerAsync(enabled)
        }
        if (p4.liveStrokeLayerEnabled) {
            FeelMiniButton("Canlı Vuruşları Fırınla (Bake)") {
                p4.liveStrokeLayerEnabled = false
                vm.bakeLiveStrokeLayerPro()
            }
        }
        Text("Perspektif & İzometrik Kılavuz", color = StudioDesignTokens.TextSecondary, fontSize = 10.sp)
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp)) {
            listOf("off" to "Kapalı", "1pt" to "1P", "2pt" to "2P", "3pt" to "3P", "iso" to "İzo 30°").forEach { (id, label) ->
                val active = p4.perspectiveMode == id
                Text(
                    text = label,
                    color = if (active) StudioDesignTokens.Accent else StudioDesignTokens.TextPrimary,
                    fontSize = 10.sp,
                    modifier = Modifier
                        .clip(RoundedCornerShape(7.dp))
                        .background(if (active) StudioDesignTokens.AccentSoft else StudioDesignTokens.Surface2)
                        .border(1.dp, if (active) StudioDesignTokens.AccentBorder else StudioDesignTokens.HairlineBorder, RoundedCornerShape(7.dp))
                        .clickable { p4.perspectiveMode = id; syncPersp() }
                        .padding(horizontal = 7.dp, vertical = 4.dp)
                )
            }
        }
        if (p4.perspectiveMode != "off") {
            FeelToggleRow("Çizim Yardımı (Perspektif Kilidi)", p4.perspectiveAssist) {
                p4.perspectiveAssist = it
                syncPersp()
            }
        }
    }
}

@Composable
private fun FeelMiniButton(label: String, onClick: () -> Unit) {
    Text(
        text = label,
        color = StudioDesignTokens.Accent,
        fontSize = 10.5.sp,
        fontWeight = FontWeight.SemiBold,
        modifier = Modifier
            .clip(RoundedCornerShape(8.dp))
            .background(StudioDesignTokens.AccentSoft)
            .border(1.dp, StudioDesignTokens.AccentBorder, RoundedCornerShape(8.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 5.dp)
    )
}

@Composable
private fun FeelSliderRow(
    label: String,
    valueText: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    onChange: (Float) -> Unit
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(label, color = StudioDesignTokens.TextSecondary, fontSize = 10.sp)
            Text(valueText, color = StudioDesignTokens.TextPrimary, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
        }
        Slider(
            value = value.coerceIn(range.start, range.endInclusive),
            onValueChange = onChange,
            valueRange = range,
            colors = SliderDefaults.colors(
                thumbColor = StudioDesignTokens.Accent,
                activeTrackColor = StudioDesignTokens.Accent
            )
        )
    }
}

@Composable
private fun FeelToggleRow(label: String, checked: Boolean, onCheckedChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(label, color = StudioDesignTokens.TextPrimary, fontSize = 10.5.sp, modifier = Modifier.weight(1f))
        Switch(
            checked = checked,
            onCheckedChange = onCheckedChange,
            colors = SwitchDefaults.colors(
                checkedThumbColor = StudioDesignTokens.Accent,
                checkedTrackColor = StudioDesignTokens.AccentSoft
            )
        )
    }
}
