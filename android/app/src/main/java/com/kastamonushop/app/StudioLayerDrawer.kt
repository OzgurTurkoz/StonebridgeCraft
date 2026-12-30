package com.kastamonushop.app

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.addLayer
import com.kastamonushop.app.viewmodel.alignLayersMultiPro
import com.kastamonushop.app.viewmodel.beginLayerProxyPreview
import com.kastamonushop.app.viewmodel.copyActiveLayerStyle
import com.kastamonushop.app.viewmodel.deleteActiveLayer
import com.kastamonushop.app.viewmodel.distributeLayersPro
import com.kastamonushop.app.viewmodel.duplicateActiveLayer
import com.kastamonushop.app.viewmodel.groupActiveLayer
import com.kastamonushop.app.viewmodel.groupLayersMultiPro
import com.kastamonushop.app.viewmodel.layerViaCopy
import com.kastamonushop.app.viewmodel.mergeLayerDown
import com.kastamonushop.app.viewmodel.moveLayerDown
import com.kastamonushop.app.viewmodel.moveLayerUp
import com.kastamonushop.app.viewmodel.pasteLayerStyleToActive
import com.kastamonushop.app.viewmodel.rasterizeActiveTextLayer
import com.kastamonushop.app.viewmodel.refreshActiveSmartFilters
import com.kastamonushop.app.viewmodel.selectLayer
import com.kastamonushop.app.viewmodel.setLayerBlendMode
import com.kastamonushop.app.viewmodel.setLayerOpacity
import com.kastamonushop.app.viewmodel.toggleClippingMask
import com.kastamonushop.app.viewmodel.toggleIsolateActiveLayerPro
import com.kastamonushop.app.viewmodel.toggleLayerLocked
import com.kastamonushop.app.viewmodel.setLayerLock
import com.kastamonushop.app.viewmodel.toggleLayerVisibility
import com.kastamonushop.app.viewmodel.ungroupActiveLayer
import com.kastamonushop.app.viewmodel.updateProxyWarpPro
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.ui.unit.Dp
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

