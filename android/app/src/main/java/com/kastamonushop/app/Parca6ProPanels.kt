package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyVectorMaskShapePro
import com.kastamonushop.app.viewmodel.combineShapeLayersPro
import com.kastamonushop.app.viewmodel.convertActiveLayerToFrame
import com.kastamonushop.app.viewmodel.createAdjustmentLayerPro
import com.kastamonushop.app.viewmodel.createFrameLayerPro
import com.kastamonushop.app.viewmodel.deleteVectorMaskPro
import com.kastamonushop.app.viewmodel.fitActiveFrameContent
import com.kastamonushop.app.viewmodel.rasterizeVectorMaskPro
import com.kastamonushop.app.viewmodel.updateProxyAdjustmentLayerPro
import com.kastamonushop.app.viewmodel.updateProxyFrameLayerPro
import com.kastamonushop.app.viewmodel.updateProxyVectorMaskShapePro
import java.util.Locale
import kotlin.math.roundToInt

/**
 * Isolated host for Parça 6 panels so StudioBottomPanelHost stays well below JVM 64KB bytecode limit.
 */
@Composable
internal fun Parca6ExtendedPanelHost(
    panel: BottomPanel,
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onPickFrameImage: () -> Unit = {}
) {
    when (panel) {
        BottomPanel.SHAPE_BOOLEAN_EDIT -> ShapeBooleanProPanel(
            vm = vm,
            state = state,
            onClose = {
                s.requestCloseActivePanelAction?.invoke() ?: run {
                    s.singleFingerPanMode = false
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            },
            onCommitted = {
                s.singleFingerPanMode = false
                s.activePanel = BottomPanel.DOCK
                s.activeWorkspaceV2 = null
            }
        )
        BottomPanel.ADJ_LAYER_PRO_EDIT -> AdjustmentLayerProPanel(
            vm = vm,
            s = s,
            onClose = {
                s.requestCloseActivePanelAction?.invoke() ?: run {
                    vm.endProxyPreview()
                    s.singleFingerPanMode = false
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            },
            onCommitted = {
                s.singleFingerPanMode = false
                s.activePanel = BottomPanel.DOCK
                s.activeWorkspaceV2 = null
            }
        )
        BottomPanel.FRAME_PRO_EDIT -> FrameToolProPanel(
            vm = vm,
            state = state,
            s = s,
            onClose = {
                s.requestCloseActivePanelAction?.invoke() ?: run {
                    vm.endProxyPreview()
                    s.singleFingerPanMode = false
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            },
            onCommitted = {
                s.singleFingerPanMode = false
                s.activePanel = BottomPanel.DOCK
                s.activeWorkspaceV2 = null
            }
        )
        BottomPanel.VECTOR_MASK_PRO_EDIT -> VectorMaskProPanel(
            vm = vm,
            s = s,
            onClose = {
                s.requestCloseActivePanelAction?.invoke() ?: run {
                    vm.endProxyPreview()
                    s.singleFingerPanMode = false
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                }
            },
            onCommitted = {
                s.singleFingerPanMode = false
                s.activePanel = BottomPanel.DOCK
                s.activeWorkspaceV2 = null
            }
        )
        else -> Unit
    }
}

// =========================================================================
// 1. SHAPE BOOLEAN PRO PANEL (UNITE / SUBTRACT / INTERSECT / EXCLUDE)
// =========================================================================
@Composable
internal fun ShapeBooleanProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    val shapeLayers = remember(state.layers) {
        state.layers.filter { !it.isBackground && !it.isGroup && !it.isText }
    }
    var selectedIds by remember(shapeLayers) {
        mutableStateOf(shapeLayers.take(2).map { it.id.toLong() }.toSet())
    }
    var selectedOp by remember { mutableStateOf("unite") }
    val ops = listOf(
        "unite" to "Birleştir",
        "subtract" to "Önü Çıkar",
        "intersect" to "Kesiştir",
        "exclude" to "Hariç Tut",
        "merge" to "Bileşen Birleştir"
    )

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Şekil Birleştir (Boolean)",
            subtitle = if (shapeLayers.size >= 2) "${selectedIds.size} şekil katmanı seçili" else "En az 2 Vektör Şekil katmanı gerekir",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.combineShapeLayersPro(
                    op = selectedOp,
                    layerIds = selectedIds.map { it.toULong() },
                    onSuccess = onCommitted
                )
            }
        )

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ops.forEach { (id, lbl) ->
                ProPill(
                    selected = selectedOp == id,
                    onClick = { selectedOp = id },
                    label = { Text(lbl, fontSize = 11.sp) }
                )
            }
        }

        if (shapeLayers.isEmpty()) {
            Surface(
                shape = RoundedCornerShape(10.dp),
                color = Color(0xFF1F2433),
                border = BorderStroke(1.dp, Color(0x33F59E0B)),
                modifier = Modifier.fillMaxWidth()
            ) {
                Text(
                    "Belgede henüz Vektör Şekil katmanı yok. Stüdyo › Vektör Şekil ile 2 şekil ekledikten sonra burada Birleştir / Çıkar / Kesiştir yapabilirsin.",
                    color = Color(0xFFFDE68A),
                    fontSize = 11.sp,
                    modifier = Modifier.padding(10.dp)
                )
            }
        } else {
            Text("Birleştirilecek Şekiller (dokunup seç):", color = Color(0xFFB4BCD0), fontSize = 11.sp)
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                shapeLayers.forEach { layer ->
                    val lid = layer.id.toLong()
                    val isSel = lid in selectedIds
                    ProPill(
                        selected = isSel,
                        onClick = {
                            selectedIds = if (isSel) selectedIds - lid else selectedIds + lid
                        },
                        label = { Text(layer.name, fontSize = 11.sp) }
                    )
                }
            }
        }
    }
}

