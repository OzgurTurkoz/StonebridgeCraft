package com.kastamonushop.app

import android.graphics.Color as AndroidColor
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyTextKernPairPro
import com.kastamonushop.app.viewmodel.applyTextStylePro
import com.kastamonushop.app.viewmodel.attachTextToCirclePathPro
import com.kastamonushop.app.viewmodel.convertTextShapePro
import com.kastamonushop.app.viewmodel.createTextStylePro
import com.kastamonushop.app.viewmodel.deleteTextStylePro
import com.kastamonushop.app.viewmodel.fillTextInPathPro
import com.kastamonushop.app.viewmodel.listTextStylesPro
import com.kastamonushop.app.viewmodel.replaceAllMissingFontsPro
import com.kastamonushop.app.viewmodel.saveOrLoadDefaultTypeStylesPro
import com.kastamonushop.app.viewmodel.setTextNumeralsPro
import com.kastamonushop.app.viewmodel.setTextPathPlacementPro
import com.kastamonushop.app.viewmodel.toggleFavoriteFontPro
import com.kastamonushop.app.viewmodel.typeOpenTypeTogglePro
import com.kastamonushop.app.viewmodel.typePathOrConvertPro
import com.kastamonushop.app.viewmodel.listFavoriteFontsAsync
import com.kastamonushop.app.viewmodel.pasteLoremIpsumPro
import kotlin.math.roundToInt

private val TEXT_PRO_SWATCHES = listOf(
    "#FFFFFF", "#111318", "#F59E0B", "#EF4444", "#38BDF8",
    "#10B981", "#A855F7", "#F43F5E", "#FDE047", "#FB923C"
)

private val TEXT_PRO_BLENDS = listOf(
    "Normal" to "Normal",
    "Multiply" to "Çarp",
    "Screen" to "Ekran",
    "Overlay" to "Kaplama",
    "SoftLight" to "Yumuşak",
    "HardLight" to "Sert"
)

private val TEXT_WARP_STYLES = listOf(
    "none" to "Yok",
    "arc" to "Yay",
    "arcLower" to "Alt Yay",
    "arcUpper" to "Üst Yay",
    "arch" to "Kemer",
    "bulge" to "Şişkin",
    "flag" to "Bayrak",
    "wave" to "Dalga",
    "rise" to "Yüksel",
    "fisheye" to "Balıkgözü"
)

private fun utf16ToCodePointIndex(text: String, utf16Idx: Int): Int {
    val clamped = utf16Idx.coerceIn(0, text.length)
    return text.codePointCount(0, clamped)
}

private fun extractWordSpans(text: String): List<Triple<String, Int, Int>> {
    val out = mutableListOf<Triple<String, Int, Int>>()
    var i = 0
    while (i < text.length) {
        while (i < text.length && text[i].isWhitespace()) i++
        if (i >= text.length) break
        val start16 = i
        while (i < text.length && !text[i].isWhitespace()) i++
        val word = text.substring(start16, i)
        val cpStart = utf16ToCodePointIndex(text, start16)
        val cpEnd = utf16ToCodePointIndex(text, i)
        if (cpEnd > cpStart) out.add(Triple(word, cpStart, cpEnd))
    }
    return out
}

// =============================================================================
// REMODELED DESIGN LANGUAGE (v2.9.63 — CapCut / Lightroom / Canva Mobile Style)
// =============================================================================

private data class MainTabSpec(val label: String, val icon: ImageVector)

