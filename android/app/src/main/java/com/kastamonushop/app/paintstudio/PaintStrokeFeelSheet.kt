package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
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
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.CompactSliderRow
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
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier
) {
    val view = LocalView.current
    var stabilizer by remember { mutableFloatStateOf(0.20f) }
    var pullStringPx by remember { mutableFloatStateOf(0f) }
    var taperStart by remember { mutableFloatStateOf(0f) }
    var taperEnd by remember { mutableFloatStateOf(0f) }
    var velocitySize by remember { mutableFloatStateOf(0f) }
    var tiltShading by remember { mutableStateOf(false) }
    var quickShapeEnabled by remember { mutableStateOf(true) }

    fun pushConfig() {
        vm.setPaintStrokeFeelPro(
            PaintStrokeFeelConfig(
                stabilizer = stabilizer,
                pullStringPx = pullStringPx,
                taperStart = taperStart,
                taperEnd = taperEnd,
                velocitySize = velocitySize,
                tiltShading = tiltShading,
                quickShapeEnabled = quickShapeEnabled
            )
        )
    }

    LaunchedEffect(Unit) {
        vm.getPaintStrokeFeelAsync { cfg ->
            stabilizer = cfg.stabilizer
            pullStringPx = cfg.pullStringPx
            taperStart = cfg.taperStart
            taperEnd = cfg.taperEnd
            velocitySize = cfg.velocitySize
            tiltShading = cfg.tiltShading
            quickShapeEnabled = cfg.quickShapeEnabled
        }
    }

    Surface(
        modifier = modifier.fillMaxWidth().heightIn(max = 400.dp),
        shape = RoundedCornerShape(18.dp),
        color = StudioV2Colors.GlassSheet,
        border = BorderStroke(1.dp, StudioV2Colors.GlassBorder),
        tonalElevation = 12.dp
    ) {
        Column(
            modifier = Modifier.padding(12.dp).verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text("His, Stabilizer & QuickShape", color = StudioDesignTokens.TextPrimary, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                Spacer(modifier = Modifier.weight(1f))
                IconButton(onClick = onDismiss, modifier = Modifier.size(32.dp)) {
                    Icon(Icons.Default.Close, contentDescription = "Kapat", tint = StudioDesignTokens.TextSecondary, modifier = Modifier.size(16.dp))
                }
            }
            CompactSliderRow("Stabilizer", "${(stabilizer * 100f).roundToInt()}%", stabilizer * 100f, 0f..100f, 20f) {
                stabilizer = it / 100f
                pushConfig()
            }
            CompactSliderRow("İpli Çekme (Pull-String)", "${pullStringPx.roundToInt()} px", pullStringPx, 0f..48f, 0f) {
                pullStringPx = it
                pushConfig()
            }
            CompactSliderRow("Başlangıç Sivrilmesi (Taper)", "${(taperStart * 100f).roundToInt()}%", taperStart * 100f, 0f..100f, 0f) {
                taperStart = it / 100f
                pushConfig()
            }
            CompactSliderRow("Bitiş Sivrilmesi (Taper)", "${(taperEnd * 100f).roundToInt()}%", taperEnd * 100f, 0f..100f, 0f) {
                taperEnd = it / 100f
                pushConfig()
            }
            CompactSliderRow("Hız Dinamiği", "${(velocitySize * 100f).roundToInt()}%", velocitySize * 100f, -100f..100f, 0f) {
                velocitySize = it / 100f
                pushConfig()
            }
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                PaintCtxChip("QuickShape (350ms)", quickShapeEnabled) {
                    PaintMotionTokens.performSnapHaptic(view)
                    quickShapeEnabled = !quickShapeEnabled
                    pushConfig()
                }
                PaintCtxChip("Eğim Gölgelendirme", tiltShading) {
                    PaintMotionTokens.performSnapHaptic(view)
                    tiltShading = !tiltShading
                    pushConfig()
                }
                PaintCtxChip("Sıfırla", false) {
                    stabilizer = 0.20f; pullStringPx = 0f; taperStart = 0f; taperEnd = 0f
                    velocitySize = 0f; tiltShading = false; quickShapeEnabled = true
                    pushConfig()
                }
            }
        }
    }
}