// =========================================================================
// 2. NON-DESTRUCTIVE ADJUSTMENT LAYER PRO PANEL (LIVE 512PX PROXY)
// =========================================================================
private data class AdjLayerSpec(
    val kind: String,
    val labelTr: String,
    val d1: Float = 0f,
    val d2: Float = 0f,
    val d3: Float = 0f
)

private val ADJ_LAYER_SPECS = listOf(
    AdjLayerSpec("brightnessContrast", "Parlaklık/Kontrast", 15f, 15f),
    AdjLayerSpec("exposure", "Pozlama", 0.4f, 0f, 1.0f),
    AdjLayerSpec("vibrance", "Canlılık", 30f, 10f),
    AdjLayerSpec("hueSaturation", "Ton/Doygunluk", 0f, 25f, 0f),
    AdjLayerSpec("colorBalance", "Renk Dengesi", 15f, 0f, -10f),
    AdjLayerSpec("blackWhite", "Siyah-Beyaz", 40f, 60f, 20f),
    AdjLayerSpec("photoFilter", "Fotoğraf Filtresi", 35f),
    AdjLayerSpec("invert", "Ters Çevir"),
    AdjLayerSpec("posterize", "Posterize", 6f),
    AdjLayerSpec("threshold", "Eşik", 128f)
)

