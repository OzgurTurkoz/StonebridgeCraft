package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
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
import com.kastamonushop.app.viewmodel.resetProxyPreview
import com.kastamonushop.app.viewmodel.setSmartFilterVisible
import com.kastamonushop.app.viewmodel.updateProxyFilterPro
import com.kastamonushop.app.viewmodel.getArtFilterGalleryCatalog
import java.util.Locale
import kotlin.math.roundToInt

/**
 * Isolated host for Parça 7 panels so StudioBottomPanelHost stays well below JVM 64KB bytecode limit.
 */
@Composable
internal fun Parca7ExtendedPanelHost(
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
        BottomPanel.ART_GALLERY_PRO_EDIT -> ArtFilterGalleryProPanel(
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
internal fun RenderLightingProPanel(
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
// 2. 47-FILTER ART GALLERY PRO PANEL (6 CATEGORIES, LIVE 512PX PROXY)
// =========================================================================
private data class ArtGalleryItem(val cmdId: String, val labelTr: String, val tab: Int)

private val ART_GALLERY_TABS = listOf("Tümü", "Sanatsal", "Fırça Darbesi", "Distorsiyon", "Eskiz", "Stilize", "Doku")

private val ART_GALLERY_ITEMS = listOf(
    // 0: Sanatsal (15)
    ArtGalleryItem("filter.gallery.dryBrush", "Kuru Fırça", 0),
    ArtGalleryItem("filter.gallery.filmGrain", "Film Greni", 0),
    ArtGalleryItem("filter.gallery.neonGlow", "Neon Işıma", 0),
    ArtGalleryItem("filter.gallery.paintDaubs", "Boya Darbesi", 0),
    ArtGalleryItem("filter.gallery.paletteKnife", "Palet Bıçağı", 0),
    ArtGalleryItem("filter.gallery.plasticWrap", "Plastik Kaplama", 0),
    ArtGalleryItem("filter.gallery.posterEdges", "Poster Kenarları", 0),
    ArtGalleryItem("filter.gallery.coloredPencil", "Renkli Kalem", 0),
    ArtGalleryItem("filter.gallery.cutout", "Kesit (Cutout)", 0),
    ArtGalleryItem("filter.gallery.fresco", "Fresk", 0),
    ArtGalleryItem("filter.gallery.roughPastels", "Pastel", 0),
    ArtGalleryItem("filter.gallery.smudgeStick", "Leke Çubuğu", 0),
    ArtGalleryItem("filter.gallery.sponge", "Sünger", 0),
    ArtGalleryItem("filter.gallery.underpainting", "Alt Boyama", 0),
    ArtGalleryItem("filter.gallery.watercolor", "Suluboya", 0),
    // 1: Fırça Darbesi (8)
    ArtGalleryItem("filter.gallery.accentedEdges", "Vurgulu Kenar", 1),
    ArtGalleryItem("filter.gallery.angledStrokes", "Açılı Darbe", 1),
    ArtGalleryItem("filter.gallery.crosshatch", "Çapraz Tarama", 1),
    ArtGalleryItem("filter.gallery.darkStrokes", "Koyu Darbe", 1),
    ArtGalleryItem("filter.gallery.inkOutlines", "Mürekkep Kontur", 1),
    ArtGalleryItem("filter.gallery.spatter", "Sıçrama", 1),
    ArtGalleryItem("filter.gallery.sprayedStrokes", "Sprey Darbesi", 1),
    ArtGalleryItem("filter.gallery.sumiE", "Sumi-e", 1),
    // 2: Distorsiyon (3)
    ArtGalleryItem("filter.gallery.diffuseGlow", "Yumuşak Işıma", 2),
    ArtGalleryItem("filter.gallery.glass", "Cam", 2),
    ArtGalleryItem("filter.gallery.oceanRipple", "Okyanus Dalgası", 2),
    // 3: Eskiz (14)
    ArtGalleryItem("filter.gallery.charcoal", "Kömür Kalem", 3),
    ArtGalleryItem("filter.gallery.chalkCharcoal", "Tebeşir & Kömür", 3),
    ArtGalleryItem("filter.gallery.chrome", "Krom", 3),
    ArtGalleryItem("filter.gallery.basRelief", "Alçak Kabartma", 3),
    ArtGalleryItem("filter.gallery.conteCrayon", "Konté Pastel", 3),
    ArtGalleryItem("filter.gallery.graphicPen", "Grafik Kalem", 3),
    ArtGalleryItem("filter.gallery.halftonePattern", "Yarım Ton", 3),
    ArtGalleryItem("filter.gallery.notePaper", "Not Kağıdı", 3),
    ArtGalleryItem("filter.gallery.photocopy", "Fotokopi", 3),
    ArtGalleryItem("filter.gallery.plaster", "Alçı", 3),
    ArtGalleryItem("filter.gallery.reticulation", "Ağ Dokusu", 3),
    ArtGalleryItem("filter.gallery.stamp", "Damga", 3),
    ArtGalleryItem("filter.gallery.tornEdges", "Yırtık Kenar", 3),
    ArtGalleryItem("filter.gallery.waterPaper", "Islak Kağıt", 3),
    // 4: Stilize (1)
    ArtGalleryItem("filter.gallery.glowingEdges", "Parlayan Kenarlar", 4),
    // 5: Doku (6)
    ArtGalleryItem("filter.gallery.stainedGlass", "Vitray", 5),
    ArtGalleryItem("filter.gallery.mosaicTiles", "Mozaik Fayans", 5),
    ArtGalleryItem("filter.gallery.craquelure", "Çatlak Boya", 5),
    ArtGalleryItem("filter.gallery.grain", "Doku Greni", 5),
    ArtGalleryItem("filter.gallery.patchwork", "Kırkyama", 5),
    ArtGalleryItem("filter.gallery.texturizer", "Dokulandırma", 5)
)

private fun parseGallerySwatchColor(hex: String): Color =
    runCatching { Color(android.graphics.Color.parseColor(hex)) }.getOrDefault(Color.White)

@Composable
internal fun ArtFilterGalleryProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    DisposableEffect(Unit) { onDispose { vm.endProxyPreview() } }

    var catalog by remember { mutableStateOf<Map<String, ArtGalleryFilterMeta>>(emptyMap()) }

    val curItem = ART_GALLERY_ITEMS.find { it.cmdId == s.artGalleryCmd }
    val tabItems = remember(s.artGalleryTab) {
        if (s.artGalleryTab == 0) ART_GALLERY_ITEMS
        else ART_GALLERY_ITEMS.filter { it.tab == s.artGalleryTab - 1 }
    }

    fun triggerGalleryPreview(
        stack: List<ArtGalleryStackItem> = s.artGalleryStack,
        singleCmd: String = s.artGalleryCmd,
        cat: Map<String, ArtGalleryFilterMeta> = catalog,
        paramValues: Map<String, Map<String, Any>> = s.artGalleryParamValues
    ) {
        val visibleStack = stack.filter { it.visible }
        if (visibleStack.isNotEmpty()) {
            vm.updateProxyFilterPro("filter.filterGallery", buildArtGalleryStackJson(stack, cat))
        } else if (singleCmd == "none" || singleCmd.isBlank()) {
            vm.resetProxyPreview()
        } else {
            val meta = cat[singleCmd]
            val values = paramValues[singleCmd] ?: defaultArtGalleryParamsFor(meta)
            vm.updateProxyFilterPro(singleCmd, serializeArtGalleryParamsJson(meta, values))
        }
    }

    LaunchedEffect(Unit) {
        vm.getArtFilterGalleryCatalog { loaded ->
            catalog = loaded
            triggerGalleryPreview(cat = loaded)
        }
    }

    val editingStackIdx = if (s.artGallerySelectedStackIndex in s.artGalleryStack.indices) {
        s.artGallerySelectedStackIndex
    } else {
        -1
    }
    val editingCmdId = if (editingStackIdx >= 0) s.artGalleryStack[editingStackIdx].cmdId else s.artGalleryCmd
    val editingItemLabel = ART_GALLERY_ITEMS.find { it.cmdId == editingCmdId }?.labelTr
        ?: if (editingCmdId == "none") "Orijinal" else editingCmdId.removePrefix("filter.gallery.")
    val editingMeta = if (editingCmdId == "none") null else catalog[editingCmdId]
    val editingValues = if (editingStackIdx >= 0) {
        s.artGalleryStack[editingStackIdx].params
    } else {
        s.artGalleryParamValues[editingCmdId] ?: defaultArtGalleryParamsFor(editingMeta)
    }

    fun updateEditingParam(key: String, value: Any) {
        s.panelHasUnsavedEdits = true
        if (editingStackIdx >= 0) {
            val updated = s.artGalleryStack.toMutableList()
            val prev = updated[editingStackIdx]
            updated[editingStackIdx] = prev.copy(params = prev.params + (key to value))
            s.artGalleryStack = updated
            triggerGalleryPreview(stack = updated)
        } else {
            val prevMap = s.artGalleryParamValues[editingCmdId] ?: defaultArtGalleryParamsFor(editingMeta)
            val nextAll = s.artGalleryParamValues + (editingCmdId to (prevMap + (key to value)))
            s.artGalleryParamValues = nextAll
            triggerGalleryPreview(paramValues = nextAll)
        }
    }

    fun resetEditingParams() {
        val defs = defaultArtGalleryParamsFor(editingMeta)
        if (editingStackIdx >= 0) {
            val updated = s.artGalleryStack.toMutableList()
            updated[editingStackIdx] = updated[editingStackIdx].copy(params = defs)
            s.artGalleryStack = updated
            triggerGalleryPreview(stack = updated)
        } else {
            val nextAll = s.artGalleryParamValues + (editingCmdId to defs)
            s.artGalleryParamValues = nextAll
            triggerGalleryPreview(paramValues = nextAll)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 350.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 12.dp, vertical = 6.dp),
        verticalArrangement = Arrangement.spacedBy(5.dp)
    ) {
        val activeStackCount = s.artGalleryStack.count { it.visible }
        BottomEditorHeader(
            title = if (activeStackCount > 0) "Sanat Galerisi · Yığın ($activeStackCount)" else if (curItem != null) "Sanat: ${curItem.labelTr}" else "Sanat Galerisi (47)",
            subtitle = if (activeStackCount > 0) "Efektleri dokunarak düzenle" else if (curItem != null) "Canlı önizleme · ayarları aşağıdan düzenle" else "Önizlemek için bir sanat filtresi seç",
            applyLabel = if (activeStackCount > 0) "Yığını Uygula" else "Uygula",
            onClose = onClose,
            onApply = {
                if (activeStackCount > 0) {
                    vm.applyFilterPro(
                        cmdId = "filter.filterGallery",
                        paramsJson = buildArtGalleryStackJson(s.artGalleryStack, catalog),
                        labelTr = "Sanat Galerisi Yığını ($activeStackCount)",
                        onSuccess = {
                            s.artGalleryStack = emptyList()
                            s.artGallerySelectedStackIndex = -1
                            s.artGalleryParamValues = emptyMap()
                            s.artGalleryCmd = "none"
                            onCommitted()
                        }
                    )
                } else if (s.artGalleryCmd == "none" || curItem == null) {
                    vm.showStatus("Önce bir sanat filtresi seçin", 2200L)
                } else {
                    val meta = catalog[s.artGalleryCmd]
                    val vals = s.artGalleryParamValues[s.artGalleryCmd] ?: defaultArtGalleryParamsFor(meta)
                    vm.applyFilterPro(
                        cmdId = s.artGalleryCmd,
                        paramsJson = serializeArtGalleryParamsJson(meta, vals),
                        labelTr = curItem.labelTr,
                        onSuccess = {
                            s.artGalleryParamValues = emptyMap()
                            s.artGalleryCmd = "none"
                            onCommitted()
                        }
                    )
                }
            }
        )

        // Compact 7 Category Tabs ("Tümü" first) + Stack Action Pill
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(5.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(
                selected = s.artGalleryCmd != "none",
                onClick = {
                    if (s.artGalleryCmd == "none") {
                        vm.showStatus("Önce bir sanat filtresi seçin", 2000L)
                    } else if (s.artGalleryStack.size >= 6) {
                        vm.showStatus("En fazla 6 sanat efekti üst üste istiflenebilir", 2400L)
                    } else if (s.artGalleryStack.lastOrNull()?.cmdId == s.artGalleryCmd) {
                        vm.showStatus("Aynı efekt art arda eklenemez", 2000L)
                    } else {
                        val meta = catalog[s.artGalleryCmd]
                        val snapshot = s.artGalleryParamValues[s.artGalleryCmd] ?: defaultArtGalleryParamsFor(meta)
                        val updated = s.artGalleryStack + ArtGalleryStackItem(
                            cmdId = s.artGalleryCmd,
                            visible = true,
                            params = snapshot
                        )
                        s.artGalleryStack = updated
                        s.artGallerySelectedStackIndex = updated.lastIndex
                        s.panelHasUnsavedEdits = true
                        triggerGalleryPreview(stack = updated)
                    }
                },
                label = { Text("+ Yığın (${s.artGalleryStack.size}/6)", fontSize = 10.sp, fontWeight = FontWeight.Bold) }
            )
            ART_GALLERY_TABS.forEachIndexed { idx, lbl ->
                ProPill(
                    selected = s.artGalleryTab == idx,
                    onClick = { s.artGalleryTab = idx },
                    label = { Text(lbl, fontSize = 10.sp) }
                )
            }
        }

        // Compact Horizontal Stack Chips right above cards (with Geri Al ↶ + × remove + Temizle)
        if (s.artGalleryStack.isNotEmpty()) {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(5.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Surface(
                    modifier = Modifier
                        .heightIn(min = 28.dp)
                        .clickable {
                            val updated = s.artGalleryStack.dropLast(1)
                            s.artGalleryStack = updated
                            if (s.artGallerySelectedStackIndex >= updated.size) {
                                s.artGallerySelectedStackIndex = updated.lastIndex
                            }
                            if (updated.isEmpty()) s.panelHasUnsavedEdits = false
                            triggerGalleryPreview(stack = updated)
                        },
                    shape = RoundedCornerShape(12.dp),
                    color = Color(0xFF23293A),
                    border = BorderStroke(1.dp, Color(0x669AA4BD))
                ) {
                    Text(
                        "↶ Geri Al",
                        color = Color.White,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp)
                    )
                }
                s.artGalleryStack.forEachIndexed { idx, stackItem ->
                    val lbl = ART_GALLERY_ITEMS.find { it.cmdId == stackItem.cmdId }?.labelTr
                        ?: stackItem.cmdId.removePrefix("filter.gallery.")
                    val isSel = editingStackIdx == idx
                    Surface(
                        modifier = Modifier
                            .heightIn(min = 28.dp)
                            .clickable {
                                s.artGallerySelectedStackIndex = if (isSel) -1 else idx
                            },
                        shape = RoundedCornerShape(12.dp),
                        color = if (isSel) Color(0xFF2B2416) else Color(0xFF1A1E28),
                        border = BorderStroke(1.dp, if (isSel) StudioV2Colors.Amber else Color(0x44FFFFFF))
                    ) {
                        Row(
                            modifier = Modifier.padding(start = 8.dp, end = 4.dp, top = 3.dp, bottom = 3.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Text(
                                "${idx + 1}. $lbl",
                                color = if (stackItem.visible) Color.White else Color(0xFF6B7280),
                                fontSize = 10.sp,
                                fontWeight = if (isSel) FontWeight.Bold else FontWeight.Medium
                            )
                            Text(
                                "×",
                                color = Color(0xFFFF8A8A),
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Bold,
                                modifier = Modifier
                                    .clickable {
                                        val updated = s.artGalleryStack.toMutableList().apply { removeAt(idx) }
                                        s.artGalleryStack = updated
                                        s.artGallerySelectedStackIndex = when {
                                            s.artGallerySelectedStackIndex == idx -> -1
                                            s.artGallerySelectedStackIndex > idx -> s.artGallerySelectedStackIndex - 1
                                            else -> s.artGallerySelectedStackIndex
                                        }
                                        if (updated.isEmpty()) s.panelHasUnsavedEdits = false
                                        triggerGalleryPreview(stack = updated)
                                    }
                                    .padding(horizontal = 4.dp)
                            )
                        }
                    }
                }
                Text(
                    "Temizle",
                    color = Color(0xFFFF8A8A),
                    fontSize = 10.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier
                        .clickable {
                            s.artGalleryStack = emptyList()
                            s.artGallerySelectedStackIndex = -1
                            s.panelHasUnsavedEdits = false
                            triggerGalleryPreview(stack = emptyList())
                        }
                        .padding(horizontal = 6.dp, vertical = 4.dp)
                )
            }
        }

        // Compact Thumbnail Cards ("Orijinal" first, then selected tab or all 47)
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            val isOriginalSel = editingStackIdx < 0 && s.artGalleryCmd == "none"
            Column(
                modifier = Modifier
                    .width(62.dp)
                    .clip(RoundedCornerShape(StudioDesignTokens.RadiusMd))
                    .clickable {
                        s.artGallerySelectedStackIndex = -1
                        s.artGalleryCmd = "none"
                        if (s.artGalleryStack.none { it.visible }) {
                            s.panelHasUnsavedEdits = false
                            vm.resetProxyPreview()
                        }
                    }
                    .padding(vertical = 1.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(2.dp)
            ) {
                Surface(
                    modifier = Modifier.size(52.dp),
                    shape = RoundedCornerShape(StudioDesignTokens.RadiusMd),
                    color = StudioDesignTokens.Surface2,
                    border = BorderStroke(
                        width = if (isOriginalSel) 2.dp else 1.dp,
                        color = if (isOriginalSel) StudioDesignTokens.Accent else StudioDesignTokens.HairlineBorder
                    )
                ) {
                    Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Icon(
                            Icons.Default.Image,
                            contentDescription = "Orijinal",
                            tint = if (isOriginalSel) StudioDesignTokens.Accent else Color(0xFF9AA4BD),
                            modifier = Modifier.size(20.dp)
                        )
                    }
                }
                Text(
                    "Orijinal",
                    color = if (isOriginalSel) Color.White else Color(0xFFB4BCD0),
                    fontSize = 9.5.sp,
                    fontWeight = if (isOriginalSel) FontWeight.Bold else FontWeight.Normal,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
            tabItems.forEach { item ->
                FilterPreviewThumbCard(
                    vm = vm,
                    cmdId = item.cmdId,
                    label = item.labelTr,
                    selected = editingStackIdx < 0 && s.artGalleryCmd == item.cmdId,
                    compact = true,
                    onClick = {
                        s.artGallerySelectedStackIndex = -1
                        s.artGalleryCmd = item.cmdId
                        s.panelHasUnsavedEdits = true
                        if (s.artGalleryStack.none { it.visible }) {
                            triggerGalleryPreview(singleCmd = item.cmdId)
                        }
                    }
                )
            }
        }

        // Dynamic Upstream Parameter Controls — immediately visible below cards without scrolling
        if (editingMeta != null && editingMeta.params.isNotEmpty()) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(Color(0xFF141821))
                    .padding(horizontal = 10.dp, vertical = 6.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = if (editingStackIdx >= 0) {
                            "Yığın #${editingStackIdx + 1} · $editingItemLabel"
                        } else {
                            "$editingItemLabel Ayarları"
                        },
                        color = StudioV2Colors.Amber,
                        fontSize = 10.5.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f)
                    )
                    Text(
                        "↺ Sıfırla",
                        color = Color(0xFF9AA4BD),
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Medium,
                        modifier = Modifier
                            .clickable { resetEditingParams() }
                            .padding(horizontal = 6.dp, vertical = 2.dp)
                    )
                }

                editingMeta.params.forEach { spec ->
                    when (spec) {
                        is ArtGalleryParamSpec.Range -> {
                            val curVal = ((editingValues[spec.key] as? Number)?.toFloat() ?: spec.default)
                                .coerceIn(spec.min, spec.max)
                            CompactSliderRow(
                                label = spec.labelTr,
                                valueText = curVal.roundToInt().toString(),
                                value = curVal,
                                range = spec.min..spec.max,
                                defaultValue = spec.default,
                                onChange = { updateEditingParam(spec.key, it.roundToInt().toFloat()) }
                            )
                        }
                        is ArtGalleryParamSpec.Choice -> {
                            val curChoice = (editingValues[spec.key] as? String)
                                ?: spec.options.firstOrNull()?.first.orEmpty()
                            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                                Text(spec.labelTr, color = Color(0xFFB7C0D6), fontSize = 10.sp)
                                Row(
                                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                    horizontalArrangement = Arrangement.spacedBy(5.dp)
                                ) {
                                    spec.options.forEach { (rawKey, optLabelTr) ->
                                        ProPill(
                                            selected = curChoice == rawKey,
                                            onClick = { updateEditingParam(spec.key, rawKey) },
                                            label = { Text(optLabelTr, fontSize = 10.sp) }
                                        )
                                    }
                                }
                            }
                        }
                        is ArtGalleryParamSpec.Toggle -> {
                            val curBool = (editingValues[spec.key] as? Boolean) ?: spec.default
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(spec.labelTr, color = Color(0xFFB7C0D6), fontSize = 10.5.sp)
                                Switch(
                                    checked = curBool,
                                    onCheckedChange = { updateEditingParam(spec.key, it) }
                                )
                            }
                        }
                        is ArtGalleryParamSpec.ColorParam -> {
                            val curHex = ((editingValues[spec.key] as? String) ?: spec.defaultHex)
                                .uppercase(Locale.US)
                            val swatches = when (spec.key) {
                                "glowColor" -> ART_GALLERY_GLOW_SWATCHES
                                "foreground" -> ART_GALLERY_FG_SWATCHES
                                else -> ART_GALLERY_BG_SWATCHES
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(spec.labelTr, color = Color(0xFFB7C0D6), fontSize = 10.sp)
                                Row(
                                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    swatches.forEach { hex ->
                                        val isSel = curHex.equals(hex, ignoreCase = true)
                                        Box(
                                            modifier = Modifier
                                                .size(44.dp)
                                                .clip(CircleShape)
                                                .clickable { updateEditingParam(spec.key, hex) },
                                            contentAlignment = Alignment.Center
                                        ) {
                                            Box(
                                                modifier = Modifier
                                                    .size(24.dp)
                                                    .clip(CircleShape)
                                                    .background(parseGallerySwatchColor(hex))
                                                    .border(
                                                        width = if (isSel) 2.5.dp else 1.dp,
                                                        color = if (isSel) StudioV2Colors.Amber else Color(0x66FFFFFF),
                                                        shape = CircleShape
                                                    )
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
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
