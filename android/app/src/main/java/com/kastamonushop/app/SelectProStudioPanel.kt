package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.ChannelItem
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import kotlin.math.roundToInt

// =============================================================================
// SEÇ & MASKELE STÜDYOSU (v2.9.69 — 5 İkonlu Sekme, 2x2 Kartlar, Küçültülebilir Şerit)
// =============================================================================

private data class SelectTabSpec(val label: String, val icon: ImageVector)

@Composable
private fun SelectMainTabBar(
    tabs: List<SelectTabSpec>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(Color(0xFF14171E))
            .border(1.dp, Color(0x18FFFFFF), RoundedCornerShape(12.dp)),
        verticalAlignment = Alignment.CenterVertically
    ) {
        tabs.forEachIndexed { idx, spec ->
            val sel = idx == selectedIndex
            val fg = if (sel) StudioV2Colors.Amber else StudioV2Colors.TextMuted
            Column(
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 46.dp)
                    .clickable { onSelect(idx) }
                    .padding(top = 6.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.SpaceBetween
            ) {
                Icon(
                    imageVector = spec.icon,
                    contentDescription = spec.label,
                    tint = fg,
                    modifier = Modifier.size(18.dp)
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    text = spec.label,
                    fontSize = 10.sp,
                    fontWeight = if (sel) FontWeight.Bold else FontWeight.Medium,
                    color = fg,
                    maxLines = 1,
                    softWrap = false,
                    overflow = TextOverflow.Clip
                )
                Spacer(Modifier.height(4.dp))
                Box(
                    modifier = Modifier
                        .fillMaxWidth(0.56f)
                        .height(2.dp)
                        .clip(RoundedCornerShape(2.dp))
                        .background(if (sel) StudioV2Colors.Amber else Color.Transparent)
                )
            }
        }
    }
}

