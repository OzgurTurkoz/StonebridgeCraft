package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyFilterGallery
import com.kastamonushop.app.viewmodel.loadFilterGalleryCatalog
import com.kastamonushop.app.viewmodel.loadFilterGalleryCategoryThumbs
import com.kastamonushop.app.viewmodel.updateProxyFilterGallery
import uniffi.kastamonushop_ffi.GalleryFilterMeta
import java.util.Locale
import kotlin.math.roundToInt

private val FILTER_GALLERY_CATEGORIES_TR = listOf(
    "Artistic" to "Sanatsal",
    "Brush Strokes" to "Fırça Darbeleri",
    "Distort" to "Bozulma",
    "Sketch" to "Eskiz",
    "Stylize" to "Stilize",
    "Texture" to "Doku"
)

private val FILTER_GALLERY_NAMES_TR = mapOf(
    // Artistic (15)
    "coloredPencil" to "Renkli Kalem",
    "cutout" to "Kesit",
    "dryBrush" to "Kuru Fırça",
    "filmGrain" to "Film Greni",
    "fresco" to "Fresk",
    "neonGlow" to "Neon Işıma",
    "paintDaubs" to "Boya Darbesi",
    "paletteKnife" to "Palet Bıçağı",
    "plasticWrap" to "Plastik Kaplama",
    "posterEdges" to "Poster Kenarı",
    "roughPastels" to "Pastel",
    "smudgeStick" to "Leke Çubuğu",
    "sponge" to "Sünger",
    "underpainting" to "Alt Boyama",
    "watercolor" to "Suluboya",
    // Brush Strokes (8)
    "accentedEdges" to "Vurgulu Kenar",
    "angledStrokes" to "Açılı Darbe",
    "crosshatch" to "Çapraz Tarama",
    "darkStrokes" to "Koyu Darbe",
    "inkOutlines" to "Mürekkep Kontur",
    "spatter" to "Sıçrama",
    "sprayedStrokes" to "Sprey Darbesi",
    "sumiE" to "Sumi-e",
    // Distort (3)
    "diffuseGlow" to "Yumuşak Işıma",
    "glass" to "Cam",
    "oceanRipple" to "Okyanus Dalgası",
    // Sketch (14)
    "basRelief" to "Alçak Kabartma",
    "chalkCharcoal" to "Tebeşir & Kömür",
    "charcoal" to "Karakalem",
    "chrome" to "Krom",
    "conteCrayon" to "Konté Pastel",
    "graphicPen" to "Grafik Kalem",
    "halftonePattern" to "Tram Deseni",
    "notePaper" to "Not Kağıdı",
    "photocopy" to "Fotokopi",
    "plaster" to "Alçı",
    "reticulation" to "Ağ Dokusu",
    "stamp" to "Damga",
    "tornEdges" to "Yırtık Kenar",
    "waterPaper" to "Islak Kağıt",
    // Stylize (1)
    "glowingEdges" to "Parlayan Kenar",
    // Texture (6)
    "craquelure" to "Çatlak Boya",
    "grain" to "Doku Greni",
    "mosaicTiles" to "Mozaik Fayans",
    "patchwork" to "Kırkyama",
    "stainedGlass" to "Vitray",
    "texturizer" to "Dokulandırma"
)

private fun filterGalleryNameTr(key: String, fallback: String): String =
    FILTER_GALLERY_NAMES_TR[key] ?: fallback

private fun defaultFilterGalleryParams(meta: GalleryFilterMeta): Map<String, Any> {
    val map = LinkedHashMap<String, Any>()
    for (p in meta.params) {
        when (p.kind) {
            "range" -> map[p.key] = p.defaultVal
            "choice" -> map[p.key] = p.choices.firstOrNull().orEmpty()
            "bool" -> map[p.key] = p.defaultBool
        }
    }
    if (meta.usesForeground) map["foreground"] = "#000000"
    if (meta.usesBackground) map["background"] = "#FFFFFF"
    if (meta.usesGlowColor) map["glowColor"] = "#009EFF"
    return map
}

