package com.kastamonushop.app

import android.graphics.Color as AndroidColor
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
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import java.io.File
import kotlin.math.roundToInt

// =============================================================================
// ÇİZ & RÖTUŞ STÜDYOSU (v2.9.83 Final — Procreate Pocket / Infinite Painter Tarzı)
// Varsayılan: 56dp ince kas-hafızası çizim barı (%90 açık tuval)
// Çekmece: 5 kategorili (Çiz | Rötuş | Karıştır | Fırçalar | Dolgu), çizimde otomatik kapanır
// =============================================================================

@Composable
private fun DrawIconToolItem(
    icon: ImageVector,
    label: String,
    selected: Boolean = false,
    enabledLook: Boolean = true,
    destructive: Boolean = false,
    modifier: Modifier = Modifier,
    onClick: () -> Unit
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
private fun DrawFadedIconStrip(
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
private fun DrawContextToggleChip(
    label: String,
    active: Boolean,
    onClick: () -> Unit
) {
    Box(
        modifier = Modifier
            .heightIn(min = 38.dp)
            .clip(RoundedCornerShape(9.dp))
            .background(if (active) StudioV2Colors.AmberSoft else Color(0x14FFFFFF))
            .then(
                if (active) Modifier.border(1.dp, StudioV2Colors.AmberBorder, RoundedCornerShape(9.dp))
                else Modifier
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(
            text = label,
            fontSize = 10.5.sp,
            fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
            color = if (active) StudioV2Colors.Amber else StudioV2Colors.TextPrimary,
            maxLines = 1,
            softWrap = false
        )
    }
}

private fun activeToolIconAndLabel(tool: ActiveTool): Pair<ImageVector, String> = when (tool) {
    ActiveTool.BRUSH -> Icons.Default.Brush to "Fırça"
    ActiveTool.PAINT_ERASER -> Icons.Default.AutoFixNormal to "Boya Silgi"
    ActiveTool.ERASER -> Icons.Default.CleaningServices to "Silgi"
    ActiveTool.PENCIL -> Icons.Default.Edit to "Kalem"
    ActiveTool.BG_ERASER -> Icons.Default.AutoFixHigh to "Arka Silgi"
    ActiveTool.MAGIC_ERASER -> Icons.Default.AutoAwesome to "Sihirli Sil"
    ActiveTool.COLOR_REPLACE -> Icons.Default.ColorLens to "Renk Değ."
    ActiveTool.ADJUST_BRUSH -> Icons.Default.Tune to "Ayar Fırça"
    ActiveTool.HISTORY_BRUSH -> Icons.Default.History to "Geçmiş"
    ActiveTool.ART_HISTORY_BRUSH -> Icons.Default.Palette to "Sanat Geç."
    ActiveTool.EYEDROPPER -> Icons.Default.Colorize to "Damlalık"
    ActiveTool.SPOT_HEAL -> Icons.Default.Healing to "Nokta Onar"
    ActiveTool.REMOVE_TOOL -> Icons.Default.Backspace to "Kaldır"
    ActiveTool.CLONE_STAMP -> Icons.Default.ContentCopy to "Klon"
    ActiveTool.HEALING_BRUSH -> Icons.Default.Healing to "Onarım"
    ActiveTool.PATCH -> Icons.Default.GridOn to "Yama"
    ActiveTool.SMUDGE -> Icons.Default.Gesture to "Dağıt"
    ActiveTool.BLUR_BRUSH -> Icons.Default.BlurOn to "Bulanık"
    ActiveTool.SHARPEN_BRUSH -> Icons.Default.Details to "Keskin"
    ActiveTool.DODGE -> Icons.Default.WbSunny to "Aydınlat"
    ActiveTool.BURN -> Icons.Default.DarkMode to "Koyulaştır"
    ActiveTool.SPONGE_SAT -> Icons.Default.InvertColors to "Sünger +"
    ActiveTool.SPONGE_DESAT -> Icons.Default.Opacity to "Sünger -"
    ActiveTool.RED_EYE -> Icons.Default.RemoveRedEye to "Kırmızı Göz"
    ActiveTool.MIXER_BRUSH -> Icons.Default.WaterDrop to "Karıştırıcı"
    ActiveTool.BUCKET -> Icons.Default.FormatColorFill to "Boya Kovası"
    ActiveTool.PATTERN_STAMP -> Icons.Default.Pattern to "Desen Damga"
    else -> Icons.Default.Brush to "Fırça"
}

@Composable
internal fun DrawRetouchProStudioPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    initialTab: Int = 0, // 0=Çiz, 1=Rötuş, 2=Karıştır, 3=Fırçalar, 4=Dolgu
    onOpenColorWheel: () -> Unit,
    onOpenBrushPro: () -> Unit,
    onOpenSymmetryPro: () -> Unit,
    onOpenPenPath: () -> Unit,
    onOpenVectorNodes: () -> Unit,
    onOpenLiquify: () -> Unit,
    onOpenFacePortrait: () -> Unit,
    onOpenContentAwareFill: () -> Unit,
    onOpenContentAwareMove: () -> Unit,
    onOpenPuppetWarp: () -> Unit,
    onOpenGradientEdit: () -> Unit,
    onOpenPatternPro: () -> Unit,
    onClose: () -> Unit
) {
    val context = LocalContext.current
    var drawerTab by remember(initialTab) { mutableIntStateOf(initialTab) }
    var lastPaintTool by remember { mutableStateOf(ActiveTool.BRUSH) }

    // CapCut/Lightroom tipi sabit yükseklikli tek-slider bağlam seçimleri
    var selectedMixerParam by remember { mutableIntStateOf(0) }
    var selectedBrushParam by remember { mutableIntStateOf(0) }
    var selectedRedEyeParam by remember { mutableIntStateOf(0) }

    // Mixer Brush live toggle states
    var mixerAutoLoad by remember { mutableStateOf(true) }
    var mixerAutoClean by remember { mutableStateOf(false) }
    var mixerSampleAll by remember { mutableStateOf(false) }

    // Live Gradient Fill state (Dolgu tab)
    var hasLiveGradient by remember { mutableStateOf(false) }
    var liveGradStyle by remember { mutableStateOf("linear") }
    var liveGradReverse by remember { mutableStateOf(false) }

    // Brush Preset dialogs
    var brushPresets by remember { mutableStateOf<List<Triple<String, Boolean, String>>>(emptyList()) }
    var showSaveBrushDialog by remember { mutableStateOf(false) }
    var saveBrushName by remember { mutableStateOf("") }
    var showRenameBrushDialog by remember { mutableStateOf(false) }
    var renameSourceName by remember { mutableStateOf("") }
    var renameTargetName by remember { mutableStateOf("") }
    var showDeleteBrushDialog by remember { mutableStateOf(false) }
    var showDefineFromSelDialog by remember { mutableStateOf(false) }
    var defineBrushName by remember { mutableStateOf("Özel Fırça") }

    val activeColor = remember(state.colorHex) {
        runCatching { Color(AndroidColor.parseColor(state.colorHex)) }.getOrDefault(Color.White)
    }

    LaunchedEffect(state.activeTool) {
        if (state.activeTool != ActiveTool.ERASER &&
            state.activeTool != ActiveTool.PAINT_ERASER &&
            state.activeTool != ActiveTool.NONE
        ) {
            lastPaintTool = state.activeTool
        }
    }

    fun reloadBrushPresets() {
        vm.listBrushPresetsAsync { list -> brushPresets = list }
    }

    fun reloadLiveGradientInfo() {
        vm.getGradientFillJsonAsync { raw ->
            if (raw.isNullOrBlank()) {
                hasLiveGradient = false
            } else {
                runCatching {
                    val obj = org.json.JSONObject(raw)
                    liveGradStyle = obj.optString("style", "linear")
                    liveGradReverse = obj.optBoolean("reverse", false)
                    hasLiveGradient = true
                }.onFailure {
                    hasLiveGradient = false
                }
            }
        }
    }

    LaunchedEffect(s.showToolPopover, drawerTab, state.layers) {
        if (s.showToolPopover) {
            when (drawerTab) {
                3 -> reloadBrushPresets()
                4 -> reloadLiveGradientInfo()
            }
        }
    }

    fun pickTool(tool: ActiveTool) {
        vm.setTool(tool)
    }

    val (activeIcon, activeLabel) = activeToolIconAndLabel(state.activeTool)
    val isEraserActive = state.activeTool == ActiveTool.ERASER || state.activeTool == ActiveTool.PAINT_ERASER
    val isCloneOrHeal = state.activeTool == ActiveTool.CLONE_STAMP || state.activeTool == ActiveTool.HEALING_BRUSH
    val isBucketOrMagic = state.activeTool == ActiveTool.BUCKET || state.activeTool == ActiveTool.MAGIC_ERASER
    val drawerCategories = remember { listOf("Çiz", "Rötuş", "Karıştır", "Fırçalar", "Dolgu") }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 8.dp, vertical = 4.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        // =====================================================================
        // B. AÇILIR 5 KATEGORİLİ ARAÇ ÇEKMECESİ (s.showToolPopover == true)
        //    Tuvale dokununca (onStrokeBegin) veya araç seçilince OTOMATİK kapanır!
        // =====================================================================
        if (s.showToolPopover) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(Color(0xF012151C))
                    .padding(horizontal = 8.dp, vertical = 8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                // 1. Üst İnce Bağlam Satırı — Aktif araca & sekmeye göre tüm 8 araç ayarı + Karıştırıcı + Canlı Degrade
                when {
                    drawerTab == 4 && hasLiveGradient -> {
                        val gradStyles = listOf(
                            "linear" to "Doğrusal",
                            "radial" to "Radyal",
                            "angle" to "Açı",
                            "reflected" to "Yansıma",
                            "diamond" to "Elmas"
                        )
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            gradStyles.forEach { (key, lbl) ->
                                DrawContextToggleChip(lbl, liveGradStyle == key) {
                                    liveGradStyle = key
                                    vm.setGradientFillPro("""{"style":"$key"}""", showBusyDialog = false)
                                }
                            }
                            DrawContextToggleChip("Ters", liveGradReverse) {
                                val nextRev = !liveGradReverse
                                liveGradReverse = nextRev
                                vm.setGradientFillPro("""{"reverse":$nextRev}""", showBusyDialog = false)
                            }
                            DrawContextToggleChip("+ Durak", false) {
                                vm.editGradientFillStopPro(
                                    action = "add",
                                    kind = "color",
                                    location = 0.5f,
                                    colorHex = state.colorHex,
                                    showBusyDialog = false
                                )
                            }
                        }
                    }
                    drawerTab != 4 && drawerTab != 3 && (drawerTab == 2 || state.activeTool == ActiveTool.MIXER_BRUSH) -> {
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                DrawContextToggleChip("Islaklık ${state.mixerWet.roundToInt()}%", selectedMixerParam == 0) {
                                    selectedMixerParam = 0
                                }
                                DrawContextToggleChip("Yük ${state.mixerLoad.roundToInt()}%", selectedMixerParam == 1) {
                                    selectedMixerParam = 1
                                }
                                DrawContextToggleChip("Karışım ${state.mixerMix.roundToInt()}%", selectedMixerParam == 2) {
                                    selectedMixerParam = 2
                                }
                                DrawContextToggleChip("Akış ${state.mixerFlow.roundToInt()}%", selectedMixerParam == 3) {
                                    selectedMixerParam = 3
                                }
                                DrawContextToggleChip("Oto Yükle", mixerAutoLoad) {
                                    vm.mixerBrushTogglePro("autoLoad", !mixerAutoLoad) { mixerAutoLoad = it }
                                }
                                DrawContextToggleChip("Oto Temizle", mixerAutoClean) {
                                    vm.mixerBrushTogglePro("autoClean", !mixerAutoClean) { mixerAutoClean = it }
                                }
                                DrawContextToggleChip("Tüm Katmanlar", mixerSampleAll) {
                                    vm.mixerBrushTogglePro("sampleAllLayers", !mixerSampleAll) { mixerSampleAll = it }
                                }
                            }
                            when (selectedMixerParam) {
                                0 -> CompactSliderRow("Islaklık", "${state.mixerWet.roundToInt()}%", state.mixerWet, 0f..100f, 55f) {
                                    vm.updateMixerParams(wet = it)
                                }
                                1 -> CompactSliderRow("Yük", "${state.mixerLoad.roundToInt()}%", state.mixerLoad, 0f..100f, 50f) {
                                    vm.updateMixerParams(load = it)
                                }
                                2 -> CompactSliderRow("Karışım", "${state.mixerMix.roundToInt()}%", state.mixerMix, 0f..100f, 50f) {
                                    vm.updateMixerParams(mix = it)
                                }
                                else -> CompactSliderRow("Akış", "${state.mixerFlow.roundToInt()}%", state.mixerFlow, 1f..100f, 100f) {
                                    vm.updateMixerParams(flow = it)
                                }
                            }
                        }
                    }
                    drawerTab != 3 && state.activeTool == ActiveTool.BG_ERASER -> {
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Row(
                                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                listOf("contiguous" to "Bitişik", "discontiguous" to "Serbest", "findEdges" to "Kenar Bul").forEach { (k, lbl) ->
                                    DrawContextToggleChip(lbl, state.bgEraserLimits == k) {
                                        vm.updateV183ToolSettings(bgLimits = k)
                                    }
                                }
                                DrawContextToggleChip("Ön Rengi Koru", state.bgEraserProtectFg) {
                                    vm.updateV183ToolSettings(bgProtectFg = !state.bgEraserProtectFg)
                                }
                            }
                            CompactSliderRow("Tolerans", "${state.bgEraserTolerance.roundToInt()}", state.bgEraserTolerance, 1f..100f, 50f) {
                                vm.updateV183ToolSettings(bgTol = it)
                            }
                        }
                    }
                    drawerTab != 3 && state.activeTool == ActiveTool.MAGIC_ERASER -> {
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Row(
                                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                DrawContextToggleChip("Bitişik", state.magicEraserContiguous) {
                                    vm.updateV183ToolSettings(magicContiguous = !state.magicEraserContiguous)
                                }
                                DrawContextToggleChip("Tüm Katmanlar", state.magicEraserSampleAll) {
                                    vm.updateV183ToolSettings(magicSampleAll = !state.magicEraserSampleAll)
                                }
                            }
                            CompactSliderRow("Tolerans", "${state.magicEraserTolerance.roundToInt()}", state.magicEraserTolerance, 0f..255f, 32f) {
                                vm.updateV183ToolSettings(magicTol = it)
                            }
                        }
                    }
                    drawerTab != 3 && state.activeTool == ActiveTool.ADJUST_BRUSH -> {
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Row(
                                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                DrawContextToggleChip("Ekle (+)", !state.adjBrushSubtract) {
                                    vm.updateV183ToolSettings(adjSubtract = false)
                                }
                                DrawContextToggleChip("Maskeden Sil (-)", state.adjBrushSubtract) {
                                    vm.updateV183ToolSettings(adjSubtract = true)
                                }
                                listOf(
                                    "exposure" to "Pozlama",
                                    "levels" to "Düzeyler",
                                    "curves" to "Eğriler",
                                    "hueSaturation" to "Renk-Doyg.",
                                    "colorBalance" to "Renk Dengesi"
                                ).forEach { (k, lbl) ->
                                    DrawContextToggleChip(lbl, state.adjBrushKind == k) {
                                        vm.updateV183ToolSettings(adjKind = k)
                                    }
                                }
                            }
                        }
                    }
                    drawerTab != 3 && state.activeTool == ActiveTool.RED_EYE -> {
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Row(
                                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                DrawContextToggleChip("Göz Bebeği ${state.redEyePupilSize.roundToInt()}%", selectedRedEyeParam == 0) {
                                    selectedRedEyeParam = 0
                                }
                                DrawContextToggleChip("Karartma ${state.redEyeDarken.roundToInt()}%", selectedRedEyeParam == 1) {
                                    selectedRedEyeParam = 1
                                }
                            }
                            if (selectedRedEyeParam == 0) {
                                CompactSliderRow("Göz Bebeği", "${state.redEyePupilSize.roundToInt()}%", state.redEyePupilSize, 1f..100f, 50f) {
                                    vm.updateRedEyeParams(pupilSize = it)
                                }
                            } else {
                                CompactSliderRow("Karartma", "${state.redEyeDarken.roundToInt()}%", state.redEyeDarken, 1f..100f, 55f) {
                                    vm.updateRedEyeParams(darken = it)
                                }
                            }
                        }
                    }
                    drawerTab != 3 && state.activeTool == ActiveTool.COLOR_REPLACE -> {
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Row(
                                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                listOf("color" to "Renk", "hue" to "Ton", "saturation" to "Doyg.", "luminosity" to "Işık").forEach { (k, lbl) ->
                                    DrawContextToggleChip(lbl, state.colorReplaceMode == k) {
                                        vm.updateColorReplaceParams(mode = k)
                                    }
                                }
                            }
                            CompactSliderRow("Tolerans", "${state.colorReplaceTolerance.roundToInt()}", state.colorReplaceTolerance, 1f..100f, 32f) {
                                vm.updateColorReplaceParams(tolerance = it)
                            }
                        }
                    }
                    drawerTab != 3 && state.activeTool == ActiveTool.REMOVE_TOOL -> {
                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            DrawContextToggleChip("Yeni Katman", state.removeNewLayer) {
                                vm.updateRemoveToolSettings(newLayer = !state.removeNewLayer)
                            }
                        }
                    }
                    drawerTab != 3 && state.activeTool == ActiveTool.BUCKET -> {
                        CompactSliderRow(
                            label = "Tolerans",
                            valueText = "${s.bucketTolerance.roundToInt()}",
                            value = s.bucketTolerance,
                            range = 1f..200f,
                            defaultValue = 32f,
                            onChange = { s.bucketTolerance = it }
                        )
                    }
                    drawerTab != 3 && (state.activeTool == ActiveTool.BRUSH || state.activeTool == ActiveTool.ERASER || state.activeTool == ActiveTool.PAINT_ERASER) -> {
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Row(
                                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                DrawContextToggleChip("Sertlik ${(state.brushHardness * 100f).roundToInt()}%", selectedBrushParam == 0) {
                                    selectedBrushParam = 0
                                }
                                DrawContextToggleChip("Akış ${(state.brushFlow * 100f).roundToInt()}%", selectedBrushParam == 1) {
                                    selectedBrushParam = 1
                                }
                            }
                            if (selectedBrushParam == 0) {
                                CompactSliderRow("Sertlik", "${(state.brushHardness * 100f).roundToInt()}%", state.brushHardness, 0f..1f, 0.8f) {
                                    vm.updateBrush(hardness = it)
                                }
                            } else {
                                CompactSliderRow("Akış", "${(state.brushFlow * 100f).roundToInt()}%", state.brushFlow, 0.05f..1f, 1f) {
                                    vm.updateBrush(flow = it)
                                }
                            }
                        }
                    }
                }

                // 2. Orta Yatay Kenarlıksız İkon Şeridi (68dp)
                when (drawerTab) {
                    // SEKME 0: ÇİZ (15 araç)
                    0 -> {
                        DrawFadedIconStrip {
                            DrawIconToolItem(Icons.Default.Brush, "Fırça", state.activeTool == ActiveTool.BRUSH) {
                                pickTool(ActiveTool.BRUSH)
                            }
                            DrawIconToolItem(Icons.Default.AutoFixNormal, "Boya Silgi", state.activeTool == ActiveTool.PAINT_ERASER) {
                                pickTool(ActiveTool.PAINT_ERASER)
                            }
                            DrawIconToolItem(Icons.Default.CleaningServices, "Silgi", state.activeTool == ActiveTool.ERASER) {
                                pickTool(ActiveTool.ERASER)
                            }
                            DrawIconToolItem(Icons.Default.Edit, "Kalem", state.activeTool == ActiveTool.PENCIL) {
                                pickTool(ActiveTool.PENCIL)
                            }
                            DrawIconToolItem(Icons.Default.AutoFixHigh, "Arka Silgi", state.activeTool == ActiveTool.BG_ERASER) {
                                pickTool(ActiveTool.BG_ERASER)
                            }
                            DrawIconToolItem(Icons.Default.AutoAwesome, "Sihirli Sil", state.activeTool == ActiveTool.MAGIC_ERASER) {
                                pickTool(ActiveTool.MAGIC_ERASER)
                            }
                            DrawIconToolItem(Icons.Default.ColorLens, "Renk Değ.", state.activeTool == ActiveTool.COLOR_REPLACE) {
                                pickTool(ActiveTool.COLOR_REPLACE)
                            }
                            DrawIconToolItem(Icons.Default.Tune, "Ayar Fırça", state.activeTool == ActiveTool.ADJUST_BRUSH) {
                                pickTool(ActiveTool.ADJUST_BRUSH)
                            }
                            DrawIconToolItem(Icons.Default.History, "Geçmiş", state.activeTool == ActiveTool.HISTORY_BRUSH) {
                                pickTool(ActiveTool.HISTORY_BRUSH)
                            }
                            DrawIconToolItem(Icons.Default.Palette, "Sanat Geç.", state.activeTool == ActiveTool.ART_HISTORY_BRUSH) {
                                pickTool(ActiveTool.ART_HISTORY_BRUSH)
                            }
                            DrawIconToolItem(Icons.Default.Straighten, "Cetvel", state.rulerEnabled) {
                                vm.toggleRuler()
                            }
                            DrawIconToolItem(Icons.Default.AutoAwesomeMosaic, "Simetri") {
                                s.showToolPopover = false
                                onOpenSymmetryPro()
                            }
                            DrawIconToolItem(Icons.Default.Colorize, "Damlalık", state.activeTool == ActiveTool.EYEDROPPER) {
                                pickTool(ActiveTool.EYEDROPPER)
                            }
                            DrawIconToolItem(Icons.Default.Create, "Vektör Kal.") {
                                s.showToolPopover = false
                                onOpenPenPath()
                            }
                            DrawIconToolItem(Icons.Default.Gesture, "Düğüm/SVG") {
                                s.showToolPopover = false
                                onOpenVectorNodes()
                            }
                        }
                    }

                    // SEKME 1: RÖTUŞ (18 araç)
                    1 -> {
                        DrawFadedIconStrip {
                            DrawIconToolItem(Icons.Default.Healing, "Nokta Onar", state.activeTool == ActiveTool.SPOT_HEAL) {
                                pickTool(ActiveTool.SPOT_HEAL)
                            }
                            DrawIconToolItem(Icons.Default.Backspace, "Kaldır", state.activeTool == ActiveTool.REMOVE_TOOL) {
                                pickTool(ActiveTool.REMOVE_TOOL)
                            }
                            DrawIconToolItem(Icons.Default.ContentCopy, "Klon", state.activeTool == ActiveTool.CLONE_STAMP) {
                                pickTool(ActiveTool.CLONE_STAMP)
                            }
                            DrawIconToolItem(Icons.Default.Healing, "Onarım", state.activeTool == ActiveTool.HEALING_BRUSH) {
                                pickTool(ActiveTool.HEALING_BRUSH)
                            }
                            DrawIconToolItem(Icons.Default.GridOn, "Yama", state.activeTool == ActiveTool.PATCH) {
                                pickTool(ActiveTool.PATCH)
                            }
                            DrawIconToolItem(Icons.Default.Waves, "Sıvılaştır") {
                                s.showToolPopover = false
                                onOpenLiquify()
                            }
                            DrawIconToolItem(Icons.Default.Person, "Yüz/Portre") {
                                s.showToolPopover = false
                                onOpenFacePortrait()
                            }
                            DrawIconToolItem(Icons.Default.AutoAwesome, "İçerik Dolgu") {
                                s.showToolPopover = false
                                onOpenContentAwareFill()
                            }
                            DrawIconToolItem(Icons.Default.OpenWith, "İçerik Taşı") {
                                s.showToolPopover = false
                                onOpenContentAwareMove()
                            }
                            DrawIconToolItem(Icons.Default.Place, "Kukla Bük") {
                                s.showToolPopover = false
                                onOpenPuppetWarp()
                            }
                            DrawIconToolItem(Icons.Default.Gesture, "Dağıt", state.activeTool == ActiveTool.SMUDGE) {
                                pickTool(ActiveTool.SMUDGE)
                            }
                            DrawIconToolItem(Icons.Default.BlurOn, "Bulanık", state.activeTool == ActiveTool.BLUR_BRUSH) {
                                pickTool(ActiveTool.BLUR_BRUSH)
                            }
                            DrawIconToolItem(Icons.Default.Details, "Keskin", state.activeTool == ActiveTool.SHARPEN_BRUSH) {
                                pickTool(ActiveTool.SHARPEN_BRUSH)
                            }
                            DrawIconToolItem(Icons.Default.WbSunny, "Aydınlat", state.activeTool == ActiveTool.DODGE) {
                                pickTool(ActiveTool.DODGE)
                            }
                            DrawIconToolItem(Icons.Default.DarkMode, "Koyulaştır", state.activeTool == ActiveTool.BURN) {
                                pickTool(ActiveTool.BURN)
                            }
                            DrawIconToolItem(Icons.Default.InvertColors, "Sünger +", state.activeTool == ActiveTool.SPONGE_SAT) {
                                pickTool(ActiveTool.SPONGE_SAT)
                            }
                            DrawIconToolItem(Icons.Default.Opacity, "Sünger -", state.activeTool == ActiveTool.SPONGE_DESAT) {
                                pickTool(ActiveTool.SPONGE_DESAT)
                            }
                            DrawIconToolItem(Icons.Default.RemoveRedEye, "Kırmızı Göz", state.activeTool == ActiveTool.RED_EYE) {
                                pickTool(ActiveTool.RED_EYE)
                            }
                        }
                    }

                    // SEKME 2: KARIŞTIR (Parça 1 Karıştırıcı Fırça 7 komut + Sıfırla)
                    2 -> {
                        DrawFadedIconStrip {
                            DrawIconToolItem(Icons.Default.WaterDrop, "Karıştırıcı", state.activeTool == ActiveTool.MIXER_BRUSH) {
                                pickTool(ActiveTool.MIXER_BRUSH)
                            }
                            DrawIconToolItem(Icons.Default.Colorize, "Boya Yükle") {
                                vm.mixerBrushLoadColorPro(state.colorHex)
                            }
                            DrawIconToolItem(Icons.Default.CleaningServices, "Temizle") {
                                vm.mixerBrushCleanPro()
                            }
                            DrawIconToolItem(Icons.Default.MyLocation, "Tuvalden Al") {
                                val cx = (state.docInfo?.width?.toFloat() ?: 512f) * 0.5f
                                val cy = (state.docInfo?.height?.toFloat() ?: 512f) * 0.5f
                                vm.mixerBrushLoadFromCanvasPro(cx, cy, mixerSampleAll)
                            }
                            DrawIconToolItem(Icons.Default.Refresh, "Oto Yükle", mixerAutoLoad) {
                                vm.mixerBrushTogglePro("autoLoad", !mixerAutoLoad) { mixerAutoLoad = it }
                            }
                            DrawIconToolItem(Icons.Default.DeleteSweep, "Oto Temizle", mixerAutoClean) {
                                vm.mixerBrushTogglePro("autoClean", !mixerAutoClean) { mixerAutoClean = it }
                            }
                            DrawIconToolItem(Icons.Default.Layers, "Tüm Katman", mixerSampleAll) {
                                vm.mixerBrushTogglePro("sampleAllLayers", !mixerSampleAll) { mixerSampleAll = it }
                            }
                            DrawIconToolItem(Icons.Default.RestartAlt, "Sıfırla") {
                                vm.resetBrushSettingsPro { raw ->
                                    runCatching { org.json.JSONObject(raw) }.getOrNull()?.let { syncSessionBrushFromJson(s, it) }
                                }
                            }
                        }
                    }

                    // SEKME 3: FIRÇALAR (Görsel Fırça Kartları + Özel Fırça Preset & Grup Yönetimi)
                    3 -> {
                        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            if (brushPresets.isNotEmpty()) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .horizontalScroll(rememberScrollState()),
                                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                                ) {
                                    brushPresets.forEach { (bName, isBuiltin, _) ->
                                        VisualBrushCard(
                                            name = bName,
                                            isCustom = !isBuiltin,
                                            selected = state.activeBrushPresetName.equals(bName, ignoreCase = true),
                                            onClick = {
                                                vm.selectBrushPresetPro(bName) { obj ->
                                                    syncSessionBrushFromJson(s, obj)
                                                }
                                            }
                                        )
                                    }
                                }
                            }
                        DrawFadedIconStrip {
                            DrawIconToolItem(Icons.Default.Tune, "Fırça Pro") {
                                s.showToolPopover = false
                                onOpenBrushPro()
                            }
                            DrawIconToolItem(Icons.Default.AddCircleOutline, "+ Kaydet") {
                                saveBrushName = "Fırçam ${brushPresets.size + 1}"
                                showSaveBrushDialog = true
                            }
                            DrawIconToolItem(Icons.Default.Save, "Güncelle") {
                                vm.updateBrushPresetPro(null) { reloadBrushPresets() }
                            }
                            DrawIconToolItem(Icons.Default.Edit, "Adlandır") {
                                reloadBrushPresets()
                                renameSourceName = brushPresets.firstOrNull { !it.second }?.first ?: ""
                                renameTargetName = renameSourceName
                                showRenameBrushDialog = true
                            }
                            DrawIconToolItem(Icons.Default.DeleteOutline, "Sil", destructive = true) {
                                reloadBrushPresets()
                                showDeleteBrushDialog = true
                            }
                            DrawIconToolItem(Icons.Default.CropFree, "Seçimden") {
                                defineBrushName = "Özel Fırça"
                                showDefineFromSelDialog = true
                            }
                            DrawIconToolItem(Icons.Default.RestartAlt, "Sıfırla") {
                                vm.resetBrushSettingsPro { raw ->
                                    runCatching { org.json.JSONObject(raw) }.getOrNull()?.let { syncSessionBrushFromJson(s, it) }
                                }
                            }
                        }
                        }
                    }

                    // SEKME 4: DOLGU (Parça 2 Degrade & Desen %100)
                    else -> {
                        DrawFadedIconStrip {
                            DrawIconToolItem(Icons.Default.FormatColorFill, "Boya Kovası", state.activeTool == ActiveTool.BUCKET) {
                                pickTool(ActiveTool.BUCKET)
                            }
                            DrawIconToolItem(Icons.Default.Gradient, "Canlı Deg.") {
                                s.showToolPopover = false
                                onOpenGradientEdit()
                            }
                            DrawIconToolItem(Icons.Default.FormatColorFill, "Degrade Boya") {
                                val docW = state.docInfo?.width?.toFloat() ?: 1024f
                                val docH = state.docInfo?.height?.toFloat() ?: 1024f
                                val stopsJson = """[[0.0,"${state.colorHex}"],[1.0,"#000000"]]"""
                                vm.paintGradientPro(
                                    x0 = 0f,
                                    y0 = docH * 0.5f,
                                    x1 = docW,
                                    y1 = docH * 0.5f,
                                    style = liveGradStyle,
                                    stopsJson = stopsJson,
                                    reverse = liveGradReverse,
                                    dither = true,
                                    opacityPct = (state.brushOpacity * 100f).coerceIn(1f, 100f)
                                )
                                s.showToolPopover = false
                            }
                            DrawIconToolItem(Icons.Default.Pattern, "Desen Damga", state.activeTool == ActiveTool.PATTERN_STAMP) {
                                pickTool(ActiveTool.PATTERN_STAMP)
                            }
                            DrawIconToolItem(Icons.Default.GridView, "Desen Dolgu") {
                                s.showToolPopover = false
                                onOpenPatternPro()
                            }
                            DrawIconToolItem(Icons.Default.IosShare, ".pat Kaydet") {
                                val outDir = File(context.cacheDir, "exported_patterns").apply { mkdirs() }
                                val outFile = File(outDir, "stonebridge_patterns_${System.currentTimeMillis()}.pat")
                                vm.exportPatternsPatPro(outFile.absolutePath)
                            }
                        }
                    }
                }

                // 3. Çekmece Alt Kategori Şeridi (5 eşit weight, kesilme SIFIR)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 42.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    drawerCategories.forEachIndexed { idx, name ->
                        val sel = idx == drawerTab
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .heightIn(min = 42.dp)
                                .clip(RoundedCornerShape(8.dp))
                                .clickable { drawerTab = idx },
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.Center
                        ) {
                            Text(
                                text = name,
                                fontSize = 10.5.sp,
                                fontWeight = if (sel) FontWeight.Bold else FontWeight.Medium,
                                color = if (sel) StudioV2Colors.Amber else StudioV2Colors.TextMuted,
                                maxLines = 1,
                                softWrap = false,
                                overflow = TextOverflow.Clip
                            )
                            Spacer(Modifier.height(2.dp))
                            Box(
                                modifier = Modifier
                                    .width(if (sel) 14.dp else 0.dp)
                                    .height(2.5.dp)
                                    .clip(CircleShape)
                                    .background(if (sel) StudioV2Colors.Amber else Color.Transparent)
                            )
                        }
                    }
                }
            }
        }

        // =====================================================================
        // A. VARSAYILAN GÖRÜNÜM — TEK İNCE 56dp KAS-HAFIZASI ÇİZİM BARI
        //    (%90 açık tuval — 360dp'de SIFIR ezilme, tüm hedefler >= 44-48dp)
        // =====================================================================
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 52.dp)
                .padding(horizontal = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            // 1. ← Geri (44.dp)
            IconButton(
                onClick = {
                    s.showToolPopover = false
                    onClose()
                },
                modifier = Modifier.size(44.dp)
            ) {
                Icon(
                    imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                    contentDescription = "Geri",
                    tint = Color.White,
                    modifier = Modifier.size(20.dp)
                )
            }

            // 2. Aktif Araç ▾ Kapsülü (weight(1f), minWidth 92.dp, tek dokunuşla çekmeceyi aç/kapa)
            Row(
                modifier = Modifier
                    .weight(1f)
                    .widthIn(min = 92.dp)
                    .heightIn(min = 44.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(if (s.showToolPopover) StudioV2Colors.AmberSoft else Color(0x18FFFFFF))
                    .then(
                        if (s.showToolPopover) Modifier.border(1.dp, StudioV2Colors.AmberBorder, RoundedCornerShape(12.dp))
                        else Modifier
                    )
                    .clickable { s.showToolPopover = !s.showToolPopover }
                    .padding(horizontal = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Icon(
                    imageVector = activeIcon,
                    contentDescription = activeLabel,
                    tint = if (s.showToolPopover) StudioV2Colors.Amber else Color.White,
                    modifier = Modifier.size(18.dp)
                )
                Text(
                    text = activeLabel,
                    color = if (s.showToolPopover) StudioV2Colors.Amber else Color.White,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    softWrap = false,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f)
                )
                Icon(
                    imageVector = if (s.showToolPopover) Icons.Default.KeyboardArrowUp else Icons.Default.KeyboardArrowDown,
                    contentDescription = "Araçlar",
                    tint = if (s.showToolPopover) StudioV2Colors.Amber else StudioV2Colors.TextMuted,
                    modifier = Modifier.size(18.dp)
                )
            }

            // 3. Akıllı Orta Hızlı Tuş (48.dp — Fırça↔Silgi / Temizle / Kaynak / Ayar)
            val quickIcon: ImageVector
            val quickDesc: String
            val quickSelected: Boolean
            val quickAction: () -> Unit
            when {
                state.activeTool == ActiveTool.MIXER_BRUSH -> {
                    quickIcon = Icons.Default.CleaningServices
                    quickDesc = "Temizle"
                    quickSelected = false
                    quickAction = { vm.mixerBrushCleanPro() }
                }
                isCloneOrHeal -> {
                    quickIcon = Icons.Default.MyLocation
                    quickDesc = "Kaynak"
                    quickSelected = state.pickingCloneSource
                    quickAction = {
                        if (state.activeTool == ActiveTool.HEALING_BRUSH) vm.startPickHealingSource()
                        else vm.requestPickCloneSource()
                    }
                }
                isBucketOrMagic -> {
                    quickIcon = Icons.Default.Tune
                    quickDesc = "Ayar"
                    quickSelected = s.showToolPopover && drawerTab == 4
                    quickAction = {
                        drawerTab = 4
                        s.showToolPopover = true
                    }
                }
                else -> {
                    quickIcon = Icons.Default.CleaningServices
                    quickDesc = if (isEraserActive) "Fırçaya Dön" else "Silgi"
                    quickSelected = isEraserActive
                    quickAction = {
                        if (isEraserActive) vm.setTool(lastPaintTool)
                        else vm.setTool(ActiveTool.ERASER)
                    }
                }
            }
            Box(
                modifier = Modifier
                    .size(48.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(if (quickSelected) StudioV2Colors.AmberSoft else Color(0x14FFFFFF))
                    .then(
                        if (quickSelected) Modifier.border(1.dp, StudioV2Colors.Amber, RoundedCornerShape(12.dp))
                        else Modifier
                    )
                    .clickable(onClick = quickAction),
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = quickIcon,
                    contentDescription = quickDesc,
                    tint = if (quickSelected) StudioV2Colors.Amber else Color.White,
                    modifier = Modifier.size(20.dp)
                )
            }

            // 4. Ayar İkonu (44.dp — Fırça Ayarları Pro)
            IconButton(
                onClick = {
                    s.showToolPopover = false
                    onOpenBrushPro()
                },
                modifier = Modifier.size(44.dp)
            ) {
                Icon(
                    imageVector = Icons.Default.Tune,
                    contentDescription = "Ayarlar",
                    tint = StudioV2Colors.TextPrimary,
                    modifier = Modifier.size(20.dp)
                )
            }

            // 5. Canlı Renk Dairesi (30.dp daire + ince beyaz halka, 44.dp dokunma hedefi)
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(CircleShape)
                    .clickable {
                        s.showToolPopover = false
                        onOpenColorWheel()
                    },
                contentAlignment = Alignment.Center
            ) {
                Box(
                    modifier = Modifier
                        .size(30.dp)
                        .clip(CircleShape)
                        .background(activeColor)
                        .border(2.dp, Color.White, CircleShape)
                )
            }
        }
    }

    // =========================================================================
    // DIALOG'LAR (imePadding() korumalı, >= 44.dp hedefler)
    // =========================================================================
    if (showSaveBrushDialog) {
        AlertDialog(
            onDismissRequest = { showSaveBrushDialog = false },
            modifier = Modifier.imePadding(),
            containerColor = Color(0xFF191D26),
            title = { Text("Fırça Önayarı Kaydet", color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold) },
            text = {
                OutlinedTextField(
                    value = saveBrushName,
                    onValueChange = { saveBrushName = it },
                    singleLine = true,
                    label = { Text("Fırça Adı", color = StudioV2Colors.TextMuted) },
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
                        val trimmed = saveBrushName.trim().ifBlank { "Fırçam ${brushPresets.size + 1}" }
                        showSaveBrushDialog = false
                        vm.saveBrushPresetPro(trimmed) { reloadBrushPresets() }
                    },
                    modifier = Modifier.heightIn(min = 44.dp)
                ) { Text("Kaydet", color = StudioV2Colors.Amber, fontWeight = FontWeight.Bold) }
            },
            dismissButton = {
                TextButton(onClick = { showSaveBrushDialog = false }, modifier = Modifier.heightIn(min = 44.dp)) {
                    Text("İptal", color = StudioV2Colors.TextMuted)
                }
            }
        )
    }

    if (showRenameBrushDialog) {
        val customPresets = brushPresets.filter { !it.second }
        AlertDialog(
            onDismissRequest = { showRenameBrushDialog = false },
            modifier = Modifier.imePadding(),
            containerColor = Color(0xFF191D26),
            title = { Text("Fırçayı Yeniden Adlandır", color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (customPresets.isNotEmpty()) {
                        Row(
                            modifier = Modifier.horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            customPresets.forEach { (nm, _, _) ->
                                DrawContextToggleChip(nm, renameSourceName == nm) {
                                    renameSourceName = nm
                                    renameTargetName = nm
                                }
                            }
                        }
                    }
                    OutlinedTextField(
                        value = renameTargetName,
                        onValueChange = { renameTargetName = it },
                        singleLine = true,
                        label = { Text("Yeni Ad", color = StudioV2Colors.TextMuted) },
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedTextColor = Color.White,
                            unfocusedTextColor = Color.White,
                            focusedBorderColor = StudioV2Colors.Amber,
                            unfocusedBorderColor = Color(0x33FFFFFF)
                        ),
                        modifier = Modifier.fillMaxWidth()
                    )
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val srcName = renameSourceName.trim()
                        val dstName = renameTargetName.trim()
                        showRenameBrushDialog = false
                        if (srcName.isNotEmpty() && dstName.isNotEmpty()) {
                            vm.renameBrushPresetPro(srcName, dstName) { reloadBrushPresets() }
                        }
                    },
                    modifier = Modifier.heightIn(min = 44.dp)
                ) { Text("Adlandır", color = StudioV2Colors.Amber, fontWeight = FontWeight.Bold) }
            },
            dismissButton = {
                TextButton(onClick = { showRenameBrushDialog = false }, modifier = Modifier.heightIn(min = 44.dp)) {
                    Text("İptal", color = StudioV2Colors.TextMuted)
                }
            }
        )
    }

    if (showDeleteBrushDialog) {
        val customPresets = brushPresets.filter { !it.second }
        AlertDialog(
            onDismissRequest = { showDeleteBrushDialog = false },
            modifier = Modifier.imePadding(),
            containerColor = Color(0xFF191D26),
            title = { Text("Fırça Önayarı Sil", color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold) },
            text = {
                if (customPresets.isEmpty()) {
                    Text("Silinebilir özel fırça önayarı bulunamadı.", color = StudioV2Colors.TextMuted, fontSize = 12.sp)
                } else {
                    Column(
                        modifier = Modifier.heightIn(max = 240.dp).verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        customPresets.forEach { (nm, _, _) ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = 44.dp)
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(Color(0xFF232836))
                                    .padding(horizontal = 10.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(nm, color = Color.White, fontSize = 12.sp, modifier = Modifier.weight(1f))
                                TextButton(
                                    onClick = {
                                        showDeleteBrushDialog = false
                                        vm.deleteBrushPresetPro(nm) { reloadBrushPresets() }
                                    },
                                    modifier = Modifier.heightIn(min = 44.dp)
                                ) { Text("Sil", color = Color(0xFFFF8A8A), fontWeight = FontWeight.Bold) }
                            }
                        }
                    }
                }
            },
            confirmButton = {},
            dismissButton = {
                TextButton(onClick = { showDeleteBrushDialog = false }, modifier = Modifier.heightIn(min = 44.dp)) {
                    Text("Kapat", color = StudioV2Colors.TextMuted)
                }
            }
        )
    }

    if (showDefineFromSelDialog) {
        AlertDialog(
            onDismissRequest = { showDefineFromSelDialog = false },
            modifier = Modifier.imePadding(),
            containerColor = Color(0xFF191D26),
            title = { Text("Seçimden Fırça Oluştur", color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold) },
            text = {
                OutlinedTextField(
                    value = defineBrushName,
                    onValueChange = { defineBrushName = it },
                    singleLine = true,
                    label = { Text("Fırça Adı", color = StudioV2Colors.TextMuted) },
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
                        val trimmed = defineBrushName.trim().ifBlank { "Özel Fırça" }
                        showDefineFromSelDialog = false
                        vm.defineBrushFromSelectionPro(trimmed) { reloadBrushPresets() }
                    },
                    modifier = Modifier.heightIn(min = 44.dp)
                ) { Text("Oluştur", color = StudioV2Colors.Amber, fontWeight = FontWeight.Bold) }
            },
            dismissButton = {
                TextButton(onClick = { showDefineFromSelDialog = false }, modifier = Modifier.heightIn(min = 44.dp)) {
                    Text("İptal", color = StudioV2Colors.TextMuted)
                }
            }
        )
    }
}