@Composable
private fun SelectSegmentedBar(
    labels: List<String>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(10.dp))
            .background(Color(0xFF1A1D24))
            .border(1.dp, Color(0x16FFFFFF), RoundedCornerShape(10.dp))
            .padding(3.dp),
        horizontalArrangement = Arrangement.spacedBy(3.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        labels.forEachIndexed { idx, label ->
            val sel = idx == selectedIndex
            Box(
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 44.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(if (sel) StudioV2Colors.AmberSoft else Color.Transparent)
                    .then(
                        if (sel) Modifier.border(1.dp, StudioV2Colors.AmberBorder, RoundedCornerShape(8.dp))
                        else Modifier
                    )
                    .clickable { onSelect(idx) }
                    .padding(horizontal = 6.dp),
                contentAlignment = Alignment.Center
            ) {
                Text(
                    text = label,
                    fontSize = 11.sp,
                    fontWeight = if (sel) FontWeight.Bold else FontWeight.Medium,
                    color = if (sel) StudioV2Colors.Amber else StudioV2Colors.TextPrimary,
                    maxLines = 1,
                    softWrap = false,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}

@Composable
private fun SelectStudioActionCard(
    icon: ImageVector,
    label: String,
    selected: Boolean = false,
    enabledLook: Boolean = true,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    Surface(
        shape = RoundedCornerShape(11.dp),
        color = if (selected) StudioV2Colors.AmberSoft else Color(0xFF191D26),
        border = BorderStroke(
            width = if (selected) 1.5.dp else 1.dp,
            color = if (selected) StudioV2Colors.Amber else Color(0x22FFFFFF)
        ),
        modifier = modifier
            .heightIn(min = 48.dp)
            .alpha(if (enabledLook) 1f else 0.55f)
            .clickable(onClick = onClick)
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(7.dp)
        ) {
            Icon(
                imageVector = icon,
                contentDescription = label,
                tint = if (selected) StudioV2Colors.Amber else StudioV2Colors.TextPrimary,
                modifier = Modifier.size(17.dp)
            )
            Text(
                text = label,
                fontSize = 11.sp,
                fontWeight = FontWeight.SemiBold,
                color = if (selected) StudioV2Colors.Amber else StudioV2Colors.TextPrimary,
                maxLines = 1,
                softWrap = false,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
internal fun SelectProStudioPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onOpenRemoveBg: () -> Unit,
    onOpenSelectSky: () -> Unit,
    onOpenColorRange: () -> Unit,
    onOpenFocusArea: () -> Unit,
    onOpenSelectModify: () -> Unit,
    onOpenRefineEdge: () -> Unit,
    onOpenTransformSelection: () -> Unit,
    onOpenVectorMask: () -> Unit,
    onOpenColorToAlpha: () -> Unit,
    onClose: () -> Unit
) {
    var mainTab by remember { mutableIntStateOf(0) } // 0=Akıllı, 1=Manuel, 2=İncelt, 3=Maske, 4=Gelişmiş
    var isCollapsed by remember { mutableStateOf(false) }
    var refineSub by remember { mutableIntStateOf(0) } // 0=Temel, 1=Kenar, 2=Benzer
    var maskSub by remember { mutableIntStateOf(0) } // 0=Katman, 1=Özellik, 2=Vektör
    var advSub by remember { mutableIntStateOf(0) } // 0=Araçlar, 1=Kayıtlı
    var growTol by remember { mutableFloatStateOf(32f) }
    var sampleAll by remember { mutableStateOf(true) }
    var savedChannels by remember { mutableStateOf<List<ChannelItem>>(emptyList()) }
    var showSaveChannelDialog by remember { mutableStateOf(false) }
    var saveChannelName by remember { mutableStateOf("") }
    var showMoveMaskDialog by remember { mutableStateOf(false) }
    var vmEnabled by remember { mutableStateOf(true) }
    var vmLinked by remember { mutableStateOf(true) }
    var vmExists by remember { mutableStateOf(false) }
    var maskProxyActive by remember { mutableStateOf(false) }
    var lastAddTool by remember { mutableStateOf(ActiveTool.SELECT_QUICK) }

    val activeLayer = state.layers.firstOrNull { it.isActive }
    val inMaskPropsTab = !isCollapsed && mainTab == 3 && maskSub == 1

    fun reloadSavedChannels() {
        vm.listChannelsAsync { list ->
            savedChannels = list.filter { it.deletable }
        }
    }

    LaunchedEffect(Unit) {
        reloadSavedChannels()
    }

    fun reloadVectorMaskInfo() {
        vm.getVectorMaskInfoAsync { en, lnk, dens, feath, ex ->
            vmEnabled = en
            vmLinked = lnk
            vmExists = ex
            if (ex) {
                s.vectorMaskDensity = dens
                s.vectorMaskFeather = feath
            }
        }
    }

    LaunchedEffect(mainTab, advSub) {
        if (mainTab == 4 && advSub == 1) {
            reloadSavedChannels()
        }
    }

    LaunchedEffect(mainTab, maskSub, activeLayer?.id) {
        if (mainTab == 3 && maskSub == 2) {
            reloadVectorMaskInfo()
        }
    }

    LaunchedEffect(inMaskPropsTab, activeLayer?.id, activeLayer?.hasMask) {
        if (inMaskPropsTab && activeLayer?.hasMask == true) {
            s.maskDensity = activeLayer.maskDensity
            s.maskFeather = activeLayer.maskFeather
            vm.beginProxyPreview()
            maskProxyActive = true
        } else if (maskProxyActive) {
            vm.endProxyPreview()
            maskProxyActive = false
        }
    }

    DisposableEffect(Unit) {
        onDispose {
            if (maskProxyActive) {
                vm.endProxyPreview()
                maskProxyActive = false
            }
        }
    }

    LaunchedEffect(state.activeTool) {
        if (state.activeTool == ActiveTool.SELECT_QUICK || state.activeTool == ActiveTool.SELECT_BRUSH_ADD) {
            lastAddTool = state.activeTool
        }
    }

    val hasSelection = state.selectionBounds != null
    val isRectMode = state.activeTool == ActiveTool.SELECT_RECT
    val isSubMode = when {
        state.quickMaskMode -> state.colorHex.equals("#000000", ignoreCase = true)
        state.activeTool == ActiveTool.SELECT_BRUSH_SUB -> true
        else -> false
    }

    val activeToolShortLabel = when {
        state.quickMaskMode -> "Hızlı Maske"
        state.activeTool == ActiveTool.SELECT_QUICK -> "Hızlı Seçim"
        state.activeTool == ActiveTool.SELECT_BRUSH_ADD -> "Seçim Fırçası"
        state.activeTool == ActiveTool.SELECT_BRUSH_SUB -> "Seçimden Sil"
        state.activeTool == ActiveTool.SELECT_LASSO -> "Kement"
        state.activeTool == ActiveTool.SELECT_MAGNETIC_LASSO -> "Manyetik Kement"
        state.activeTool == ActiveTool.SELECT_RECT -> if (state.selectEllipse) "Elips Seçim" else "Kutu Seçim"
        state.activeTool == ActiveTool.SELECT_WAND -> "Sihirli Değnek"
        state.activeTool == ActiveTool.SELECT_OBJECT -> "Nesne Seçimi"
        hasSelection -> "Seçim Aktif"
        else -> "Araç Seç"
    }

    fun toggleAddSubOrShape() {
        when {
            state.quickMaskMode -> {
                val nextHex = if (isSubMode) "#FFFFFF" else "#000000"
                vm.updateBrush(colorHex = nextHex)
                vm.setTool(ActiveTool.BRUSH)
            }
            isRectMode -> vm.toggleSelectEllipse()
            isSubMode -> vm.setTool(lastAddTool)
            else -> vm.setTool(ActiveTool.SELECT_BRUSH_SUB)
        }
    }

    // =========================================================================
    // KÜÇÜLTÜLMÜŞ 1 SATIRLIK ÇİZİM ŞERİDİ (SIFIR EZİLME — 4 DENGELİ ÖĞE)
    // =========================================================================
    if (isCollapsed) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 10.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            IconButton(onClick = onClose, modifier = Modifier.size(44.dp)) {
                Icon(
                    imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                    contentDescription = "Geri",
                    tint = Color.White,
                    modifier = Modifier.size(20.dp)
                )
            }

            // Compact [Ekle + / Sil -] or [Kutu / Elips] toggle (wrapContentWidth, never crushed)
            val toggleActive = if (isRectMode) state.selectEllipse else isSubMode
            val toggleLabel = when {
                isRectMode -> if (state.selectEllipse) "Elips" else "Kutu"
                isSubMode -> "Sil -"
                else -> "Ekle +"
            }
            Surface(
                shape = RoundedCornerShape(10.dp),
                color = if (toggleActive) StudioV2Colors.AmberSoft else Color(0xFF1F222C),
                border = BorderStroke(1.dp, if (toggleActive) StudioV2Colors.Amber else Color(0xFF333848)),
                modifier = Modifier
                    .wrapContentWidth()
                    .heightIn(min = 44.dp)
                    .clickable { toggleAddSubOrShape() }
            ) {
                Box(
                    modifier = Modifier.padding(horizontal = 10.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = toggleLabel,
                        color = if (toggleActive) StudioV2Colors.Amber else Color.White,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        softWrap = false
                    )
                }
            }

            // Active tool name (minWidth 84.dp, ellipsized cleanly)
            Text(
                text = activeToolShortLabel,
                color = if (hasSelection) Color(0xFF6EE7B7) else StudioV2Colors.TextPrimary,
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                softWrap = false,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .weight(1f)
                    .widthIn(min = 84.dp)
            )

            // Expand button [▲ Stüdyo]
            Surface(
                shape = RoundedCornerShape(10.dp),
                color = StudioV2Colors.AmberSoft,
                border = BorderStroke(1.dp, StudioV2Colors.Amber),
                modifier = Modifier
                    .wrapContentWidth()
                    .heightIn(min = 44.dp)
                    .clickable { isCollapsed = false }
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    Icon(
                        imageVector = Icons.Default.KeyboardArrowUp,
                        contentDescription = "Genişlet",
                        tint = StudioV2Colors.Amber,
                        modifier = Modifier.size(16.dp)
                    )
                    Text(
                        text = "Stüdyo",
                        color = StudioV2Colors.Amber,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        softWrap = false
                    )
                }
            }
        }
        return
    }

    // =========================================================================
    // GENİŞLETİLMİŞ 5 SEKMELİ "SEÇ & MASKELE STÜDYOSU"
    // =========================================================================
    val mainTabs = remember {
        listOf(
            SelectTabSpec("Akıllı", Icons.Default.AutoAwesome),
            SelectTabSpec("Manuel", Icons.Default.Gesture),
            SelectTabSpec("İncelt", Icons.Default.Tune),
            SelectTabSpec("Maske", Icons.Default.Masks),
            SelectTabSpec("Gelişmiş", Icons.Default.ColorLens)
        )
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        // 1. Pinned Top Header (Zero overflow)
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            IconButton(onClick = onClose, modifier = Modifier.size(44.dp)) {
                Icon(
                    imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                    contentDescription = "Geri",
                    tint = Color.White,
                    modifier = Modifier.size(20.dp)
                )
            }

            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Seç & Maskele",
                    color = Color.White,
                    fontSize = 13.5.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Text(
                    text = if (hasSelection) "Seçim Aktif · $activeToolShortLabel" else activeToolShortLabel,
                    color = if (hasSelection) Color(0xFF6EE7B7) else StudioV2Colors.TextMuted,
                    fontSize = 10.5.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }

            // Compact dual segmented toggle: [Ekle + | Sil -] or [Kutu | Elips]
            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(10.dp))
                    .background(Color(0xFF1A1D24))
                    .border(1.dp, Color(0x18FFFFFF), RoundedCornerShape(10.dp))
                    .padding(2.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                val leftLbl = if (isRectMode) "Kutu" else "Ekle +"
                val rightLbl = if (isRectMode) "Elips" else "Sil -"
                val rightSel = if (isRectMode) state.selectEllipse else isSubMode
                Box(
                    modifier = Modifier
                        .heightIn(min = 38.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(if (!rightSel) StudioV2Colors.AmberSoft else Color.Transparent)
                        .clickable {
                            when {
                                isRectMode -> if (state.selectEllipse) vm.toggleSelectEllipse()
                                state.quickMaskMode -> {
                                    vm.updateBrush(colorHex = "#FFFFFF")
                                    vm.setTool(ActiveTool.BRUSH)
                                }
                                else -> vm.setTool(lastAddTool)
                            }
                        }
                        .padding(horizontal = 8.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = leftLbl,
                        fontSize = 10.5.sp,
                        fontWeight = if (!rightSel) FontWeight.Bold else FontWeight.Medium,
                        color = if (!rightSel) StudioV2Colors.Amber else StudioV2Colors.TextMuted,
                        maxLines = 1,
                        softWrap = false
                    )
                }
                Box(
                    modifier = Modifier
                        .heightIn(min = 38.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(if (rightSel) StudioV2Colors.AmberSoft else Color.Transparent)
                        .clickable {
                            when {
                                isRectMode -> if (!state.selectEllipse) vm.toggleSelectEllipse()
                                state.quickMaskMode -> {
                                    vm.updateBrush(colorHex = "#000000")
                                    vm.setTool(ActiveTool.BRUSH)
                                }
                                else -> vm.setTool(ActiveTool.SELECT_BRUSH_SUB)
                            }
                        }
                        .padding(horizontal = 8.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = rightLbl,
                        fontSize = 10.5.sp,
                        fontWeight = if (rightSel) FontWeight.Bold else FontWeight.Medium,
                        color = if (rightSel) StudioV2Colors.Amber else StudioV2Colors.TextMuted,
                        maxLines = 1,
                        softWrap = false
                    )
                }
            }

            // Collapse toggle [▼] for full-canvas drawing
            IconButton(
                onClick = { isCollapsed = true },
                modifier = Modifier.size(44.dp)
            ) {
                Icon(
                    imageVector = Icons.Default.KeyboardArrowDown,
                    contentDescription = "Küçült",
                    tint = StudioV2Colors.TextPrimary,
                    modifier = Modifier.size(20.dp)
                )
            }
        }

        // 2. 5 Fixed Icon Main Tabs (pinned, equal weight, never clips)
        SelectMainTabBar(
            tabs = mainTabs,
            selectedIndex = mainTab,
            onSelect = { mainTab = it }
        )

        // 3. Scrollable Tab Body (fits mostly without scrolling; max 260dp guarded)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(max = 260.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            when (mainTab) {
                // =============================================================
                // SEKME 0: AKILLI
                // =============================================================
                0 -> {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        SelectStudioActionCard(
                            icon = Icons.Default.AutoFixHigh,
                            label = "Arka Planı Kaldır",
                            onClick = onOpenRemoveBg,
                            modifier = Modifier.weight(1f)
                        )
                        SelectStudioActionCard(
                            icon = Icons.Default.PersonSearch,
                            label = "Konuyu Seç",
                            onClick = { vm.selectSubject() },
                            modifier = Modifier.weight(1f)
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        SelectStudioActionCard(
                            icon = Icons.Default.Cloud,
                            label = "Gökyüzü Seç",
                            onClick = onOpenSelectSky,
                            modifier = Modifier.weight(1f)
                        )
                        SelectStudioActionCard(
                            icon = Icons.Default.CenterFocusWeak,
                            label = "Nesne Seçimi",
                            selected = state.activeTool == ActiveTool.SELECT_OBJECT,
                            onClick = { vm.setTool(ActiveTool.SELECT_OBJECT) },
                            modifier = Modifier.weight(1f)
                        )
                    }
                    SelectStudioActionCard(
                        icon = Icons.Default.TouchApp,
                        label = "Hızlı Seçim Fırçası",
                        selected = state.activeTool == ActiveTool.SELECT_QUICK,
                        onClick = { vm.setTool(ActiveTool.SELECT_QUICK) },
                        modifier = Modifier.fillMaxWidth()
                    )
                    SelectSegmentedBar(
                        labels = listOf("Yumuşak Kenar", "Keskin Kenar"),
                        selectedIndex = if (s.quickSelectEnhanceEdge) 0 else 1,
                        onSelect = { idx -> s.quickSelectEnhanceEdge = (idx == 0) }
                    )
                }

                // =============================================================
                // SEKME 1: MANUEL
                // =============================================================
                1 -> {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        SelectStudioActionCard(
                            icon = Icons.Default.AddCircleOutline,
                            label = "Seçim Fırçası",
                            selected = state.activeTool == ActiveTool.SELECT_BRUSH_ADD || state.activeTool == ActiveTool.SELECT_BRUSH_SUB,
                            onClick = { vm.setTool(ActiveTool.SELECT_BRUSH_ADD) },
                            modifier = Modifier.weight(1f)
                        )
                        SelectStudioActionCard(
                            icon = Icons.Default.Gesture,
                            label = "Kement",
                            selected = state.activeTool == ActiveTool.SELECT_LASSO,
                            onClick = { vm.setTool(ActiveTool.SELECT_LASSO) },
                            modifier = Modifier.weight(1f)
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        SelectStudioActionCard(
                            icon = Icons.Default.Attractions,
                            label = "Manyetik Kement",
                            selected = state.activeTool == ActiveTool.SELECT_MAGNETIC_LASSO,
                            onClick = { vm.setTool(ActiveTool.SELECT_MAGNETIC_LASSO) },
                            modifier = Modifier.weight(1f)
                        )
                        SelectStudioActionCard(
                            icon = Icons.Default.CropSquare,
                            label = "Kutu / Elips",
                            selected = state.activeTool == ActiveTool.SELECT_RECT,
                            onClick = { vm.setTool(ActiveTool.SELECT_RECT) },
                            modifier = Modifier.weight(1f)
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        SelectStudioActionCard(
                            icon = Icons.Default.AutoAwesome,
                            label = "Sihirli Değnek",
                            selected = state.activeTool == ActiveTool.SELECT_WAND,
                            onClick = { vm.setTool(ActiveTool.SELECT_WAND) },
                            modifier = Modifier.weight(1f)
                        )
                        SelectStudioActionCard(
                            icon = Icons.Default.SelectAll,
                            label = "Tümünü Seç",
                            onClick = { vm.selectAllCanvas() },
                            modifier = Modifier.weight(1f)
                        )
                    }

                    // Contextual bottom control strip based on active manual tool
                    when (state.activeTool) {
                        ActiveTool.SELECT_RECT -> {
                            SelectSegmentedBar(
                                labels = listOf("Kutu", "Elips"),
                                selectedIndex = if (state.selectEllipse) 1 else 0,
                                onSelect = { idx ->
                                    if ((idx == 1) != state.selectEllipse) vm.toggleSelectEllipse()
                                }
                            )
                        }
                        ActiveTool.SELECT_WAND -> {
                            CompactSliderRow(
                                label = "Tolerans",
                                valueText = "${state.wandTolerance.roundToInt()}",
                                value = state.wandTolerance,
                                range = 1f..200f,
                                defaultValue = 32f,
                                onChange = { vm.updateWandTolerance(it) }
                            )
                        }
                        ActiveTool.SELECT_QUICK, ActiveTool.SELECT_BRUSH_ADD, ActiveTool.SELECT_BRUSH_SUB, ActiveTool.BRUSH -> {
                            CompactSliderRow(
                                label = "Boyut",
                                valueText = "${state.brushSize.roundToInt()}px",
                                value = state.brushSize,
                                range = 4f..240f,
                                defaultValue = 28f,
                                onChange = { vm.updateBrush(size = it) }
                            )
                        }
                        else -> Unit
                    }
                }

                // =============================================================
                // SEKME 2: İNCELT (Temel | Kenar)
                // =============================================================
                2 -> {
                    if (!hasSelection) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .background(StudioV2Colors.AmberSoft)
                                .border(1.dp, StudioV2Colors.AmberBorder, RoundedCornerShape(10.dp))
                                .padding(horizontal = 10.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text(
                                text = "Önce bir alan seç",
                                fontSize = 11.sp,
                                color = StudioV2Colors.Amber,
                                fontWeight = FontWeight.Medium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f).padding(end = 8.dp)
                            )
                            Surface(
                                shape = RoundedCornerShape(8.dp),
                                color = StudioV2Colors.Amber,
                                modifier = Modifier
                                    .heightIn(min = 44.dp)
                                    .clickable { vm.selectSubject() }
                            ) {
                                Box(
                                    modifier = Modifier.padding(horizontal = 12.dp),
                                    contentAlignment = Alignment.Center
                                ) {
                                    Text("Konuyu Seç", fontSize = 11.sp, fontWeight = FontWeight.Bold, color = Color(0xFF111318))
                                }
                            }
                        }
                    }

                    SelectSegmentedBar(
                        labels = listOf("Temel", "Kenar", "Benzer"),
                        selectedIndex = refineSub,
                        onSelect = { refineSub = it }
                    )

                    if (refineSub == 0) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.Tune,
                                label = "Seçimi İncelt",
                                enabledLook = hasSelection,
                                onClick = onOpenSelectModify,
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.AutoAwesome,
                                label = "Seç ve Maskele",
                                enabledLook = hasSelection,
                                onClick = onOpenRefineEdge,
                                modifier = Modifier.weight(1f)
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.SwapHoriz,
                                label = "Ters Çevir",
                                enabledLook = hasSelection,
                                onClick = { vm.selectInverse() },
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.Transform,
                                label = "Seçimi Dönüştür",
                                enabledLook = hasSelection,
                                onClick = onOpenTransformSelection,
                                modifier = Modifier.weight(1f)
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.Gesture,
                                label = "Çalışma Yoluna Çevir",
                                enabledLook = hasSelection,
                                onClick = { vm.selectionToWorkPathPro(2f) },
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.Category,
                                label = "Vektör Şekle Çevir",
                                enabledLook = hasSelection,
                                onClick = { vm.selectionToShapeLayerPro(2f) },
                                modifier = Modifier.weight(1f)
                            )
                        }
                        SelectStudioActionCard(
                            icon = Icons.Default.Replay,
                            label = "Son Seçimi Geri Getir",
                            onClick = { vm.reselectPro() },
                            modifier = Modifier.fillMaxWidth()
                        )
                    } else if (refineSub == 1) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.BlurOn,
                                label = "Yumuşat (6px)",
                                enabledLook = hasSelection,
                                onClick = { vm.featherSelection(6f) },
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.UnfoldMore,
                                label = "Genişlet (+4px)",
                                enabledLook = hasSelection,
                                onClick = { vm.applyModifySelection("expand", 4f) },
                                modifier = Modifier.weight(1f)
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.UnfoldLess,
                                label = "Daralt (-4px)",
                                enabledLook = hasSelection,
                                onClick = { vm.applyModifySelection("contract", 4f) },
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.AutoAwesome,
                                label = "Seç ve Maskele",
                                enabledLook = hasSelection,
                                onClick = onOpenRefineEdge,
                                modifier = Modifier.weight(1f)
                            )
                        }
                    } else {
                        CompactSliderRow(
                            label = "Tolerans",
                            valueText = "${growTol.roundToInt()}",
                            value = growTol,
                            range = 0f..100f,
                            defaultValue = 32f,
                            onChange = { growTol = it }
                        )
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(min = 44.dp)
                                .clip(RoundedCornerShape(10.dp))
                                .background(Color(0xFF191D26))
                                .border(1.dp, Color(0x22FFFFFF), RoundedCornerShape(10.dp))
                                .padding(horizontal = 10.dp, vertical = 4.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                text = "Tüm Katmanlar",
                                fontSize = 11.5.sp,
                                fontWeight = FontWeight.SemiBold,
                                color = StudioV2Colors.TextPrimary
                            )
                            Switch(
                                checked = sampleAll,
                                onCheckedChange = { sampleAll = it },
                                colors = SwitchDefaults.colors(
                                    checkedThumbColor = Color(0xFF111318),
                                    checkedTrackColor = StudioV2Colors.Amber
                                )
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.OpenInFull,
                                label = "Bitişik Büyüt (Grow)",
                                enabledLook = hasSelection,
                                onClick = {
                                    vm.applyGrowOrSimilarSelection(
                                        similar = false,
                                        tolerance = growTol,
                                        sampleAllLayers = sampleAll
                                    )
                                },
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.Colorize,
                                label = "Benzer Renkler (Similar)",
                                enabledLook = hasSelection,
                                onClick = {
                                    vm.applyGrowOrSimilarSelection(
                                        similar = true,
                                        tolerance = growTol,
                                        sampleAllLayers = sampleAll
                                    )
                                },
                                modifier = Modifier.weight(1f)
                            )
                        }
                    }
                }

                // =============================================================
                // SEKME 3: MASKE (Katman | Özellik | Vektör)
                // =============================================================
                3 -> {
                    SelectSegmentedBar(
                        labels = listOf("Katman", "Özellik", "Vektör"),
                        selectedIndex = maskSub,
                        onSelect = { maskSub = it }
                    )

                    if (maskSub == 0) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .background(Color(0xFF191D26))
                                .border(
                                    1.dp,
                                    if (state.quickMaskMode) StudioV2Colors.AmberBorder else Color(0x22FFFFFF),
                                    RoundedCornerShape(10.dp)
                                )
                                .padding(horizontal = 10.dp, vertical = 4.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                Icon(
                                    imageVector = Icons.Default.Masks,
                                    contentDescription = "Hızlı Maske",
                                    tint = if (state.quickMaskMode) Color(0xFFFF6B6B) else StudioV2Colors.TextPrimary,
                                    modifier = Modifier.size(18.dp)
                                )
                                Text(
                                    text = "Hızlı Maske (Q)",
                                    fontSize = 11.5.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    color = StudioV2Colors.TextPrimary
                                )
                            }
                            Switch(
                                checked = state.quickMaskMode,
                                onCheckedChange = { vm.toggleQuickMaskMode(it) },
                                colors = SwitchDefaults.colors(
                                    checkedThumbColor = Color(0xFF111318),
                                    checkedTrackColor = StudioV2Colors.Amber
                                )
                            )
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.FilterFrames,
                                label = "Katmana Maskele",
                                enabledLook = hasSelection,
                                onClick = { vm.addLayerMask("revealSelection") },
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.ContentCut,
                                label = "Katmana Kes",
                                enabledLook = hasSelection,
                                onClick = { vm.layerViaCutPro() },
                                modifier = Modifier.weight(1f)
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.Layers,
                                label = "Birleştirip Kopyala",
                                onClick = { vm.copyMergedToNewLayerPro() },
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.Close,
                                label = "Seçimi Bırak",
                                enabledLook = hasSelection,
                                onClick = { vm.deselect() },
                                modifier = Modifier.weight(1f)
                            )
                        }

                        Text(
                            text = "Maske Oluştur & Yönet",
                            fontSize = 10.5.sp,
                            fontWeight = FontWeight.Bold,
                            color = StudioV2Colors.TextMuted,
                            modifier = Modifier.padding(top = 2.dp, start = 2.dp)
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.Visibility,
                                label = "Seçimi Göster",
                                enabledLook = hasSelection,
                                onClick = { vm.addLayerMask("revealSelection") },
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.VisibilityOff,
                                label = "Seçimi Gizle",
                                enabledLook = hasSelection,
                                onClick = { vm.maskHideSelection() },
                                modifier = Modifier.weight(1f)
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.CheckBoxOutlineBlank,
                                label = "Beyaz Maske (Tümü)",
                                onClick = { vm.addLayerMask("revealAll") },
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.IndeterminateCheckBox,
                                label = "Siyah Maske (Gizle)",
                                onClick = { vm.addLayerMask("hideAll") },
                                modifier = Modifier.weight(1f)
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.Opacity,
                                label = "Şeffaflıktan",
                                onClick = { vm.maskFromTransparency() },
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.AutoAwesome,
                                label = "Tüm Nesneleri Maskele",
                                onClick = { vm.maskAllObjects() },
                                modifier = Modifier.weight(1f)
                            )
                        }

                        if (activeLayer?.hasMask == true) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                SelectStudioActionCard(
                                    icon = if (activeLayer.maskEnabled) Icons.Default.Visibility else Icons.Default.VisibilityOff,
                                    label = if (activeLayer.maskEnabled) "Maske Açık" else "Maske Kapalı",
                                    selected = activeLayer.maskEnabled,
                                    onClick = { vm.toggleLayerMaskEnabled(activeLayer.id, !activeLayer.maskEnabled) },
                                    modifier = Modifier.weight(1f)
                                )
                                SelectStudioActionCard(
                                    icon = Icons.Default.InvertColors,
                                    label = "Ters Çevir",
                                    onClick = { vm.invertActiveLayerMask() },
                                    modifier = Modifier.weight(1f)
                                )
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                SelectStudioActionCard(
                                    icon = Icons.Default.Check,
                                    label = "Maskeyi Uygula",
                                    onClick = {
                                        if (state.maskViewMode != "off") vm.setMaskViewMode("off")
                                        vm.applyActiveLayerMask()
                                    },
                                    modifier = Modifier.weight(1f)
                                )
                                SelectStudioActionCard(
                                    icon = Icons.Default.DeleteOutline,
                                    label = "Maskeyi Sil",
                                    onClick = {
                                        if (state.maskViewMode != "off") vm.setMaskViewMode("off")
                                        vm.deleteActiveLayerMask()
                                    },
                                    modifier = Modifier.weight(1f)
                                )
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                SelectStudioActionCard(
                                    icon = Icons.Default.Link,
                                    label = "Maske Zinciri",
                                    onClick = { vm.toggleLayerMaskLinkedPro() },
                                    modifier = Modifier.weight(1f)
                                )
                                SelectStudioActionCard(
                                    icon = Icons.Default.DriveFileMove,
                                    label = "Maskeyi Aktar",
                                    enabledLook = state.layers.count { it.id != activeLayer.id && !it.isGroup } > 0,
                                    onClick = {
                                        if (state.layers.any { it.id != activeLayer.id && !it.isGroup }) {
                                            showMoveMaskDialog = true
                                        } else {
                                            vm.showActionHud("Maskeyi aktaracak başka katman yok")
                                        }
                                    },
                                    modifier = Modifier.weight(1f)
                                )
                            }
                        }
                    } else if (maskSub == 1) {
                        if (activeLayer?.hasMask != true) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(StudioV2Colors.AmberSoft)
                                    .border(1.dp, StudioV2Colors.AmberBorder, RoundedCornerShape(10.dp))
                                    .padding(horizontal = 10.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Text(
                                    text = "Aktif katmanda maske yok",
                                    fontSize = 11.sp,
                                    color = StudioV2Colors.Amber,
                                    fontWeight = FontWeight.Medium,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f).padding(end = 8.dp)
                                )
                                Surface(
                                    shape = RoundedCornerShape(8.dp),
                                    color = StudioV2Colors.Amber,
                                    modifier = Modifier
                                        .heightIn(min = 44.dp)
                                        .clickable {
                                            vm.addLayerMask(if (hasSelection) "revealSelection" else "revealAll")
                                        }
                                ) {
                                    Box(
                                        modifier = Modifier.padding(horizontal = 12.dp),
                                        contentAlignment = Alignment.Center
                                    ) {
                                        Text("Maske Ekle", fontSize = 11.sp, fontWeight = FontWeight.Bold, color = Color(0xFF111318))
                                    }
                                }
                            }
                        }

                        val viewIdx = when (state.maskViewMode) {
                            "overlay", "rubylith" -> 1
                            "gray", "maskOnly" -> 2
                            else -> 0
                        }
                        SelectSegmentedBar(
                            labels = listOf("Normal", "Kırmızı", "Siyah/Beyaz"),
                            selectedIndex = viewIdx,
                            onSelect = { idx ->
                                if (idx == viewIdx) return@SelectSegmentedBar
                                when (idx) {
                                    0 -> vm.setMaskViewMode("off")
                                    1 -> vm.setMaskViewMode("toggleOverlay")
                                    else -> vm.setMaskViewMode("toggleGray")
                                }
                            }
                        )

                        CompactSliderRow(
                            label = "Yoğunluk",
                            valueText = "${s.maskDensity.roundToInt()}%",
                            value = s.maskDensity,
                            range = 0f..100f,
                            defaultValue = 100f,
                            onChange = {
                                s.maskDensity = it
                                vm.updateProxyMaskProps(s.maskDensity, s.maskFeather)
                            }
                        )
                        CompactSliderRow(
                            label = "Yumuşatma",
                            valueText = "${s.maskFeather.roundToInt()}px",
                            value = s.maskFeather,
                            range = 0f..100f,
                            defaultValue = 0f,
                            onChange = {
                                s.maskFeather = it
                                vm.updateProxyMaskProps(s.maskDensity, s.maskFeather)
                            }
                        )
                        Surface(
                            shape = RoundedCornerShape(10.dp),
                            color = StudioV2Colors.Amber,
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(min = 44.dp)
                                .alpha(if (activeLayer?.hasMask == true) 1f else 0.5f)
                                .clickable {
                                    vm.applyLayerMaskProps(s.maskDensity, s.maskFeather) {
                                        if (inMaskPropsTab && activeLayer?.hasMask == true) {
                                            vm.beginProxyPreview()
                                            maskProxyActive = true
                                        }
                                    }
                                }
                        ) {
                            Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(horizontal = 12.dp)) {
                                Text(
                                    text = "Özellikleri Uygula",
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = Color(0xFF111318)
                                )
                            }
                        }
                    } else {
                        SelectStudioActionCard(
                            icon = Icons.Default.CropFree,
                            label = "Vektör Maske Pro",
                            onClick = onOpenVectorMask,
                            modifier = Modifier.fillMaxWidth()
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.Visibility,
                                label = "Tümünü Göster",
                                onClick = { vm.vectorMaskActionPro("revealAll") { reloadVectorMaskInfo() } },
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.VisibilityOff,
                                label = "Tümünü Gizle",
                                onClick = { vm.vectorMaskActionPro("hideAll") { reloadVectorMaskInfo() } },
                                modifier = Modifier.weight(1f)
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.Gesture,
                                label = "Yoldan Maske",
                                onClick = { vm.vectorMaskActionPro("currentPath") { reloadVectorMaskInfo() } },
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.InvertColors,
                                label = "Ters Çevir",
                                onClick = { vm.vectorMaskActionPro("invert") { reloadVectorMaskInfo() } },
                                modifier = Modifier.weight(1f)
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = if (vmEnabled) Icons.Default.Visibility else Icons.Default.VisibilityOff,
                                label = if (vmExists && !vmEnabled) "Vektör Kapalı" else "Açık / Kapalı",
                                selected = vmExists && vmEnabled,
                                onClick = { vm.vectorMaskActionPro("toggleEnabled") { reloadVectorMaskInfo() } },
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.Link,
                                label = "Zincir Bağla/Ayır",
                                selected = vmExists && vmLinked,
                                onClick = { vm.vectorMaskActionPro("toggleLinked") { reloadVectorMaskInfo() } },
                                modifier = Modifier.weight(1f)
                            )
                        }
                        CompactSliderRow(
                            label = "Vektör Yoğunluk",
                            valueText = "${s.vectorMaskDensity.roundToInt()}%",
                            value = s.vectorMaskDensity,
                            range = 0f..100f,
                            defaultValue = 100f,
                            onChange = { s.vectorMaskDensity = it }
                        )
                        CompactSliderRow(
                            label = "Vektör Yumuşatma",
                            valueText = "${s.vectorMaskFeather.roundToInt()}px",
                            value = s.vectorMaskFeather,
                            range = 0f..100f,
                            defaultValue = 0f,
                            onChange = { s.vectorMaskFeather = it }
                        )
                        Surface(
                            shape = RoundedCornerShape(10.dp),
                            color = StudioV2Colors.Amber,
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(min = 44.dp)
                                .clickable {
                                    vm.editVectorMaskPropsPro(s.vectorMaskDensity, s.vectorMaskFeather)
                                }
                        ) {
                            Box(contentAlignment = Alignment.Center, modifier = Modifier.padding(horizontal = 12.dp)) {
                                Text(
                                    text = "Vektör Ayarını Uygula",
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = Color(0xFF111318)
                                )
                            }
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.Gesture,
                                label = "Yoldan Seçim Yap",
                                onClick = { vm.vectorPathSelectionPro("replace") },
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.FilterFrames,
                                label = "Maskeyi Ters Çevir",
                                onClick = { vm.invertActiveLayerMask() },
                                modifier = Modifier.weight(1f)
                            )
                        }
                    }
                }

                // =============================================================
                // SEKME 4: GELİŞMİŞ (Araçlar | Kayıtlı)
                // =============================================================
                else -> {
                    SelectSegmentedBar(
                        labels = listOf("Araçlar", "Kayıtlı"),
                        selectedIndex = advSub,
                        onSelect = { advSub = it }
                    )

                    if (advSub == 0) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.Colorize,
                                label = "Renk Aralığı",
                                onClick = onOpenColorRange,
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.CenterFocusWeak,
                                label = "Odak Alanı Seç",
                                onClick = onOpenFocusArea,
                                modifier = Modifier.weight(1f)
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            SelectStudioActionCard(
                                icon = Icons.Default.WbSunny,
                                label = "Işıklılığı Seç",
                                onClick = { vm.loadLuminositySelectionPro() },
                                modifier = Modifier.weight(1f)
                            )
                            SelectStudioActionCard(
                                icon = Icons.Default.Opacity,
                                label = "Renkten Şeffaflığa",
                                onClick = onOpenColorToAlpha,
                                modifier = Modifier.weight(1f)
                            )
                        }
                    } else {
                        Surface(
                            shape = RoundedCornerShape(10.dp),
                            color = StudioV2Colors.Amber,
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(min = 44.dp)
                                .alpha(if (hasSelection) 1f else 0.5f)
                                .clickable {
                                    if (!hasSelection) {
                                        vm.showActionHud("Önce kaydedilecek bir alan seçin")
                                    } else {
                                        saveChannelName = "Seçim ${savedChannels.size + 1}"
                                        showSaveChannelDialog = true
                                    }
                                }
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.Center
                            ) {
                                Icon(
                                    imageVector = Icons.Default.BookmarkAdd,
                                    contentDescription = "Seçimi Kaydet",
                                    tint = Color(0xFF111318),
                                    modifier = Modifier.size(17.dp)
                                )
                                Spacer(Modifier.width(6.dp))
                                Text(
                                    text = "+ Seçimi Kaydet",
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = Color(0xFF111318)
                                )
                            }
                        }

                        if (savedChannels.isEmpty()) {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(Color(0xFF191D26))
                                    .border(1.dp, Color(0x18FFFFFF), RoundedCornerShape(10.dp))
                                    .padding(horizontal = 12.dp, vertical = 12.dp)
                            ) {
                                Text(
                                    text = "Aktif seçimi alfa kanalı olarak kaydedip daha sonra tek dokunuşla geri yükleyebilirsin.",
                                    fontSize = 11.sp,
                                    color = StudioV2Colors.TextMuted,
                                    lineHeight = 15.sp
                                )
                            }
                        } else {
                            savedChannels.forEach { ch ->
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .heightIn(min = 44.dp)
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(Color(0xFF191D26))
                                        .border(1.dp, Color(0x22FFFFFF), RoundedCornerShape(10.dp))
                                        .padding(start = 10.dp, end = 4.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                                ) {
                                    Row(
                                        modifier = Modifier
                                            .weight(1f)
                                            .heightIn(min = 44.dp)
                                            .clickable { vm.loadChannelAsSelectionPro(ch.name, invert = false) },
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                                    ) {
                                        Icon(
                                            imageVector = Icons.Default.Bookmark,
                                            contentDescription = ch.name,
                                            tint = StudioV2Colors.Amber,
                                            modifier = Modifier.size(16.dp)
                                        )
                                        Text(
                                            text = ch.name,
                                            fontSize = 11.5.sp,
                                            fontWeight = FontWeight.SemiBold,
                                            color = StudioV2Colors.TextPrimary,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                    }
                                    Surface(
                                        shape = RoundedCornerShape(8.dp),
                                        color = Color(0xFF232836),
                                        border = BorderStroke(1.dp, Color(0x24FFFFFF)),
                                        modifier = Modifier
                                            .heightIn(min = 44.dp)
                                            .clickable { vm.loadChannelAsSelectionPro(ch.name, invert = true) }
                                    ) {
                                        Box(
                                            modifier = Modifier.padding(horizontal = 10.dp),
                                            contentAlignment = Alignment.Center
                                        ) {
                                            Text(
                                                text = "Ters",
                                                fontSize = 11.sp,
                                                fontWeight = FontWeight.SemiBold,
                                                color = StudioV2Colors.TextPrimary
                                            )
                                        }
                                    }
                                    IconButton(
                                        onClick = {
                                            vm.deleteChannelPro(ch.name) { reloadSavedChannels() }
                                        },
                                        modifier = Modifier.size(44.dp)
                                    ) {
                                        Icon(
                                            imageVector = Icons.Default.Close,
                                            contentDescription = "Sil",
                                            tint = StudioV2Colors.TextMuted,
                                            modifier = Modifier.size(18.dp)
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

    if (showSaveChannelDialog) {
        AlertDialog(
            onDismissRequest = { showSaveChannelDialog = false },
            modifier = Modifier.imePadding(),
            containerColor = Color(0xFF191D26),
            title = {
                Text(
                    text = "Seçimi Kanal Olarak Kaydet",
                    color = Color.White,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold
                )
            },
            text = {
                OutlinedTextField(
                    value = saveChannelName,
                    onValueChange = { saveChannelName = it },
                    singleLine = true,
                    label = { Text("Kanal Adı", color = StudioV2Colors.TextMuted) },
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedTextColor = Color.White,
                        unfocusedTextColor = Color.White,
                        focusedBorderColor = StudioV2Colors.Amber,
                        unfocusedBorderColor = Color(0x33FFFFFF)
                    ),
                    modifier = Modifier.fillMaxWidth()
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val trimmed = saveChannelName.trim().ifBlank { "Seçim ${savedChannels.size + 1}" }
                        showSaveChannelDialog = false
                        vm.saveSelectionAsChannelPro(trimmed) { reloadSavedChannels() }
                    },
                    modifier = Modifier.heightIn(min = 44.dp)
                ) {
                    Text("Kaydet", color = StudioV2Colors.Amber, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(
                    onClick = { showSaveChannelDialog = false },
                    modifier = Modifier.heightIn(min = 44.dp)
                ) {
                    Text("İptal", color = StudioV2Colors.TextMuted)
                }
            }
        )
    }

    if (showMoveMaskDialog && activeLayer != null) {
        val candidates = state.layers.filter { it.id != activeLayer.id && !it.isGroup }
        AlertDialog(
            onDismissRequest = { showMoveMaskDialog = false },
            modifier = Modifier.imePadding(),
            containerColor = Color(0xFF191D26),
            title = {
                Text(
                    text = "Maskeyi Başka Katmana Aktar",
                    color = Color.White,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold
                )
            },
            text = {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 260.dp)
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    candidates.forEach { target ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(min = 44.dp)
                                .clip(RoundedCornerShape(10.dp))
                                .background(Color(0xFF232836))
                                .padding(horizontal = 10.dp, vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            Text(
                                text = target.name,
                                color = Color.White,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Medium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f)
                            )
                            TextButton(
                                onClick = {
                                    showMoveMaskDialog = false
                                    vm.moveLayerMaskToPro(target.id, copy = false)
                                },
                                modifier = Modifier.heightIn(min = 44.dp)
                            ) {
                                Text("Taşı", color = StudioV2Colors.Amber, fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
                            }
                            TextButton(
                                onClick = {
                                    showMoveMaskDialog = false
                                    vm.moveLayerMaskToPro(target.id, copy = true)
                                },
                                modifier = Modifier.heightIn(min = 44.dp)
                            ) {
                                Text("Kopyala", color = Color(0xFF6EE7B7), fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
                            }
                        }
                    }
                }
            },
            confirmButton = {},
            dismissButton = {
                TextButton(
                    onClick = { showMoveMaskDialog = false },
                    modifier = Modifier.heightIn(min = 44.dp)
                ) {
                    Text("Kapat", color = StudioV2Colors.TextMuted)
                }
            }
        )
    }
}
