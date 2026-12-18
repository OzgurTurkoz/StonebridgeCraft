package com.kastamonushop.app

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyFilterGallery
import com.kastamonushop.app.viewmodel.applyFilterPro
import com.kastamonushop.app.viewmodel.loadFilterGalleryCatalog
import com.kastamonushop.app.viewmodel.loadFilterGalleryCategoryThumbs
import com.kastamonushop.app.viewmodel.updateProxyFilterGallery
import com.kastamonushop.app.viewmodel.updateProxyFilterPro
import uniffi.kastamonushop_ffi.GalleryFilterMeta
import java.util.Locale
import kotlin.math.roundToInt

private val GALLERY_SEL_GOLD = Color(0xFFF5B700)

private fun applyFilterGallerySelection(
    vm: EditorViewModel,
    s: StudioSessionState,
    catalogByKey: Map<String, GalleryFilterMeta>
) {
    val visibleStackCount = s.fgProStack.count { it.visible }
    val finish: () -> Unit = {
        s.panelHasUnsavedEdits = false
        s.resetFilterGalleryPro()
        s.activePanel = BottomPanel.DOCK
        s.activeWorkspaceV2 = s.lastWorkspaceV2
    }
    when {
        visibleStackCount > 0 -> vm.applyFilterPro(
            cmdId = "filter.filterGallery",
            paramsJson = buildFilterGalleryStackJson(s.fgProStack, catalogByKey),
            labelTr = "Filtre Galerisi Yığını ($visibleStackCount)",
            onSuccess = finish
        )
        s.fgProSelectedKey == "original" || catalogByKey[s.fgProSelectedKey] == null -> {
            vm.endProxyPreview()
            finish()
        }
        else -> {
            val meta = catalogByKey[s.fgProSelectedKey]
            vm.applyFilterGallery(
                filterKey = s.fgProSelectedKey,
                paramsJson = serializeFilterGalleryParamsJson(meta, s.fgProParams),
                labelTr = filterGalleryNameTr(s.fgProSelectedKey, meta?.name ?: s.fgProSelectedKey),
                onSuccess = finish
            )
        }
    }
}

private fun pushFilterGalleryPreview(
    vm: EditorViewModel,
    s: StudioSessionState,
    catalogByKey: Map<String, GalleryFilterMeta>,
    stack: List<FilterGalleryStackEntry> = s.fgProStack,
    singleKey: String = s.fgProSelectedKey,
    singleParams: Map<String, Any> = s.fgProParams
) {
    when {
        stack.any { it.visible } -> {
            s.panelHasUnsavedEdits = true
            vm.updateProxyFilterPro("filter.filterGallery", buildFilterGalleryStackJson(stack, catalogByKey))
        }
        singleKey == "original" -> {
            s.panelHasUnsavedEdits = false
            vm.updateProxyFilterGallery("original", "{}", markDirty = false)
        }
        else -> vm.updateProxyFilterGallery(
            singleKey,
            serializeFilterGalleryParamsJson(catalogByKey[singleKey], singleParams),
            markDirty = true
        )
    }
}

