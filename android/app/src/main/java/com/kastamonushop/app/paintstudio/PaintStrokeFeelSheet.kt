package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.BorderStroke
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.StudioDesignTokens
import com.kastamonushop.app.StudioV2Colors
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.getPaintStrokeFeelAsync
import com.kastamonushop.app.viewmodel.setPaintStrokeFeelPro
import uniffi.kastamonushop_ffi.PaintStrokeFeelConfig
import kotlin.math.roundToInt

@Composable
internal fun PaintStrokeFeelSheet(
    vm: EditorViewModel,
    showTelemetryHud: Boolean,
    onToggleTelemetryHud: (Boolean) -> Unit,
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
            curveX1 = cfg.curveX1
            curveY1 = cfg.curveY1
            curveX2 = cfg.curveX2
            curveY2 = cfg.curveY2
        }
    }

    fun pushFeel() {
        vm.setPaintStrokeFeelPro(
            PaintStrokeFeelConfig(
                stabilizer = stabilizer, pullStringPx = pullString,
                taperStart = taperStart, taperEnd = taperEnd, velocitySize = velocitySize,
                tiltShading = tiltShading, quickShapeEnabled = quickShape,
                curveX1 = curveX1, curveY1 = curveY1, curveX2 = curveX2, curveY2 = curveY2
            )
        )
    }

    Surface(
        modifier = modifier.widthIn(max = 360.dp).fillMaxWidth().heightIn(max = 460.dp),
        shape = RoundedCornerShape(16.dp),
        color = StudioV2Colors.GlassBar,
        border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder),
        tonalElevation = 10.dp
    ) {
        Column(
            modifier = Modifier.padding(12.dp).verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(5.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Çizim Hissi & Dinamikler", color = StudioDesignTokens.TextPrimary, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                Icon(Icons.Default.Close, contentDescription = "Kapat", tint = StudioDesignTokens.TextSecondary, modifier = Modifier.size(18.dp).clickable(onClick = onDismiss))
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
            FeelToggleRow("QuickShape (Beklet -> Düzgün Şekil)", quickShape) { quickShape = it; pushFeel() }
            FeelToggleRow("Kalem Eğim Gölgeleme", tiltShading) { tiltShading = it; pushFeel() }
            FeelToggleRow("Performans HUD", showTelemetryHud, onToggleTelemetryHud)
        }
    }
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
