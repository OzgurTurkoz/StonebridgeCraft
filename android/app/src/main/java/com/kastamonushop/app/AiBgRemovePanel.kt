package com.kastamonushop.app

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.AiBgRemoveUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.cancelAiBgRemoveSession
import com.kastamonushop.app.viewmodel.commitAiBgRemoveSession
import com.kastamonushop.app.viewmodel.startAiBgRemoveSession
import com.kastamonushop.app.viewmodel.updateAiBgRemoveParams
import kotlin.math.roundToInt

@Composable
internal fun AiBgRemovePanel(
    vm: EditorViewModel,
    onClose: () -> Unit,
    onCommitted: () -> Unit,
    onOpenSelectAndMask: () -> Unit = {}
) {
    val context = LocalContext.current
    val aiState by vm.aiBgState.collectAsState()
    var sessionClosed by remember { mutableStateOf(false) }
    val handleCancel: () -> Unit = {
        if (!sessionClosed) {
            sessionClosed = true
            vm.cancelAiBgRemoveSession(onCancelled = onClose)
        }
    }

    LaunchedEffect(Unit) {
        vm.startAiBgRemoveSession(context, sampleAllLayers = false)
    }

    DisposableEffect(Unit) {
        onDispose {
            if (!sessionClosed) {
                vm.cancelAiBgRemoveSession()
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 340.dp)
            .imePadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "AI Arka Plan Sil",
            subtitle = if (aiState.isInferring) "Çevrimdışı U2-NetP çıkarımı" else "Tahribatsız canlı önizleme",
            applyLabel = if (aiState.isPreviewReady) "Uygula" else null,
            onClose = handleCancel,
            onApply = {
                if (aiState.isPreviewReady && !aiState.isInferring) {
                    vm.commitAiBgRemoveSession(onCommitted = {
                        sessionClosed = true
                        onCommitted()
                    })
                }
            }
        )

        when {
            aiState.isInferring -> AiBgInferringRow(
                onCancel = handleCancel
            )
            aiState.errorMessage != null -> AiBgErrorRow(
                message = aiState.errorMessage ?: "AI işlemi başarısız oldu.",
                onRetry = { vm.startAiBgRemoveSession(context, sampleAllLayers = aiState.sampleAllLayers) },
                onCancel = handleCancel
            )
            aiState.isPreviewReady -> AiBgControlsSection(
                aiState = aiState,
                onMode = { vm.updateAiBgRemoveParams(mode = it) },
                onSampleAllLayers = { next -> vm.startAiBgRemoveSession(context, sampleAllLayers = next) },
                onRefine = { vm.updateAiBgRemoveParams(refineEdges = it) },
                onContrast = { vm.updateAiBgRemoveParams(contrast = it) },
                onEdgeShift = { vm.updateAiBgRemoveParams(edgeShiftPx = it) },
                onFeather = { vm.updateAiBgRemoveParams(featherPx = it) },
                onInvert = { vm.updateAiBgRemoveParams(invert = it) },
                onRefineEdgeHandoff = {
                    if (aiState.isPreviewReady && !aiState.isInferring) {
                        vm.commitAiBgRemoveSession(onCommitted = {
                            sessionClosed = true
                            onOpenSelectAndMask()
                        })
                    }
                }
            )
        }
    }
}

@Composable
private fun AiBgInferringRow(onCancel: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        CircularProgressIndicator(
            modifier = Modifier.size(24.dp),
            strokeWidth = 2.5.dp,
            color = StudioDesignTokens.Accent
        )
        Text(
            text = "AI özneyi algılıyor…",
            color = Color.White,
            fontSize = 13.sp,
            fontWeight = FontWeight.Medium,
            modifier = Modifier.weight(1f)
        )
        OutlinedButton(
            onClick = onCancel,
            modifier = Modifier.heightIn(min = 44.dp)
        ) {
            Text("İptal", fontSize = 12.sp)
        }
    }
}

@Composable
private fun AiBgErrorRow(
    message: String,
    onRetry: () -> Unit,
    onCancel: () -> Unit
) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(text = message, color = Color(0xFFFF8A8A), fontSize = 12.sp)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = onRetry, modifier = Modifier.heightIn(min = 44.dp)) {
                Text("Tekrar Dene", fontSize = 12.sp)
            }
            OutlinedButton(onClick = onCancel, modifier = Modifier.heightIn(min = 44.dp)) {
                Text("İptal", fontSize = 12.sp)
            }
        }
    }
}

@Composable
private fun AiBgControlsSection(
    aiState: AiBgRemoveUiState,
    onMode: (String) -> Unit,
    onSampleAllLayers: (Boolean) -> Unit,
    onRefine: (Boolean) -> Unit,
    onContrast: (Float) -> Unit,
    onEdgeShift: (Float) -> Unit,
    onFeather: (Float) -> Unit,
    onInvert: (Boolean) -> Unit,
    onRefineEdgeHandoff: () -> Unit
) {
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        listOf(
            "mask" to "Katman Maskesi",
            "selection" to "Özne Seç",
            "cutout_layer" to "Yeni Katman"
        ).forEach { (key, lbl) ->
            ProPill(
                selected = aiState.mode == key,
                onClick = { onMode(key) },
                label = { Text(lbl, fontSize = 11.sp) }
            )
        }
    }
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        ProPill(
            selected = aiState.sampleAllLayers,
            onClick = { onSampleAllLayers(!aiState.sampleAllLayers) },
            label = {
                Text(
                    if (aiState.sampleAllLayers) "Tüm Katmanlar ✓" else "Tüm Katmanlar",
                    fontSize = 11.sp
                )
            }
        )
        ProPill(
            selected = aiState.refineEdges,
            onClick = { onRefine(!aiState.refineEdges) },
            label = {
                Text(
                    if (aiState.refineEdges) "Kenar İyileştirme: AÇIK" else "Kenar İyileştirme: Kapalı",
                    fontSize = 11.sp
                )
            }
        )
        ProPill(
            selected = aiState.invert,
            onClick = { onInvert(!aiState.invert) },
            label = { Text(if (aiState.invert) "Ters Çevir ✓" else "Ters Çevir", fontSize = 11.sp) }
        )
        ProPill(
            selected = false,
            onClick = onRefineEdgeHandoff,
            label = { Text("Kenar İncelt", fontSize = 11.sp) }
        )
    }
    CompactSliderRow(
        label = "Maske Keskinliği",
        valueText = "${(aiState.contrast * 100f).roundToInt()}%",
        value = aiState.contrast,
        range = 0f..2f,
        defaultValue = 1.0f,
        onChange = onContrast
    )
    CompactSliderRow(
        label = "Kenar Daralt/Genişlet",
        valueText = "${aiState.edgeShiftPx.roundToInt()}px",
        value = aiState.edgeShiftPx,
        range = -12f..12f,
        defaultValue = 0f,
        onChange = onEdgeShift
    )
    CompactSliderRow(
        label = "Kenar Yumuşatma",
        valueText = "${aiState.featherPx.roundToInt()}px",
        value = aiState.featherPx,
        range = 0f..20f,
        defaultValue = 0f,
        onChange = onFeather
    )
}