@Composable
internal fun BoxScope.StudioLayerDrawer(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    layerThumbs: Map<ULong, ImageBitmap>,
    topDrawerOffset: Dp,
    onExportSingleLayer: (String) -> Unit,
    onPickReplaceSmartObjectImage: () -> Unit,
    onOpenAiBgRemove: () -> Unit
) {
    val context = LocalContext.current
        // Right Floating Layers Drawer (v2.5.1: 2-tab layout so layers list is ALWAYS spacious & visible)
        if (s.showLayers) {
            val activeLayer = state.layers.firstOrNull { it.isActive }
            var editingDrawerSmartFilter by remember { mutableStateOf<uniffi.kastamonushop_ffi.SmartFilterItem?>(null) }
            LaunchedEffect(activeLayer?.id, activeLayer?.isSmartObject) {
                if (activeLayer?.isSmartObject == true) {
                    vm.refreshActiveSmartFilters()
                }
            }
            editingDrawerSmartFilter?.let { sf ->
                SmartFilterEditDialog(
                    item = sf,
                    vm = vm,
                    onDismiss = { editingDrawerSmartFilter = null }
                )
            }
            var layersDrawerTab by remember { mutableIntStateOf(0) } // 0: Katmanlar, 1: Özellikler
            val layout = rememberStudioLayoutInfo()
            Surface(
                modifier = if (layout.isLandscape) {
                    Modifier
                        .align(Alignment.CenterEnd)
                        .displayCutoutPadding()
                        .navigationBarsPadding()
                        .statusBarsPadding()
                        .padding(end = 8.dp, top = 8.dp, bottom = 8.dp)
                        .width(300.dp)
                        .fillMaxHeight()
                } else {
                    Modifier
                        .align(Alignment.TopEnd)
                        .statusBarsPadding()
                        .padding(end = 10.dp, top = topDrawerOffset, bottom = 104.dp)
                        .width(276.dp)
                        .fillMaxHeight(0.72f)
                },
                shape = RoundedCornerShape(16.dp),
                color = StudioV2Colors.GlassSheet,
                border = androidx.compose.foundation.BorderStroke(1.dp, StudioV2Colors.GlassBorder),
                tonalElevation = 8.dp
            ) {
                Column(modifier = Modifier.padding(12.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("Katmanlar (${state.layers.size})", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp, color = Color.White)
                        Row {
                            IconButton(onClick = { vm.addLayer() }, modifier = Modifier.size(44.dp)) {
                                Icon(StudioToolIcons.AddThin, contentDescription = "Yeni Katman", tint = Color.White, modifier = Modifier.size(19.dp))
                            }
                            IconButton(onClick = { vm.deleteActiveLayer() }, modifier = Modifier.size(44.dp)) {
                                Icon(StudioToolIcons.TrashThin, contentDescription = "Katmanı Sil", tint = StudioDesignTokens.Danger, modifier = Modifier.size(19.dp))
                            }
                        }
                    }

                    // 2-Tab Switcher: Katmanlar (Default) | Özellikler (Pro Controls)
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(top = 4.dp, bottom = 6.dp),
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        ProPill(
                            selected = layersDrawerTab == 0,
                            onClick = { layersDrawerTab = 0 },
                            label = { Text("Katmanlar", fontSize = 10.5.sp) }
                        )
                        ProPill(
                            selected = layersDrawerTab == 1,
                            onClick = { layersDrawerTab = 1 },
                            label = { Text("Özellikler", fontSize = 10.5.sp) }
                        )
                        ProPill(
                            selected = s.layerMultiSelectMode,
                            onClick = {
                                s.layerMultiSelectMode = !s.layerMultiSelectMode
                                if (!s.layerMultiSelectMode) s.selectedLayerIds = emptySet()
                                else layersDrawerTab = 0
                            },
                            label = {
                                Text(
                                    if (s.selectedLayerIds.isNotEmpty()) "Çoklu (${s.selectedLayerIds.size})" else "Çoklu Seç",
                                    fontSize = 10.5.sp
                                )
                            }
                        )
                    }

                    // v2.9.88: Global Efekt Hedef Modu (Sadece Seçili Katman ↔ Tüm Katmanlar)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(bottom = 6.dp)
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        ProPill(
                            selected = !state.effectTargetAllLayers,
                            onClick = { vm.setEffectTargetAllLayers(false) },
                            label = { Text("Sadece Seçili Katman", fontSize = 10.sp) }
                        )
                        ProPill(
                            selected = state.effectTargetAllLayers,
                            onClick = { vm.setEffectTargetAllLayers(true) },
                            label = { Text("Tüm Katmanlar", fontSize = 10.sp) }
                        )
                    }

                    if (layersDrawerTab == 1) {
                        // Tab 1: Scrollable Pro Properties for Active Layer
                        Column(
                            modifier = Modifier.weight(1f).verticalScroll(rememberScrollState()),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            // v2.9.22 Quick Layer Actions: Copy/Paste Style + Export Single Layer PNG
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                ProPill(
                                    selected = false,
                                    onClick = { vm.copyActiveLayerStyle() },
                                    label = { Text("Stili Kopyala", fontSize = 10.sp) }
                                )
                                ProPill(
                                    selected = state.hasCopiedStyle,
                                    onClick = { vm.pasteLayerStyleToActive() },
                                    label = { Text("Stili Yapıştır", fontSize = 10.sp) }
                                )
                                ProPill(
                                    selected = false,
                                    onClick = {
                                        val active = state.layers.firstOrNull { it.isActive }
                                        if (active != null) {
                                            s.exportLayerTargetId = active.id
                                            val safeName = active.name.replace(Regex("[^a-zA-Z0-9_-]"), "_").ifBlank { "katman" }
                                            onExportSingleLayer("${safeName}.png")
                                        }
                                    },
                                    label = { Text("Katmanı PNG Aktar", fontSize = 10.sp) }
                                )
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                IconButton(
                                    onClick = {
                                        s.showLayers = false
                                        vm.setTool(ActiveTool.NONE)
                                        s.resetTransformPro()
                                        vm.beginProxyPreview()
                                        s.activePanel = BottomPanel.LAYER_TRANSFORM
                                    },
                                    modifier = Modifier.size(32.dp)
                                ) {
                                    Icon(Icons.Default.OpenWith, contentDescription = "Dönüştür", tint = MaterialTheme.colorScheme.primary, modifier = Modifier.size(18.dp))
                                }
                                IconButton(
                                    onClick = {
                                        s.showLayers = false
                                        vm.setTool(ActiveTool.NONE)
                                        s.showFxFineTune = false
                                        vm.beginLayerProxyPreview()
                                        s.activePanel = BottomPanel.LAYER_FX_EDIT
                                    },
                                    modifier = Modifier.size(32.dp)
                                ) {
                                    Icon(Icons.Default.AutoAwesome, contentDescription = "Efekt (fx)", tint = Color(0xFFFFD54F), modifier = Modifier.size(18.dp))
                                }
                                IconButton(onClick = { vm.moveLayerUp() }, modifier = Modifier.size(44.dp)) {
                                    Icon(Icons.Default.ArrowUpward, contentDescription = "Yukarı", tint = Color.White, modifier = Modifier.size(18.dp))
                                }
                                IconButton(onClick = { vm.moveLayerDown() }, modifier = Modifier.size(44.dp)) {
                                    Icon(Icons.Default.ArrowDownward, contentDescription = "Aşağı", tint = Color.White, modifier = Modifier.size(18.dp))
                                }
                                IconButton(onClick = { vm.duplicateActiveLayer() }, modifier = Modifier.size(44.dp)) {
                                    Icon(Icons.Default.ContentCopy, contentDescription = "Çoğalt", tint = Color.White, modifier = Modifier.size(17.dp))
                                }
                                val activeIdx = state.layers.indexOfFirst { it.isActive }
                                val canMergeDown = if (activeIdx in 0 until state.layers.lastIndex) {
                                    val activeDepth = state.layers[activeIdx].depth
                                    var hasLowerSibling = false
                                    for (i in (activeIdx + 1) until state.layers.size) {
                                        val d = state.layers[i].depth
                                        if (d < activeDepth) break
                                        if (d == activeDepth) {
                                            hasLowerSibling = true
                                            break
                                        }
                                    }
                                    hasLowerSibling
                                } else {
                                    false
                                }
                                IconButton(
                                    onClick = { vm.mergeLayerDown() },
                                    enabled = canMergeDown,
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(
                                        Icons.Default.MergeType,
                                        contentDescription = "Birleştir",
                                        tint = if (canMergeDown) Color.White else Color.White.copy(alpha = 0.35f),
                                        modifier = Modifier.size(18.dp)
                                    )
                                }
                            }

                            Row(
                                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(5.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                val isActiveGroup = activeLayer?.isGroup == true
                                val isActiveClipped = activeLayer?.clipped == true
                                val hasActiveMask = activeLayer?.hasMask == true
                                ProPill(
                                    selected = hasActiveMask || state.maskPaintMode,
                                    onClick = { s.showLayers = false; s.activePanel = BottomPanel.LAYER_MASK_EDIT },
                                    label = { Text(if (hasActiveMask) "Maske ✓" else "Maske", fontSize = 10.sp) }
                                )
                                ProPill(
                                    selected = s.activePanel == BottomPanel.AI_BG_REMOVE_EDIT,
                                    onClick = onOpenAiBgRemove,
                                    label = {
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(3.dp)
                                        ) {
                                            Icon(
                                                Icons.Default.AutoAwesome,
                                                contentDescription = null,
                                                modifier = Modifier.size(12.dp)
                                            )
                                            Text("AI Sil", fontSize = 10.sp)
                                        }
                                    }
                                )
                                ProPill(
                                    selected = isActiveClipped,
                                    onClick = { vm.toggleClippingMask() },
                                    label = { Text(if (isActiveClipped) "↳ Kırp" else "Kırpma", fontSize = 10.sp) }
                                )
                                ProPill(
                                    selected = state.isolatedLayerIds.isNotEmpty(),
                                    onClick = { vm.toggleIsolateActiveLayerPro() },
                                    label = { Text(if (state.isolatedLayerIds.isNotEmpty()) "İzole ✓" else "İzole Et", fontSize = 10.sp) }
                                )
                                ProPill(
                                    selected = isActiveGroup,
                                    onClick = { if (isActiveGroup) vm.ungroupActiveLayer() else vm.groupActiveLayer() },
                                    label = { Text(if (isActiveGroup) "Dağıt" else "Grupla", fontSize = 10.sp) }
                                )
                                ProPill(
                                    selected = s.activePanel == BottomPanel.BLEND_IF_EDIT,
                                    onClick = {
                                        s.showLayers = false
                                        vm.setTool(ActiveTool.NONE)
                                        s.blendIfThisBlack = 0f; s.blendIfThisWhite = 255f
                                        s.blendIfUnderBlack = 0f; s.blendIfUnderWhite = 255f; s.blendIfFeather = 20f
                                        vm.beginLayerProxyPreview()
                                        s.activePanel = BottomPanel.BLEND_IF_EDIT
                                    },
                                    label = { Text("Blend If", fontSize = 10.sp) }
                                )
                                if (activeLayer?.isText == true) {
                                    ProPill(selected = false, onClick = { vm.rasterizeActiveTextLayer() }, label = { Text("Rasterleştir", fontSize = 10.sp) })
                                }
                                if (activeLayer?.isSmartObject == true) {
                                    Surface(
                                        shape = RoundedCornerShape(10.dp),
                                        color = Color(0x2638BDF8),
                                        border = androidx.compose.foundation.BorderStroke(1.dp, Color(0x8838BDF8)),
                                        modifier = Modifier
                                            .heightIn(min = 44.dp)
                                            .clip(RoundedCornerShape(10.dp))
                                            .clickable {
                                                s.replaceSmartObjectPending = true
                                                onPickReplaceSmartObjectImage()
                                            }
                                    ) {
                                        Box(modifier = Modifier.padding(horizontal = 10.dp), contentAlignment = Alignment.Center) {
                                            Text("İçerik Değiştir", fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold, color = Color(0xFF7DD3FC), maxLines = 1, softWrap = false)
                                        }
                                    }
                                    if (state.activeSmartFilters.isNotEmpty()) {
                                        Surface(
                                            shape = RoundedCornerShape(10.dp),
                                            color = StudioV2Colors.AmberSoft,
                                            border = androidx.compose.foundation.BorderStroke(1.dp, StudioV2Colors.Amber),
                                            modifier = Modifier
                                                .heightIn(min = 44.dp)
                                                .clip(RoundedCornerShape(10.dp))
                                                .clickable {
                                                    editingDrawerSmartFilter = state.activeSmartFilters.first()
                                                }
                                        ) {
                                            Box(modifier = Modifier.padding(horizontal = 10.dp), contentAlignment = Alignment.Center) {
                                                Text("Akıllı Filtre (${state.activeSmartFilters.size})", fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold, color = StudioV2Colors.Amber, maxLines = 1, softWrap = false)
                                            }
                                        }
                                    }
                                }
                                if (state.selectionBounds != null) {
                                    ProPill(selected = false, onClick = { vm.layerViaCopy() }, label = { Text("Seçimden Katman", fontSize = 10.sp) })
                                }
                            }

                            if (activeLayer != null) {
                                LayerProControlsSection(
                                    activeLayer = activeLayer,
                                    state = state,
                                    vm = vm,
                                    onOpenMatting = {
                                        s.showLayers = false
                                        vm.setTool(ActiveTool.NONE)
                                        s.activePanel = BottomPanel.LAYER_MATTING_EDIT
                                    },
                                    onPickReplaceSmartObject = {
                                        s.replaceSmartObjectPending = true
                                        onPickReplaceSmartObjectImage()
                                    },
                                    onOpenWarp = {
                                        s.showLayers = false
                                        vm.setTool(ActiveTool.NONE)
                                        s.resetWarpPro()
                                        vm.beginProxyPreview()
                                        vm.updateProxyWarpPro(s.warpStyle, s.warpBend, s.warpHDist, s.warpVDist, s.warpVertical, s.warpInterp)
                                        s.activePanel = BottomPanel.WARP_PRO_EDIT
                                    },
                                    onOpenTransform = {
                                        s.showLayers = false
                                        vm.setTool(ActiveTool.NONE)
                                        s.resetTransformPro()
                                        vm.beginProxyPreview()
                                        s.activePanel = BottomPanel.LAYER_TRANSFORM
                                    }
                                )
                            }
                        }
                    } else {
                        // Tab 0 (Default): Compact Opacity + Blend + Quick Order + FULL SPACIOUS LAYERS LIST
                        if (activeLayer != null) {
                            CompactSliderRow(
                                label = "Opaklık",
                                valueText = "${(activeLayer.opacity * 100).toInt()}%",
                                value = activeLayer.opacity,
                                range = 0f..1f,
                                defaultValue = 1f
                            ) {
                                vm.setLayerOpacity(activeLayer.id, it)
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(4.dp)
                            ) {
                                Box(modifier = Modifier.weight(1f)) {
                                    val currentOpt = BEGINNER_BLEND_MODES.firstOrNull {
                                        it.engineName.equals(activeLayer.blendMode, ignoreCase = true)
                                    }
                                    OutlinedButton(
                                        onClick = { s.showBlendMenu = true },
                                        modifier = Modifier.fillMaxWidth().height(32.dp),
                                        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)
                                    ) {
                                        Text(
                                            text = currentOpt?.labelTr ?: localizeEngineLabelTr(activeLayer.blendMode),
                                            fontSize = 10.5.sp,
                                            color = Color.White,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                    }
                                    DropdownMenu(
                                        expanded = s.showBlendMenu,
                                        onDismissRequest = { s.showBlendMenu = false }
                                    ) {
                                        BEGINNER_BLEND_MODES.forEach { opt ->
                                            DropdownMenuItem(
                                                text = {
                                                    Column {
                                                        Text(opt.labelTr, fontWeight = FontWeight.Medium, fontSize = 13.sp)
                                                        Text(opt.hintTr, fontSize = 10.sp, color = Color.Gray)
                                                    }
                                                },
                                                onClick = {
                                                    s.showBlendMenu = false
                                                    vm.setLayerBlendMode(activeLayer.id, opt.engineName)
                                                }
                                            )
                                        }
                                    }
                                }
                                IconButton(onClick = { vm.moveLayerUp() }, modifier = Modifier.size(44.dp)) {
                                    Icon(Icons.Default.ArrowUpward, contentDescription = "Yukarı", tint = Color.White, modifier = Modifier.size(16.dp))
                                }
                                IconButton(onClick = { vm.moveLayerDown() }, modifier = Modifier.size(44.dp)) {
                                    Icon(Icons.Default.ArrowDownward, contentDescription = "Aşağı", tint = Color.White, modifier = Modifier.size(16.dp))
                                }
                                IconButton(onClick = { vm.duplicateActiveLayer() }, modifier = Modifier.size(44.dp)) {
                                    Icon(Icons.Default.ContentCopy, contentDescription = "Çoğalt", tint = Color.White, modifier = Modifier.size(15.dp))
                                }
                            }
                        }

                        HorizontalDivider(modifier = Modifier.padding(vertical = 6.dp))

                    LazyColumn(
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier.weight(1f)
                    ) {
                        val drawerLayers = if (state.isolatedLayerIds.isEmpty()) state.layers else state.layers.filter { it.id in state.isolatedLayerIds }
                        items(drawerLayers, key = { it.id.toLong() }) { layer ->
                            val isMultiPicked = layer.id in s.selectedLayerIds
                            val bg = when {
                                isMultiPicked -> StudioDesignTokens.Accent.copy(alpha = 0.28f)
                                layer.isActive -> MaterialTheme.colorScheme.primary.copy(alpha = 0.28f)
                                else -> MaterialTheme.colorScheme.surfaceVariant
                            }
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(bg)
                                    .clickable {
                                        if (s.layerMultiSelectMode) {
                                            s.selectedLayerIds = if (isMultiPicked) s.selectedLayerIds - layer.id else s.selectedLayerIds + layer.id
                                        } else {
                                            vm.selectLayer(layer.id)
                                        }
                                    }
                                    .padding(horizontal = 6.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                if (s.layerMultiSelectMode) {
                                    Icon(
                                        imageVector = if (isMultiPicked) Icons.Default.CheckBox else Icons.Default.CheckBoxOutlineBlank,
                                        contentDescription = "Çoklu Seç",
                                        tint = if (isMultiPicked) StudioDesignTokens.Accent else Color(0xFF94A3B8),
                                        modifier = Modifier.size(18.dp).padding(end = 2.dp)
                                    )
                                }
                                IconButton(
                                    onClick = { vm.toggleLayerVisibility(layer.id, !layer.visible) },
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(
                                        if (layer.visible) Icons.Default.Visibility else Icons.Default.VisibilityOff,
                                        contentDescription = "Görünürlük",
                                        tint = if (layer.visible) Color.White else Color.Gray,
                                        modifier = Modifier.size(18.dp)
                                    )
                                }
                                Column(modifier = Modifier.weight(1f).padding(start = (4 + layer.depth.toInt().coerceAtMost(3) * 12).dp)) {
                                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                        if (layer.clipped) {
                                            Text("↳", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = Color(0xFF4F9CFF))
                                        }
                                        if (layer.isGroup) {
                                            Icon(Icons.Default.Folder, contentDescription = null, tint = Color(0xFFFFD54F), modifier = Modifier.size(14.dp))
                                        }
                                        labelColorToCompose(layer.labelColor)?.let { dotCol ->
                                            Box(modifier = Modifier.size(8.dp).clip(CircleShape).background(dotCol))
                                        }
                                        Text(localizeEngineLabelTr(layer.name), fontSize = 13.sp, fontWeight = FontWeight.Medium, color = Color.White, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                        if (layer.isSmartObject) {
                                            Text("SO", fontSize = 10.sp, fontWeight = FontWeight.Bold, color = Color(0xFF38BDF8))
                                        }
                                        if (layer.lockTransparency) {
                                            Text("α", fontSize = 10.sp, fontWeight = FontWeight.Bold, color = StudioV2Colors.Amber)
                                        }
                                        if (layer.fxBadges.isNotEmpty()) {
                                            Text(
                                                text = "fx: " + layer.fxBadges.joinToString(" · "),
                                                fontSize = 10.sp,
                                                color = Color(0xFFFFD54F),
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis
                                            )
                                        }
                                    }
                                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                                        Text(
                                            "${localizeEngineLabelTr(layer.blendMode)} · ${(layer.opacity * 100).toInt()}%",
                                            fontSize = 10.sp,
                                            color = Color(0xFFB8BCC8)
                                        )
                                        if (layer.hasMask) {
                                            Text(
                                                text = if (layer.maskEnabled) "Maske" else "Maske (Kapalı)",
                                                fontSize = 10.sp,
                                                fontWeight = FontWeight.SemiBold,
                                                color = if (layer.maskEnabled) Color(0xFF2ED573) else Color(0xFFFF8A80)
                                            )
                                        }
                                    }
                                }
                                // v4.6.0: 1-tap Alpha Lock toggle button per layer row
                                Box(
                                    modifier = Modifier
                                        .size(30.dp)
                                        .clip(RoundedCornerShape(8.dp))
                                        .background(if (layer.lockTransparency) StudioDesignTokens.AccentSoft else Color.Transparent)
                                        .clickable { vm.setLayerLock(layer.id, "transparency", !layer.lockTransparency) },
                                    contentAlignment = Alignment.Center
                                ) {
                                    Text(
                                        text = "α",
                                        fontSize = 13.sp,
                                        fontWeight = FontWeight.Bold,
                                        color = if (layer.lockTransparency) StudioDesignTokens.Accent else StudioDesignTokens.TextMuted
                                    )
                                }
                                // Parça A3: Tactile vertical drag-to-reorder handle
                                var dragAccumPx by remember(layer.id) { mutableFloatStateOf(0f) }
                                Box(
                                    modifier = Modifier
                                        .size(34.dp)
                                        .clip(RoundedCornerShape(StudioDesignTokens.RadiusSm))
                                        .pointerInput(layer.id) {
                                            detectDragGestures(
                                                onDragStart = {
                                                    dragAccumPx = 0f
                                                    if (!layer.isActive) vm.selectLayer(layer.id)
                                                },
                                                onDrag = { change, dragAmount ->
                                                    change.consume()
                                                    dragAccumPx += dragAmount.y
                                                    if (dragAccumPx <= -44f) {
                                                        dragAccumPx = 0f
                                                        vm.moveLayerUp()
                                                    } else if (dragAccumPx >= 44f) {
                                                        dragAccumPx = 0f
                                                        vm.moveLayerDown()
                                                    }
                                                },
                                                onDragEnd = { dragAccumPx = 0f },
                                                onDragCancel = { dragAccumPx = 0f }
                                            )
                                        },
                                    contentAlignment = Alignment.Center
                                ) {
                                    Icon(
                                        imageVector = Icons.Default.DragHandle,
                                        contentDescription = "Sürükleyerek Sırala",
                                        tint = StudioDesignTokens.TextMuted,
                                        modifier = Modifier.size(18.dp)
                                    )
                                }
                                if (layer.isBackground) {
                                    IconButton(
                                        onClick = { vm.toggleLayerLocked(layer.id, !layer.locked) },
                                        modifier = Modifier.size(44.dp)
                                    ) {
                                        Icon(
                                            if (layer.locked) Icons.Default.Lock else Icons.Default.LockOpen,
                                            contentDescription = if (layer.locked) "Fotoğraf Kilitli" else "Fotoğraf Kilidi Açık",
                                            tint = if (layer.locked) Color(0xFFFFB74D) else Color(0xFF8E93A6),
                                            modifier = Modifier.size(16.dp)
                                        )
                                    }
                                }
                                Spacer(modifier = Modifier.width(4.dp))
                                // Mini layer preview box (checkerboard + layer content thumbnail)
                                val thumb = layerThumbs[layer.id]
                                Box(
                                    modifier = Modifier
                                        .size(42.dp)
                                        .clip(RoundedCornerShape(7.dp))
                                        .border(1.dp, Color(0xFF454A5C), RoundedCornerShape(7.dp)),
                                    contentAlignment = Alignment.Center
                                ) {
                                    Canvas(modifier = Modifier.fillMaxSize()) {
                                        val cell = 6.dp.toPx()
                                        val cols = (size.width / cell).toInt() + 1
                                        val rows = (size.height / cell).toInt() + 1
                                        for (ry in 0 until rows) {
                                            for (rx in 0 until cols) {
                                                val light = ((rx + ry) and 1) == 0
                                                drawRect(
                                                    color = if (light) Color(0xFFD6D8E0) else Color(0xFFA8ACB8),
                                                    topLeft = Offset(rx * cell, ry * cell),
                                                    size = Size(cell, cell)
                                                )
                                            }
                                        }
                                    }
                                    if (thumb != null) {
                                        Image(
                                            bitmap = thumb,
                                            contentDescription = "${layer.name} önizleme",
                                            contentScale = ContentScale.Fit,
                                            modifier = Modifier.fillMaxSize()
                                        )
                                    } else {
                                        Icon(
                                            imageVector = Icons.Default.Tune,
                                            contentDescription = null,
                                            tint = Color(0xFF2B2F3D),
                                            modifier = Modifier.size(18.dp)
                                        )
                                    }
                                }
                            }
                        }
                    }
                    if (s.layerMultiSelectMode && s.selectedLayerIds.size >= 2) {
                        val idsList = state.layers.filter { it.id in s.selectedLayerIds }.map { it.id }
                        HorizontalDivider(modifier = Modifier.padding(vertical = 6.dp))
                        Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(4.dp)
                            ) {
                                listOf(
                                    "leftEdges" to "Sol",
                                    "horizontalCenters" to "Y.Orta",
                                    "rightEdges" to "Sağ",
                                    "topEdges" to "Üst",
                                    "verticalCenters" to "D.Orta",
                                    "bottomEdges" to "Alt"
                                ).forEach { (edge, lbl) ->
                                    ProPill(
                                        selected = false,
                                        onClick = { vm.alignLayersMultiPro(edge, idsList) },
                                        label = { Text(lbl, fontSize = 9.5.sp) }
                                    )
                                }
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(5.dp)
                            ) {
                                if (idsList.size >= 3) {
                                    ProPill(
                                        selected = false,
                                        onClick = { vm.distributeLayersPro("horizontally", idsList) },
                                        label = { Text("Yatay Dağıt", fontSize = 9.5.sp) }
                                    )
                                    ProPill(
                                        selected = false,
                                        onClick = { vm.distributeLayersPro("vertically", idsList) },
                                        label = { Text("Dikey Dağıt", fontSize = 9.5.sp) }
                                    )
                                }
                                ProPill(
                                    selected = true,
                                    onClick = {
                                        vm.groupLayersMultiPro(idsList, "Grup") {
                                            s.selectedLayerIds = emptySet()
                                            s.layerMultiSelectMode = false
                                        }
                                    },
                                    label = { Text("Grupla (${idsList.size})", fontSize = 9.5.sp) }
                                )
                            }
                        }
                    }
                    }
                }
            }
        }
}