private fun buildAdjLayerProJson(s: StudioSessionState): String {
    val loc = Locale.US
    return when (s.adjLayerKind) {
        "brightnessContrast" -> String.format(loc, """{"brightness":%.1f,"contrast":%.1f}""", s.adjLayerP1, s.adjLayerP2)
        "exposure" -> String.format(loc, """{"exposure":%.2f,"offset":%.3f,"gamma":%.2f}""", s.adjLayerP1, s.adjLayerP2, s.adjLayerP3.coerceIn(0.2f, 3.0f))
        "vibrance" -> String.format(loc, """{"vibrance":%.1f,"saturation":%.1f}""", s.adjLayerP1, s.adjLayerP2)
        "hueSaturation" -> String.format(loc, """{"hue":%.1f,"saturation":%.1f,"lightness":%.1f}""", s.adjLayerP1, s.adjLayerP2, s.adjLayerP3)
        "colorBalance" -> String.format(loc, """{"midtones":[%.1f,%.1f,%.1f]}""", s.adjLayerP1, s.adjLayerP2, s.adjLayerP3)
        "blackWhite" -> String.format(loc, """{"reds":%.1f,"yellows":%.1f,"blues":%.1f}""", s.adjLayerP1, s.adjLayerP2, s.adjLayerP3)
        "photoFilter" -> String.format(loc, """{"color":"%s","density":%.1f,"preserveLuminosity":true}""", s.adjLayerColorHex, s.adjLayerP1.coerceIn(1f, 100f))
        "posterize" -> String.format(loc, """{"levels":%d}""", s.adjLayerP1.roundToInt().coerceIn(2, 64))
        "threshold" -> String.format(loc, """{"level":%d}""", s.adjLayerP1.roundToInt().coerceIn(1, 255))
        else -> "{}"
    }
}