@Composable
private fun StudioMainTabBar(
    tabs: List<MainTabSpec>,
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

private data class SegmentedItem(val label: String, val showDot: Boolean = false)

@Composable
private fun StudioSegmentedBar(
    items: List<SegmentedItem>,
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
        items.forEachIndexed { idx, item ->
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
                    .padding(horizontal = 4.dp),
                contentAlignment = Alignment.Center
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    Text(
                        text = item.label,
                        fontSize = 10.5.sp,
                        fontWeight = if (sel) FontWeight.Bold else FontWeight.Medium,
                        color = if (sel) StudioV2Colors.Amber else StudioV2Colors.TextPrimary,
                        maxLines = 1,
                        softWrap = false,
                        overflow = TextOverflow.Ellipsis
                    )
                    if (item.showDot) {
                        Box(
                            modifier = Modifier
                                .size(5.dp)
                                .clip(CircleShape)
                                .background(StudioV2Colors.Amber)
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun StudioActionCard(
    icon: ImageVector,
    label: String,
    enabledLook: Boolean = true,
    accent: Boolean = false,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    Surface(
        shape = RoundedCornerShape(11.dp),
        color = if (accent) StudioV2Colors.AmberSoft else Color(0xFF191D26),
        border = BorderStroke(
            width = 1.dp,
            color = if (accent) StudioV2Colors.AmberBorder else Color(0x22FFFFFF)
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
                tint = if (accent) StudioV2Colors.Amber else StudioV2Colors.TextPrimary,
                modifier = Modifier.size(17.dp)
            )
            Text(
                text = label,
                fontSize = 11.sp,
                fontWeight = FontWeight.SemiBold,
                color = if (accent) StudioV2Colors.Amber else StudioV2Colors.TextPrimary,
                maxLines = 1,
                softWrap = false,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
private fun FadedHorizontalRow(
    modifier: Modifier = Modifier,
    spacedBy: androidx.compose.ui.unit.Dp = 6.dp,
    content: @Composable RowScope.() -> Unit
) {
    Box(modifier = modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(end = 14.dp),
            horizontalArrangement = Arrangement.spacedBy(spacedBy),
            verticalAlignment = Alignment.CenterVertically,
            content = content
        )
        Box(
            modifier = Modifier
                .align(Alignment.CenterEnd)
                .width(16.dp)
                .height(44.dp)
                .background(
                    Brush.horizontalGradient(
                        colors = listOf(Color.Transparent, Color(0xE6101319))
                    )
                )
        )
    }
}

@Composable
internal fun TextProStudioPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    docW: Float,
    studioFonts: List<EditorViewModel.StudioFontOption>,
    onImportFont: () -> Unit,
    onCreateSelection: () -> Unit,
    onRasterize: () -> Unit,
    onClose: () -> Unit,
    onApply: () -> Unit,
    onSwitchToNew: () -> Unit = {}
) {
    var mainTab by remember { mutableIntStateOf(0) } // 0=Metin, 1=Biçim, 2=Efekt, 3=Bükme, 4=Yol
    var metinSub by remember { mutableIntStateOf(0) } // 0=İçerik, 1=Font, 2=Stiller
    var bicimSub by remember { mutableIntStateOf(0) } // 0=Temel, 1=Paragraf, 2=Pro
    var basicParam by remember { mutableIntStateOf(0) } // 0..4
    var paraParam by remember { mutableIntStateOf(0) } // 0..4
    var proSub by remember { mutableIntStateOf(0) } // 0=Tipografi, 1=OpenType
    var fxSub by remember { mutableIntStateOf(0) } // 0=Renk, 1=Gölge, 2=Kontur, 3=Degrade, 4=Arka Plan
    var activePreset by remember { mutableStateOf("Sade") }

    // Styles & Fonts cached state
    var favoriteFonts by remember { mutableStateOf<Set<String>>(emptySet()) }
    var onlyFavFonts by remember { mutableStateOf(false) }
    var charStyles by remember { mutableStateOf<List<Pair<Int, String>>>(emptyList()) }
    var paraStyles by remember { mutableStateOf<List<Pair<Int, String>>>(emptyList()) }
    var showSaveStyleDialog by remember { mutableStateOf(false) }
    var styleNameInput by remember { mutableStateOf("") }
    var saveAsParagraph by remember { mutableStateOf(false) }

    fun reloadTextStyles() {
        vm.listTextStylesPro(false) { charStyles = it }
        vm.listTextStylesPro(true) { paraStyles = it }
    }

    LaunchedEffect(Unit) {
        vm.listFavoriteFontsAsync { favoriteFonts = it }
    }
    LaunchedEffect(s.textEditLayerId) {
        reloadTextStyles()
    }

    // Debounced live path placement (180ms — prevents Undo spam & isBusy flicker)
    var pathPlacementDirty by remember { mutableStateOf(false) }
    LaunchedEffect(s.textPathStartPx, s.textPathFlip, pathPlacementDirty) {
        if (pathPlacementDirty && s.textEditLayerId != null) {
            kotlinx.coroutines.delay(180L)
            vm.setTextPathPlacementPro(s.textPathStartPx, null, s.textPathFlip)
            pathPlacementDirty = false
        }
    }

    val mainTabs = remember {
        listOf(
            MainTabSpec("Metin", Icons.Default.TextFields),
            MainTabSpec("Biçim", Icons.Default.FormatSize),
            MainTabSpec("Efekt", Icons.Default.AutoAwesome),
            MainTabSpec("Bükme", Icons.Default.Waves),
            MainTabSpec("Yol", Icons.Default.Timeline)
        )
    }

    Column(
        modifier = Modifier
            .imePadding()
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        val isEditing = s.textEditLayerId != null
        BottomEditorHeader(
            title = if (isEditing) "Metni Düzenle" else "Metin Stüdyosu",
            subtitle = "Sürükle · Merkezde mıknatıslanır",
            applyLabel = if (isEditing) "Kaydet" else "Uygula",
            onClose = onClose,
            onApply = onApply,
            secondaryActionLabel = if (isEditing) "Yeni" else null,
            secondaryActionIcon = if (isEditing) Icons.Default.Add else null,
            onSecondaryAction = if (isEditing) onSwitchToNew else null
        )

        // 5-Icon Main Tab Bar (pinned at top, equal weight, never clips)
        StudioMainTabBar(
            tabs = mainTabs,
            selectedIndex = mainTab,
            onSelect = { mainTab = it }
        )

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(max = 260.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            when (mainTab) {
                // =============================================================
                // SEKME 0: METİN (İçerik | Font | Stiller)
                // =============================================================
                0 -> {
                    StudioSegmentedBar(
                        items = listOf(
                            SegmentedItem("İçerik"),
                            SegmentedItem("Font"),
                            SegmentedItem("Stiller"),
                            SegmentedItem("Bul & Pro")
                        ),
                        selectedIndex = metinSub,
                        onSelect = { metinSub = it }
                    )

                    when (metinSub) {
                        // --- 0.0: İÇERİK ---
                        0 -> {
                            var tfv by remember { mutableStateOf(TextFieldValue(s.textDraft, TextRange(s.textDraft.length))) }
                            if (tfv.text != s.textDraft) {
                                tfv = TextFieldValue(s.textDraft, TextRange(s.textDraft.length))
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                OutlinedTextField(
                                    value = tfv,
                                    onValueChange = { next ->
                                        val textChanged = next.text != s.textDraft
                                        tfv = next
                                        if (textChanged) {
                                            s.textDraft = next.text
                                            val maxCp = next.text.codePointCount(0, next.text.length)
                                            s.textStyleRuns = s.textStyleRuns.mapNotNull { r ->
                                                val cs = r.start.coerceAtMost(maxCp)
                                                val ce = r.end.coerceAtMost(maxCp)
                                                if (ce > cs) r.copy(start = cs, end = ce) else null
                                            }
                                        }
                                        val selMin = kotlin.math.min(next.selection.start, next.selection.end)
                                        val selMax = kotlin.math.max(next.selection.start, next.selection.end)
                                        s.textSelectionStart = utf16ToCodePointIndex(next.text, selMin)
                                        s.textSelectionEnd = utf16ToCodePointIndex(next.text, selMax)
                                    },
                                    placeholder = { Text("Yazını buraya yaz...", fontSize = 12.sp, color = StudioV2Colors.TextMuted) },
                                    singleLine = false,
                                    maxLines = 2,
                                    textStyle = LocalTextStyle.current.copy(color = Color.White, fontSize = 13.sp),
                                    modifier = Modifier.imePadding().weight(1f)
                                )
                            }

                            val wordSpans = remember(s.textDraft) { extractWordSpans(s.textDraft) }
                            if (wordSpans.size >= 2 || s.textStyleRuns.isNotEmpty()) {
                                FadedHorizontalRow(spacedBy = 5.dp) {
                                    Text("Kelime:", color = StudioV2Colors.TextMuted, fontSize = 10.sp)
                                    wordSpans.forEach { (word, cpS, cpE) ->
                                        val isSelWord = s.textSelectionStart == cpS && s.textSelectionEnd == cpE
                                        val hasRun = s.textStyleRuns.any { it.start == cpS && it.end == cpE }
                                        TypographyTouchPill(
                                            selected = isSelWord || hasRun,
                                            onClick = {
                                                if (isSelWord) {
                                                    s.textSelectionStart = 0; s.textSelectionEnd = 0
                                                } else {
                                                    s.textSelectionStart = cpS; s.textSelectionEnd = cpE
                                                }
                                            },
                                            label = { Text(if (hasRun) "✦ $word" else word, fontSize = 10.5.sp, fontWeight = if (isSelWord) FontWeight.Bold else FontWeight.Medium) }
                                        )
                                    }
                                    if (s.textStyleRuns.isNotEmpty()) {
                                        TypographyTouchPill(
                                            selected = false,
                                            onClick = {
                                                s.textStyleRuns = emptyList()
                                                s.textSelectionStart = 0; s.textSelectionEnd = 0
                                            },
                                            label = { Text("Vurguları Temizle", fontSize = 10.5.sp, color = Color(0xFFFF8A8A)) }
                                        )
                                    }
                                }
                            }

                            val selStart = s.textSelectionStart
                            val selEnd = s.textSelectionEnd
                            if (selEnd > selStart) {
                                val activeRun = s.textStyleRuns.find { it.start == selStart && it.end == selEnd }
                                    ?: TextRunOverride(start = selStart, end = selEnd)
                                fun upsertRun(updated: TextRunOverride) {
                                    val rest = s.textStyleRuns.filterNot { it.start == selStart && it.end == selEnd }
                                    s.textStyleRuns = rest + updated
                                }
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(Color(0xFF141821))
                                        .padding(horizontal = 8.dp, vertical = 6.dp),
                                    verticalArrangement = Arrangement.spacedBy(5.dp)
                                ) {
                                    FadedHorizontalRow(spacedBy = 4.dp) {
                                        Text("Vurgu:", color = StudioV2Colors.Amber, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
                                        listOf("#FACC15", "#FB7185", "#38BDF8", "#34D399", "#C084FC", "#FFFFFF", "#111827").forEach { hex ->
                                            val isCol = activeRun.colorHex.equals(hex, ignoreCase = true)
                                            Box(
                                                modifier = Modifier
                                                    .size(44.dp)
                                                    .clip(CircleShape)
                                                    .clickable { upsertRun(activeRun.copy(colorHex = hex)) },
                                                contentAlignment = Alignment.Center
                                            ) {
                                                Box(
                                                    modifier = Modifier
                                                        .size(22.dp)
                                                        .clip(CircleShape)
                                                        .background(Color(AndroidColor.parseColor(hex)))
                                                        .border(if (isCol) 2.5.dp else 1.dp, if (isCol) StudioV2Colors.Amber else Color(0x66FFFFFF), CircleShape)
                                                )
                                            }
                                        }
                                        TypographyTouchPill(
                                            selected = activeRun.bold == true,
                                            onClick = { upsertRun(activeRun.copy(bold = !(activeRun.bold == true))) },
                                            label = { Text("K", fontWeight = FontWeight.ExtraBold, fontSize = 11.sp) }
                                        )
                                        TypographyTouchPill(
                                            selected = activeRun.italic == true,
                                            onClick = { upsertRun(activeRun.copy(italic = !(activeRun.italic == true))) },
                                            label = { Text("İ", fontStyle = FontStyle.Italic, fontSize = 11.sp) }
                                        )
                                        TypographyTouchPill(
                                            selected = activeRun.underline == true,
                                            onClick = { upsertRun(activeRun.copy(underline = !(activeRun.underline == true))) },
                                            label = { Text("A̲", fontSize = 11.sp) }
                                        )
                                    }
                                    val runScalePct = ((activeRun.sizeScale ?: 1f) * 100f).coerceIn(100f, 200f)
                                    CompactSliderRow(
                                        label = "Kelime Boyutu",
                                        valueText = "%${runScalePct.roundToInt()}",
                                        value = runScalePct,
                                        range = 100f..200f,
                                        defaultValue = 100f,
                                        onChange = { upsertRun(activeRun.copy(sizeScale = it / 100f)) }
                                    )
                                }
                            }
                        }

                        // --- 0.1: FONT ---
                        1 -> {
                            val activeIsFav = favoriteFonts.any { it.equals(s.textFontFamily, ignoreCase = true) }
                            val sortedFonts = remember(studioFonts, favoriteFonts, onlyFavFonts) {
                                val base = if (onlyFavFonts) {
                                    studioFonts.filter { f -> favoriteFonts.any { it.equals(f.family, ignoreCase = true) } }
                                } else {
                                    studioFonts
                                }
                                base.sortedByDescending { f -> favoriteFonts.any { it.equals(f.family, ignoreCase = true) } }
                            }
                            FadedHorizontalRow {
                                TypographyTouchPill(
                                    selected = false,
                                    onClick = onImportFont,
                                    label = { Text("+ Font", fontSize = 11.sp, color = StudioV2Colors.Amber, fontWeight = FontWeight.Bold) }
                                )
                                TypographyTouchPill(
                                    selected = activeIsFav,
                                    onClick = { vm.toggleFavoriteFontPro(s.textFontFamily) { favoriteFonts = it } },
                                    label = { Text(if (activeIsFav) "★ Favori" else "☆ Favori", fontSize = 10.5.sp) }
                                )
                                TypographyTouchPill(
                                    selected = !onlyFavFonts,
                                    onClick = { onlyFavFonts = false },
                                    label = { Text("Tümü", fontSize = 10.5.sp) }
                                )
                                TypographyTouchPill(
                                    selected = onlyFavFonts,
                                    onClick = { onlyFavFonts = true },
                                    label = { Text("★ Favoriler (${favoriteFonts.size})", fontSize = 10.5.sp) }
                                )
                            }
                            FadedHorizontalRow {
                                sortedFonts.forEach { f ->
                                    val isFav = favoriteFonts.any { it.equals(f.family, ignoreCase = true) }
                                    TypographyTouchPill(
                                        selected = s.textFontFamily.equals(f.family, true),
                                        onClick = { s.textFontFamily = f.family },
                                        label = { Text(if (isFav) "★ ${f.displayName}" else f.displayName, fontSize = 11.sp, fontFamily = f.composeFont) }
                                    )
                                }
                            }
                        }

                        // --- 0.2: STİLLER (Hazır Görünümler + Şablonlar & Araçlar) ---
                        2 -> {
                            Text("Hazır Görünümler", fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold, color = StudioV2Colors.TextMuted)
                            FadedHorizontalRow {
                                TypographyTouchPill(selected = activePreset == "Sade", onClick = {
                                    activePreset = "Sade"
                                    s.textColorHex = "#FFFFFF"; s.textBold = false; s.textCaps = "normal"; s.textTracking = 0f
                                    s.textStrokeWidth = 0f; s.textShadowEnabled = false; s.textGlowSize = 0f
                                    s.textGradientEnabled = false; s.textBgEnabled = false; s.textRotationDeg = 0f; s.textOpacity = 1f
                                }, label = { Text("Sade", fontSize = 10.5.sp) })
                                TypographyTouchPill(selected = activePreset == "YouTube", onClick = {
                                    activePreset = "YouTube"
                                    s.textColorHex = "#FDE047"; s.textBold = true; s.textCaps = "all"; s.textTracking = 0f
                                    s.textStrokeWidth = 10f; s.textStrokeColor = "#111318"
                                    s.textShadowEnabled = true; s.textShadowDist = 10f; s.textShadowBlur = 12f; s.textShadowColor = "#000000"
                                    s.textGlowSize = 0f; s.textGradientEnabled = false; s.textBgEnabled = false; s.textOpacity = 1f
                                }, label = { Text("YouTube", fontSize = 10.5.sp) })
                                TypographyTouchPill(selected = activePreset == "Neon", onClick = {
                                    activePreset = "Neon"
                                    s.textColorHex = "#FFFFFF"; s.textBold = true; s.textCaps = "normal"; s.textTracking = 40f
                                    s.textStrokeWidth = 0f; s.textShadowEnabled = false
                                    s.textGlowSize = 28f; s.textGlowColor = "#38BDF8"
                                    s.textGradientEnabled = false; s.textBgEnabled = false; s.textOpacity = 1f
                                }, label = { Text("Neon", fontSize = 10.5.sp) })
                                TypographyTouchPill(selected = activePreset == "Etiket", onClick = {
                                    activePreset = "Etiket"
                                    s.textColorHex = "#FFFFFF"; s.textBold = true; s.textCaps = "normal"; s.textTracking = 0f
                                    s.textStrokeWidth = 0f; s.textShadowEnabled = false; s.textGlowSize = 0f; s.textGradientEnabled = false
                                    s.textBgEnabled = true; s.textBgColor = "#111318"; s.textBgOpacity = 0.85f; s.textBgRadius = 16f; s.textBgPadding = 18f; s.textOpacity = 1f
                                }, label = { Text("Etiket", fontSize = 10.5.sp) })
                                TypographyTouchPill(selected = activePreset == "Altın", onClick = {
                                    activePreset = "Altın"
                                    s.textColorHex = "#FDE047"; s.textBold = true; s.textCaps = "all"; s.textTracking = 20f
                                    s.textGradientEnabled = true; s.textGradientEndColor = "#F97316"; s.textGradientAngle = 90f
                                    s.textStrokeWidth = 4f; s.textStrokeColor = "#111318"
                                    s.textShadowEnabled = true; s.textShadowDist = 8f; s.textShadowBlur = 10f; s.textShadowColor = "#000000"
                                    s.textGlowSize = 0f; s.textBgEnabled = false; s.textOpacity = 1f
                                }, label = { Text("Altın", fontSize = 10.5.sp) })
                                TypographyTouchPill(selected = activePreset == "Sinema", onClick = {
                                    activePreset = "Sinema"
                                    s.textColorHex = "#FFFFFF"; s.textBold = false; s.textCaps = "all"; s.textTracking = 200f
                                    s.textStrokeWidth = 0f; s.textShadowEnabled = true; s.textShadowDist = 4f; s.textShadowBlur = 16f; s.textShadowColor = "#000000"
                                    s.textGlowSize = 0f; s.textGradientEnabled = false; s.textBgEnabled = false; s.textOpacity = 0.95f
                                }, label = { Text("Sinema", fontSize = 10.5.sp) })
                            }

                            Text("Şablonlar & Araçlar", fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold, color = StudioV2Colors.TextMuted)
                            FadedHorizontalRow {
                                TypographyTouchPill(
                                    selected = false,
                                    onClick = {
                                        if (s.textEditLayerId == null) {
                                            vm.showStatus("Önce 'Uygula' ile metni katmana ekleyin", 2200L)
                                        } else {
                                            styleNameInput = ""
                                            showSaveStyleDialog = true
                                        }
                                    },
                                    label = { Text("+ Stil Kaydet", fontSize = 10.5.sp, color = StudioV2Colors.Amber, fontWeight = FontWeight.Bold) }
                                )
                                TypographyTouchPill(
                                    selected = false,
                                    onClick = {
                                        if (s.textEditLayerId == null) vm.showStatus("Önce 'Uygula' ile metni katmana ekleyin", 2200L)
                                        else vm.saveOrLoadDefaultTypeStylesPro(true)
                                    },
                                    label = { Text("Varsayılan Yap", fontSize = 10.5.sp) }
                                )
                                TypographyTouchPill(
                                    selected = false,
                                    onClick = { vm.saveOrLoadDefaultTypeStylesPro(false) },
                                    label = { Text("Varsayılanı Yükle", fontSize = 10.5.sp) }
                                )
                                TypographyTouchPill(
                                    selected = false,
                                    onClick = { vm.pasteLoremIpsumPro { updated -> s.textDraft = updated } },
                                    label = { Text("Lorem Ipsum", fontSize = 10.5.sp) }
                                )
                                TypographyTouchPill(
                                    selected = false,
                                    onClick = { vm.replaceAllMissingFontsPro() },
                                    label = { Text("Eksik Fontları Düzelt", fontSize = 10.5.sp) }
                                )
                            }

                            if (charStyles.isNotEmpty() || paraStyles.isNotEmpty()) {
                                FadedHorizontalRow {
                                    charStyles.forEach { (sid, sname) ->
                                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                                            TypographyTouchPill(
                                                selected = false,
                                                onClick = { vm.applyTextStylePro(false, sid, sname) },
                                                label = { Text("K: $sname", fontSize = 10.5.sp) }
                                            )
                                            TypographyTouchPill(
                                                selected = false,
                                                onClick = { vm.deleteTextStylePro(false, sid) { reloadTextStyles() } },
                                                label = { Text("×", fontSize = 12.sp, fontWeight = FontWeight.Bold) }
                                            )
                                        }
                                    }
                                    paraStyles.forEach { (sid, sname) ->
                                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                                            TypographyTouchPill(
                                                selected = false,
                                                onClick = { vm.applyTextStylePro(true, sid, sname) },
                                                label = { Text("P: $sname", fontSize = 10.5.sp) }
                                            )
                                            TypographyTouchPill(
                                                selected = false,
                                                onClick = { vm.deleteTextStylePro(true, sid) { reloadTextStyles() } },
                                                label = { Text("×", fontSize = 12.sp, fontWeight = FontWeight.Bold) }
                                            )
                                        }
                                    }
                                }
                            }
                        }

                        // --- 0.3: BUL & DEĞİŞTİR / STİL YÖNETİMİ / OPENTYPE SETLERİ ---
                        else -> TextFindStyleProSheet(
                            vm = vm,
                            charStyles = charStyles,
                            paraStyles = paraStyles,
                            onRefreshStyles = { reloadTextStyles() }
                        )
                    }
                }

                // =============================================================
                // SEKME 1: BİÇİM (Temel | Paragraf | Pro)
                // =============================================================
                1 -> {
                    StudioSegmentedBar(
                        items = listOf(
                            SegmentedItem("Temel"),
                            SegmentedItem("Paragraf"),
                            SegmentedItem("Pro")
                        ),
                        selectedIndex = bicimSub,
                        onSelect = { bicimSub = it }
                    )

                    when (bicimSub) {
                        // --- 1.0: TEMEL ---
                        0 -> {
                            FadedHorizontalRow {
                                TypographyTouchPill(selected = s.textBold, onClick = { s.textBold = !s.textBold }, label = { Text("K", fontWeight = FontWeight.ExtraBold, fontSize = 12.sp) })
                                TypographyTouchPill(selected = s.textItalic, onClick = { s.textItalic = !s.textItalic }, label = { Text("İ", fontStyle = FontStyle.Italic, fontSize = 12.sp) })
                                TypographyTouchPill(selected = s.textUnderline, onClick = { s.textUnderline = !s.textUnderline }, label = { Text("A̲", fontSize = 12.sp) })
                                TypographyTouchPill(selected = s.textStrike, onClick = { s.textStrike = !s.textStrike }, label = { Text("S̶", fontSize = 12.sp) })
                                TypographyTouchPill(selected = s.textAlign == "left", onClick = { s.textAlign = "left" }, label = { Icon(Icons.Default.FormatAlignLeft, "Sol", modifier = Modifier.size(16.dp)) })
                                TypographyTouchPill(selected = s.textAlign == "center", onClick = { s.textAlign = "center" }, label = { Icon(Icons.Default.FormatAlignCenter, "Orta", modifier = Modifier.size(16.dp)) })
                                TypographyTouchPill(selected = s.textAlign == "right", onClick = { s.textAlign = "right" }, label = { Icon(Icons.Default.FormatAlignRight, "Sağ", modifier = Modifier.size(16.dp)) })
                                TypographyTouchPill(selected = s.textAlign == "justify", onClick = { s.textAlign = "justify" }, label = { Icon(Icons.Default.FormatAlignJustify, "Yasla", modifier = Modifier.size(16.dp)) })
                                TypographyTouchPill(selected = s.textAlign == "justifyAll", onClick = { s.textAlign = "justifyAll" }, label = { Text("Tam Yasla", fontSize = 10.sp) })
                            }

                            FadedHorizontalRow {
                                listOf("Boyut", "Döndür", "Opaklık", "Harf Ara", "Satır Ara").forEachIndexed { idx, lbl ->
                                    TypographyTouchPill(
                                        selected = basicParam == idx,
                                        onClick = { basicParam = idx },
                                        label = { Text(lbl, fontSize = 10.5.sp) }
                                    )
                                }
                            }

                            val defSize = (docW * 0.055f).coerceIn(24f, 180f)
                            when (basicParam) {
                                0 -> CompactSliderRow("Boyut", "${s.textSizePx.roundToInt()}px", s.textSizePx, 8f..420f, defSize) { s.textSizePx = it }
                                1 -> CompactSliderRow("Döndür", "${s.textRotationDeg.roundToInt()}°", s.textRotationDeg, -180f..180f, 0f) { s.textRotationDeg = it }
                                2 -> CompactSliderRow("Opaklık", "%${(s.textOpacity * 100).roundToInt()}", s.textOpacity, 0.05f..1f, 1f) { s.textOpacity = it }
                                3 -> CompactSliderRow("Harf Ara", "${s.textTracking.roundToInt()}", s.textTracking, -60f..360f, 0f) { s.textTracking = it }
                                else -> CompactSliderRow("Satır Ara", String.format("%.2f", s.textLineHeight), s.textLineHeight, 0.8f..2.4f, 1.2f) { s.textLineHeight = it }
                            }
                        }

                        // --- 1.1: PARAGRAF ---
                        1 -> {
                            FadedHorizontalRow {
                                listOf("Kutu Gen.", "Paragraf", "Taban", "Karışım", "Esnet").forEachIndexed { idx, lbl ->
                                    TypographyTouchPill(
                                        selected = paraParam == idx,
                                        onClick = { paraParam = idx },
                                        label = { Text(lbl, fontSize = 10.5.sp) }
                                    )
                                }
                            }

                            when (paraParam) {
                                0 -> {
                                    CompactSliderRow(
                                        "Kutu Gen.",
                                        if (s.textBoxWidthNorm < 0.05f) "Serbest" else "%${(s.textBoxWidthNorm * 100).roundToInt()}",
                                        s.textBoxWidthNorm,
                                        0f..0.95f,
                                        0f
                                    ) { s.textBoxWidthNorm = it }
                                    if (s.textEditLayerId != null) {
                                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                            TypographyTouchPill(selected = false, onClick = { vm.convertTextShapePro(true) }, label = { Text("Paragrafa Çevir", fontSize = 10.5.sp) })
                                            TypographyTouchPill(selected = false, onClick = { vm.convertTextShapePro(false) }, label = { Text("Noktaya Çevir", fontSize = 10.5.sp) })
                                        }
                                    }
                                }
                                1 -> {
                                    CompactSliderRow("İlk Satır Girintisi", "${s.textFirstLineIndent.roundToInt()}pt", s.textFirstLineIndent, 0f..120f, 0f) { s.textFirstLineIndent = it }
                                    CompactSliderRow("Sol Girinti", "${s.textStartIndent.roundToInt()}pt", s.textStartIndent, 0f..120f, 0f) { s.textStartIndent = it }
                                    CompactSliderRow("Sağ Girinti", "${s.textEndIndent.roundToInt()}pt", s.textEndIndent, 0f..120f, 0f) { s.textEndIndent = it }
                                    CompactSliderRow("Paragraf Öncesi", "${s.textSpaceBefore.roundToInt()}pt", s.textSpaceBefore, 0f..100f, 0f) { s.textSpaceBefore = it }
                                    CompactSliderRow("Paragraf Sonrası", "${s.textSpaceAfter.roundToInt()}pt", s.textSpaceAfter, 0f..100f, 0f) { s.textSpaceAfter = it }
                                    FadedHorizontalRow {
                                        listOf("auto" to "Yön: Oto", "ltr" to "LTR →", "rtl" to "← RTL").forEach { (dirId, dirLbl) ->
                                            TypographyTouchPill(selected = s.textDirection == dirId, onClick = { s.textDirection = dirId }, label = { Text(dirLbl, fontSize = 10.5.sp) })
                                        }
                                        TypographyTouchPill(
                                            selected = s.textHyphenate,
                                            onClick = { s.textHyphenate = !s.textHyphenate },
                                            label = { Text(if (s.textHyphenate) "Heceleme: Açık" else "Heceleme: Kapalı", fontSize = 10.5.sp) }
                                        )
                                        TypographyTouchPill(
                                            selected = s.textVertical,
                                            onClick = { s.textVertical = !s.textVertical },
                                            label = { Text("Dikey", fontSize = 10.5.sp) }
                                        )
                                    }
                                }
                                2 -> CompactSliderRow("Taban", "${s.textBaselineShift.roundToInt()}px", s.textBaselineShift, -60f..60f, 0f) { s.textBaselineShift = it }
                                3 -> FadedHorizontalRow {
                                    TEXT_PRO_BLENDS.forEach { (id, lbl) ->
                                        TypographyTouchPill(selected = s.textBlendMode == id, onClick = { s.textBlendMode = id }, label = { Text(lbl, fontSize = 10.5.sp) })
                                    }
                                }
                                else -> {
                                    CompactSliderRow("Yatay Ölçek", "%${s.textHScale.roundToInt()}", s.textHScale, 50f..200f, 100f) { s.textHScale = it }
                                    CompactSliderRow("Dikey Ölçek", "%${s.textVScale.roundToInt()}", s.textVScale, 50f..200f, 100f) { s.textVScale = it }
                                }
                            }
                        }

                        // --- 1.2: PRO (Hızlı Tipografi Toggle + Tipografi | OpenType) ---
                        else -> {
                            FadedHorizontalRow {
                                TypographyTouchPill(selected = s.textCaps == "all", onClick = { s.textCaps = if (s.textCaps == "all") "normal" else "all" }, label = { Text("AA", fontSize = 11.sp, fontWeight = FontWeight.SemiBold) })
                                TypographyTouchPill(selected = s.textCaps == "small", onClick = { s.textCaps = if (s.textCaps == "small") "normal" else "small" }, label = { Text("aA", fontSize = 11.sp, fontWeight = FontWeight.SemiBold) })
                                TypographyTouchPill(selected = s.textBaselineMode == "superscript", onClick = { s.textBaselineMode = if (s.textBaselineMode == "superscript") "normal" else "superscript" }, label = { Text("X²", fontSize = 11.sp, fontWeight = FontWeight.SemiBold) })
                                TypographyTouchPill(selected = s.textBaselineMode == "subscript", onClick = { s.textBaselineMode = if (s.textBaselineMode == "subscript") "normal" else "subscript" }, label = { Text("X₂", fontSize = 11.sp, fontWeight = FontWeight.SemiBold) })
                                TypographyTouchPill(selected = s.textFauxBold, onClick = { s.textFauxBold = !s.textFauxBold }, label = { Text("Yapay Kalın", fontSize = 10.5.sp) })
                                TypographyTouchPill(selected = s.textFauxItalic, onClick = { s.textFauxItalic = !s.textFauxItalic }, label = { Text("Yapay İtalik", fontSize = 10.5.sp) })
                            }

                            StudioSegmentedBar(
                                items = listOf(
                                    SegmentedItem("Tipografi"),
                                    SegmentedItem("OpenType", showDot = s.textActiveOpenTypeFeatures.isNotEmpty() || s.textActiveNumeralStyle != "default")
                                ),
                                selectedIndex = proSub,
                                onSelect = { proSub = it }
                            )

                            if (proSub == 0) {
                                CompactSliderRow(
                                    "Ağırlık",
                                    if (s.textWeight < 100) "Oto" else "${s.textWeight}",
                                    s.textWeight.toFloat(),
                                    0f..900f,
                                    0f
                                ) { v -> s.textWeight = if (v < 100f) 0 else ((v / 100f).roundToInt() * 100).coerceIn(100, 900) }

                                FadedHorizontalRow {
                                    Text("Kerning", fontSize = 10.sp, color = StudioV2Colors.TextMuted)
                                    listOf("metrics" to "Metrik", "optical" to "Optik", "off" to "Kapalı").forEach { (id, lbl) ->
                                        TypographyTouchPill(selected = s.textKerningMode == id, onClick = { s.textKerningMode = id }, label = { Text(lbl, fontSize = 10.5.sp) })
                                    }
                                }

                                if (s.textEditLayerId != null && s.textSelectionStart >= 1) {
                                    FadedHorizontalRow {
                                        Text("Harf Çifti", fontSize = 10.sp, color = StudioV2Colors.TextMuted)
                                        TypographyTouchPill(
                                            selected = false,
                                            onClick = { vm.applyTextKernPairPro(s.textSelectionStart, -20f) },
                                            label = { Text("-20", fontSize = 10.5.sp, fontWeight = FontWeight.Bold) }
                                        )
                                        TypographyTouchPill(
                                            selected = false,
                                            onClick = { vm.applyTextKernPairPro(s.textSelectionStart, 20f) },
                                            label = { Text("+20", fontSize = 10.5.sp, fontWeight = FontWeight.Bold) }
                                        )
                                    }
                                }

                                FadedHorizontalRow {
                                    Text("Kenar", fontSize = 10.sp, color = StudioV2Colors.TextMuted)
                                    listOf(
                                        "smooth" to "Yumuşak",
                                        "sharp" to "Keskin",
                                        "crisp" to "Net",
                                        "strong" to "Güçlü",
                                        "none" to "Piksel (Yok)"
                                    ).forEach { (id, lbl) ->
                                        TypographyTouchPill(selected = s.textAntiAlias == id, onClick = { s.textAntiAlias = id }, label = { Text(lbl, fontSize = 10.5.sp) })
                                    }
                                }

                                CompactSliderRow(
                                    "Var Ağırlık",
                                    if (s.textVarWght < 100f) "Oto" else "${s.textVarWght.roundToInt()}",
                                    s.textVarWght,
                                    0f..900f,
                                    0f
                                ) { v -> s.textVarWght = if (v < 100f) 0f else v }
                                CompactSliderRow(
                                    "Var Genişlik",
                                    if (s.textVarWdth < 50f) "Oto" else "%${s.textVarWdth.roundToInt()}",
                                    s.textVarWdth,
                                    0f..200f,
                                    0f
                                ) { v -> s.textVarWdth = if (v < 50f) 0f else v }
                                CompactSliderRow(
                                    "Var Eğim",
                                    if (kotlin.math.abs(s.textVarSlnt) < 0.1f) "0°" else "${s.textVarSlnt.roundToInt()}°",
                                    s.textVarSlnt,
                                    -20f..20f,
                                    0f
                                ) { s.textVarSlnt = it }
                            } else {
                                val requireApplied: () -> Boolean = {
                                    if (s.textEditLayerId == null) {
                                        vm.showStatus("Önce 'Uygula' ile metni katmana ekleyin", 2200L)
                                        false
                                    } else true
                                }
                                FadedHorizontalRow {
                                    listOf(
                                        "standardLigatures" to "Ligatür",
                                        "discretionaryLigatures" to "Özel Lig.",
                                        "swash" to "Swash",
                                        "ordinals" to "Sıra (1st)",
                                        "ornaments" to "Süsleme",
                                        "fractions" to "Kesirler",
                                        "titlingAlternates" to "Başlık",
                                        "contextualAlternates" to "Bağlamsal"
                                    ).forEach { (fid, lbl) ->
                                        val on = s.textActiveOpenTypeFeatures.contains(fid)
                                        TypographyTouchPill(
                                            selected = on,
                                            onClick = {
                                                if (requireApplied()) {
                                                    val next = !on
                                                    s.textActiveOpenTypeFeatures = if (next) s.textActiveOpenTypeFeatures + fid else s.textActiveOpenTypeFeatures - fid
                                                    vm.typeOpenTypeTogglePro(fid, next)
                                                }
                                            },
                                            label = { Text(lbl, fontSize = 10.5.sp) }
                                        )
                                    }
                                }

                                FadedHorizontalRow {
                                    Text("Rakam", fontSize = 10.sp, color = StudioV2Colors.TextMuted)
                                    listOf(
                                        "default" to "Varsayılan",
                                        "tabular" to "Tablo (Tabular)",
                                        "lining" to "Hizalı (Lining)",
                                        "oldstyle" to "Eski Stil",
                                        "proportional" to "Orantılı"
                                    ).forEach { (nid, lbl) ->
                                        TypographyTouchPill(
                                            selected = s.textActiveNumeralStyle == nid,
                                            onClick = {
                                                if (requireApplied()) {
                                                    s.textActiveNumeralStyle = nid
                                                    vm.setTextNumeralsPro(nid, lbl)
                                                }
                                            },
                                            label = { Text(lbl, fontSize = 10.5.sp) }
                                        )
                                    }
                                }

                                FadedHorizontalRow {
                                    Text("Set", fontSize = 10.sp, color = StudioV2Colors.TextMuted)
                                    for (setIdx in 1..20) {
                                        val fid = "set$setIdx"
                                        val lbl = String.format("SS%02d", setIdx)
                                        val on = s.textActiveOpenTypeFeatures.contains(fid)
                                        TypographyTouchPill(
                                            selected = on,
                                            onClick = {
                                                if (requireApplied()) {
                                                    val next = !on
                                                    s.textActiveOpenTypeFeatures = if (next) s.textActiveOpenTypeFeatures + fid else s.textActiveOpenTypeFeatures - fid
                                                    vm.typeOpenTypeTogglePro(fid, next)
                                                }
                                            },
                                            label = { Text(lbl, fontSize = 10.5.sp) }
                                        )
                                    }
                                }
                            }
                        }
                    }
                }

                // =============================================================
                // SEKME 2: EFEKT (Renk | Gölge | Kontur | Degrade | Arka Plan)
                // =============================================================
                2 -> {
                    StudioSegmentedBar(
                        items = listOf(
                            SegmentedItem("Renk"),
                            SegmentedItem("Gölge", showDot = s.textShadowEnabled || s.textGlowSize > 0.4f),
                            SegmentedItem("Kontur", showDot = s.textStrokeWidth > 0.4f),
                            SegmentedItem("Degrade", showDot = s.textGradientEnabled),
                            SegmentedItem("Arka Plan", showDot = s.textBgEnabled)
                        ),
                        selectedIndex = fxSub,
                        onSelect = { fxSub = it }
                    )

                    when (fxSub) {
                        // --- 2.0: RENK ---
                        0 -> {
                            Text("Metin Rengi", fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold, color = StudioV2Colors.TextMuted)
                            ColorSwatchRowV2(selectedHex = s.textColorHex, onSelect = { s.textColorHex = it })
                        }

                        // --- 2.1: GÖLGE (+ Neon Işıma) ---
                        1 -> {
                            var shadowParam by remember { mutableIntStateOf(0) }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text("Gölge", fontSize = 12.sp, fontWeight = FontWeight.SemiBold, color = StudioV2Colors.TextPrimary)
                                Switch(
                                    checked = s.textShadowEnabled,
                                    onCheckedChange = { s.textShadowEnabled = it },
                                    colors = SwitchDefaults.colors(
                                        checkedThumbColor = Color(0xFF111318),
                                        checkedTrackColor = StudioV2Colors.Amber
                                    )
                                )
                            }
                            if (s.textShadowEnabled) {
                                FadedHorizontalRow {
                                    TypographyTouchPill(selected = shadowParam == 0, onClick = { shadowParam = 0 }, label = { Text("Mesafe", fontSize = 10.5.sp) })
                                    TypographyTouchPill(selected = shadowParam == 1, onClick = { shadowParam = 1 }, label = { Text("Bulanık", fontSize = 10.5.sp) })
                                    TypographyTouchPill(selected = shadowParam == 2, onClick = { shadowParam = 2 }, label = { Text("Açı", fontSize = 10.5.sp) })
                                }
                                when (shadowParam) {
                                    0 -> CompactSliderRow("Mesafe", "${s.textShadowDist.roundToInt()}px", s.textShadowDist, 0f..50f, 10f) { s.textShadowDist = it }
                                    1 -> CompactSliderRow("Bulanık", "${s.textShadowBlur.roundToInt()}px", s.textShadowBlur, 0f..40f, 12f) { s.textShadowBlur = it }
                                    else -> CompactSliderRow("Açı", "${s.textShadowAngle.roundToInt()}°", s.textShadowAngle, -180f..180f, 120f) { s.textShadowAngle = it }
                                }
                                ColorSwatchRowV2(selectedHex = s.textShadowColor, onSelect = { s.textShadowColor = it })
                            }
                            // Neon Glow preserved cleanly right below Shadow
                            CompactSliderRow("Neon Işıma", "${s.textGlowSize.roundToInt()}px", s.textGlowSize, 0f..60f, 0f) { s.textGlowSize = it }
                            if (s.textGlowSize > 0.4f) {
                                ColorSwatchRowV2(selectedHex = s.textGlowColor, onSelect = { s.textGlowColor = it; if (s.textGlowSize < 1f) s.textGlowSize = 24f })
                            }
                        }

                        // --- 2.2: KONTUR ---
                        2 -> {
                            CompactSliderRow("Kalınlık", "${s.textStrokeWidth.roundToInt()}px", s.textStrokeWidth, 0f..36f, 0f) { s.textStrokeWidth = it }
                            ColorSwatchRowV2(selectedHex = s.textStrokeColor, onSelect = { s.textStrokeColor = it; if (s.textStrokeWidth < 1f) s.textStrokeWidth = 6f })
                        }

                        // --- 2.3: DEGRADE ---
                        3 -> {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text("Degrade Renk Geçişi", fontSize = 12.sp, fontWeight = FontWeight.SemiBold, color = StudioV2Colors.TextPrimary)
                                Switch(
                                    checked = s.textGradientEnabled,
                                    onCheckedChange = { s.textGradientEnabled = it },
                                    colors = SwitchDefaults.colors(
                                        checkedThumbColor = Color(0xFF111318),
                                        checkedTrackColor = StudioV2Colors.Amber
                                    )
                                )
                            }
                            if (s.textGradientEnabled) {
                                CompactSliderRow("Açı", "${s.textGradientAngle.roundToInt()}°", s.textGradientAngle, -180f..180f, 90f) { s.textGradientAngle = it }
                                ColorSwatchRowV2(selectedHex = s.textGradientEndColor, onSelect = { s.textGradientEndColor = it })
                            }
                        }

                        // --- 2.4: ARKA PLAN ---
                        else -> {
                            var bgParam by remember { mutableIntStateOf(0) }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text("Arka Plan Kutusu", fontSize = 12.sp, fontWeight = FontWeight.SemiBold, color = StudioV2Colors.TextPrimary)
                                Switch(
                                    checked = s.textBgEnabled,
                                    onCheckedChange = { s.textBgEnabled = it },
                                    colors = SwitchDefaults.colors(
                                        checkedThumbColor = Color(0xFF111318),
                                        checkedTrackColor = StudioV2Colors.Amber
                                    )
                                )
                            }
                            if (s.textBgEnabled) {
                                FadedHorizontalRow {
                                    TypographyTouchPill(selected = bgParam == 0, onClick = { bgParam = 0 }, label = { Text("Opaklık", fontSize = 10.5.sp) })
                                    TypographyTouchPill(selected = bgParam == 1, onClick = { bgParam = 1 }, label = { Text("Köşe", fontSize = 10.5.sp) })
                                    TypographyTouchPill(selected = bgParam == 2, onClick = { bgParam = 2 }, label = { Text("Boşluk", fontSize = 10.5.sp) })
                                }
                                when (bgParam) {
                                    0 -> CompactSliderRow("Opaklık", "%${(s.textBgOpacity * 100).roundToInt()}", s.textBgOpacity, 0.1f..1f, 0.85f) { s.textBgOpacity = it }
                                    1 -> CompactSliderRow("Köşe", "${s.textBgRadius.roundToInt()}px", s.textBgRadius, 0f..60f, 16f) { s.textBgRadius = it }
                                    else -> CompactSliderRow("Boşluk", "${s.textBgPadding.roundToInt()}px", s.textBgPadding, 6f..72f, 18f) { s.textBgPadding = it }
                                }
                                ColorSwatchRowV2(selectedHex = s.textBgColor, onSelect = { s.textBgColor = it })
                            }
                        }
                    }
                }

                // =============================================================
                // SEKME 3: BÜKME (Tek ekrana sığan sade Warp seçici + Büküm)
                // =============================================================
                3 -> {
                    FadedHorizontalRow {
                        TEXT_WARP_STYLES.forEach { (id, lbl) ->
                            TypographyTouchPill(
                                selected = s.textWarpStyle == id,
                                onClick = { s.textWarpStyle = id },
                                label = { Text(lbl, fontSize = 11.sp) }
                            )
                        }
                    }
                    if (s.textWarpStyle != "none") {
                        CompactSliderRow("Büküm", "${s.textWarpBend.roundToInt()}%", s.textWarpBend, -100f..100f, 0f) { s.textWarpBend = it }
                    }
                }

                // =============================================================
                // SEKME 4: YOL (Yola & Şekle Sar + Metinden Dönüştür 2x2 Grid)
                // =============================================================
                else -> {
                    val isApplied = s.textEditLayerId != null
                    if (!isApplied) {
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
                                text = "Yol ve dönüştürme için metni katmana ekle",
                                fontSize = 10.5.sp,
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
                                    .clickable(onClick = onApply)
                            ) {
                                Box(
                                    modifier = Modifier.padding(horizontal = 12.dp),
                                    contentAlignment = Alignment.Center
                                ) {
                                    Text("Uygula", fontSize = 11.sp, fontWeight = FontWeight.Bold, color = Color(0xFF111318))
                                }
                            }
                        }
                    }

                    Text("Yola & Şekle Sar", fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold, color = StudioV2Colors.TextMuted)
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        StudioActionCard(
                            icon = Icons.Default.RadioButtonUnchecked,
                            label = "Daireye Sar",
                            enabledLook = isApplied,
                            accent = isApplied,
                            onClick = {
                                if (!isApplied) vm.showStatus("Önce 'Uygula' ile metni katmana ekleyin", 2200L)
                                else vm.attachTextToCirclePathPro(s.textPathCircleRadiusNorm, s.textPathStartPx, s.textPathFlip)
                            },
                            modifier = Modifier.weight(1f)
                        )
                        StudioActionCard(
                            icon = Icons.Default.Link,
                            label = "Yola Bağla",
                            enabledLook = isApplied,
                            onClick = {
                                if (!isApplied) vm.showStatus("Önce 'Uygula' ile metni katmana ekleyin", 2200L)
                                else vm.typePathOrConvertPro("attachToPath", "Yola bağlama")
                            },
                            modifier = Modifier.weight(1f)
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        StudioActionCard(
                            icon = Icons.Default.FormatColorFill,
                            label = "Şeklin İçine Doldur",
                            enabledLook = isApplied,
                            onClick = {
                                if (!isApplied) vm.showStatus("Önce 'Uygula' ile metni katmana ekleyin", 2200L)
                                else vm.fillTextInPathPro()
                            },
                            modifier = Modifier.weight(1f)
                        )
                        StudioActionCard(
                            icon = Icons.Default.LinkOff,
                            label = "Yoldan Ayır",
                            enabledLook = isApplied,
                            onClick = {
                                if (!isApplied) vm.showStatus("Önce 'Uygula' ile metni katmana ekleyin", 2200L)
                                else vm.typePathOrConvertPro("detachFromPath", "Yoldan ayırma")
                            },
                            modifier = Modifier.weight(1f)
                        )
                    }

                    if (isApplied) {
                        CompactSliderRow(
                            "Başlangıç Kaydır",
                            "${s.textPathStartPx.roundToInt()}px",
                            s.textPathStartPx,
                            0f..600f,
                            0f
                        ) { v ->
                            s.textPathStartPx = v
                            pathPlacementDirty = true
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text("Ters Çevir (İç/Dış)", fontSize = 11.5.sp, fontWeight = FontWeight.Medium, color = StudioV2Colors.TextPrimary)
                            Switch(
                                checked = s.textPathFlip,
                                onCheckedChange = {
                                    s.textPathFlip = it
                                    pathPlacementDirty = true
                                },
                                colors = SwitchDefaults.colors(
                                    checkedThumbColor = Color(0xFF111318),
                                    checkedTrackColor = StudioV2Colors.Amber
                                )
                            )
                        }
                    }

                    Text("Metinden Dönüştür", fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold, color = StudioV2Colors.TextMuted)
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        StudioActionCard(
                            icon = Icons.Default.CropFree,
                            label = "Fotoğrafa Maskele",
                            enabledLook = true,
                            onClick = onCreateSelection,
                            modifier = Modifier.weight(1f)
                        )
                        StudioActionCard(
                            icon = Icons.Default.Transform,
                            label = "Vektör Şekle Çevir",
                            enabledLook = isApplied,
                            onClick = {
                                if (!isApplied) vm.showStatus("Önce 'Uygula' ile metni katmana ekleyin", 2200L)
                                else vm.typePathOrConvertPro("convertToShape", "Vektör şekle çevirme")
                            },
                            modifier = Modifier.weight(1f)
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        StudioActionCard(
                            icon = Icons.Default.Gesture,
                            label = "Çalışma Yolu",
                            enabledLook = isApplied,
                            onClick = {
                                if (!isApplied) vm.showStatus("Önce 'Uygula' ile metni katmana ekleyin", 2200L)
                                else vm.typePathOrConvertPro("createWorkPath", "Çalışma yolu oluşturma")
                            },
                            modifier = Modifier.weight(1f)
                        )
                        StudioActionCard(
                            icon = Icons.Default.Layers,
                            label = "Rasterize Et",
                            enabledLook = true,
                            onClick = onRasterize,
                            modifier = Modifier.weight(1f)
                        )
                    }
                }
            }
        }
    }

    if (showSaveStyleDialog) {
        AlertDialog(
            onDismissRequest = { showSaveStyleDialog = false },
            modifier = Modifier.imePadding(),
            title = { Text("Metin Stili Kaydet", fontSize = 15.sp, fontWeight = FontWeight.Bold) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = styleNameInput,
                        onValueChange = { styleNameInput = it },
                        singleLine = true,
                        label = { Text("Stil Adı", fontSize = 12.sp) },
                        modifier = Modifier.fillMaxWidth()
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        TypographyTouchPill(selected = !saveAsParagraph, onClick = { saveAsParagraph = false }, label = { Text("Karakter Stili", fontSize = 11.sp) })
                        TypographyTouchPill(selected = saveAsParagraph, onClick = { saveAsParagraph = true }, label = { Text("Paragraf Stili", fontSize = 11.sp) })
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = {
                    val nm = styleNameInput.trim().ifBlank { if (saveAsParagraph) "Paragraf Stili" else "Karakter Stili" }
                    showSaveStyleDialog = false
                    vm.createTextStylePro(saveAsParagraph, nm) { reloadTextStyles() }
                }) { Text("Kaydet") }
            },
            dismissButton = {
                TextButton(onClick = { showSaveStyleDialog = false }) { Text("İptal") }
            }
        )
    }
}

