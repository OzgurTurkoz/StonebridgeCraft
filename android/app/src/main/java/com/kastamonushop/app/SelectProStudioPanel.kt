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
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.ChannelItem
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.deleteChannelPro
import com.kastamonushop.app.viewmodel.defineBrushFromSelectionPro
import com.kastamonushop.app.viewmodel.nextUniqueStampBrushName
import com.kastamonushop.app.viewmodel.loadChannelAsSelectionPro
import com.kastamonushop.app.viewmodel.loadLuminositySelectionPro
import com.kastamonushop.app.viewmodel.moveLayerMaskToPro
import com.kastamonushop.app.viewmodel.saveSelectionAsChannelPro
import com.kastamonushop.app.viewmodel.selectAllCanvas
import com.kastamonushop.app.viewmodel.selectSubjectAi
import com.kastamonushop.app.viewmodel.setSelectCombineMode
import com.kastamonushop.app.viewmodel.toggleRuler
import com.kastamonushop.app.viewmodel.toggleSelectEllipse
import com.kastamonushop.app.viewmodel.updateBrush
import com.kastamonushop.app.viewmodel.updateWandTolerance
import com.kastamonushop.app.viewmodel.getVectorMaskInfoAsync
import com.kastamonushop.app.viewmodel.listChannelsAsync
import kotlin.math.roundToInt

// =============================================================================
// SEÇ & MASKELE STÜDYOSU (v2.9.80 Final — Lightroom / CapCut Tarzı 3 Katmanlı Tuş Takımı)
// =============================================================================

@Composable
internal fun StudioIconToolItem(
    icon: ImageVector,
    label: String,
    selected: Boolean = false,
    enabledLook: Boolean = true,
    destructive: Boolean = false,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val iconTint = when {
        selected -> StudioV2Colors.Amber
        destructive -> Color(0xFFFF8A8A)
        else -> StudioV2Colors.TextPrimary
    }
    val labelColor = when {
        selected -> StudioV2Colors.Amber
        destructive -> Color(0xFFFFA8A8)
        else -> StudioV2Colors.TextPrimary
    }
    val circleBg = when {
        selected -> StudioV2Colors.AmberSoft
        destructive -> Color(0x1AFF5252)
        else -> Color(0x14FFFFFF)
    }

    Column(
        modifier = modifier
            .widthIn(min = 62.dp, max = 74.dp)
            .heightIn(min = 60.dp)
            .clip(RoundedCornerShape(10.dp))
            .alpha(if (enabledLook) 1f else 0.48f)
            .clickable(onClick = onClick)
            .padding(horizontal = 3.dp, vertical = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        Box(
            modifier = Modifier
                .size(38.dp)
                .clip(CircleShape)
                .background(circleBg)
                .then(
                    if (selected) Modifier.border(1.2.dp, StudioV2Colors.Amber, CircleShape)
                    else Modifier
                ),
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = icon,
                contentDescription = label,
                tint = iconTint,
                modifier = Modifier.size(21.dp)
            )
        }
        Text(
            text = label,
            fontSize = 10.5.sp,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
            color = labelColor,
            maxLines = 1,
            softWrap = false,
            textAlign = TextAlign.Center,
            overflow = TextOverflow.Ellipsis
        )
    }
}

@Composable
internal fun FadedIconToolStrip(
    modifier: Modifier = Modifier,
    content: @Composable RowScope.() -> Unit
) {
    Box(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 64.dp)
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(end = 18.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically,
            content = content
        )
        Box(
            modifier = Modifier
                .align(Alignment.CenterEnd)
                .width(18.dp)
                .height(64.dp)
                .background(
                    Brush.horizontalGradient(
                        colors = listOf(Color.Transparent, Color(0xE6101319))
                    )
                )
        )
    }
}