private fun serializeFilterGalleryParamsJson(meta: GalleryFilterMeta?, values: Map<String, Any>): String {
    if (meta == null) return "{}"
    val parts = mutableListOf<String>()
    for (p in meta.params) {
        when (p.kind) {
            "range" -> {
                val raw = (values[p.key] as? Number)?.toFloat() ?: p.defaultVal
                val clamped = raw.coerceIn(p.minVal, p.maxVal).roundToInt()
                parts.add(""""${p.key}":$clamped""")
            }
            "choice" -> {
                val chosen = (values[p.key] as? String)?.takeIf { it in p.choices }
                    ?: p.choices.firstOrNull()
                    ?: continue
                parts.add(""""${p.key}":"$chosen"""")
            }
            "bool" -> {
                val flag = (values[p.key] as? Boolean) ?: p.defaultBool
                parts.add(""""${p.key}":$flag""")
            }
        }
    }
    if (meta.usesForeground) {
        val hex = (values["foreground"] as? String)?.takeIf { it.startsWith("#") && it.length == 7 } ?: "#000000"
        parts.add(""""foreground":"${hex.uppercase(Locale.US)}"""")
    }
    if (meta.usesBackground) {
        val hex = (values["background"] as? String)?.takeIf { it.startsWith("#") && it.length == 7 } ?: "#FFFFFF"
        parts.add(""""background":"${hex.uppercase(Locale.US)}"""")
    }
    if (meta.usesGlowColor) {
        val hex = (values["glowColor"] as? String)?.takeIf { it.startsWith("#") && it.length == 7 } ?: "#009EFF"
        parts.add(""""glowColor":"${hex.uppercase(Locale.US)}"""")
    }
    return "{${parts.joinToString(",")}}"
}

@Composable
internal fun FilterGalleryProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    val catalog by vm.filterGalleryCatalog.collectAsState()
    val thumbs by vm.filterGalleryThumbs.collectAsState()

    LaunchedEffect(Unit) {
        vm.loadFilterGalleryCatalog()
    }

    val catFilters = remember(catalog, s.fgProCategory) {
        catalog.filter { it.category == s.fgProCategory }
    }

    LaunchedEffect(s.fgProCategory, catFilters) {
        if (catFilters.isNotEmpty()) {
            vm.loadFilterGalleryCategoryThumbs(catFilters.map { it.key })
        }
    }

    val selectedMeta = remember(catalog, s.fgProSelectedKey) {
        if (s.fgProSelectedKey == "original") null else catalog.find { it.key == s.fgProSelectedKey }
    }

    fun pushProxy(meta: GalleryFilterMeta?, vals: Map<String, Any>) {
        if (meta == null) {
            s.panelHasUnsavedEdits = false
            vm.updateProxyFilterGallery("original", "{}", markDirty = false)
        } else {
            vm.updateProxyFilterGallery(
                filterKey = meta.key,
                paramsJson = serializeFilterGalleryParamsJson(meta, vals),
                markDirty = true
            )
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 280.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        BottomEditorHeader(
            title = selectedMeta?.let { "Filtre Galerisi · ${filterGalleryNameTr(it.key, it.name)}" } ?: "Filtre Galerisi",
            subtitle = if (selectedMeta != null) "Canlı 512px önizleme · ayarları düzenle" else "6 kategori, 47 sanatsal filtre",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                if (s.fgProSelectedKey == "original" || selectedMeta == null) {
                    vm.endProxyPreview()
                    s.panelHasUnsavedEdits = false
                    s.resetFilterGalleryPro()
                    s.activePanel = BottomPanel.DOCK
                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                } else {
                    val labelTr = filterGalleryNameTr(selectedMeta.key, selectedMeta.name)
                    vm.applyFilterGallery(
                        filterKey = selectedMeta.key,
                        paramsJson = serializeFilterGalleryParamsJson(selectedMeta, s.fgProParams),
                        labelTr = labelTr
                    ) {
                        s.panelHasUnsavedEdits = false
                        s.resetFilterGalleryPro()
                        s.activePanel = BottomPanel.DOCK
                        s.activeWorkspaceV2 = s.lastWorkspaceV2
                    }
                }
            }
        )

        // 6 Turkish Category Tabs
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            FILTER_GALLERY_CATEGORIES_TR.forEach { (catKey, catLabelTr) ->
                ProPill(
                    selected = s.fgProCategory == catKey,
                    onClick = { s.fgProCategory = catKey },
                    label = { Text(catLabelTr, fontSize = 10.5.sp) }
                )
            }
        }

        // Horizontal Live Thumbnail Strip ("Orijinal" + active category filters)
        val selGold = Color(0xFFF5B700)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            // Original tile
            val isOrig = s.fgProSelectedKey == "original"
            Column(
                modifier = Modifier
                    .width(64.dp)
                    .clickable {
                        s.fgProSelectedKey = "original"
                        s.fgProParams = emptyMap()
                        pushProxy(null, emptyMap())
                    },
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                Box(
                    modifier = Modifier
                        .size(56.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(Color(0xFF2A2C36))
                        .border(
                            width = if (isOrig) 2.dp else 1.dp,
                            color = if (isOrig) selGold else Color(0x33FFFFFF),
                            shape = RoundedCornerShape(10.dp)
                        ),
                    contentAlignment = Alignment.Center
                ) {
                    val origBmp = thumbs["original"]
                    if (origBmp != null) {
                        Image(
                            bitmap = origBmp,
                            contentDescription = "Orijinal",
                            contentScale = ContentScale.Crop,
                            modifier = Modifier.fillMaxSize()
                        )
                    } else {
                        Text("Orij", color = Color(0xFF8B95B0), fontSize = 10.sp)
                    }
                }
                Spacer(Modifier.height(3.dp))
                Text(
                    text = "Orijinal",
                    color = if (isOrig) selGold else Color(0xFFD0D7E5),
                    fontSize = 9.5.sp,
                    fontWeight = if (isOrig) FontWeight.Bold else FontWeight.Normal,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    textAlign = TextAlign.Center
                )
            }

            // Category filter tiles
            catFilters.forEach { meta ->
                val isSel = s.fgProSelectedKey == meta.key
                val labelTr = filterGalleryNameTr(meta.key, meta.name)
                Column(
                    modifier = Modifier
                        .width(64.dp)
                        .clickable {
                            val defs = defaultFilterGalleryParams(meta)
                            s.fgProSelectedKey = meta.key
                            s.fgProParams = defs
                            pushProxy(meta, defs)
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
                                color = if (isSel) selGold else Color(0x33FFFFFF),
                                shape = RoundedCornerShape(10.dp)
                            ),
                        contentAlignment = Alignment.Center
                    ) {
                        val bmp = thumbs[meta.key]
                        if (bmp != null) {
                            Image(
                                bitmap = bmp,
                                contentDescription = labelTr,
                                contentScale = ContentScale.Crop,
                                modifier = Modifier.fillMaxSize()
                            )
                        } else {
                            CircularProgressIndicator(
                                modifier = Modifier.size(16.dp),
                                strokeWidth = 1.5.dp,
                                color = Color(0xFF6B7280)
                            )
                        }
                    }
                    Spacer(Modifier.height(3.dp))
                    Text(
                        text = labelTr,
                        color = if (isSel) selGold else Color(0xFFD0D7E5),
                        fontSize = 9.5.sp,
                        fontWeight = if (isSel) FontWeight.Bold else FontWeight.Normal,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        textAlign = TextAlign.Center
                    )
                }
            }
        }

        // Dynamic parameter controls for selected filter
        if (selectedMeta != null) {
            Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                selectedMeta.params.forEach { prm ->
                    val labelTr = artGalleryParamLabelTr(prm.key)
                    when (prm.kind) {
                        "range" -> {
                            val curVal = ((s.fgProParams[prm.key] as? Number)?.toFloat() ?: prm.defaultVal)
                                .coerceIn(prm.minVal, prm.maxVal)
                            CompactSliderRow(
                                label = labelTr,
                                valueText = curVal.roundToInt().toString(),
                                value = curVal,
                                range = prm.minVal..prm.maxVal,
                                defaultValue = prm.defaultVal,
                                onChange = { v ->
                                    val next = s.fgProParams + (prm.key to v.roundToInt().toFloat())
                                    s.fgProParams = next
                                    pushProxy(selectedMeta, next)
                                }
                            )
                        }
                        "choice" -> {
                            val curChoice = (s.fgProParams[prm.key] as? String)
                                ?: prm.choices.firstOrNull().orEmpty()
                            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                                Text(labelTr, color = Color(0xFFB7C0D6), fontSize = 10.sp)
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .horizontalScroll(rememberScrollState()),
                                    horizontalArrangement = Arrangement.spacedBy(5.dp)
                                ) {
                                    prm.choices.forEach { opt ->
                                        ProPill(
                                            selected = curChoice == opt,
                                            onClick = {
                                                val next = s.fgProParams + (prm.key to opt)
                                                s.fgProParams = next
                                                pushProxy(selectedMeta, next)
                                            },
                                            label = { Text(artGalleryChoiceLabelTr(opt), fontSize = 10.sp) }
                                        )
                                    }
                                }
                            }
                        }
                        "bool" -> {
                            val curBool = (s.fgProParams[prm.key] as? Boolean) ?: prm.defaultBool
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(labelTr, color = Color(0xFFB7C0D6), fontSize = 10.5.sp)
                                Switch(
                                    checked = curBool,
                                    onCheckedChange = { checked ->
                                        val next = s.fgProParams + (prm.key to checked)
                                        s.fgProParams = next
                                        pushProxy(selectedMeta, next)
                                    }
                                )
                            }
                        }
                    }
                }

                // Color swatch rows when filter uses foreground, background, or glowColor
                if (selectedMeta.usesForeground) {
                    FilterGallerySwatchRow(
                        label = "Ön Plan",
                        swatches = ART_GALLERY_FG_SWATCHES,
                        currentHex = (s.fgProParams["foreground"] as? String) ?: "#000000",
                        onSelect = { hex ->
                            val next = s.fgProParams + ("foreground" to hex)
                            s.fgProParams = next
                            pushProxy(selectedMeta, next)
                        }
                    )
                }
                if (selectedMeta.usesBackground) {
                    FilterGallerySwatchRow(
                        label = "Arka Plan",
                        swatches = ART_GALLERY_BG_SWATCHES,
                        currentHex = (s.fgProParams["background"] as? String) ?: "#FFFFFF",
                        onSelect = { hex ->
                            val next = s.fgProParams + ("background" to hex)
                            s.fgProParams = next
                            pushProxy(selectedMeta, next)
                        }
                    )
                }
                if (selectedMeta.usesGlowColor) {
                    FilterGallerySwatchRow(
                        label = "Parlama Rengi",
                        swatches = ART_GALLERY_GLOW_SWATCHES,
                        currentHex = (s.fgProParams["glowColor"] as? String) ?: "#009EFF",
                        onSelect = { hex ->
                            val next = s.fgProParams + ("glowColor" to hex)
                            s.fgProParams = next
                            pushProxy(selectedMeta, next)
                        }
                    )
                }
            }
        }
    }
}

@Composable
private fun FilterGallerySwatchRow(
    label: String,
    swatches: List<String>,
    currentHex: String,
    onSelect: (String) -> Unit
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(label, color = Color(0xFFB7C0D6), fontSize = 10.sp)
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            swatches.forEach { hex ->
                val isSel = currentHex.equals(hex, ignoreCase = true)
                Box(
                    modifier = Modifier
                        .size(34.dp)
                        .clip(CircleShape)
                        .clickable { onSelect(hex) },
                    contentAlignment = Alignment.Center
                ) {
                    Box(
                        modifier = Modifier
                            .size(22.dp)
                            .clip(CircleShape)
                            .background(parseSafeColorHex(hex, Color.White))
                            .border(
                                width = if (isSel) 2.5.dp else 1.dp,
                                color = if (isSel) Color(0xFFF5B700) else Color(0x66FFFFFF),
                                shape = CircleShape
                            )
                    )
                }
            }
        }
    }
}
