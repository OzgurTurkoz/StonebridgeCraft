package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyFilterPro
import com.kastamonushop.app.viewmodel.clearSmartFilters
import com.kastamonushop.app.viewmodel.deleteSmartFilter
import com.kastamonushop.app.viewmodel.moveSmartFilter
import com.kastamonushop.app.viewmodel.newSmartObjectViaCopy
import com.kastamonushop.app.viewmodel.refreshActiveSmartFilters
import com.kastamonushop.app.viewmodel.setSmartFilterVisible
import com.kastamonushop.app.viewmodel.updateProxyFilterPro
import java.util.Locale
import kotlin.math.roundToInt

/**
 * Isolated host for Parça 7 panels so StudioBottomPanelHost stays well below JVM 64KB bytecode limit.
 */
@Composable
internal fun RenderArtGalleryPanelHost(
    panel: BottomPanel,
    vm: EditorViewModel,
    s: StudioSessionState
) {
    when (panel) {
        BottomPanel.RENDER_STUDIO_PRO_EDIT -> RenderLightingProPanel(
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
// 1. RENDER & 3D LIGHTING PRO PANEL (7 PROCEDURAL & LIGHTING ENGINES)
// =========================================================================
private data class RenderProSpec(val cmdId: String, val labelTr: String)

private val RENDER_PRO_SPECS = listOf(
    RenderProSpec("filter.render.lightingEffects", "3D Işıklandırma"),
    RenderProSpec("filter.render.relight", "Yeniden Işıklandır"),
    RenderProSpec("filter.render.fibers", "Lifler"),
    RenderProSpec("filter.render.differenceClouds", "Fark Bulutları"),
    RenderProSpec("filter.render.tree", "Ağaç Üret"),
    RenderProSpec("filter.render.pictureFrame", "Resim Çerçevesi"),
    RenderProSpec("filter.render.flame", "Alev")
)

private val PICTURE_FRAMES = listOf(
    "vineWithFlowers" to "Çiçekli Sarmaşık",
    "vineWithLeaves" to "Yapraklı Sarmaşık",
    "ivy" to "Sarmaşık",
    "roses" to "Güller",
    "daisies" to "Papatyalar",
    "bamboo" to "Bambu",
    "waves" to "Dalgalar",
    "zigzag" to "Zikzak",
    "rope" to "Halat"
)

internal fun buildRenderProJson(s: StudioSessionState): String {
    val loc = Locale.US
    return when (s.renderProCmd) {
        "filter.render.tree" -> String.format(
            loc,
            """{"baseTreeType":%d,"leavesAmount":%d,"branchesHeight":%d,"newLayer":true,"offsetXNorm":%.4f,"offsetYNorm":%.4f,"renderScale":%.3f}""",
            s.renderProP1.roundToInt().coerceIn(1, 34),
            s.renderProP2.roundToInt().coerceIn(0, 100),
            s.renderProP3.roundToInt().coerceIn(50, 200),
            s.renderOffsetXNorm.coerceIn(-0.9f, 0.9f),
            s.renderOffsetYNorm.coerceIn(-0.9f, 0.9f),
            s.renderScale.coerceIn(0.25f, 2.5f)
        )
        "filter.render.pictureFrame" -> String.format(
            loc,
            """{"frame":"%s","newLayer":true,"offsetXNorm":%.4f,"offsetYNorm":%.4f,"renderScale":%.3f}""",
            s.renderProMode.ifBlank { "vineWithFlowers" },
            s.renderOffsetXNorm.coerceIn(-0.9f, 0.9f),
            s.renderOffsetYNorm.coerceIn(-0.9f, 0.9f),
            s.renderScale.coerceIn(0.25f, 2.5f)
        )
        "filter.render.fibers" -> String.format(
            loc,
            """{"variance":%d,"strength":%d}""",
            s.renderProP1.roundToInt().coerceIn(1, 64),
            s.renderProP2.roundToInt().coerceIn(1, 64)
        )
        "filter.render.lightingEffects" -> String.format(
            loc,
            """{"lightType":"%s","intensity":%d,"angle":%d,"elevation":%d,"cone":%d,"hotspot":%d,"gloss":%d,"metallic":%d,"exposure":%d,"ambience":%d,"texture":"%s","height":%d,"whiteIsHigh":%s}""",
            if (s.lightFxType in listOf("spot", "point", "infinite")) s.lightFxType else "spot",
            s.lightFxIntensity.roundToInt().coerceIn(-100, 100),
            s.lightFxAngle.roundToInt().coerceIn(-180, 180),
            s.lightFxElevation.roundToInt().coerceIn(0, 90),
            s.lightFxCone.roundToInt().coerceIn(1, 89),
            s.lightFxHotspot.roundToInt().coerceIn(0, 100),
            s.lightFxGloss.roundToInt().coerceIn(-100, 100),
            s.lightFxMetallic.roundToInt().coerceIn(-100, 100),
            s.lightFxExposure.roundToInt().coerceIn(-100, 100),
            s.lightFxAmbience.roundToInt().coerceIn(-100, 100),
            if (s.lightFxTexture in listOf("none", "red", "green", "blue", "alpha", "luminance")) s.lightFxTexture else "none",
            s.lightFxHeight.roundToInt().coerceIn(0, 100),
            if (s.lightFxWhiteHigh) "true" else "false"
        )
        "filter.render.relight" -> String.format(
            loc,
            """{"angle":%d,"elevation":%d,"intensity":%d,"ambient":%d,"warmth":%d,"softness":%d}""",
            s.relightAngle.roundToInt().coerceIn(-180, 180),
            s.relightElevation.roundToInt().coerceIn(0, 90),
            s.relightIntensity.roundToInt().coerceIn(0, 100),
            s.relightAmbient.roundToInt().coerceIn(0, 100),
            s.relightWarmth.roundToInt().coerceIn(-100, 100),
            s.relightSoftness.roundToInt().coerceIn(1, 100)
        )
        "filter.render.flame" -> {
            val useCol = s.flameColorHex.isNotBlank()
            val colPart = if (useCol) String.format(loc, ""","useCustomColor":true,"color":"%s" """, s.flameColorHex).trimEnd() else ""
            String.format(
                loc,
                """{"flameType":"%s","flameStyle":"%s","length":%d,"width":%d,"turbulent":%d,"opacity":%d,"newLayer":%s,"offsetXNorm":%.4f,"offsetYNorm":%.4f,"renderScale":%.3f%s}""",
                s.flameType.ifBlank { "candleLight" },
                s.flameStyle.ifBlank { "normal" },
                s.flameLength.roundToInt().coerceIn(20, 800),
                s.flameWidth.roundToInt().coerceIn(10, 300),
                s.flameTurbulent.roundToInt().coerceIn(0, 100),
                s.flameOpacity.roundToInt().coerceIn(10, 100),
                if (s.flameNewLayer) "true" else "false",
                s.renderOffsetXNorm.coerceIn(-0.9f, 0.9f),
                s.renderOffsetYNorm.coerceIn(-0.9f, 0.9f),
                s.renderScale.coerceIn(0.25f, 2.5f),
                colPart
            )
        }
        else -> "{}"
    }
}

@Composable
private fun RenderLightingProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    DisposableEffect(Unit) {
        onDispose {
            s.renderOffsetXNorm = 0f; s.renderOffsetYNorm = 0f; s.renderScale = 1f
            vm.endProxyPreview()
        }
    }

    val curSpec = RENDER_PRO_SPECS.find { it.cmdId == s.renderProCmd } ?: RENDER_PRO_SPECS.first()
    val triggerPreview: () -> Unit = {
        vm.updateProxyFilterPro(s.renderProCmd, buildRenderProJson(s))
    }

    LaunchedEffect(Unit) { triggerPreview() }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Işık & Render Pro",
            subtitle = curSpec.labelTr,
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                val createsNewLayer = s.renderProCmd == "filter.render.tree" ||
                    s.renderProCmd == "filter.render.pictureFrame" ||
                    (s.renderProCmd == "filter.render.flame" && s.flameNewLayer)
                vm.applyFilterPro(
                    cmdId = s.renderProCmd,
                    paramsJson = buildRenderProJson(s),
                    labelTr = curSpec.labelTr,
                    onSuccess = {
                        s.renderOffsetXNorm = 0f; s.renderOffsetYNorm = 0f; s.renderScale = 1f
                        if (createsNewLayer) {
                            vm.showStatus("Yeni katmana eklendi — Dönüştür ile konumlandırabilirsin", 3200L)
                        }
                        onCommitted()
                    }
                )
            }
        )

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(max = 260.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            RENDER_PRO_SPECS.forEach { spec ->
                FilterPreviewThumbCard(
                    vm = vm,
                    cmdId = spec.cmdId,
                    label = spec.labelTr,
                    selected = s.renderProCmd == spec.cmdId,
                    onClick = {
                        s.renderProCmd = spec.cmdId
                        s.renderOffsetXNorm = 0f; s.renderOffsetYNorm = 0f; s.renderScale = 1f
                        when (spec.cmdId) {
                            "filter.render.lightingEffects" -> {
                                s.lightFxType = "spot"; s.lightFxIntensity = 75f
                                s.lightFxAngle = 135f; s.lightFxElevation = 45f
                                s.lightFxCone = 45f; s.lightFxHotspot = 50f
                                s.lightFxGloss = 0f; s.lightFxMetallic = 0f
                                s.lightFxExposure = 0f; s.lightFxAmbience = 8f
                                s.lightFxTexture = "none"; s.lightFxHeight = 50f; s.lightFxWhiteHigh = true
                            }
                            "filter.render.relight" -> {
                                s.relightAngle = 45f; s.relightElevation = 40f
                                s.relightIntensity = 40f; s.relightAmbient = 55f
                                s.relightWarmth = 0f; s.relightSoftness = 25f
                            }
                            "filter.render.tree" -> { s.renderProP1 = 1f; s.renderProP2 = 55f; s.renderProP3 = 100f }
                            "filter.render.fibers" -> { s.renderProP1 = 16f; s.renderProP2 = 4f }
                            "filter.render.pictureFrame" -> { s.renderProMode = "vineWithFlowers" }
                            "filter.render.flame" -> {
                                s.flameType = "candleLight"; s.flameStyle = "normal"
                                s.flameLength = 320f; s.flameWidth = 90f
                                s.flameTurbulent = 25f; s.flameOpacity = 80f
                                s.flameColorHex = ""; s.flameNewLayer = true
                            }
                        }
                        triggerPreview()
                    }
                )
            }
        }

        when (s.renderProCmd) {
            "filter.render.lightingEffects" -> {
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    listOf("spot" to "Spot Işık", "point" to "Nokta Işık", "infinite" to "Sonsuz Işık").forEach { (id, lbl) ->
                        ProPill(
                            selected = s.lightFxType == id,
                            onClick = { s.lightFxType = id; triggerPreview() },
                            label = { Text(lbl, fontSize = 10.sp) }
                        )
                    }
                }
                CompactSliderRow("Işık Gücü", "${s.lightFxIntensity.roundToInt()}", s.lightFxIntensity, range = -100f..100f, defaultValue = 75f, onChange = { s.lightFxIntensity = it; triggerPreview() })
                CompactSliderRow("Işık Açısı", "${s.lightFxAngle.roundToInt()}°", s.lightFxAngle, range = -180f..180f, defaultValue = 135f, onChange = { s.lightFxAngle = it; triggerPreview() })
                CompactSliderRow("Yükseklik", "${s.lightFxElevation.roundToInt()}°", s.lightFxElevation, range = 0f..90f, defaultValue = 45f, onChange = { s.lightFxElevation = it; triggerPreview() })
                if (s.lightFxType == "spot") {
                    CompactSliderRow("Koni Açısı", "${s.lightFxCone.roundToInt()}°", s.lightFxCone, range = 1f..89f, defaultValue = 45f, onChange = { s.lightFxCone = it; triggerPreview() })
                    CompactSliderRow("Odak Noktası", "%${s.lightFxHotspot.roundToInt()}", s.lightFxHotspot, range = 0f..100f, defaultValue = 50f, onChange = { s.lightFxHotspot = it; triggerPreview() })
                }
                CompactSliderRow("Parlaklık", "${s.lightFxGloss.roundToInt()}", s.lightFxGloss, range = -100f..100f, defaultValue = 0f, onChange = { s.lightFxGloss = it; triggerPreview() })
                CompactSliderRow("Metalik", "${s.lightFxMetallic.roundToInt()}", s.lightFxMetallic, range = -100f..100f, defaultValue = 0f, onChange = { s.lightFxMetallic = it; triggerPreview() })
                CompactSliderRow("Pozlama", "${s.lightFxExposure.roundToInt()}", s.lightFxExposure, range = -100f..100f, defaultValue = 0f, onChange = { s.lightFxExposure = it; triggerPreview() })
                CompactSliderRow("Ortam Işığı", "${s.lightFxAmbience.roundToInt()}", s.lightFxAmbience, range = -100f..100f, defaultValue = 8f, onChange = { s.lightFxAmbience = it; triggerPreview() })
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    listOf(
                        "none" to "Doku Yok",
                        "luminance" to "Parlaklık",
                        "red" to "Kırmızı",
                        "green" to "Yeşil",
                        "blue" to "Mavi",
                        "alpha" to "Alfa"
                    ).forEach { (id, lbl) ->
                        ProPill(
                            selected = s.lightFxTexture == id,
                            onClick = { s.lightFxTexture = id; triggerPreview() },
                            label = { Text(lbl, fontSize = 10.sp) }
                        )
                    }
                }
                if (s.lightFxTexture != "none") {
                    CompactSliderRow("Kabartma Yüksekliği", "%${s.lightFxHeight.roundToInt()}", s.lightFxHeight, range = 0f..100f, defaultValue = 50f, onChange = { s.lightFxHeight = it; triggerPreview() })
                    ProPill(
                        selected = s.lightFxWhiteHigh,
                        onClick = { s.lightFxWhiteHigh = !s.lightFxWhiteHigh; triggerPreview() },
                        label = { Text(if (s.lightFxWhiteHigh) "Beyaz Yüksek ✓" else "Siyah Yüksek", fontSize = 10.sp) }
                    )
                }
            }
            "filter.render.relight" -> {
                CompactSliderRow("Işık Açısı", "${s.relightAngle.roundToInt()}°", s.relightAngle, range = -180f..180f, defaultValue = 45f, onChange = { s.relightAngle = it; triggerPreview() })
                CompactSliderRow("Yükseklik", "${s.relightElevation.roundToInt()}°", s.relightElevation, range = 0f..90f, defaultValue = 40f, onChange = { s.relightElevation = it; triggerPreview() })
                CompactSliderRow("Yoğunluk", "%${s.relightIntensity.roundToInt()}", s.relightIntensity, range = 0f..100f, defaultValue = 40f, onChange = { s.relightIntensity = it; triggerPreview() })
                CompactSliderRow("Ortam Işığı", "%${s.relightAmbient.roundToInt()}", s.relightAmbient, range = 0f..100f, defaultValue = 55f, onChange = { s.relightAmbient = it; triggerPreview() })
                CompactSliderRow("Sıcaklık", "${s.relightWarmth.roundToInt()}", s.relightWarmth, range = -100f..100f, defaultValue = 0f, onChange = { s.relightWarmth = it; triggerPreview() })
                CompactSliderRow("Yumuşaklık", "%${s.relightSoftness.roundToInt()}", s.relightSoftness, range = 1f..100f, defaultValue = 25f, onChange = { s.relightSoftness = it; triggerPreview() })
            }
            "filter.render.tree" -> {
                CompactSliderRow("Ağaç Türü", "#${s.renderProP1.roundToInt()}", s.renderProP1, range = 1f..34f, defaultValue = 1f, onChange = { s.renderProP1 = it; triggerPreview() })
                CompactSliderRow("Yaprak Yoğunluğu", "%${s.renderProP2.roundToInt()}", s.renderProP2, range = 0f..100f, defaultValue = 55f, onChange = { s.renderProP2 = it; triggerPreview() })
                CompactSliderRow("Dal Yüksekliği", "%${s.renderProP3.roundToInt()}", s.renderProP3, range = 50f..200f, defaultValue = 100f, onChange = { s.renderProP3 = it; triggerPreview() })
            }
            "filter.render.pictureFrame" -> {
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    PICTURE_FRAMES.forEach { (id, lbl) ->
                        ProPill(
                            selected = s.renderProMode == id,
                            onClick = { s.renderProMode = id; triggerPreview() },
                            label = { Text(lbl, fontSize = 10.sp) }
                        )
                    }
                }
            }
            "filter.render.flame" -> {
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    listOf(
                        "candleLight" to "Mum Alevi",
                        "oneFlameAlongPath" to "Tek Alev",
                        "multipleFlamesAlongPath" to "Çoklu Alev",
                        "multipleFlamesVariousLength" to "Değişken Boy",
                        "multipleFlamesOneDirection" to "Tek Yön"
                    ).forEach { (ftId, ftLbl) ->
                        ProPill(
                            selected = s.flameType == ftId,
                            onClick = { s.flameType = ftId; triggerPreview() },
                            label = { Text(ftLbl, fontSize = 10.sp) }
                        )
                    }
                }
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    listOf("normal" to "Normal", "violent" to "Şiddetli", "flat" to "Düz").forEach { (stId, stLbl) ->
                        ProPill(
                            selected = s.flameStyle == stId,
                            onClick = { s.flameStyle = stId; triggerPreview() },
                            label = { Text(stLbl, fontSize = 10.sp) }
                        )
                    }
                    ProPill(
                        selected = s.flameNewLayer,
                        onClick = { s.flameNewLayer = !s.flameNewLayer; triggerPreview() },
                        label = { Text(if (s.flameNewLayer) "Yeni Katman ✓" else "Aktif Katman", fontSize = 10.sp) }
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    listOf(
                        "" to "Doğal Ateş",
                        "#38BDF8" to "Mavi Plazma",
                        "#22C55E" to "Zümrüt",
                        "#A855F7" to "Mor Büyü",
                        "#EF4444" to "Kızıl"
                    ).forEach { (hex, cLbl) ->
                        ProPill(
                            selected = s.flameColorHex == hex,
                            onClick = { s.flameColorHex = hex; triggerPreview() },
                            label = { Text(cLbl, fontSize = 10.sp) }
                        )
                    }
                }
                CompactSliderRow("Uzunluk", "${s.flameLength.roundToInt()}px", s.flameLength, range = 20f..800f, defaultValue = 320f, onChange = { s.flameLength = it; triggerPreview() })
                CompactSliderRow("Genişlik", "${s.flameWidth.roundToInt()}px", s.flameWidth, range = 10f..300f, defaultValue = 90f, onChange = { s.flameWidth = it; triggerPreview() })
                CompactSliderRow("Türbülans", "%${s.flameTurbulent.roundToInt()}", s.flameTurbulent, range = 0f..100f, defaultValue = 25f, onChange = { s.flameTurbulent = it; triggerPreview() })
                CompactSliderRow("Opaklık", "%${s.flameOpacity.roundToInt()}", s.flameOpacity, range = 10f..100f, defaultValue = 80f, onChange = { s.flameOpacity = it; triggerPreview() })
            }
            "filter.render.fibers" -> {
                CompactSliderRow("Varyans", "${s.renderProP1.roundToInt()}", s.renderProP1, range = 1f..64f, defaultValue = 16f, onChange = { s.renderProP1 = it; triggerPreview() })
                CompactSliderRow("Güç", "${s.renderProP2.roundToInt()}", s.renderProP2, range = 1f..64f, defaultValue = 4f, onChange = { s.renderProP2 = it; triggerPreview() })
            }
            else -> {
                Text("Canlı önizleme aktif — uygulamak için Uygula'ya dokun.", color = Color(0xFF9AA4BD), fontSize = 11.sp)
            }
        }
        }
    }
}