@Composable
internal fun SelectInlineSubTabs(
    labels: List<String>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier
) {
    Row(
        modifier = modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        labels.forEachIndexed { idx, label ->
            val sel = idx == selectedIndex
            Box(
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 44.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(if (sel) StudioV2Colors.AmberSoft else Color(0x0DFFFFFF))
                    .clickable { onSelect(idx) }
                    .padding(horizontal = 8.dp),
                contentAlignment = Alignment.Center
            ) {
                Text(
                    text = label,
                    fontSize = 11.sp,
                    fontWeight = if (sel) FontWeight.Bold else FontWeight.Medium,
                    color = if (sel) StudioV2Colors.Amber else StudioV2Colors.TextMuted,
                    maxLines = 1,
                    softWrap = false,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
    }
}

@Composable
private fun SelectCompactDualPill(
    leftLabel: String,
    rightLabel: String,
    rightSelected: Boolean,
    onSelectLeft: () -> Unit,
    onSelectRight: () -> Unit,
    modifier: Modifier = Modifier
) {
    Row(
        modifier = modifier
            .clip(RoundedCornerShape(10.dp))
            .background(Color(0x18FFFFFF))
            .padding(2.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Box(
            modifier = Modifier
                .heightIn(min = 38.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(if (!rightSelected) StudioV2Colors.AmberSoft else Color.Transparent)
                .clickable(onClick = onSelectLeft)
                .padding(horizontal = 9.dp),
            contentAlignment = Alignment.Center
        ) {
            Text(
                text = leftLabel,
                fontSize = 10.5.sp,
                fontWeight = if (!rightSelected) FontWeight.Bold else FontWeight.Medium,
                color = if (!rightSelected) StudioV2Colors.Amber else StudioV2Colors.TextMuted,
                maxLines = 1,
                softWrap = false
            )
        }
        Box(
            modifier = Modifier
                .heightIn(min = 38.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(if (rightSelected) StudioV2Colors.AmberSoft else Color.Transparent)
                .clickable(onClick = onSelectRight)
                .padding(horizontal = 9.dp),
            contentAlignment = Alignment.Center
        ) {
            Text(
                text = rightLabel,
                fontSize = 10.5.sp,
                fontWeight = if (rightSelected) FontWeight.Bold else FontWeight.Medium,
                color = if (rightSelected) StudioV2Colors.Amber else StudioV2Colors.TextMuted,
                maxLines = 1,
                softWrap = false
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
    onOpenAiBgRemove: () -> Unit = {},
    onOpenContentAwareFill: () -> Unit = {},
    onOpenContentAwareMove: () -> Unit = {},
    onOpenLayerMatting: () -> Unit = {},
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

    LaunchedEffect(Unit) {
        reloadSavedChannels()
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

    val context = LocalContext.current
    val hasSelection = state.selectionBounds != null
    val isRectMode = state.activeTool == ActiveTool.SELECT_RECT
    val isSubMode = when {
        state.quickMaskMode -> state.colorHex.equals("#000000", ignoreCase = true)
        state.activeTool == ActiveTool.SELECT_BRUSH_SUB -> true
        else -> false
    }
    val isInteractiveDrawTool = state.quickMaskMode ||
        state.activeTool == ActiveTool.SELECT_QUICK ||
        state.activeTool == ActiveTool.SELECT_BRUSH_ADD ||
        state.activeTool == ActiveTool.SELECT_BRUSH_SUB ||
        state.activeTool == ActiveTool.SELECT_AI_ERASER ||
        state.activeTool == ActiveTool.SELECT_LASSO ||
        state.activeTool == ActiveTool.SELECT_MAGNETIC_LASSO ||
        state.activeTool == ActiveTool.SELECT_RECT

    val activeToolShortLabel = when {
        state.quickMaskMode -> "Hızlı Maske"
        state.activeTool == ActiveTool.SELECT_QUICK -> "Hızlı Seçim"
        state.activeTool == ActiveTool.SELECT_BRUSH_ADD -> "Seçim Fırçası"
        state.activeTool == ActiveTool.SELECT_BRUSH_SUB -> "Seçimden Sil"
        state.activeTool == ActiveTool.SELECT_AI_ERASER -> "AI Akıllı Silgi"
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
            IconButton(onClick = onClose, modifier = Modifier.size(48.dp)) {
                Icon(
                    imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                    contentDescription = "Geri",
                    tint = Color.White,
                    modifier = Modifier.size(20.dp)
                )
            }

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
    // GENİŞLETİLMİŞ 3 KATMANLI MİMARİ (ÜST BAĞLAM → ORTA İKON ŞERİDİ → ALT BAŞPARMAK BAR)
    // =========================================================================
    val categoryNames = remember { listOf("Akıllı", "Manuel", "İncelt", "Maske", "Gelişmiş") }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 10.dp, vertical = 6.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        // ---------------------------------------------------------------------
        // KATMAN 1: ÜST İNCE BAĞLAM ŞERİDİ (40-44dp, sadece aktif araca/sekmeye göre)
        // ---------------------------------------------------------------------
        val showNoSelBanner = !hasSelection && (mainTab == 2 || (mainTab == 3 && maskSub == 0))
        if (showNoSelBanner) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 42.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(StudioV2Colors.AmberSoft)
                    .padding(horizontal = 10.dp, vertical = 3.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Text(
                    text = "Önce alan seç",
                    fontSize = 11.sp,
                    color = StudioV2Colors.Amber,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f).padding(end = 8.dp)
                )
                Surface(
                    shape = RoundedCornerShape(8.dp),
                    color = StudioV2Colors.Amber,
                    modifier = Modifier
                        .heightIn(min = 36.dp)
                        .clickable { vm.selectSubjectAi(context) }
                ) {
                    Box(
                        modifier = Modifier.padding(horizontal = 10.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text("Konuyu Seç", fontSize = 11.sp, fontWeight = FontWeight.Bold, color = Color(0xFF111318))
                    }
                }
            }
        } else if (isInteractiveDrawTool && (mainTab == 0 || mainTab == 1)) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 42.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(Color(0x14FFFFFF))
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 8.dp, vertical = 2.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                if (state.activeTool != ActiveTool.SELECT_AI_ERASER) {
                    SelectCompactDualPill(
                        leftLabel = if (isRectMode) "Kutu" else "Ekle +",
                        rightLabel = if (isRectMode) "Elips" else "Sil -",
                        rightSelected = if (isRectMode) state.selectEllipse else isSubMode,
                        onSelectLeft = {
                            when {
                                isRectMode -> if (state.selectEllipse) vm.toggleSelectEllipse()
                                state.quickMaskMode -> {
                                    vm.updateBrush(colorHex = "#FFFFFF")
                                    vm.setTool(ActiveTool.BRUSH)
                                }
                                else -> vm.setTool(lastAddTool)
                            }
                        },
                        onSelectRight = {
                            when {
                                isRectMode -> if (!state.selectEllipse) vm.toggleSelectEllipse()
                                state.quickMaskMode -> {
                                    vm.updateBrush(colorHex = "#000000")
                                    vm.setTool(ActiveTool.BRUSH)
                                }
                                else -> vm.setTool(ActiveTool.SELECT_BRUSH_SUB)
                            }
                        }
                    )
                } else {
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .background(Color(0x28FF5252))
                            .padding(horizontal = 10.dp, vertical = 6.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = "Akıllı Silgi • Silme Modu",
                            color = Color(0xFFFF8A80),
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                }
                if (isRectMode) {
                    val combineMode = when {
                        state.selectSubtractMode -> "subtract"
                        state.selectAddMode -> "add"
                        else -> "replace"
                    }
                    listOf(
                        "replace" to "Yeni",
                        "add" to "Ekle+",
                        "subtract" to "Sil-"
                    ).forEach { (key, lbl) ->
                        ProPill(
                            selected = combineMode == key,
                            onClick = { vm.setSelectCombineMode(key) },
                            label = { Text(lbl, fontSize = 10.5.sp) }
                        )
                    }
                }
                if (state.activeTool == ActiveTool.SELECT_QUICK) {
                    SelectCompactDualPill(
                        leftLabel = "Yumuşak",
                        rightLabel = "Keskin",
                        rightSelected = !s.quickSelectEnhanceEdge,
                        onSelectLeft = { s.quickSelectEnhanceEdge = true },
                        onSelectRight = { s.quickSelectEnhanceEdge = false }
                    )
                }
                if (state.activeTool == ActiveTool.SELECT_BRUSH_ADD ||
                    state.activeTool == ActiveTool.SELECT_BRUSH_SUB ||
                    state.activeTool == ActiveTool.SELECT_QUICK ||
                    state.activeTool == ActiveTool.SELECT_AI_ERASER
                ) {
                    ProPill(
                        selected = state.rulerEnabled,
                        onClick = { vm.toggleRuler() },
                        label = {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(3.dp)
                            ) {
                                Icon(
                                    Icons.Default.Straighten,
                                    contentDescription = "Cetvel",
                                    modifier = Modifier.size(13.dp)
                                )
                                Text("Cetvel", fontSize = 10.5.sp)
                            }
                        }
                    )
                }
                if (hasSelection) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                        modifier = Modifier.padding(start = 2.dp)
                    ) {
                        Box(
                            modifier = Modifier
                                .size(7.dp)
                                .clip(CircleShape)
                                .background(Color(0xFF34D399))
                        )
                        Text(
                            text = "Seçim Aktif",
                            fontSize = 10.5.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = Color(0xFF6EE7B7),
                            maxLines = 1,
                            softWrap = false
                        )
                    }
                }
            }
        } else if (mainTab == 1 && state.activeTool == ActiveTool.SELECT_WAND) {
            CompactSliderRow(
                label = "Tolerans",
                valueText = "${state.wandTolerance.roundToInt()}",
                value = state.wandTolerance,
                range = 1f..200f,
                defaultValue = 32f,
                onChange = { vm.updateWandTolerance(it) }
            )
        }

        // Brush size compact strip when brush-based selection tools are active on Manuel tab
        if ((mainTab == 0 && (state.activeTool == ActiveTool.SELECT_QUICK || state.activeTool == ActiveTool.SELECT_AI_ERASER)) || (mainTab == 1 && (state.activeTool == ActiveTool.SELECT_BRUSH_ADD || state.activeTool == ActiveTool.SELECT_BRUSH_SUB || state.activeTool == ActiveTool.SELECT_QUICK || state.activeTool == ActiveTool.SELECT_AI_ERASER))) {
            CompactSliderRow(
                label = "Boyut",
                valueText = "${state.brushSize.roundToInt()}px",
                value = state.brushSize,
                range = 4f..240f,
                defaultValue = 28f,
                onChange = { vm.updateBrush(size = it) }
            )
        }

        // ---------------------------------------------------------------------
        // KATMAN 2: ORTA SATIR — KENARLIKSIZ YATAY İKONLU ARAÇ ŞERİDİ & ALT SEKMELER
        // ---------------------------------------------------------------------
        when (mainTab) {
            // =================================================================
            // SEKME 0: AKILLI
            // =================================================================
            0 -> {
                FadedIconToolStrip {
                    StudioIconToolItem(
                        icon = Icons.Default.TouchApp,
                        label = "Hızlı Seçim",
                        selected = state.activeTool == ActiveTool.SELECT_QUICK,
                        onClick = { vm.setTool(ActiveTool.SELECT_QUICK) }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.PersonSearch,
                        label = "Konuyu Seç",
                        onClick = { vm.selectSubjectAi(context) }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.AutoFixNormal,
                        label = "Akıllı Silgi",
                        selected = state.activeTool == ActiveTool.SELECT_AI_ERASER,
                        onClick = { vm.setTool(ActiveTool.SELECT_AI_ERASER) }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.AutoFixHigh,
                        label = "Arka Plan",
                        onClick = onOpenRemoveBg
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.AutoAwesome,
                        label = "AI Arka Plan",
                        onClick = onOpenAiBgRemove
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.CenterFocusWeak,
                        label = "Nesne Seç",
                        selected = state.activeTool == ActiveTool.SELECT_OBJECT,
                        onClick = { vm.setTool(ActiveTool.SELECT_OBJECT) }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.Cloud,
                        label = "Gökyüzü",
                        onClick = onOpenSelectSky
                    )
                }
            }

            // =================================================================
            // SEKME 1: MANUEL
            // =================================================================
            1 -> {
                FadedIconToolStrip {
                    StudioIconToolItem(
                        icon = Icons.Default.AddCircleOutline,
                        label = "Fırça",
                        selected = state.activeTool == ActiveTool.SELECT_BRUSH_ADD || state.activeTool == ActiveTool.SELECT_BRUSH_SUB,
                        onClick = { vm.setTool(ActiveTool.SELECT_BRUSH_ADD) }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.AutoFixNormal,
                        label = "Akıllı Silgi",
                        selected = state.activeTool == ActiveTool.SELECT_AI_ERASER,
                        onClick = { vm.setTool(ActiveTool.SELECT_AI_ERASER) }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.Gesture,
                        label = "Kement",
                        selected = state.activeTool == ActiveTool.SELECT_LASSO,
                        onClick = { vm.setTool(ActiveTool.SELECT_LASSO) }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.Attractions,
                        label = "Manyetik",
                        selected = state.activeTool == ActiveTool.SELECT_MAGNETIC_LASSO,
                        onClick = { vm.setTool(ActiveTool.SELECT_MAGNETIC_LASSO) }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.CropSquare,
                        label = "Kutu/Elips",
                        selected = state.activeTool == ActiveTool.SELECT_RECT,
                        onClick = { vm.setTool(ActiveTool.SELECT_RECT) }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.AutoAwesome,
                        label = "Değnek",
                        selected = state.activeTool == ActiveTool.SELECT_WAND,
                        onClick = { vm.setTool(ActiveTool.SELECT_WAND) }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.SelectAll,
                        label = "Tümünü Seç",
                        onClick = { vm.selectAllCanvas() }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.AutoFixNormal,
                        label = "Arka Plan Silgi",
                        selected = state.activeTool == ActiveTool.BG_ERASER,
                        onClick = { vm.setTool(ActiveTool.BG_ERASER) }
                    )
                    StudioIconToolItem(
                        icon = Icons.Default.CleaningServices,
                        label = "Sihirli Silgi",
                        selected = state.activeTool == ActiveTool.MAGIC_ERASER,
                        onClick = { vm.setTool(ActiveTool.MAGIC_ERASER) }
                    )
                }
            }

            // =================================================================
            // SEKME 2: İNCELT (İşlem | Temel | Kenar | Benzer)
            // =================================================================
            2 -> {
                SelectProRefineSubTab(
                    vm = vm,
                    state = state,
                    hasSelection = hasSelection,
                    refineSub = refineSub,
                    onSelectRefineSub = { refineSub = it },
                    growTol = growTol,
                    onChangeGrowTol = { growTol = it },
                    sampleAll = sampleAll,
                    onChangeSampleAll = { sampleAll = it },
                    onOpenSelectModify = onOpenSelectModify,
                    onOpenRefineEdge = onOpenRefineEdge,
                    onOpenTransformSelection = onOpenTransformSelection,
                    onOpenContentAwareFill = onOpenContentAwareFill,
                    onOpenContentAwareMove = onOpenContentAwareMove,
                    onOpenLayerMatting = onOpenLayerMatting
                )
            }

            // =================================================================
            // SEKME 3: MASKE (Katman | Özellik | Vektör)
            // =================================================================
            3 -> {
                SelectProMaskSubTab(
                    vm = vm,
                    state = state,
                    s = s,
                    activeLayer = activeLayer,
                    hasSelection = hasSelection,
                    maskSub = maskSub,
                    onSelectMaskSub = { maskSub = it },
                    inMaskPropsTab = inMaskPropsTab,
                    onSetMaskProxyActive = { maskProxyActive = it },
                    onShowMoveMaskDialog = { showMoveMaskDialog = true },
                    vmEnabled = vmEnabled,
                    vmLinked = vmLinked,
                    vmExists = vmExists,
                    onReloadVectorMaskInfo = { reloadVectorMaskInfo() },
                    onOpenVectorMask = onOpenVectorMask
                )
            }

            // =================================================================
            // SEKME 4: GELİŞMİŞ (Araçlar | Kayıtlı)
            // =================================================================
            else -> {
                SelectInlineSubTabs(
                    labels = listOf("Araçlar", "Kayıtlı"),
                    selectedIndex = advSub,
                    onSelect = { advSub = it }
                )

                if (advSub == 0) {
                    FadedIconToolStrip {
                        StudioIconToolItem(
                            icon = Icons.Default.Colorize,
                            label = "Renk Aralığı",
                            onClick = onOpenColorRange
                        )
                        StudioIconToolItem(
                            icon = Icons.Default.CenterFocusWeak,
                            label = "Odak Alanı",
                            onClick = onOpenFocusArea
                        )
                        StudioIconToolItem(
                            icon = Icons.Default.WbSunny,
                            label = "Işıklılık",
                            onClick = { vm.loadLuminositySelectionPro() }
                        )
                        StudioIconToolItem(
                            icon = Icons.Default.Opacity,
                            label = "Şeffaflığa",
                            onClick = onOpenColorToAlpha
                        )
                        StudioIconToolItem(
                            icon = Icons.Default.Brush,
                            label = "Seçimden Fırça",
                            enabledLook = hasSelection,
                            onClick = {
                                vm.defineBrushFromSelectionPro(vm.nextUniqueStampBrushName()) {
                                    vm.setTool(ActiveTool.BRUSH)
                                }
                            }
                        )
                    }
                } else {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 210.dp)
                            .verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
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
                            Text(
                                text = "Aktif seçimi alfa kanalı olarak kaydedip daha sonra tek dokunuşla geri yükleyebilirsin.",
                                fontSize = 11.sp,
                                color = StudioV2Colors.TextMuted,
                                lineHeight = 15.sp,
                                modifier = Modifier.padding(horizontal = 4.dp, vertical = 4.dp)
                            )
                        } else {
                            savedChannels.forEach { ch ->
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .heightIn(min = 44.dp)
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(Color(0x14FFFFFF))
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
                                    Box(
                                        modifier = Modifier
                                            .heightIn(min = 44.dp)
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(Color(0x1AFFFFFF))
                                            .clickable { vm.loadChannelAsSelectionPro(ch.name, invert = true) }
                                            .padding(horizontal = 10.dp),
                                        contentAlignment = Alignment.Center
                                    ) {
                                        Text(
                                            text = "Ters",
                                            fontSize = 11.sp,
                                            fontWeight = FontWeight.SemiBold,
                                            color = StudioV2Colors.TextPrimary
                                        )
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

        // ---------------------------------------------------------------------
        // KATMAN 3: EN ALT SABİT BAŞPARMAK KATEGORİ BARI (48dp, kenarlıksız)
        // ---------------------------------------------------------------------
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .padding(top = 2.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            IconButton(onClick = onClose, modifier = Modifier.size(48.dp)) {
                Icon(
                    imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                    contentDescription = "Geri",
                    tint = Color.White,
                    modifier = Modifier.size(20.dp)
                )
            }

            Row(
                modifier = Modifier
                    .weight(1f)
                    .horizontalScroll(rememberScrollState()),
                verticalAlignment = Alignment.CenterVertically
            ) {
                categoryNames.forEachIndexed { idx, name ->
                    val sel = idx == mainTab
                    Column(
                        modifier = Modifier
                            .heightIn(min = 48.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .clickable { mainTab = idx }
                            .padding(horizontal = 10.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center
                    ) {
                        Text(
                            text = name,
                            fontSize = 11.5.sp,
                            fontWeight = if (sel) FontWeight.Bold else FontWeight.Medium,
                            color = if (sel) StudioV2Colors.Amber else StudioV2Colors.TextMuted,
                            maxLines = 1,
                            softWrap = false,
                            overflow = TextOverflow.Clip
                        )
                        Spacer(Modifier.height(3.dp))
                        Box(
                            modifier = Modifier
                                .width(if (sel) 16.dp else 0.dp)
                                .height(3.dp)
                                .clip(CircleShape)
                                .background(if (sel) StudioV2Colors.Amber else Color.Transparent)
                        )
                    }
                }
            }

            IconButton(onClick = { isCollapsed = true }, modifier = Modifier.size(48.dp)) {
                Icon(
                    imageVector = Icons.Default.KeyboardArrowDown,
                    contentDescription = "Küçült",
                    tint = StudioV2Colors.TextPrimary,
                    modifier = Modifier.size(20.dp)
                )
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
