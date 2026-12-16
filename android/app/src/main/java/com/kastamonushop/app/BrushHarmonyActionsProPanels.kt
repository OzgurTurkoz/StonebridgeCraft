package com.kastamonushop.app

import android.graphics.Color as AndroidColor
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.data.CustomBrushPreset
import com.kastamonushop.app.data.MacroRecipe
import com.kastamonushop.app.data.MacroStep
import com.kastamonushop.app.data.PresetLibraryStores
import com.kastamonushop.app.data.SavedColorPalette
import com.kastamonushop.app.ui.canvas.VulkanCanvasView
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.ToolPresetItem
import com.kastamonushop.app.viewmodel.addColorsToSwatchGroupPro
import com.kastamonushop.app.viewmodel.applyBezierPathPro
import com.kastamonushop.app.viewmodel.defineBrushFromSelectionPro
import com.kastamonushop.app.viewmodel.deleteSwatchPro
import com.kastamonushop.app.viewmodel.deleteToolPresetPro
import com.kastamonushop.app.viewmodel.extractDominantPalette
import com.kastamonushop.app.viewmodel.listToolPresetsAsync
import com.kastamonushop.app.viewmodel.nextUniqueStampBrushName
import com.kastamonushop.app.viewmodel.renameSwatchGroupPro
import com.kastamonushop.app.viewmodel.renameToolPresetPro
import com.kastamonushop.app.viewmodel.rotateBrushTipPro
import com.kastamonushop.app.viewmodel.runMacroRecipe
import com.kastamonushop.app.viewmodel.saveBrushPresetPro
import com.kastamonushop.app.viewmodel.saveToolPresetPro
import com.kastamonushop.app.viewmodel.selectBrushPresetPro
import com.kastamonushop.app.viewmodel.selectToolPresetPro
import com.kastamonushop.app.viewmodel.setBrushTexturePatternPro
import com.kastamonushop.app.viewmodel.updateBrush
import com.kastamonushop.app.viewmodel.updateBrushDynamics
import com.kastamonushop.app.viewmodel.updateBrushProEngineDynamics
import com.kastamonushop.app.viewmodel.getBrushSettingsJsonAsync
import com.kastamonushop.app.viewmodel.listBrushPresetsAsync
import com.kastamonushop.app.viewmodel.listPatternsAsync
import com.kastamonushop.app.viewmodel.listSwatchesAsync
import com.kastamonushop.app.viewmodel.resetSwatchesPro
import com.kastamonushop.app.viewmodel.resetToolPresetsPro
import kotlin.math.roundToInt

/**
 * Isolated host for Parça 8 panels so StudioBottomPanelHost stays well below JVM 64KB bytecode limit.
 */
@Composable
internal fun BrushHarmonyActionsPanelHost(
    panel: BottomPanel,
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onImportSwatches: () -> Unit = {},
    onExportSwatches: () -> Unit = {},
    onImportAbr: () -> Unit = {},
    onImportBrushImage: () -> Unit = {}
) {
    val closeToDock: () -> Unit = {
        s.requestCloseActivePanelAction?.invoke() ?: run {
            vm.endProxyPreview()
            s.singleFingerPanMode = false
            s.activePanel = BottomPanel.DOCK
            s.activeWorkspaceV2 = s.lastWorkspaceV2
        }
    }
    val commitToDock: () -> Unit = {
        s.singleFingerPanMode = false
        s.activePanel = BottomPanel.DOCK
        s.activeWorkspaceV2 = null
    }
    when (panel) {
        BottomPanel.PALETTE_STUDIO_PRO_EDIT -> PaletteHarmonyProPanel(vm, state, s, onImportSwatches, onExportSwatches, closeToDock)
        BottomPanel.BRUSH_DYNAMICS_PRO_EDIT -> BrushDynamicsProPanel(vm, state, s, onImportAbr, onImportBrushImage, closeToDock)
        BottomPanel.PEN_PATH_PRO_EDIT -> PenBezierPathProPanel(vm, state, s, closeToDock, commitToDock)
        BottomPanel.ACTIONS_GRID_PRO_EDIT -> ActionsAndGridProPanel(vm, s, closeToDock)
        else -> Unit
    }
}

private fun computeColorHarmonies(baseHex: String, mode: Int): List<String> {
    val argb = runCatching { AndroidColor.parseColor(if (baseHex.startsWith("#")) baseHex else "#$baseHex") }
        .getOrDefault(AndroidColor.WHITE)
    val hsv = FloatArray(3)
    AndroidColor.colorToHSV(argb, hsv)
    val shifts = when (mode) {
        0 -> listOf(0f, 180f)                      // Tamamlayıcı
        1 -> listOf(-30f, 0f, 30f)                 // Analog
        2 -> listOf(0f, 120f, 240f)                // Üçlü
        else -> listOf(0f, 150f, 210f)             // Bölünmüş Tamamlayıcı
    }
    return shifts.map { dh ->
        val h = ((hsv[0] + dh) % 360f + 360f) % 360f
        val c = AndroidColor.HSVToColor(floatArrayOf(h, hsv[1].coerceAtLeast(0.25f), hsv[2].coerceAtLeast(0.25f)))
        String.format("#%06X", 0xFFFFFF and c)
    }
}

