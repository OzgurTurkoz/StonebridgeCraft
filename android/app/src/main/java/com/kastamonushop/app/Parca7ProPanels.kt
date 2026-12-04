package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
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

private fun buildRenderProJson(s: StudioSessionState): String {
    val loc = Locale.US
    return when (s.renderProCmd) {
        "filter.render.tree" -> String.format(
            loc,
            """{"baseTreeType":%d,"leavesAmount":%d,"branchesHeight":%d}""",
            s.renderProP1.roundToInt().coerceIn(1, 34),
            s.renderProP2.roundToInt().coerceIn(0, 100),
            s.renderProP3.roundToInt().coerceIn(50, 200)
        )
        "filter.render.pictureFrame" -> String.format(
            loc,
            """{"frame":"%s"}""",
            s.renderProMode.ifBlank { "vineWithFlowers" }
        )
        "filter.render.fibers" -> String.format(
            loc,
            """{"variance":%d,"strength":%d}""",
            s.renderProP1.roundToInt().coerceIn(1, 64),
            s.renderProP2.roundToInt().coerceIn(1, 64)
        )
        "filter.render.flame" -> {
            val useCol = s.flameColorHex.isNotBlank()
            val colPart = if (useCol) String.format(loc, ""","useCustomColor":true,"color":"%s" """, s.flameColorHex).trimEnd() else ""
            String.format(
                loc,
                """{"flameType":"%s","flameStyle":"%s","length":%d,"width":%d,"turbulent":%d,"opacity":%d,"newLayer":%s%s}""",
                s.flameType.ifBlank { "candleLight" },
                s.flameStyle.ifBlank { "normal" },
                s.flameLength.roundToInt().coerceIn(20, 450),
                s.flameWidth.roundToInt().coerceIn(10, 200),
                s.flameTurbulent.roundToInt().coerceIn(0, 100),
                s.flameOpacity.roundToInt().coerceIn(10, 100),
                if (s.flameNewLayer) "true" else "false",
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
    DisposableEffect(Unit) { onDispose { vm.endProxyPreview() } }

    val curSpec = RENDER_PRO_SPECS.find { it.cmdId == s.renderProCmd } ?: RENDER_PRO_SPECS.first()
    val triggerPreview: () -> Unit = {
        vm.updateProxyFilterPro(s.renderProCmd, buildRenderProJson(s))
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
            title = "Işık & Render Pro",
            subtitle = curSpec.labelTr,
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                vm.applyFilterPro(
                    cmdId = s.renderProCmd,
                    paramsJson = buildRenderProJson(s),
                    labelTr = curSpec.labelTr,
                    onSuccess = onCommitted
                )
            }
        )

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
                        when (spec.cmdId) {
                            "filter.render.tree" -> { s.renderProP1 = 1f; s.renderProP2 = 55f; s.renderProP3 = 100f }
                            "filter.render.fibers" -> { s.renderProP1 = 16f; s.renderProP2 = 4f }
                            "filter.render.pictureFrame" -> { s.renderProMode = "vineWithFlowers" }
                            "filter.render.flame" -> {
                                s.flameType = "candleLight"; s.flameStyle = "normal"
                                s.flameLength = 150f; s.flameWidth = 40f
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
                CompactSliderRow("Uzunluk", "${s.flameLength.roundToInt()}px", s.flameLength, range = 20f..450f, defaultValue = 150f, onChange = { s.flameLength = it; triggerPreview() })
                CompactSliderRow("Genişlik", "${s.flameWidth.roundToInt()}px", s.flameWidth, range = 10f..200f, defaultValue = 40f, onChange = { s.flameWidth = it; triggerPreview() })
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

// =========================================================================
// 2. 47-FILTER ART GALLERY PRO PANEL (6 CATEGORIES, LIVE 512PX PROXY)
// =========================================================================
private data class ArtGalleryItem(val cmdId: String, val labelTr: String, val tab: Int)

private val ART_GALLERY_TABS = listOf("Sanatsal", "Fırça Darbesi", "Distorsiyon", "Eskiz", "Stilize", "Doku")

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

@Composable
internal fun ArtFilterGalleryProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    DisposableEffect(Unit) { onDispose { vm.endProxyPreview() } }

    val curItem = ART_GALLERY_ITEMS.find { it.cmdId == s.artGalleryCmd } ?: ART_GALLERY_ITEMS.first()
    val tabItems = remember(s.artGalleryTab) { ART_GALLERY_ITEMS.filter { it.tab == s.artGalleryTab } }

    fun buildGalleryStackJson(stack: List<Pair<String, Boolean>>): String {
        val entries = stack.joinToString(",") { (cmdId, vis) ->
            val key = cmdId.removePrefix("filter.gallery.")
            """{"filter":"$key","params":{},"visible":$vis}"""
        }
        return """{"effects":[$entries]}"""
    }

    fun triggerGalleryPreview(stack: List<Pair<String, Boolean>> = s.artGalleryStack, singleCmd: String = s.artGalleryCmd) {
        val visibleStack = stack.filter { it.second }
        if (visibleStack.isNotEmpty()) {
            vm.updateProxyFilterPro("filter.filterGallery", buildGalleryStackJson(stack))
        } else {
            vm.updateProxyFilterPro(singleCmd, "{}")
        }
    }

    LaunchedEffect(Unit) {
        triggerGalleryPreview()
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 280.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        val activeStackCount = s.artGalleryStack.count { it.second }
        BottomEditorHeader(
            title = "Sanat Galerisi (47 Filtre)",
            subtitle = if (activeStackCount > 0) "Efekt Yığını ($activeStackCount filtre)" else curItem.labelTr,
            applyLabel = if (activeStackCount > 0) "Yığını Uygula" else "Uygula",
            onClose = onClose,
            onApply = {
                if (activeStackCount > 0) {
                    vm.applyFilterPro(
                        cmdId = "filter.filterGallery",
                        paramsJson = buildGalleryStackJson(s.artGalleryStack),
                        labelTr = "Sanat Galerisi Yığını ($activeStackCount)",
                        onSuccess = {
                            s.artGalleryStack = emptyList()
                            onCommitted()
                        }
                    )
                } else {
                    vm.applyFilterPro(
                        cmdId = s.artGalleryCmd,
                        paramsJson = "{}",
                        labelTr = curItem.labelTr,
                        onSuccess = onCommitted
                    )
                }
            }
        )

        // 6 Category Tabs + Stack Action Pill
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(
                selected = true,
                onClick = {
                    if (s.artGalleryStack.size < 6) {
                        val updated = s.artGalleryStack + (s.artGalleryCmd to true)
                        s.artGalleryStack = updated
                        s.panelHasUnsavedEdits = true
                        triggerGalleryPreview(updated, s.artGalleryCmd)
                    } else {
                        vm.showStatus("En fazla 6 sanat efekti üst üste istiflenebilir", 2400L)
                    }
                },
                label = { Text("+ Yığına Ekle (${s.artGalleryStack.size}/6)", fontSize = 10.sp, fontWeight = FontWeight.Bold) }
            )
            ART_GALLERY_TABS.forEachIndexed { idx, lbl ->
                ProPill(
                    selected = s.artGalleryTab == idx,
                    onClick = {
                        s.artGalleryTab = idx
                        val first = ART_GALLERY_ITEMS.firstOrNull { it.tab == idx }
                        if (first != null) {
                            s.artGalleryCmd = first.cmdId
                            if (s.artGalleryStack.none { it.second }) {
                                triggerGalleryPreview(s.artGalleryStack, first.cmdId)
                            }
                        }
                    },
                    label = { Text(lbl, fontSize = 10.sp) }
                )
            }
        }

        // Live visual preview cards for selected category (lazy 88px LRU cached)
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            tabItems.forEach { item ->
                FilterPreviewThumbCard(
                    vm = vm,
                    cmdId = item.cmdId,
                    label = item.labelTr,
                    selected = s.artGalleryCmd == item.cmdId,
                    onClick = {
                        s.artGalleryCmd = item.cmdId
                        if (s.artGalleryStack.none { it.second }) {
                            triggerGalleryPreview(s.artGalleryStack, item.cmdId)
                        }
                    }
                )
            }
        }

        // Stacked Effects Strip (filter.filterGallery)
        if (s.artGalleryStack.isNotEmpty()) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Efekt Yığını (Üst Üste Uygulanır)", color = StudioV2Colors.Amber, fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold)
                TextButton(
                    onClick = {
                        s.artGalleryStack = emptyList()
                        s.panelHasUnsavedEdits = false
                        triggerGalleryPreview(emptyList(), s.artGalleryCmd)
                    },
                    contentPadding = PaddingValues(horizontal = 6.dp, vertical = 0.dp)
                ) {
                    Text("Temizle", color = Color(0xFFFF8A8A), fontSize = 10.sp)
                }
            }
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                s.artGalleryStack.forEachIndexed { idx, (cmdId, visible) ->
                    val lbl = ART_GALLERY_ITEMS.find { it.cmdId == cmdId }?.labelTr ?: cmdId.removePrefix("filter.gallery.")
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(Color(0xFF1A1E28))
                            .padding(horizontal = 8.dp, vertical = 2.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Text(
                            "${idx + 1}. $lbl",
                            color = if (visible) Color.White else Color(0xFF6B7280),
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f)
                        )
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            IconButton(
                                onClick = {
                                    val updated = s.artGalleryStack.toMutableList()
                                    updated[idx] = cmdId to !visible
                                    s.artGalleryStack = updated
                                    triggerGalleryPreview(updated, s.artGalleryCmd)
                                },
                                modifier = Modifier.size(44.dp)
                            ) {
                                Icon(
                                    if (visible) Icons.Default.Visibility else Icons.Default.VisibilityOff,
                                    contentDescription = "Efekt Görünürlüğü",
                                    tint = if (visible) StudioV2Colors.Amber else Color(0xFF6B7280),
                                    modifier = Modifier.size(16.dp)
                                )
                            }
                            IconButton(
                                onClick = {
                                    val updated = s.artGalleryStack.toMutableList().apply { removeAt(idx) }
                                    s.artGalleryStack = updated
                                    if (updated.isEmpty()) s.panelHasUnsavedEdits = false
                                    triggerGalleryPreview(updated, s.artGalleryCmd)
                                },
                                modifier = Modifier.size(44.dp)
                            ) {
                                Icon(
                                    Icons.Default.Close,
                                    contentDescription = "Yığından Kaldır",
                                    tint = Color(0xFFFF8A8A),
                                    modifier = Modifier.size(16.dp)
                                )
                            }
                        }
                    }
                }
            }
        } else {
            Text("Tek efekt önizlemesi aktif — birden fazla efekti birleştirmek için + Yığına Ekle'ye dokun.", color = Color(0xFF9AA4BD), fontSize = 11.sp)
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