// =========================================================================
// 3. SMART OBJECT & SMART FILTERS PRO STRIP (INSIDE LAYERS DRAWER)
// =========================================================================
@Composable
internal fun SmartObjectProStrip(
    vm: EditorViewModel,
    state: EditorUiState,
    onPickReplaceContent: () -> Unit
) {
    val activeLayer = state.layers.find { it.isActive } ?: return
    if (!activeLayer.isSmartObject) return

    LaunchedEffect(activeLayer.id, state.docInfo) {
        vm.refreshActiveSmartFilters()
    }

    val smartFilters = state.activeSmartFilters
    var editingSmartFilter by remember { mutableStateOf<uniffi.kastamonushop_ffi.SmartFilterItem?>(null) }

    editingSmartFilter?.let { item ->
        SmartFilterEditDialog(
            item = item,
            vm = vm,
            onDismiss = { editingSmartFilter = null }
        )
    }

    Surface(
        shape = RoundedCornerShape(12.dp),
        color = StudioDesignTokens.Surface2,
        border = BorderStroke(1.dp, Color(0x444F9CFF)),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(
            modifier = Modifier.padding(10.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Icon(Icons.Default.AutoAwesomeMosaic, contentDescription = null, tint = Color(0xFF4F9CFF), modifier = Modifier.size(16.dp))
                Text("Akıllı Nesne & Filtreler (${smartFilters.size})", color = Color.White, fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
            }

            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                ProPill(selected = false, onClick = onPickReplaceContent, label = { Text("İçeriği Değiştir", fontSize = 10.sp) })
                ProPill(selected = false, onClick = { vm.newSmartObjectViaCopy() }, label = { Text("Bağımsız Kopya", fontSize = 10.sp) })
                if (smartFilters.isNotEmpty()) {
                    ProPill(selected = false, onClick = { vm.clearSmartFilters() }, label = { Text("Filtreleri Temizle", fontSize = 10.sp, color = Color(0xFFFF8A8A)) })
                }
            }

            if (smartFilters.isEmpty()) {
                Text(
                    "Bu Akıllı Nesne'ye uygulanan tüm filtreler burada tahribatsız listelenir.",
                    color = Color(0xFF8B95B0),
                    fontSize = 10.sp
                )
            } else {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    smartFilters.forEach { sf ->
                        val idxInt = sf.index.toInt()
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(8.dp))
                                .background(StudioDesignTokens.Surface3)
                                .padding(horizontal = 8.dp, vertical = 5.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            IconButton(
                                onClick = { vm.setSmartFilterVisible(sf.index, !sf.visible) },
                                modifier = Modifier.size(44.dp)
                            ) {
                                Icon(
                                    imageVector = if (sf.visible) Icons.Default.Visibility else Icons.Default.VisibilityOff,
                                    contentDescription = "Görünürlük",
                                    tint = if (sf.visible) Color(0xFF4F9CFF) else Color(0xFF6B7280),
                                    modifier = Modifier.size(14.dp)
                                )
                            }
                            Text(
                                text = sf.command.substringAfterLast('.'),
                                color = if (sf.visible) Color.White else Color(0xFF7D869C),
                                fontSize = 11.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f)
                            )
                            IconButton(
                                onClick = { editingSmartFilter = sf },
                                modifier = Modifier.size(44.dp)
                            ) {
                                Icon(Icons.Default.Tune, contentDescription = "Karışım / Düzenle", tint = Color(0xFF93C5FD), modifier = Modifier.size(14.dp))
                            }
                            if (idxInt > 0) {
                                IconButton(
                                    onClick = { vm.moveSmartFilter(sf.index, (idxInt - 1).toUInt()) },
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(Icons.Default.KeyboardArrowUp, contentDescription = "Yukarı", tint = Color(0xFFB4BCD0), modifier = Modifier.size(14.dp))
                                }
                            }
                            IconButton(
                                onClick = { vm.deleteSmartFilter(sf.index) },
                                modifier = Modifier.size(44.dp)
                            ) {
                                Icon(Icons.Default.Delete, contentDescription = "Sil", tint = Color(0xFFFF8A8A), modifier = Modifier.size(14.dp))
                            }
                        }
                    }
                }
            }
        }
    }
}