// =========================================================================
// 1. SMART PALETTE & COLOR HARMONY STUDIO PRO
// =========================================================================
@Composable
private fun PaletteHarmonyProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onImportSwatches: () -> Unit,
    onExportSwatches: () -> Unit,
    onClose: () -> Unit
) {
    var engineSwatchGroups by remember { mutableStateOf<List<Pair<String, List<Pair<String, String>>>>>(emptyList()) }
    LaunchedEffect(s.swatchRefreshTick) {
        vm.listSwatchesAsync { engineSwatchGroups = it }
    }
    val ctx = LocalContext.current
    var extracted by remember { mutableStateOf<List<String>>(emptyList()) }
    var loading by remember { mutableStateOf(false) }
    var harmonyMode by remember { mutableIntStateOf(0) }
    var savedPalettes by remember { mutableStateOf(PresetLibraryStores.loadPalettes(ctx)) }
    var showSaveDialog by remember { mutableStateOf(false) }
    var paletteNameDraft by remember { mutableStateOf("Marka Paletim") }

    val harmonies = remember(state.colorHex, harmonyMode) {
        computeColorHarmonies(state.colorHex, harmonyMode)
    }

    LaunchedEffect(Unit) {
        loading = true
        vm.extractDominantPalette(6) { cols ->
            extracted = cols
            loading = false
        }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .imePadding()
                .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        BottomEditorHeader(
            title = "Renk Paleti & Uyum Stüdyosu",
            subtitle = "Aktif Renk: ${state.colorHex.uppercase()}",
            applyLabel = null,
            onClose = onClose,
            onApply = null
        )

        // Extracted Dominant Palette from Photo
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text("Fotoğraftan Çıkarılan Palet", color = StudioDesignTokens.TextPrimary, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                TextButton(
                    onClick = {
                        loading = true
                        vm.extractDominantPalette(6) { cols ->
                            extracted = cols
                            loading = false
                        }
                    },
                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)
                ) {
                    Text("Yenile", color = StudioDesignTokens.TextSecondary, fontSize = 11.sp)
                }
                if (extracted.isNotEmpty()) {
                    TextButton(
                        onClick = { showSaveDialog = true },
                        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)
                    ) {
                        Text("Paleti Kaydet", color = StudioDesignTokens.Accent, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }

        if (loading) {
            LinearProgressIndicator(
                modifier = Modifier.fillMaxWidth().height(3.dp),
                color = StudioDesignTokens.Accent,
                trackColor = StudioDesignTokens.Surface3
            )
        } else {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                extracted.forEach { hex ->
                    PaletteSwatchTile(hex = hex, selected = state.colorHex.equals(hex, true)) {
                        vm.updateBrush(colorHex = hex)
                        vm.showActionHud("Renk seçildi: $hex")
                    }
                }
            }
        }

        // Color Harmony Generator
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            listOf("Tamamlayıcı", "Analog", "Üçlü", "Bölünmüş").forEachIndexed { idx, lbl ->
                ProPill(selected = harmonyMode == idx, onClick = { harmonyMode = idx }, label = { Text(lbl, fontSize = 10.sp) })
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            harmonies.forEach { hex ->
                PaletteSwatchTile(hex = hex, selected = state.colorHex.equals(hex, true)) {
                    vm.updateBrush(colorHex = hex)
                    vm.showActionHud("Uyum rengi: $hex")
                }
            }
        }

        // v2.9.24 PhotoCraft Swatches Library (.aco / .ase)
        var swatchDeleteMode by remember { mutableStateOf(false) }
        var renameGroupTarget by remember { mutableStateOf<String?>(null) }
        var renameGroupDraft by remember { mutableStateOf("") }
        HorizontalDivider(color = StudioDesignTokens.HairlineBorder)
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(
                selected = true,
                onClick = {
                    val cols = extracted.ifEmpty { harmonies }
                    vm.addColorsToSwatchGroupPro("Fotoğraf Kartelası", cols) {
                        s.swatchRefreshTick++
                    }
                },
                label = { Text("+ Kartelaya Kaydet", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = onImportSwatches,
                label = { Text(".aco/.ase Yükle", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = onExportSwatches,
                label = { Text(".aco Dışa Aktar", fontSize = 10.sp) }
            )
            ProPill(
                selected = swatchDeleteMode,
                onClick = { swatchDeleteMode = !swatchDeleteMode },
                label = { Text(if (swatchDeleteMode) "Silme Modu ✓" else "Renk Sil", fontSize = 10.sp, color = if (swatchDeleteMode) Color(0xFFFF8A8A) else StudioDesignTokens.TextPrimary) }
            )
            ProPill(
                selected = false,
                onClick = {
                    s.confirmDestructiveAction = "Özel renk kartelaları varsayılana sıfırlansın mı?" to {
                        vm.resetSwatchesPro { s.swatchRefreshTick++ }
                    }
                },
                label = { Text("Kartela Sıfırla", fontSize = 10.sp, color = Color(0xFFFF8A8A)) }
            )
        }
        if (engineSwatchGroups.isNotEmpty()) {
            engineSwatchGroups.asReversed().forEach { (gName, swatches) ->
                if (swatches.isNotEmpty()) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Text(
                            gName,
                            color = StudioDesignTokens.TextSecondary,
                            fontSize = 10.5.sp,
                            modifier = Modifier
                                .widthIn(max = 88.dp)
                                .clickable { renameGroupTarget = gName; renameGroupDraft = gName },
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        Row(
                            modifier = Modifier.weight(1f).horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(2.dp)
                        ) {
                            swatches.forEach { (nm, hex) ->
                                Box(
                                    modifier = Modifier
                                        .size(44.dp)
                                        .clip(CircleShape)
                                        .clickable {
                                            if (swatchDeleteMode) {
                                                vm.deleteSwatchPro(nm, gName) { s.swatchRefreshTick++ }
                                            } else {
                                                vm.updateBrush(colorHex = hex)
                                                vm.showActionHud("$nm ($hex)")
                                            }
                                        },
                                    contentAlignment = Alignment.Center
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(28.dp)
                                            .clip(CircleShape)
                                            .background(parseSafeColorHex(hex, Color.White))
                                            .border(1.dp, StudioDesignTokens.HairlineBorder, CircleShape)
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        val renGrp = renameGroupTarget
        if (renGrp != null) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                OutlinedTextField(
                    value = renameGroupDraft,
                    onValueChange = { renameGroupDraft = it.take(28) },
                    label = { Text("'$renGrp' yeni grup adı", fontSize = 10.sp) },
                    singleLine = true,
                    modifier = Modifier.imePadding().weight(1f)
                )
                Button(
                    onClick = {
                        vm.renameSwatchGroupPro(renGrp, renameGroupDraft) {
                            renameGroupTarget = null
                            s.swatchRefreshTick++
                        }
                    },
                    modifier = Modifier.heightIn(min = 44.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = StudioDesignTokens.Accent, contentColor = Color(0xFF111215))
                ) {
                    Text("Kaydet", fontSize = 11.sp, fontWeight = FontWeight.Bold)
                }
                IconButton(onClick = { renameGroupTarget = null }, modifier = Modifier.size(44.dp)) {
                    Icon(Icons.Default.Close, contentDescription = "İptal", tint = StudioDesignTokens.TextMuted)
                }
            }
        }

        // Saved Palettes
        if (savedPalettes.isNotEmpty()) {
            Text("Kayıtlı Paletlerim", color = StudioDesignTokens.TextSecondary, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
            savedPalettes.forEach { pal ->
                Surface(
                    shape = RoundedCornerShape(StudioDesignTokens.RadiusMd),
                    color = StudioDesignTokens.Surface2,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Text(pal.name, color = StudioDesignTokens.TextPrimary, fontSize = 11.sp, fontWeight = FontWeight.Medium, modifier = Modifier.widthIn(max = 90.dp), maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Row(modifier = Modifier.weight(1f).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                            pal.colors.forEach { hex ->
                                Box(
                                    modifier = Modifier
                                        .size(24.dp)
                                        .clip(CircleShape)
                                        .background(parseSafeColorHex(hex, Color.White))
                                        .border(1.dp, StudioDesignTokens.HairlineBorder, CircleShape)
                                        .clickable {
                                            vm.updateBrush(colorHex = hex)
                                            vm.showActionHud("Renk: $hex")
                                        }
                                )
                            }
                        }
                        IconButton(
                            onClick = {
                                val next = savedPalettes.filterNot { it.id == pal.id }
                                PresetLibraryStores.savePalettes(ctx, next)
                                savedPalettes = next
                            },
                            modifier = Modifier.size(30.dp)
                        ) {
                            Icon(Icons.Default.DeleteOutline, contentDescription = "Sil", tint = StudioDesignTokens.Danger, modifier = Modifier.size(16.dp))
                        }
                    }
                }
            }
        }
    }

    if (showSaveDialog) {
        AlertDialog(
            onDismissRequest = { showSaveDialog = false },
            containerColor = StudioDesignTokens.Surface1,
            title = { Text("Paleti Kaydet", color = StudioDesignTokens.TextPrimary, fontSize = 15.sp, fontWeight = FontWeight.Bold) },
            text = {
                OutlinedTextField(modifier = Modifier.imePadding(), 
                    value = paletteNameDraft,
                    onValueChange = { paletteNameDraft = it.take(28) },
                    label = { Text("Palet Adı") },
                    singleLine = true
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    val item = SavedColorPalette(
                        id = "pal_${System.currentTimeMillis()}",
                        name = paletteNameDraft.ifBlank { "Paletim" },
                        colors = extracted.ifEmpty { harmonies }
                    )
                    val next = listOf(item) + savedPalettes
                    PresetLibraryStores.savePalettes(ctx, next)
                    savedPalettes = next
                    showSaveDialog = false
                }) { Text("Kaydet", color = StudioDesignTokens.Accent, fontWeight = FontWeight.Bold) }
            },
            dismissButton = {
                TextButton(onClick = { showSaveDialog = false }) { Text("İptal", color = StudioDesignTokens.TextMuted) }
            }
        )
    }
}

@Composable
private fun PaletteSwatchTile(hex: String, selected: Boolean, onClick: () -> Unit) {
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        modifier = Modifier
            .clip(RoundedCornerShape(StudioDesignTokens.RadiusSm))
            .clickable(onClick = onClick)
            .padding(2.dp)
    ) {
        Box(
            modifier = Modifier
                .size(38.dp)
                .clip(RoundedCornerShape(StudioDesignTokens.RadiusSm))
                .background(parseSafeColorHex(hex, Color.White))
                .border(
                    width = if (selected) 2.dp else 1.dp,
                    color = if (selected) StudioDesignTokens.Accent else StudioDesignTokens.HairlineBorder,
                    shape = RoundedCornerShape(StudioDesignTokens.RadiusSm)
                )
        )
        Text(hex.uppercase(), color = StudioDesignTokens.TextMuted, fontSize = 9.5.sp)
    }
}

// =========================================================================
// 2. BRUSH DYNAMICS PRO & CUSTOM BRUSH PRESET STUDIO
// =========================================================================
internal fun syncSessionBrushFromJson(s: StudioSessionState, rawObj: org.json.JSONObject) {
    val obj = rawObj.optJSONObject("brush") ?: rawObj
    if (obj.has("spacing")) s.brushSpacing = obj.optDouble("spacing", s.brushSpacing.toDouble()).toFloat().coerceIn(0.05f, 2.0f)
    obj.optJSONObject("scattering")?.let { sc ->
        if (!sc.optBoolean("enabled", true)) {
            s.brushScatter = 0f
        } else {
            val j = sc.optJSONObject("scatter")?.optDouble("jitter", Double.NaN)
            if (j != null && !j.isNaN()) s.brushScatter = j.toFloat().coerceIn(0f, 5f)
            else if (sc.has("scatter")) s.brushScatter = sc.optDouble("scatter", s.brushScatter.toDouble()).toFloat().coerceIn(0f, 5f)
        }
    }
    obj.optJSONObject("shapeDynamics")?.let { sd ->
        if (!sd.optBoolean("enabled", true)) {
            s.brushSizeJitter = 0f
            s.brushAngleJitter = 0f
        } else {
            sd.optJSONObject("size")?.let { if (it.has("jitter")) s.brushSizeJitter = it.optDouble("jitter", s.brushSizeJitter.toDouble()).toFloat().coerceIn(0f, 1f) }
            sd.optJSONObject("angle")?.let { if (it.has("jitter")) s.brushAngleJitter = it.optDouble("jitter", s.brushAngleJitter.toDouble()).toFloat().coerceIn(0f, 1f) }
        }
    }
    obj.optJSONObject("transfer")?.let { tr ->
        if (!tr.optBoolean("enabled", true)) {
            s.brushOpacityJitter = 0f
        } else {
            tr.optJSONObject("opacity")?.let {
                if (it.has("jitter")) s.brushOpacityJitter = it.optDouble("jitter", s.brushOpacityJitter.toDouble()).toFloat().coerceIn(0f, 1f)
            }
        }
    }
    obj.optJSONObject("smoothing")?.let { sm ->
        if (!sm.optBoolean("enabled", true)) {
            s.brushSmoothing = 0f
            s.brushPulledString = false
        } else {
            if (sm.has("amount")) s.brushSmoothing = sm.optDouble("amount", s.brushSmoothing.toDouble()).toFloat().coerceIn(0f, 1f)
            if (sm.has("pulledString")) s.brushPulledString = sm.optBoolean("pulledString", s.brushPulledString)
        }
    }
    if (obj.has("roundness")) s.brushRoundness = obj.optDouble("roundness", s.brushRoundness.toDouble()).toFloat().coerceIn(0.05f, 1f)
    if (obj.has("wetEdges")) s.brushWetEdges = obj.optBoolean("wetEdges", s.brushWetEdges)
    if (obj.has("noise")) s.brushNoise = obj.optBoolean("noise", s.brushNoise)
    obj.optJSONObject("colorDynamics")?.let { cd ->
        if (!cd.optBoolean("enabled", true)) {
            s.brushHueJitter = 0f
            s.brushSatJitter = 0f
            s.brushBrightJitter = 0f
        } else {
            if (cd.has("hueJitter")) s.brushHueJitter = cd.optDouble("hueJitter", s.brushHueJitter.toDouble()).toFloat().coerceIn(0f, 1f)
            if (cd.has("saturationJitter")) s.brushSatJitter = cd.optDouble("saturationJitter", s.brushSatJitter.toDouble()).toFloat().coerceIn(0f, 1f)
            if (cd.has("brightnessJitter")) s.brushBrightJitter = cd.optDouble("brightnessJitter", s.brushBrightJitter.toDouble()).toFloat().coerceIn(0f, 1f)
        }
    }
    obj.optJSONObject("dualBrush")?.let { db ->
        if (db.has("enabled")) s.brushDualEnabled = db.optBoolean("enabled", s.brushDualEnabled)
        if (db.has("size")) s.brushDualSize = db.optDouble("size", s.brushDualSize.toDouble()).toFloat().coerceIn(2f, 200f)
        if (db.has("scatter")) s.brushDualScatter = db.optDouble("scatter", s.brushDualScatter.toDouble()).toFloat().coerceIn(0f, 5f)
    }
    obj.optJSONObject("texture")?.let { tx ->
        if (tx.has("enabled")) s.brushTextureEnabled = tx.optBoolean("enabled", s.brushTextureEnabled)
        if (tx.has("scale")) s.brushTextureScale = (tx.optDouble("scale", 1.0).toFloat() * 100f).coerceIn(10f, 400f)
    }
}

@Composable
internal fun VisualBrushCard(
    name: String,
    isCustom: Boolean,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val lower = name.lowercase()
    val isSoft = lower.contains("soft") || lower.contains("airbrush") || lower.contains("blur") || lower.contains("yumuşak")
    val isCalligraphy = lower.contains("calligraphy") || lower.contains("flat") || lower.contains("chisel") || lower.contains("kaligrafi")
    val isTextured = lower.contains("pencil") || lower.contains("chalk") || lower.contains("charcoal") ||
        lower.contains("pastel") || lower.contains("spatter") || lower.contains("dry") || lower.contains("rough") ||
        lower.contains("noise") || lower.contains("tebeşir") || lower.contains("kömür")
    val isFine = lower.contains("fine") || lower.contains("thin") || lower.contains("ince")

    Surface(
        shape = RoundedCornerShape(10.dp),
        color = if (selected) StudioV2Colors.AmberSoft else Color(0xFF1A1E28),
        border = BorderStroke(
            width = if (selected) 1.5.dp else 1.dp,
            color = if (selected) StudioDesignTokens.Accent else Color(0x22FFFFFF)
        ),
        modifier = modifier
            .width(76.dp)
            .height(68.dp)
            .clickable(onClick = onClick)
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 4.dp, vertical = 4.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.SpaceBetween
        ) {
            Canvas(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(34.dp)
            ) {
                val w = size.width
                val h = size.height
                val strokeColor = if (selected) StudioV2Colors.Amber else Color.White
                val path = Path().apply {
                    moveTo(w * 0.12f, h * 0.72f)
                    cubicTo(w * 0.32f, h * 0.12f, w * 0.68f, h * 0.88f, w * 0.88f, h * 0.28f)
                }
                when {
                    isSoft -> {
                        drawPath(path, strokeColor.copy(alpha = 0.14f), style = Stroke(width = 14f, cap = StrokeCap.Round, join = StrokeJoin.Round))
                        drawPath(path, strokeColor.copy(alpha = 0.30f), style = Stroke(width = 9f, cap = StrokeCap.Round, join = StrokeJoin.Round))
                        drawPath(path, strokeColor.copy(alpha = 0.85f), style = Stroke(width = 4.5f, cap = StrokeCap.Round, join = StrokeJoin.Round))
                    }
                    isCalligraphy -> {
                        val steps = 16
                        for (i in 0..steps) {
                            val t = i / steps.toFloat()
                            val x = w * (0.14f + 0.72f * t)
                            val y = h * (0.5f + 0.26f * kotlin.math.sin((t * 2.0 * Math.PI).toFloat()))
                            drawLine(
                                color = strokeColor.copy(alpha = 0.9f),
                                start = Offset(x - 4.5f, y + 3.2f),
                                end = Offset(x + 4.5f, y - 3.2f),
                                strokeWidth = 3.0f,
                                cap = StrokeCap.Butt
                            )
                        }
                    }
                    isTextured -> {
                        val steps = 22
                        for (i in 0..steps) {
                            val t = i / steps.toFloat()
                            val cx = w * (0.12f + 0.76f * t)
                            val cy = h * (0.5f + 0.28f * kotlin.math.sin((t * 2.0 * Math.PI).toFloat()))
                            val jitterX = ((i * 7 % 5) - 2) * 1.4f
                            val jitterY = ((i * 11 % 5) - 2) * 1.3f
                            val rad = 1.6f + (i % 3) * 0.9f
                            drawCircle(
                                color = strokeColor.copy(alpha = 0.55f + (i % 4) * 0.11f),
                                radius = rad,
                                center = Offset(cx + jitterX, cy + jitterY)
                            )
                        }
                    }
                    else -> {
                        val sw = if (isFine) 2.2f else 5.2f
                        drawPath(path, strokeColor.copy(alpha = 0.92f), style = Stroke(width = sw, cap = StrokeCap.Round, join = StrokeJoin.Round))
                    }
                }
            }
            Text(
                text = if (isCustom) "★ $name" else name,
                fontSize = 9.5.sp,
                lineHeight = 11.sp,
                fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                color = if (selected) StudioV2Colors.Amber else StudioDesignTokens.TextPrimary,
                maxLines = 2,
                textAlign = TextAlign.Center,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
private fun BrushDynamicsProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onImportAbr: () -> Unit = {},
    onImportBrushImage: () -> Unit = {},
    onClose: () -> Unit
) {
    val ctx = LocalContext.current
    var savedBrushes by remember { mutableStateOf(PresetLibraryStores.loadBrushes(ctx)) }
    var showSaveDialog by remember { mutableStateOf(false) }
    var brushNameDraft by remember { mutableStateOf("Özel Fırçam") }
    var showDefineFromSelDialog by remember { mutableStateOf(false) }
    var stampBrushNameDraft by remember { mutableStateOf("İmza Damga") }

    val pushDynamics: () -> Unit = {
        vm.updateBrushDynamics(
            spacing = s.brushSpacing,
            scatter = s.brushScatter,
            sizeJitter = s.brushSizeJitter,
            angleJitter = s.brushAngleJitter,
            opacityJitter = s.brushOpacityJitter
        )
    }
    val pushProEngine: () -> Unit = {
        vm.updateBrushProEngineDynamics(
            smoothing = s.brushSmoothing,
            pulledString = s.brushPulledString,
            roundness = s.brushRoundness,
            wetEdges = s.brushWetEdges,
            noise = s.brushNoise,
            hueJitter = s.brushHueJitter,
            satJitter = s.brushSatJitter,
            brightJitter = s.brushBrightJitter,
            dualEnabled = s.brushDualEnabled,
            dualSize = s.brushDualSize,
            dualScatter = s.brushDualScatter
        )
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 280.dp)
            .imePadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Fırça Stüdyosu Pro",
            subtitle = "Dinamikler, .abr Fırça, Görsel Uç & Doku Deseni",
            applyLabel = "Kaydet",
            onClose = onClose,
            onApply = { showSaveDialog = true }
        )

        LaunchedEffect(Unit) {
            vm.getBrushSettingsJsonAsync { raw ->
                runCatching { org.json.JSONObject(raw) }.getOrNull()?.let { obj ->
                    syncSessionBrushFromJson(s, obj)
                }
            }
            if (s.patList.isEmpty()) {
                vm.listPatternsAsync { items ->
                    s.patList = items
                    if (items.isNotEmpty() && s.brushTexturePatternId.isBlank()) {
                        s.brushTexturePatternId = items.first().first
                    }
                }
            } else if (s.brushTexturePatternId.isBlank()) {
                s.brushTexturePatternId = s.patList.first().first
            }
        }

        // v2.9.28 Parça 4: .abr import, Image brush, Tip rotation, Texture pattern
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Surface(
                shape = RoundedCornerShape(10.dp),
                color = StudioV2Colors.AmberSoft,
                border = androidx.compose.foundation.BorderStroke(1.dp, StudioV2Colors.Amber),
                modifier = Modifier
                    .heightIn(min = 44.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .clickable(onClick = onImportAbr)
            ) {
                Box(modifier = Modifier.padding(horizontal = 12.dp), contentAlignment = Alignment.Center) {
                    Text("+ .abr Fırça", fontSize = 11.sp, fontWeight = FontWeight.Bold, color = StudioV2Colors.Amber, maxLines = 1, softWrap = false)
                }
            }
            ProPill(selected = false, onClick = onImportBrushImage, label = { Text("+ Görselden Uç", fontSize = 10.sp) })
            ProPill(selected = false, onClick = { showDefineFromSelDialog = true }, label = { Text("+ Seçimden İmza", fontSize = 10.sp) })
            ProPill(selected = false, onClick = { vm.rotateBrushTipPro(-15f) }, label = { Text("↺ -15°", fontSize = 10.sp) })
            ProPill(selected = false, onClick = { vm.rotateBrushTipPro(15f) }, label = { Text("↻ +15°", fontSize = 10.sp) })
            ProPill(
                selected = s.brushTextureEnabled,
                onClick = {
                    val patId = s.brushTexturePatternId.ifBlank { s.patList.firstOrNull()?.first.orEmpty() }
                    if (patId.isNotBlank()) {
                        s.brushTexturePatternId = patId
                        s.brushTextureEnabled = !s.brushTextureEnabled
                        vm.setBrushTexturePatternPro(patId, s.brushTextureScale, s.brushTextureEnabled)
                    } else {
                        vm.showStatus("Önce Desen Dolgu panelinden bir desen tanımla veya .pat yükle", 2800L)
                    }
                },
                label = { Text(if (s.brushTextureEnabled) "Doku ✓" else "Fırça Dokusu", fontSize = 10.sp) }
            )
        }
        var engineBrushPresets by remember { mutableStateOf<List<Triple<String, Boolean, String>>>(emptyList()) }
        LaunchedEffect(s.brushPresetsRefreshTick) {
            vm.listBrushPresetsAsync { engineBrushPresets = it }
        }
        var textureScaleUserTick by remember { mutableIntStateOf(0) }
        LaunchedEffect(textureScaleUserTick) {
            if (textureScaleUserTick == 0) return@LaunchedEffect
            kotlinx.coroutines.delay(120L)
            if (s.brushTextureEnabled && s.brushTexturePatternId.isNotBlank()) {
                vm.setBrushTexturePatternPro(s.brushTexturePatternId, s.brushTextureScale, true, silent = true)
            }
        }
        if (engineBrushPresets.isNotEmpty()) {
            Text("İçe Aktarılan & Motor Fırçaları (${engineBrushPresets.size})", color = StudioDesignTokens.TextSecondary, fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold)
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                engineBrushPresets.forEach { (bName, isBuiltin, _) ->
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
        if (s.brushTextureEnabled && s.patList.isNotEmpty()) {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(5.dp)
            ) {
                s.patList.forEach { (pid, pnm) ->
                    ProPill(
                        selected = s.brushTexturePatternId == pid,
                        onClick = {
                            s.brushTexturePatternId = pid
                            vm.setBrushTexturePatternPro(pid, s.brushTextureScale, true, silent = false)
                        },
                        label = { Text(pnm, fontSize = 9.5.sp) }
                    )
                }
            }
            CompactSliderRow(
                label = "Doku Ölçeği",
                valueText = "%${s.brushTextureScale.roundToInt()}",
                value = s.brushTextureScale,
                range = 10f..400f,
                defaultValue = 100f,
                onChange = { s.brushTextureScale = it; textureScaleUserTick++ }
            )
        }

        CompactSliderRow("Aralık", "${(s.brushSpacing * 100).roundToInt()}%", s.brushSpacing, range = 0.05f..2.0f, defaultValue = 0.15f, onChange = { s.brushSpacing = it; pushDynamics() })
        CompactSliderRow("Dağılma", "${(s.brushScatter * 100).roundToInt()}%", s.brushScatter, range = 0f..5.0f, defaultValue = 0f, onChange = { s.brushScatter = it; pushDynamics() })
        CompactSliderRow("Boyut Tit.", "${(s.brushSizeJitter * 100).roundToInt()}%", s.brushSizeJitter, range = 0f..1f, defaultValue = 0f, onChange = { s.brushSizeJitter = it; pushDynamics() })
        CompactSliderRow("Açı Tit.", "${(s.brushAngleJitter * 100).roundToInt()}%", s.brushAngleJitter, range = 0f..1f, defaultValue = 0f, onChange = { s.brushAngleJitter = it; pushDynamics() })
        CompactSliderRow("Opak. Tit.", "${(s.brushOpacityJitter * 100).roundToInt()}%", s.brushOpacityJitter, range = 0f..1f, defaultValue = 0f, onChange = { s.brushOpacityJitter = it; pushDynamics() })

        Text("Pro Fırça Motoru (Stabilizatör, Suluboya & Renk)", color = StudioDesignTokens.TextSecondary, fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold)
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(
                selected = s.brushPulledString,
                onClick = {
                    s.brushPulledString = !s.brushPulledString
                    if (s.brushPulledString && s.brushSmoothing < 0.25f) s.brushSmoothing = 0.45f
                    pushProEngine()
                },
                label = { Text(if (s.brushPulledString) "İpli Stabilizatör ✓" else "İpli Stabilizatör", fontSize = 10.sp) }
            )
            ProPill(
                selected = s.brushWetEdges,
                onClick = { s.brushWetEdges = !s.brushWetEdges; pushProEngine() },
                label = { Text(if (s.brushWetEdges) "Islak Kenar ✓" else "Islak Kenar", fontSize = 10.sp) }
            )
            ProPill(
                selected = s.brushNoise,
                onClick = { s.brushNoise = !s.brushNoise; pushProEngine() },
                label = { Text(if (s.brushNoise) "Gürültü ✓" else "Gürültü", fontSize = 10.sp) }
            )
            ProPill(
                selected = s.brushDualEnabled,
                onClick = { s.brushDualEnabled = !s.brushDualEnabled; pushProEngine() },
                label = { Text(if (s.brushDualEnabled) "Çift Fırça ✓" else "Çift Fırça", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = {
                    s.brushSmoothing = 0f; s.brushPulledString = false; s.brushRoundness = 1f
                    s.brushWetEdges = false; s.brushNoise = false
                    s.brushHueJitter = 0f; s.brushSatJitter = 0f; s.brushBrightJitter = 0f
                    s.brushDualEnabled = false; s.brushDualSize = 24f; s.brushDualScatter = 0f
                    pushProEngine()
                    vm.showActionHud("Pro fırça motoru sıfırlandı")
                },
                label = { Text("Sıfırla", fontSize = 10.sp, color = Color(0xFFFF8A8A)) }
            )
        }
        CompactSliderRow("Stabilizatör", "%${(s.brushSmoothing * 100).roundToInt()}", s.brushSmoothing, range = 0f..1f, defaultValue = 0f, onChange = { s.brushSmoothing = it; pushProEngine() })
        CompactSliderRow("Yuvarlaklık", "%${(s.brushRoundness * 100).roundToInt()}", s.brushRoundness, range = 0.05f..1f, defaultValue = 1f, onChange = { s.brushRoundness = it; pushProEngine() })
        CompactSliderRow("Ton Titreşimi", "%${(s.brushHueJitter * 100).roundToInt()}", s.brushHueJitter, range = 0f..1f, defaultValue = 0f, onChange = { s.brushHueJitter = it; pushProEngine() })
        CompactSliderRow("Doyg. Titreşimi", "%${(s.brushSatJitter * 100).roundToInt()}", s.brushSatJitter, range = 0f..1f, defaultValue = 0f, onChange = { s.brushSatJitter = it; pushProEngine() })
        CompactSliderRow("Parl. Titreşimi", "%${(s.brushBrightJitter * 100).roundToInt()}", s.brushBrightJitter, range = 0f..1f, defaultValue = 0f, onChange = { s.brushBrightJitter = it; pushProEngine() })
        if (s.brushDualEnabled) {
            CompactSliderRow("Çift Fırça Boyut", "${s.brushDualSize.roundToInt()} px", s.brushDualSize, range = 2f..200f, defaultValue = 24f, onChange = { s.brushDualSize = it; pushProEngine() })
            CompactSliderRow("Çift Dağılma", "%${(s.brushDualScatter * 100).roundToInt()}", s.brushDualScatter, range = 0f..5f, defaultValue = 0f, onChange = { s.brushDualScatter = it; pushProEngine() })
        }

        if (savedBrushes.isNotEmpty()) {
            Text("Kayıtlı Fırçalarım (${savedBrushes.size})", color = StudioDesignTokens.TextSecondary, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                savedBrushes.forEach { b ->
                    Surface(
                        shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
                        color = StudioDesignTokens.Surface2,
                        border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder)
                    ) {
                        Row(
                            modifier = Modifier
                                .clickable {
                                    vm.updateBrush(size = b.size, hardness = b.hardness, opacity = b.opacity, flow = b.flow)
                                    s.brushSpacing = b.spacing
                                    s.brushScatter = b.scatter
                                    s.brushSizeJitter = b.sizeJitter
                                    s.brushAngleJitter = b.angleJitter
                                    s.brushOpacityJitter = b.opacityJitter
                                    pushDynamics()
                                    s.brushSmoothing = 0f
                                    s.brushPulledString = false
                                    s.brushRoundness = 1f
                                    s.brushWetEdges = false
                                    s.brushNoise = false
                                    s.brushHueJitter = 0f
                                    s.brushSatJitter = 0f
                                    s.brushBrightJitter = 0f
                                    s.brushDualEnabled = false
                                    pushProEngine()
                                    vm.showActionHud("Fırça yüklendi: ${b.name}")
                                }
                                .padding(start = 10.dp, end = 4.dp, top = 5.dp, bottom = 5.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Text(b.name, color = StudioDesignTokens.TextPrimary, fontSize = 11.sp)
                            IconButton(
                                onClick = {
                                    val next = savedBrushes.filterNot { it.id == b.id }
                                    PresetLibraryStores.saveBrushes(ctx, next)
                                    savedBrushes = next
                                },
                                modifier = Modifier.size(44.dp)
                            ) {
                                Icon(Icons.Default.Close, contentDescription = "Sil", tint = StudioDesignTokens.TextMuted, modifier = Modifier.size(15.dp))
                            }
                        }
                    }
                }
            }
        }

        // v2.9.36 Parça 7: Engine Tool Presets (tool.presets.list/select/new/edit/reset)
        var engineToolPresets by remember { mutableStateOf<List<com.kastamonushop.app.viewmodel.ToolPresetItem>>(emptyList()) }
        var showSaveToolPreset by remember { mutableStateOf(false) }
        var toolPresetDraft by remember { mutableStateOf("") }
        var renamingToolPreset by remember { mutableStateOf<String?>(null) }
        var renameToolDraft by remember { mutableStateOf("") }

        fun reloadToolPresets() {
            vm.listToolPresetsAsync("") { engineToolPresets = it }
        }
        LaunchedEffect(Unit) { reloadToolPresets() }

        Text("Motor Araç Şablonları (${engineToolPresets.size})", color = StudioDesignTokens.TextSecondary, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ProPill(
                selected = showSaveToolPreset,
                onClick = { showSaveToolPreset = !showSaveToolPreset },
                label = { Text("+ Şablon", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = {
                    s.confirmDestructiveAction = "Özel araç şablonları varsayılana sıfırlansın mı?" to {
                        vm.resetToolPresetsPro { reloadToolPresets() }
                    }
                },
                label = { Text("Sıfırla", fontSize = 10.sp, color = Color(0xFFFF8A8A)) }
            )
            engineToolPresets.forEach { tp ->
                Surface(
                    shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
                    color = StudioDesignTokens.Surface2,
                    border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder)
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier.padding(start = 10.dp, end = 2.dp)
                    ) {
                        Text(
                            text = tp.name,
                            color = StudioDesignTokens.TextPrimary,
                            fontSize = 11.sp,
                            modifier = Modifier
                                .clickable { vm.selectToolPresetPro(tp.name) { obj -> syncSessionBrushFromJson(s, obj) } }
                                .padding(vertical = 8.dp)
                        )
                        IconButton(
                            onClick = {
                                renamingToolPreset = tp.name
                                renameToolDraft = tp.name
                            },
                            modifier = Modifier.size(44.dp)
                        ) {
                            Icon(Icons.Default.Edit, contentDescription = "Yeniden Adlandır", tint = Color(0xFF93C5FD), modifier = Modifier.size(15.dp))
                        }
                        IconButton(
                            onClick = {
                                s.confirmDestructiveAction = "'${tp.name}' araç şablonu silinsin mi?" to {
                                    vm.deleteToolPresetPro(tp.name) { reloadToolPresets() }
                                }
                            },
                            modifier = Modifier.size(44.dp)
                        ) {
                            Icon(Icons.Default.Close, contentDescription = "Sil", tint = Color(0xFFFF8A8A), modifier = Modifier.size(14.dp))
                        }
                    }
                }
            }
        }
        if (showSaveToolPreset) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                OutlinedTextField(
                    value = toolPresetDraft,
                    onValueChange = { toolPresetDraft = it.take(28) },
                    label = { Text("Yeni araç şablonu adı", fontSize = 10.sp) },
                    singleLine = true,
                    modifier = Modifier.imePadding().weight(1f)
                )
                Button(
                    onClick = {
                        val nm = toolPresetDraft.trim().ifBlank { "Fırça Şablonu" }
                        vm.saveToolPresetPro(nm, "brush") {
                            toolPresetDraft = ""
                            showSaveToolPreset = false
                            reloadToolPresets()
                        }
                    },
                    modifier = Modifier.heightIn(min = 44.dp)
                ) {
                    Text("Kaydet", fontSize = 11.sp)
                }
            }
        }
        if (renamingToolPreset != null) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                OutlinedTextField(
                    value = renameToolDraft,
                    onValueChange = { renameToolDraft = it.take(28) },
                    label = { Text("Yeni şablon adı", fontSize = 10.sp) },
                    singleLine = true,
                    modifier = Modifier.weight(1f)
                )
                Button(
                    onClick = {
                        val old = renamingToolPreset
                        val nw = renameToolDraft.trim()
                        if (old != null && nw.isNotEmpty()) {
                            vm.renameToolPresetPro(old, nw) { reloadToolPresets() }
                        }
                        renamingToolPreset = null
                        renameToolDraft = ""
                    },
                    modifier = Modifier.heightIn(min = 44.dp)
                ) {
                    Text("Kaydet", fontSize = 11.sp)
                }
            }
        }
    }

    if (showDefineFromSelDialog) {
        AlertDialog(
            onDismissRequest = { showDefineFromSelDialog = false },
            containerColor = StudioDesignTokens.Surface1,
            title = { Text("Seçimden Fırça / İmza Oluştur", color = StudioDesignTokens.TextPrimary, fontSize = 15.sp, fontWeight = FontWeight.Bold) },
            text = {
                Column(
                    modifier = Modifier.imePadding(),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Text(
                        "Aktif seçim (veya tüm tuval) kalıcı damga/imza fırçasına dönüştürülür.",
                        color = StudioDesignTokens.TextSecondary,
                        fontSize = 12.sp
                    )
                    OutlinedTextField(
                        value = stampBrushNameDraft,
                        onValueChange = { stampBrushNameDraft = it },
                        singleLine = true,
                        label = { Text("Fırça / İmza Adı", fontSize = 12.sp) }
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = {
                    val nm = stampBrushNameDraft.trim().ifBlank { vm.nextUniqueStampBrushName() }
                    showDefineFromSelDialog = false
                    vm.defineBrushFromSelectionPro(nm) {
                        s.brushPresetsRefreshTick++
                        vm.setTool(ActiveTool.BRUSH)
                    }
                }) {
                    Text("Oluştur", color = StudioDesignTokens.Accent, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { showDefineFromSelDialog = false }) {
                    Text("İptal", color = StudioDesignTokens.TextSecondary)
                }
            }
        )
    }

    if (showSaveDialog) {
        AlertDialog(
            onDismissRequest = { showSaveDialog = false },
            containerColor = StudioDesignTokens.Surface1,
            title = { Text("Özel Fırça Kaydet", color = StudioDesignTokens.TextPrimary, fontSize = 15.sp, fontWeight = FontWeight.Bold) },
            text = {
                OutlinedTextField(modifier = Modifier.imePadding(), 
                    value = brushNameDraft,
                    onValueChange = { brushNameDraft = it.take(24) },
                    label = { Text("Fırça Adı") },
                    singleLine = true
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    val nm = brushNameDraft.trim().ifBlank { "Fırçam ${savedBrushes.size + 1}" }
                    showSaveDialog = false
                    vm.saveBrushPresetPro(
                        name = nm,
                        captureSize = true,
                        toolSettings = true,
                        captureColor = false
                    ) {
                        s.brushPresetsRefreshTick++
                    }
                }) { Text("Kaydet", color = StudioDesignTokens.Accent, fontWeight = FontWeight.Bold) }
            },
            dismissButton = {
                TextButton(onClick = { showSaveDialog = false }) { Text("İptal", color = StudioDesignTokens.TextMuted) }
            }
        )
    }
}

// =========================================================================
// 3. PEN TOOL & BEZIER PATH STUDIO PRO
// =========================================================================
@Composable
private fun PenBezierPathProPanel(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "Vektör Kalem (Pen & Yol)",
            subtitle = "${s.penPathPoints.size} nokta · Tuvale dokunarak yol çiz",
            applyLabel = null,
            onClose = onClose,
            onApply = null
        )

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(
                selected = s.penPathClosed,
                onClick = { s.penPathClosed = !s.penPathClosed },
                label = { Text(if (s.penPathClosed) "Kapalı Yol" else "Açık Yol", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = false,
                onClick = { if (s.penPathPoints.isNotEmpty()) s.penPathPoints = s.penPathPoints.dropLast(1) },
                label = { Text("Son Noktayı Al", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = false,
                onClick = { s.penPathPoints = emptyList() },
                label = { Text("Temizle", fontSize = 10.5.sp, color = StudioDesignTokens.Danger) }
            )
        }

        CompactSliderRow(
            label = "Kontur",
            valueText = "${s.penStrokeWidth.roundToInt()}px",
            value = s.penStrokeWidth,
            range = 1f..48f,
            defaultValue = 6f,
            onChange = { s.penStrokeWidth = it }
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            val canRun = s.penPathPoints.size >= 2
            Button(
                enabled = canRun,
                onClick = {
                    vm.applyBezierPathPro(s.penPathPoints, true, "select", s.penStrokeWidth, state.colorHex) {
                        s.penPathPoints = emptyList()
                        onCommitted()
                    }
                },
                colors = ButtonDefaults.buttonColors(containerColor = StudioDesignTokens.Surface3, contentColor = StudioDesignTokens.TextPrimary),
                modifier = Modifier.weight(1f),
                contentPadding = PaddingValues(horizontal = 6.dp, vertical = 8.dp)
            ) { Text("Seçim Yap", fontSize = 11.sp, fontWeight = FontWeight.SemiBold) }

            Button(
                enabled = canRun,
                onClick = {
                    vm.applyBezierPathPro(s.penPathPoints, s.penPathClosed, "stroke", s.penStrokeWidth, state.colorHex) {
                        s.penPathPoints = emptyList()
                        onCommitted()
                    }
                },
                colors = ButtonDefaults.buttonColors(containerColor = StudioDesignTokens.Surface3, contentColor = StudioDesignTokens.TextPrimary),
                modifier = Modifier.weight(1f),
                contentPadding = PaddingValues(horizontal = 6.dp, vertical = 8.dp)
            ) { Text("Yolu Çiz", fontSize = 11.sp, fontWeight = FontWeight.SemiBold) }

            Button(
                enabled = s.penPathPoints.size >= 3,
                onClick = {
                    vm.applyBezierPathPro(s.penPathPoints, true, "fill", s.penStrokeWidth, state.colorHex) {
                        s.penPathPoints = emptyList()
                        onCommitted()
                    }
                },
                colors = ButtonDefaults.buttonColors(containerColor = StudioDesignTokens.Accent, contentColor = Color(0xFF111215)),
                modifier = Modifier.weight(1f),
                contentPadding = PaddingValues(horizontal = 6.dp, vertical = 8.dp)
            ) { Text("Doldur", fontSize = 11.sp, fontWeight = FontWeight.Bold) }
        }
    }
}

// =========================================================================
// 4. MACRO ACTIONS / RECIPES & DESIGN GRID + GUIDES PRO
// =========================================================================
@Composable
private fun ActionsAndGridProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    val ctx = LocalContext.current
    var userMacros by remember { mutableStateOf(PresetLibraryStores.loadUserMacros(ctx)) }
    val allMacros = remember(userMacros) { PresetLibraryStores.builtInMacros + userMacros }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        BottomEditorHeader(
            title = "Tarifler (Aksiyon) & Izgara",
            subtitle = "Tek tıkla çoklu işlem + tasarım kılavuzları",
            applyLabel = null,
            onClose = onClose,
            onApply = null
        )

        // Macro Recipes
        Text("Hazır & Özel Tarifler", color = StudioDesignTokens.TextPrimary, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            allMacros.forEach { recipe ->
                Surface(
                    shape = RoundedCornerShape(StudioDesignTokens.RadiusMd),
                    color = StudioDesignTokens.Surface2,
                    border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder),
                    modifier = Modifier
                        .clip(RoundedCornerShape(StudioDesignTokens.RadiusMd))
                        .clickable { vm.runMacroRecipe(recipe) }
                ) {
                    Column(
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(2.dp)
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                            Icon(Icons.Default.PlayArrow, contentDescription = null, tint = StudioDesignTokens.Accent, modifier = Modifier.size(15.dp))
                            Text(recipe.name, color = StudioDesignTokens.TextPrimary, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
                        }
                        Text("${recipe.steps.size} adım · Tek tık", color = StudioDesignTokens.TextMuted, fontSize = 10.sp)
                    }
                }
            }
        }

        // Design Grid & Custom Guides
        Text("Tasarım Izgarası & Kılavuzlar", color = StudioDesignTokens.TextPrimary, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(
                selected = s.designGridEnabled,
                onClick = { s.designGridEnabled = !s.designGridEnabled },
                label = { Text(if (s.designGridEnabled) "Izgara: AÇIK" else "Izgara: Kapalı", fontSize = 10.5.sp) }
            )
            listOf(2, 3, 4, 8, 12).forEach { div ->
                ProPill(
                    selected = s.designGridEnabled && s.designGridDivisions == div,
                    onClick = {
                        s.designGridEnabled = true
                        s.designGridDivisions = div
                    },
                    label = { Text("${div}×${div}", fontSize = 10.5.sp) }
                )
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(
                selected = false,
                onClick = { s.customVGuides = (s.customVGuides + 0.5f).distinct() },
                label = { Text("+ Dikey Merkez", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = { s.customHGuides = (s.customHGuides + 0.5f).distinct() },
                label = { Text("+ Yatay Merkez", fontSize = 10.sp) }
            )
            ProPill(
                selected = false,
                onClick = {
                    s.customVGuides = listOf(0.25f, 0.5f, 0.75f)
                    s.customHGuides = listOf(0.25f, 0.5f, 0.75f)
                },
                label = { Text("+ Çeyrek Kılavuzlar", fontSize = 10.sp) }
            )
            if (s.customVGuides.isNotEmpty() || s.customHGuides.isNotEmpty()) {
                ProPill(
                    selected = false,
                    onClick = {
                        s.customVGuides = emptyList()
                        s.customHGuides = emptyList()
                    },
                    label = { Text("Kılavuzları Temizle", fontSize = 10.sp, color = StudioDesignTokens.Danger) }
                )
            }
        }
    }
}

// =========================================================================
// 5. CANVAS OVERLAYS: DESIGN GRID, CUSTOM GUIDES & LIVE PEN BEZIER PATH
// =========================================================================
@Composable
internal fun BrushPathCanvasOverlays(
    canvasView: VulkanCanvasView?,
    cameraTick: Int,
    docW: Float,
    docH: Float,
    gridEnabled: Boolean,
    gridDivisions: Int,
    vGuides: List<Float>,
    hGuides: List<Float>,
    penModeActive: Boolean,
    penPoints: List<Pair<Float, Float>>,
    penClosed: Boolean
) {
    if (canvasView == null) return
    if (!gridEnabled && vGuides.isEmpty() && hGuides.isEmpty() && (!penModeActive || penPoints.isEmpty())) return

    val dash = remember { PathEffect.dashPathEffect(floatArrayOf(8f, 6f), 0f) }
    val bezPath = remember { Path() }
    Canvas(modifier = Modifier.fillMaxSize()) {
        if (cameraTick < 0) return@Canvas

        // Design Grid
        if (gridEnabled && gridDivisions >= 2) {
            val gridColor = Color(0x44FFFFFF)
            for (i in 1 until gridDivisions) {
                val frac = i.toFloat() / gridDivisions.toFloat()
                val (vx0, vy0) = canvasView.docToScreen(docW * frac, 0f)
                val (vx1, vy1) = canvasView.docToScreen(docW * frac, docH)
                drawLine(gridColor, Offset(vx0, vy0), Offset(vx1, vy1), strokeWidth = 1.2f)

                val (hx0, hy0) = canvasView.docToScreen(0f, docH * frac)
                val (hx1, hy1) = canvasView.docToScreen(docW, docH * frac)
                drawLine(gridColor, Offset(hx0, hy0), Offset(hx1, hy1), strokeWidth = 1.2f)
            }
        }

        // Custom Guides (Cyan)
        val guideColor = Color(0xCC22D3EE)
        vGuides.forEach { frac ->
            val (x0, y0) = canvasView.docToScreen(docW * frac, 0f)
            val (x1, y1) = canvasView.docToScreen(docW * frac, docH)
            drawLine(guideColor, Offset(x0, y0), Offset(x1, y1), strokeWidth = 1.8f, pathEffect = dash)
        }
        hGuides.forEach { frac ->
            val (x0, y0) = canvasView.docToScreen(0f, docH * frac)
            val (x1, y1) = canvasView.docToScreen(docW, docH * frac)
            drawLine(guideColor, Offset(x0, y0), Offset(x1, y1), strokeWidth = 1.8f, pathEffect = dash)
        }

        // Live Pen Tool Path Preview
        if (penModeActive && penPoints.isNotEmpty()) {
            val screenPts = penPoints.map { (dx, dy) ->
                val (sx, sy) = canvasView.docToScreen(dx, dy)
                Offset(sx, sy)
            }
            if (screenPts.size >= 2) {
                bezPath.reset()
            val p = bezPath.apply {
                    moveTo(screenPts[0].x, screenPts[0].y)
                    for (i in 1 until screenPts.size) {
                        lineTo(screenPts[i].x, screenPts[i].y)
                    }
                    if (penClosed && screenPts.size >= 3) close()
                }
                drawPath(p, Color(0x88000000), style = Stroke(width = 4.5f))
                drawPath(p, StudioDesignTokens.Accent, style = Stroke(width = 2.4f))
            }
            screenPts.forEachIndexed { idx, pt ->
                drawCircle(Color.White, radius = 8f, center = pt)
                drawCircle(
                    if (idx == 0) StudioDesignTokens.Success else StudioDesignTokens.Accent,
                    radius = 5f,
                    center = pt
                )
            }
        }
    }
}