@Composable
internal fun AdjustmentLayerProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    DisposableEffect(Unit) { onDispose { vm.endProxyPreview() } }

    val curSpec = ADJ_LAYER_SPECS.find { it.kind == s.adjLayerKind } ?: ADJ_LAYER_SPECS.first()
    val triggerPreview: () -> Unit = {
        vm.updateProxyAdjustmentLayerPro(s.adjLayerKind, buildAdjLayerProJson(s))
    }

    LaunchedEffect(Unit) { triggerPreview() }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Ayar Katmanı Ekle",
            subtitle = "Tahribatsız: ${curSpec.labelTr} (Katmanlar'dan gizlenip maskelenebilir)",
            applyLabel = "Katman Ekle",
            onClose = onClose,
            onApply = {
                vm.createAdjustmentLayerPro(
                    kind = s.adjLayerKind,
                    paramsJson = buildAdjLayerProJson(s),
                    labelTr = curSpec.labelTr,
                    onSuccess = onCommitted
                )
            }
        )

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ADJ_LAYER_SPECS.forEach { spec ->
                ProPill(
                    selected = s.adjLayerKind == spec.kind,
                    onClick = {
                        s.adjLayerKind = spec.kind
                        s.adjLayerP1 = spec.d1
                        s.adjLayerP2 = spec.d2
                        s.adjLayerP3 = spec.d3
                        triggerPreview()
                    },
                    label = { Text(spec.labelTr, fontSize = 10.sp) }
                )
            }
        }

        when (s.adjLayerKind) {
            "brightnessContrast" -> {
                CompactSliderRow("Parlaklık", "${s.adjLayerP1.roundToInt()}", s.adjLayerP1, range = -100f..100f, defaultValue = 0f, onChange = { s.adjLayerP1 = it; triggerPreview() })
                CompactSliderRow("Kontrast", "${s.adjLayerP2.roundToInt()}", s.adjLayerP2, range = -100f..100f, defaultValue = 0f, onChange = { s.adjLayerP2 = it; triggerPreview() })
            }
            "exposure" -> {
                CompactSliderRow("Pozlama", String.format(Locale.US, "%.2f", s.adjLayerP1), s.adjLayerP1, range = -3f..3f, defaultValue = 0f, onChange = { s.adjLayerP1 = it; triggerPreview() })
                CompactSliderRow("Ofset", String.format(Locale.US, "%.2f", s.adjLayerP2), s.adjLayerP2, range = -0.3f..0.3f, defaultValue = 0f, onChange = { s.adjLayerP2 = it; triggerPreview() })
                CompactSliderRow("Gama", String.format(Locale.US, "%.2f", s.adjLayerP3), s.adjLayerP3, range = 0.25f..2.5f, defaultValue = 1.0f, onChange = { s.adjLayerP3 = it; triggerPreview() })
            }
            "vibrance" -> {
                CompactSliderRow("Canlılık", "${s.adjLayerP1.roundToInt()}", s.adjLayerP1, range = -100f..100f, defaultValue = 0f, onChange = { s.adjLayerP1 = it; triggerPreview() })
                CompactSliderRow("Doygunluk", "${s.adjLayerP2.roundToInt()}", s.adjLayerP2, range = -100f..100f, defaultValue = 0f, onChange = { s.adjLayerP2 = it; triggerPreview() })
            }
            "hueSaturation" -> {
                CompactSliderRow("Ton", "${s.adjLayerP1.roundToInt()}°", s.adjLayerP1, range = -180f..180f, defaultValue = 0f, onChange = { s.adjLayerP1 = it; triggerPreview() })
                CompactSliderRow("Doygunluk", "${s.adjLayerP2.roundToInt()}", s.adjLayerP2, range = -100f..100f, defaultValue = 0f, onChange = { s.adjLayerP2 = it; triggerPreview() })
                CompactSliderRow("Açıklık", "${s.adjLayerP3.roundToInt()}", s.adjLayerP3, range = -100f..100f, defaultValue = 0f, onChange = { s.adjLayerP3 = it; triggerPreview() })
            }
            "colorBalance" -> {
                CompactSliderRow("Cyan ↔ Kırmızı", "${s.adjLayerP1.roundToInt()}", s.adjLayerP1, range = -100f..100f, defaultValue = 0f, onChange = { s.adjLayerP1 = it; triggerPreview() })
                CompactSliderRow("Macenta ↔ Yeşil", "${s.adjLayerP2.roundToInt()}", s.adjLayerP2, range = -100f..100f, defaultValue = 0f, onChange = { s.adjLayerP2 = it; triggerPreview() })
                CompactSliderRow("Sarı ↔ Mavi", "${s.adjLayerP3.roundToInt()}", s.adjLayerP3, range = -100f..100f, defaultValue = 0f, onChange = { s.adjLayerP3 = it; triggerPreview() })
            }
            "blackWhite" -> {
                CompactSliderRow("Kırmızılar", "${s.adjLayerP1.roundToInt()}", s.adjLayerP1, range = -100f..200f, defaultValue = 40f, onChange = { s.adjLayerP1 = it; triggerPreview() })
                CompactSliderRow("Sarılar", "${s.adjLayerP2.roundToInt()}", s.adjLayerP2, range = -100f..200f, defaultValue = 60f, onChange = { s.adjLayerP2 = it; triggerPreview() })
                CompactSliderRow("Maviler", "${s.adjLayerP3.roundToInt()}", s.adjLayerP3, range = -100f..200f, defaultValue = 20f, onChange = { s.adjLayerP3 = it; triggerPreview() })
            }
            "photoFilter" -> {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text("Filtre Rengi:", color = Color(0xFFB4BCD0), fontSize = 11.sp)
                    RainbowColorWheelTrigger(
                        currentHex = s.adjLayerColorHex,
                        sizeDp = 28.dp,
                        onPickHex = { s.adjLayerColorHex = it; triggerPreview() }
                    )
                    Text(s.adjLayerColorHex.uppercase(), color = Color.White, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                }
                CompactSliderRow("Yoğunluk", "%${s.adjLayerP1.roundToInt()}", s.adjLayerP1, range = 1f..100f, defaultValue = 35f, onChange = { s.adjLayerP1 = it; triggerPreview() })
            }
            "posterize" -> {
                CompactSliderRow("Seviye", "${s.adjLayerP1.roundToInt()}", s.adjLayerP1, range = 2f..32f, defaultValue = 6f, onChange = { s.adjLayerP1 = it; triggerPreview() })
            }
            "threshold" -> {
                CompactSliderRow("Eşik", "${s.adjLayerP1.roundToInt()}", s.adjLayerP1, range = 1f..255f, defaultValue = 128f, onChange = { s.adjLayerP1 = it; triggerPreview() })
            }
            else -> {
                Text("Canlı önizleme aktif — ayrı ayar katmanı olarak eklenecek.", color = Color(0xFF9AA4BD), fontSize = 11.sp)
            }
        }
    }
}