@Composable
internal fun FilterGalleryProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    val catalog by vm.filterGalleryCatalog.collectAsState()
    val thumbs by vm.filterGalleryThumbs.collectAsState()
    val thumbsLoading by vm.filterGalleryThumbsLoading.collectAsState()

    LaunchedEffect(Unit) { vm.loadFilterGalleryCatalog() }

    val catalogByKey = remember(catalog) { catalog.associateBy { it.key } }
    val catFilters = remember(catalog, s.fgProCategory) { catalog.filter { it.category == s.fgProCategory } }

    LaunchedEffect(s.fgProCategory, catFilters) {
        if (catFilters.isNotEmpty()) vm.loadFilterGalleryCategoryThumbs(catFilters.map { it.key })
    }

    val editStackIdx = s.fgProSelectedStackIndex.takeIf { it in s.fgProStack.indices } ?: -1
    val activeKey = if (editStackIdx >= 0) s.fgProStack[editStackIdx].key else s.fgProSelectedKey
    val activeMeta = if (activeKey == "original") null else catalogByKey[activeKey]
    val activeParams = if (editStackIdx >= 0) s.fgProStack[editStackIdx].params else s.fgProParams
    val visibleStackCount = s.fgProStack.count { it.visible }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 280.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        BottomEditorHeader(
            title = when {
                visibleStackCount > 0 -> "Filtre Galerisi · Yığın ($visibleStackCount)"
                activeMeta != null -> "Filtre Galerisi · ${filterGalleryNameTr(activeMeta.key, activeMeta.name)}"
                else -> "Filtre Galerisi"
            },
            subtitle = when {
                visibleStackCount > 0 -> "Yığındaki filtreye dokunarak ayarlarını düzenle"
                activeMeta != null -> "Canlı 512px önizleme · ayarları düzenle"
                else -> "6 kategori, 47 sanatsal filtre"
            },
            applyLabel = if (visibleStackCount > 0) "Yığını Uygula" else "Uygula",
            onClose = onClose,
            onApply = { applyFilterGallerySelection(vm, s, catalogByKey) }
        )

        FilterGalleryThumbStrip(
            selectedCategory = s.fgProCategory,
            selectedKey = if (editStackIdx < 0) s.fgProSelectedKey else "",
            stackSize = s.fgProStack.size,
            canAddToStack = s.fgProSelectedKey != "original",
            catFilters = catFilters,
            thumbs = thumbs,
            thumbsLoading = thumbsLoading,
            onSelectCategory = { s.fgProCategory = it },
            onAddToStack = {
                val curKey = s.fgProSelectedKey
                when {
                    curKey == "original" -> vm.showStatus("Önce bir filtre seçin", 1800L)
                    s.fgProStack.size >= 6 -> vm.showStatus("En fazla 6 efekt üst üste istiflenebilir", 2200L)
                    s.fgProStack.lastOrNull()?.key == curKey -> vm.showStatus("Aynı efekt art arda eklenemez", 1800L)
                    else -> {
                        val next = s.fgProStack + FilterGalleryStackEntry(key = curKey, visible = true, params = s.fgProParams)
                        s.fgProStack = next
                        s.fgProSelectedStackIndex = next.lastIndex
                        pushFilterGalleryPreview(vm, s, catalogByKey, stack = next)
                    }
                }
            },
            onSelectOriginal = {
                s.fgProSelectedStackIndex = -1
                s.fgProSelectedKey = "original"
                s.fgProParams = emptyMap()
                pushFilterGalleryPreview(vm, s, catalogByKey, singleKey = "original", singleParams = emptyMap())
            },
            onSelectFilter = { meta ->
                val defs = defaultFilterGalleryParams(meta)
                s.fgProSelectedStackIndex = -1
                s.fgProSelectedKey = meta.key
                s.fgProParams = defs
                pushFilterGalleryPreview(vm, s, catalogByKey, singleKey = meta.key, singleParams = defs)
            }
        )

        if (s.fgProStack.isNotEmpty()) {
            FilterGalleryStackRow(
                stack = s.fgProStack,
                selectedIndex = editStackIdx,
                onSelectIndex = { idx -> s.fgProSelectedStackIndex = if (editStackIdx == idx) -1 else idx },
                onToggleVisible = { idx ->
                    val next = s.fgProStack.toMutableList().also { it[idx] = it[idx].copy(visible = !it[idx].visible) }
                    s.fgProStack = next
                    pushFilterGalleryPreview(vm, s, catalogByKey, stack = next)
                },
                onRemoveAt = { idx ->
                    val next = s.fgProStack.toMutableList().apply { removeAt(idx) }
                    s.fgProStack = next
                    s.fgProSelectedStackIndex = when {
                        editStackIdx == idx -> -1
                        editStackIdx > idx -> editStackIdx - 1
                        else -> editStackIdx
                    }
                    pushFilterGalleryPreview(vm, s, catalogByKey, stack = next)
                },
                onUndoLast = {
                    val next = s.fgProStack.dropLast(1)
                    s.fgProStack = next
                    if (s.fgProSelectedStackIndex >= next.size) s.fgProSelectedStackIndex = next.lastIndex
                    pushFilterGalleryPreview(vm, s, catalogByKey, stack = next)
                },
                onClearAll = {
                    s.fgProStack = emptyList()
                    s.fgProSelectedStackIndex = -1
                    pushFilterGalleryPreview(vm, s, catalogByKey, stack = emptyList())
                }
            )
        }

        if (activeMeta != null) {
            FilterGalleryParamsSection(
                meta = activeMeta,
                values = activeParams,
                onParamChange = { k, v ->
                    if (editStackIdx >= 0) {
                        val next = s.fgProStack.toMutableList()
                        next[editStackIdx] = next[editStackIdx].copy(params = next[editStackIdx].params + (k to v))
                        s.fgProStack = next
                        pushFilterGalleryPreview(vm, s, catalogByKey, stack = next)
                    } else {
                        val next = s.fgProParams + (k to v)
                        s.fgProParams = next
                        pushFilterGalleryPreview(vm, s, catalogByKey, singleParams = next)
                    }
                }
            )
        }
    }
}