@Composable
private fun TypographyTouchPill(
    selected: Boolean,
    onClick: () -> Unit,
    label: @Composable () -> Unit,
    modifier: Modifier = Modifier
) {
    Surface(
        shape = RoundedCornerShape(11.dp),
        color = if (selected) StudioV2Colors.AmberSoft else Color(0x16FFFFFF),
        border = BorderStroke(
            width = 1.dp,
            color = if (selected) StudioV2Colors.AmberBorder else Color(0x1CFFFFFF)
        ),
        modifier = modifier
            .defaultMinSize(minWidth = 44.dp, minHeight = 44.dp)
            .heightIn(min = 44.dp)
            .clickable(onClick = onClick)
    ) {
        Box(
            modifier = Modifier.padding(horizontal = 11.dp, vertical = 6.dp),
            contentAlignment = Alignment.Center
        ) {
            CompositionLocalProvider(
                LocalContentColor provides if (selected) StudioV2Colors.Amber else StudioV2Colors.TextPrimary
            ) {
                label()
            }
        }
    }
}

@Composable
internal fun RainbowColorWheelTrigger(
    currentHex: String,
    sizeDp: androidx.compose.ui.unit.Dp = 26.dp,
    onPickHex: (String) -> Unit
) {
    var openWheel by remember { mutableStateOf(false) }
    val sweep = remember {
        Brush.sweepGradient(
            listOf(
                Color(0xFFFF3B30), Color(0xFFFF9500), Color(0xFFFFCC00),
                Color(0xFF34C759), Color(0xFF00C7BE), Color(0xFF007AFF),
                Color(0xFFAF52DE), Color(0xFFFF2D55), Color(0xFFFF3B30)
            )
        )
    }
    Box(
        modifier = Modifier
            .size(sizeDp)
            .clip(CircleShape)
            .background(sweep)
            .border(1.5.dp, Color.White, CircleShape)
            .clickable { openWheel = true },
        contentAlignment = Alignment.Center
    ) {
        Icon(Icons.Default.ColorLens, contentDescription = "Renk Çarkı", tint = Color.White, modifier = Modifier.size(sizeDp * 0.58f))
    }
    if (openWheel) {
        ProColorWheelDialog(
            initialHex = currentHex,
            showOpacity = false,
            onDismiss = { openWheel = false },
            onConfirm = { pickedHex, _ ->
                openWheel = false
                onPickHex(pickedHex)
            }
        )
    }
}

@Composable
private fun ColorSwatchRowV2(selectedHex: String, onSelect: (String) -> Unit) {
    FadedHorizontalRow(spacedBy = 8.dp) {
        RainbowColorWheelTrigger(currentHex = selectedHex, sizeDp = 28.dp, onPickHex = onSelect)
        TEXT_PRO_SWATCHES.forEach { hex ->
            val col = remember(hex) { runCatching { Color(AndroidColor.parseColor(hex)) }.getOrDefault(Color.White) }
            val sel = selectedHex.equals(hex, ignoreCase = true)
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(CircleShape)
                    .clickable { onSelect(hex) },
                contentAlignment = Alignment.Center
            ) {
                Box(
                    modifier = Modifier
                        .size(26.dp)
                        .clip(CircleShape)
                        .background(col)
                        .border(
                            width = if (sel) 2.5.dp else 1.dp,
                            color = if (sel) StudioV2Colors.Amber else Color(0x44FFFFFF),
                            shape = CircleShape
                        )
                )
            }
        }
    }
}