// =========================================================================
// 3. FRAME TOOL PRO PANEL (LIVE 512PX PROXY + CONVERT + FIT)
// =========================================================================
@Composable
internal fun FrameToolProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit,
    onPickFrameImage: () -> Unit = {}
) {
    DisposableEffect(Unit) { onDispose { vm.endProxyPreview() } }

    val docW = (state.docInfo?.width?.toInt() ?: 2048).coerceAtLeast(16)
    val docH = (state.docInfo?.height?.toInt() ?: 2048).coerceAtLeast(16)

    val computeRect: () -> IntArray = {
        val w = (docW * s.frameNormW).roundToInt().coerceIn(8, docW)
        val h = (docH * s.frameNormH).roundToInt().coerceIn(8, docH)
        val x = ((docW * s.frameNormCx) - w * 0.5f).roundToInt().coerceIn(0, (docW - w).coerceAtLeast(0))
        val y = ((docH * s.frameNormCy) - h * 0.5f).roundToInt().coerceIn(0, (docH - h).coerceAtLeast(0))
        intArrayOf(x, y, w, h)
    }
    val triggerPreview: () -> Unit = {
        val r = computeRect()
        vm.updateProxyFrameLayerPro(r[0], r[1], r[2], r[3], s.frameShape)
    }

    LaunchedEffect(Unit) { triggerPreview() }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Çerçeve Aracı (Frame)",
            subtitle = "Boş çerçeve ekle veya 'Fotoğraf Yerleştir' ile içine görsel koy",
            applyLabel = "Fotoğraf Yerleştir",
            onClose = onClose,
            onApply = onPickFrameImage
        )

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(selected = s.frameShape == "rectangle", onClick = { s.frameShape = "rectangle"; triggerPreview() }, label = { Text("Dikdörtgen", fontSize = 10.5.sp) })
            ProPill(selected = s.frameShape == "ellipse", onClick = { s.frameShape = "ellipse"; triggerPreview() }, label = { Text("Elips / Daire", fontSize = 10.5.sp) })
            ProPill(selected = false, onClick = { s.frameShape = "rectangle"; s.frameNormW = 0.65f; s.frameNormH = 0.65f; triggerPreview() }, label = { Text("1:1 Kare", fontSize = 10.5.sp) })
            ProPill(selected = false, onClick = { s.frameShape = "rectangle"; s.frameNormW = 0.60f; s.frameNormH = 0.75f; triggerPreview() }, label = { Text("4:5 Portre", fontSize = 10.5.sp) })
            ProPill(selected = false, onClick = { s.frameShape = "rectangle"; s.frameNormW = 0.85f; s.frameNormH = 0.48f; triggerPreview() }, label = { Text("16:9", fontSize = 10.5.sp) })
            ProPill(selected = false, onClick = {
                val r = computeRect()
                vm.createFrameLayerPro(r[0], r[1], r[2], r[3], s.frameShape, "", onSuccess = onCommitted)
            }, label = { Text("Boş Çerçeve", fontSize = 10.5.sp) })
        }

        CompactSliderRow("Genişlik", "%${(s.frameNormW * 100).roundToInt()}", s.frameNormW, range = 0.10f..1.0f, defaultValue = 0.65f, onChange = { s.frameNormW = it; triggerPreview() })
        CompactSliderRow("Yükseklik", "%${(s.frameNormH * 100).roundToInt()}", s.frameNormH, range = 0.10f..1.0f, defaultValue = 0.65f, onChange = { s.frameNormH = it; triggerPreview() })
        CompactSliderRow("Yatay Konum", "%${(s.frameNormCx * 100).roundToInt()}", s.frameNormCx, range = 0.10f..0.90f, defaultValue = 0.50f, onChange = { s.frameNormCx = it; triggerPreview() })
        CompactSliderRow("Dikey Konum", "%${(s.frameNormCy * 100).roundToInt()}", s.frameNormCy, range = 0.10f..0.90f, defaultValue = 0.50f, onChange = { s.frameNormCy = it; triggerPreview() })

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(selected = false, onClick = { vm.convertActiveLayerToFrame("", onSuccess = onCommitted) }, label = { Text("Katmanı Çerçeveye Çevir", fontSize = 10.sp) })
            ProPill(selected = false, onClick = { vm.fitActiveFrameContent("contentToFrame", onSuccess = onCommitted) }, label = { Text("İçeriği Sığdır", fontSize = 10.sp) })
            ProPill(selected = false, onClick = { vm.fitActiveFrameContent("frameToContent", onSuccess = onCommitted) }, label = { Text("Çerçeveyi Sığdır", fontSize = 10.sp) })
        }
    }
}