@Composable
private fun FilterGalleryThumbStrip(
    selectedCategory: String,
    selectedKey: String,
    stackSize: Int,
    canAddToStack: Boolean,
    catFilters: List<GalleryFilterMeta>,
    thumbs: Map<String, ImageBitmap>,
    thumbsLoading: Boolean,
    onSelectCategory: (String) -> Unit,
    onAddToStack: () -> Unit,
    onSelectOriginal: () -> Unit,
    onSelectFilter: (GalleryFilterMeta) -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        ProPill(
            selected = canAddToStack,
            onClick = onAddToStack,
            label = { Text("+ Yığın ($stackSize/6)", fontSize = 10.sp, fontWeight = FontWeight.Bold) }
        )
        FILTER_GALLERY_CATEGORIES_TR.forEach { (catKey, catLabelTr) ->
            ProPill(
                selected = selectedCategory == catKey,
                onClick = { onSelectCategory(catKey) },
                label = { Text(catLabelTr, fontSize = 10.5.sp) }
            )
        }
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        FilterGalleryThumbTile(
            label = "Orijinal",
            selected = selectedKey == "original",
            bitmap = thumbs["original"],
            loading = thumbsLoading,
            onClick = onSelectOriginal
        )
        catFilters.forEach { meta ->
            val labelTr = filterGalleryNameTr(meta.key, meta.name)
            FilterGalleryThumbTile(
                label = labelTr,
                selected = selectedKey == meta.key,
                bitmap = thumbs[meta.key],
                loading = thumbsLoading,
                onClick = { onSelectFilter(meta) }
            )
        }
    }
}

@Composable
private fun FilterGalleryThumbTile(
    label: String,
    selected: Boolean,
    bitmap: ImageBitmap?,
    loading: Boolean,
    onClick: () -> Unit
) {
    Column(
        modifier = Modifier
            .width(64.dp)
            .clickable(onClick = onClick),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Box(
            modifier = Modifier
                .size(56.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(Color(0xFF2A2C36))
                .border(
                    width = if (selected) 2.dp else 1.dp,
                    color = if (selected) GALLERY_SEL_GOLD else Color(0x33FFFFFF),
                    shape = RoundedCornerShape(10.dp)
                ),
            contentAlignment = Alignment.Center
        ) {
            when {
                bitmap != null -> Image(
                    bitmap = bitmap,
                    contentDescription = label,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize()
                )
                loading -> CircularProgressIndicator(
                    modifier = Modifier.size(16.dp),
                    strokeWidth = 1.5.dp,
                    color = Color(0xFF6B7280)
                )
                else -> Text(
                    text = label.take(2).uppercase(Locale.forLanguageTag("tr")),
                    color = Color(0xFF9AA4BD),
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold
                )
            }
        }
        Spacer(Modifier.height(3.dp))
        Text(
            text = label,
            color = if (selected) GALLERY_SEL_GOLD else Color(0xFFD0D7E5),
            fontSize = 9.5.sp,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            textAlign = TextAlign.Center
        )
    }
}

@Composable
private fun FilterGalleryStackRow(
    stack: List<FilterGalleryStackEntry>,
    selectedIndex: Int,
    onSelectIndex: (Int) -> Unit,
    onToggleVisible: (Int) -> Unit,
    onRemoveAt: (Int) -> Unit,
    onUndoLast: () -> Unit,
    onClearAll: () -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(5.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Surface(
            modifier = Modifier
                .heightIn(min = 28.dp)
                .clickable(onClick = onUndoLast),
            shape = RoundedCornerShape(12.dp),
            color = Color(0xFF252A36)
        ) {
            Text(
                text = "↶",
                color = Color(0xFFD0D7E5),
                fontSize = 12.sp,
                modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp)
            )
        }
        stack.forEachIndexed { idx, entry ->
            val isSel = selectedIndex == idx
            val name = filterGalleryNameTr(entry.key)
            Surface(
                shape = RoundedCornerShape(12.dp),
                color = if (isSel) Color(0xFF3A3220) else Color(0xFF232733),
                modifier = Modifier
                    .heightIn(min = 28.dp)
                    .border(
                        width = if (isSel) 1.5.dp else 1.dp,
                        color = if (isSel) GALLERY_SEL_GOLD else Color(0x33FFFFFF),
                        shape = RoundedCornerShape(12.dp)
                    )
                    .clickable { onSelectIndex(idx) }
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp)
                ) {
                    Text(
                        text = if (entry.visible) "●" else "○",
                        color = if (entry.visible) GALLERY_SEL_GOLD else Color(0xFF6B7280),
                        fontSize = 10.sp,
                        modifier = Modifier.clickable { onToggleVisible(idx) }
                    )
                    Text(
                        text = "${idx + 1}. $name",
                        color = if (entry.visible) Color.White else Color(0xFF7D869C),
                        fontSize = 10.sp,
                        maxLines = 1
                    )
                    Text(
                        text = "×",
                        color = Color(0xFFFF8A8A),
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.clickable { onRemoveAt(idx) }
                    )
                }
            }
        }
        Surface(
            modifier = Modifier
                .heightIn(min = 28.dp)
                .clickable(onClick = onClearAll),
            shape = RoundedCornerShape(12.dp),
            color = Color(0xFF342226)
        ) {
            Text(
                text = "Temizle",
                color = Color(0xFFFF8A8A),
                fontSize = 10.sp,
                modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp)
            )
        }
    }
}