// =========================================================================
// 4. VECTOR MASK PRO PANEL (7 SHAPES, LIVE 512PX PROXY, INVERT, DELETE, RASTERIZE)
// =========================================================================
@Composable
internal fun VectorMaskProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    DisposableEffect(Unit) { onDispose { vm.endProxyPreview() } }

    val shapes = listOf(
        "ellipse" to "Elips",
        "roundedRect" to "Yuvarlak Kutu",
        "rect" to "Dikdörtgen",
        "star" to "Yıldız",
        "hexagon" to "Altıgen",
        "triangle" to "Üçgen",
        "diamond" to "Elmas"
    )
    val triggerPreview: () -> Unit = {
        vm.updateProxyVectorMaskShapePro(s.vmaskShape, s.vmaskCx, s.vmaskCy, s.vmaskW, s.vmaskH, s.vmaskInvert)
    }

    LaunchedEffect(Unit) { triggerPreview() }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Vektör Maske Pro",
            subtitle = "Keskin kenarlı, çözünürlükten bağımsız katman maskesi",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.applyVectorMaskShapePro(
                    shape = s.vmaskShape,
                    cxNorm = s.vmaskCx,
                    cyNorm = s.vmaskCy,
                    wNorm = s.vmaskW,
                    hNorm = s.vmaskH,
                    invert = s.vmaskInvert,
                    onSuccess = onCommitted
                )
            }
        )

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            shapes.forEach { (id, lbl) ->
                ProPill(
                    selected = s.vmaskShape == id,
                    onClick = { s.vmaskShape = id; triggerPreview() },
                    label = { Text(lbl, fontSize = 10.sp) }
                )
            }
        }

        CompactSliderRow("Genişlik", "%${(s.vmaskW * 100).roundToInt()}", s.vmaskW, range = 0.10f..1.0f, defaultValue = 0.72f, onChange = { s.vmaskW = it; triggerPreview() })
        CompactSliderRow("Yükseklik", "%${(s.vmaskH * 100).roundToInt()}", s.vmaskH, range = 0.10f..1.0f, defaultValue = 0.72f, onChange = { s.vmaskH = it; triggerPreview() })
        CompactSliderRow("Yatay Konum", "%${(s.vmaskCx * 100).roundToInt()}", s.vmaskCx, range = 0.10f..0.90f, defaultValue = 0.50f, onChange = { s.vmaskCx = it; triggerPreview() })
        CompactSliderRow("Dikey Konum", "%${(s.vmaskCy * 100).roundToInt()}", s.vmaskCy, range = 0.10f..0.90f, defaultValue = 0.50f, onChange = { s.vmaskCy = it; triggerPreview() })

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(selected = s.vmaskInvert, onClick = { s.vmaskInvert = !s.vmaskInvert; triggerPreview() }, label = { Text("Ters Çevir", fontSize = 10.sp) })
            ProPill(selected = false, onClick = { vm.rasterizeVectorMaskPro(onSuccess = onCommitted) }, label = { Text("Piksele Çevir", fontSize = 10.sp) })
            ProPill(selected = false, onClick = { vm.deleteVectorMaskPro(onSuccess = onCommitted) }, label = { Text("Maskeyi Sil", fontSize = 10.sp, color = Color(0xFFFF8A8A)) })
        }
    }
}