@Composable
private fun FilterGalleryParamsSection(
    meta: GalleryFilterMeta,
    values: Map<String, Any>,
    onParamChange: (String, Any) -> Unit
) {
    Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
        meta.params.forEach { prm ->
            val labelTr = artGalleryParamLabelTr(prm.key)
            when (prm.kind) {
                "range" -> {
                    val curVal = ((values[prm.key] as? Number)?.toFloat() ?: prm.defaultVal)
                        .coerceIn(prm.minVal, prm.maxVal)
                    CompactSliderRow(
                        label = labelTr,
                        valueText = curVal.roundToInt().toString(),
                        value = curVal,
                        range = prm.minVal..prm.maxVal,
                        defaultValue = prm.defaultVal,
                        onChange = { v -> onParamChange(prm.key, v.roundToInt().toFloat()) }
                    )
                }
                "choice" -> {
                    val curChoice = (values[prm.key] as? String)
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
                                    onClick = { onParamChange(prm.key, opt) },
                                    label = { Text(artGalleryChoiceLabelTr(opt), fontSize = 10.sp) }
                                )
                            }
                        }
                    }
                }
                "bool" -> {
                    val curBool = (values[prm.key] as? Boolean) ?: prm.defaultBool
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(labelTr, color = Color(0xFFB7C0D6), fontSize = 10.5.sp)
                        Switch(
                            checked = curBool,
                            onCheckedChange = { checked -> onParamChange(prm.key, checked) }
                        )
                    }
                }
            }
        }

        if (meta.usesForeground) {
            FilterGallerySwatchRow(
                label = "Ön Plan",
                swatches = ART_GALLERY_FG_SWATCHES,
                currentHex = (values["foreground"] as? String) ?: "#000000",
                onSelect = { onParamChange("foreground", it) }
            )
        }
        if (meta.usesBackground) {
            FilterGallerySwatchRow(
                label = "Arka Plan",
                swatches = ART_GALLERY_BG_SWATCHES,
                currentHex = (values["background"] as? String) ?: "#FFFFFF",
                onSelect = { onParamChange("background", it) }
            )
        }
        if (meta.usesGlowColor) {
            FilterGallerySwatchRow(
                label = "Parlama Rengi",
                swatches = ART_GALLERY_GLOW_SWATCHES,
                currentHex = (values["glowColor"] as? String) ?: "#009EFF",
                onSelect = { onParamChange("glowColor", it) }
            )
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
            horizontalArrangement = Arrangement.spacedBy(2.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            swatches.forEach { hex ->
                val isSel = currentHex.equals(hex, ignoreCase = true)
                Box(
                    modifier = Modifier
                        .size(44.dp)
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
                                color = if (isSel) GALLERY_SEL_GOLD else Color(0x66FFFFFF),
                                shape = CircleShape
                            )
                    )
                }
            }
            RainbowColorWheelTrigger(
                currentHex = currentHex,
                sizeDp = 26.dp,
                onPickHex = onSelect
            )
        }
    }
}
