package com.kastamonushop.app

import android.graphics.Color as AndroidColor
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorViewModel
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
    onApply: () -> Unit
) {
    var tab by remember { mutableIntStateOf(0) } // 0=Yazı, 1=Biçim, 2=Efekt, 3=Bükme
    var activePreset by remember { mutableStateOf("Sade") }
    var formatParam by remember { mutableIntStateOf(0) } // Single-slider selector in Biçim tab!

    Column(
        modifier = Modifier
            .imePadding()
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        BottomEditorHeader(
            title = if (s.textEditLayerId != null) "Metni Düzenle" else "Metin Stüdyosu",
            subtitle = "Sürükle · Merkezde mıknatıslanır",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = onApply
        )

        // 4 Clean Studio v2.0 Tabs (pinned above scroll area)
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            listOf("Yazı", "Biçim", "Efektler", "Bükme & Yol").forEachIndexed { idx, lbl ->
                ProPill(
                    selected = tab == idx,
                    onClick = { tab = idx },
                    label = { Text(lbl, fontSize = 11.sp, fontWeight = if (tab == idx) FontWeight.Bold else FontWeight.Medium) },
                    modifier = Modifier.weight(1f)
                )
            }
        }

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(max = 240.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(7.dp)
        ) {
        when (tab) {
            // ================================================================
            // TAB 0: YAZI, HAZIR ŞABLONLAR, FONT & RENK
            // ================================================================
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
                    if (s.textEditLayerId != null) {
                        ProPill(
                            selected = false,
                            onClick = { s.textEditLayerId = null },
                            label = { Text("+ Yeni", fontSize = 11.sp) }
                        )
                    }
                }

                // v2.9.58: Quick Word Selection Chips + Per-Word Rich TextRun Highlight Strip
                val wordSpans = remember(s.textDraft) { extractWordSpans(s.textDraft) }
                if (wordSpans.size >= 2 || s.textStyleRuns.isNotEmpty()) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("Kelime:", color = StudioV2Colors.TextMuted, fontSize = 10.sp)
                        wordSpans.forEach { (word, cpS, cpE) ->
                            val isSelWord = s.textSelectionStart == cpS && s.textSelectionEnd == cpE
                            val hasRun = s.textStyleRuns.any { it.start == cpS && it.end == cpE }
                            ProPill(
                                selected = isSelWord || hasRun,
                                onClick = {
                                    if (isSelWord) {
                                        s.textSelectionStart = 0; s.textSelectionEnd = 0
                                    } else {
                                        s.textSelectionStart = cpS; s.textSelectionEnd = cpE
                                    }
                                },
                                label = { Text(if (hasRun) "✦ $word" else word, fontSize = 10.sp, fontWeight = if (isSelWord) FontWeight.Bold else FontWeight.Medium) }
                            )
                        }
                        if (s.textStyleRuns.isNotEmpty()) {
                            ProPill(
                                selected = false,
                                onClick = {
                                    s.textStyleRuns = emptyList()
                                    s.textSelectionStart = 0; s.textSelectionEnd = 0
                                },
                                label = { Text("Vurguları Temizle", fontSize = 10.sp, color = Color(0xFFFF8A8A)) }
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
                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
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
                            ProPill(
                                selected = activeRun.bold == true,
                                onClick = { upsertRun(activeRun.copy(bold = !(activeRun.bold == true))) },
                                label = { Text("K", fontWeight = FontWeight.ExtraBold, fontSize = 11.sp) }
                            )
                            ProPill(
                                selected = activeRun.italic == true,
                                onClick = { upsertRun(activeRun.copy(italic = !(activeRun.italic == true))) },
                                label = { Text("İ", fontStyle = FontStyle.Italic, fontSize = 11.sp) }
                            )
                            ProPill(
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

                // One-Tap Pro Text Presets — all rendered LIVE on canvas at 60 FPS!
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    ProPill(selected = activePreset == "Sade", onClick = {
                        activePreset = "Sade"
                        s.textColorHex = "#FFFFFF"; s.textBold = false; s.textCaps = "normal"; s.textTracking = 0f
                        s.textStrokeWidth = 0f; s.textShadowEnabled = false; s.textGlowSize = 0f
                        s.textGradientEnabled = false; s.textBgEnabled = false; s.textRotationDeg = 0f; s.textOpacity = 1f
                    }, label = { Text("Sade", fontSize = 10.5.sp) })
                    ProPill(selected = activePreset == "YouTube", onClick = {
                        activePreset = "YouTube"
                        s.textColorHex = "#FDE047"; s.textBold = true; s.textCaps = "all"; s.textTracking = 0f
                        s.textStrokeWidth = 10f; s.textStrokeColor = "#111318"
                        s.textShadowEnabled = true; s.textShadowDist = 10f; s.textShadowBlur = 12f; s.textShadowColor = "#000000"
                        s.textGlowSize = 0f; s.textGradientEnabled = false; s.textBgEnabled = false; s.textOpacity = 1f
                    }, label = { Text("YouTube", fontSize = 10.5.sp) })
                    ProPill(selected = activePreset == "Neon", onClick = {
                        activePreset = "Neon"
                        s.textColorHex = "#FFFFFF"; s.textBold = true; s.textCaps = "normal"; s.textTracking = 40f
                        s.textStrokeWidth = 0f; s.textShadowEnabled = false
                        s.textGlowSize = 28f; s.textGlowColor = "#38BDF8"
                        s.textGradientEnabled = false; s.textBgEnabled = false; s.textOpacity = 1f
                    }, label = { Text("Neon", fontSize = 10.5.sp) })
                    ProPill(selected = activePreset == "Etiket", onClick = {
                        activePreset = "Etiket"
                        s.textColorHex = "#FFFFFF"; s.textBold = true; s.textCaps = "normal"; s.textTracking = 0f
                        s.textStrokeWidth = 0f; s.textShadowEnabled = false; s.textGlowSize = 0f; s.textGradientEnabled = false
                        s.textBgEnabled = true; s.textBgColor = "#111318"; s.textBgOpacity = 0.85f; s.textBgRadius = 16f; s.textBgPadding = 18f; s.textOpacity = 1f
                    }, label = { Text("Etiket", fontSize = 10.5.sp) })
                    ProPill(selected = activePreset == "Altın", onClick = {
                        activePreset = "Altın"
                        s.textColorHex = "#FDE047"; s.textBold = true; s.textCaps = "all"; s.textTracking = 20f
                        s.textGradientEnabled = true; s.textGradientEndColor = "#F97316"; s.textGradientAngle = 90f
                        s.textStrokeWidth = 4f; s.textStrokeColor = "#111318"
                        s.textShadowEnabled = true; s.textShadowDist = 8f; s.textShadowBlur = 10f; s.textShadowColor = "#000000"
                        s.textGlowSize = 0f; s.textBgEnabled = false; s.textOpacity = 1f
                    }, label = { Text("Altın", fontSize = 10.5.sp) })
                    ProPill(selected = activePreset == "Sinema", onClick = {
                        activePreset = "Sinema"
                        s.textColorHex = "#FFFFFF"; s.textBold = false; s.textCaps = "all"; s.textTracking = 200f
                        s.textStrokeWidth = 0f; s.textShadowEnabled = true; s.textShadowDist = 4f; s.textShadowBlur = 16f; s.textShadowColor = "#000000"
                        s.textGlowSize = 0f; s.textGradientEnabled = false; s.textBgEnabled = false; s.textOpacity = 0.95f
                    }, label = { Text("Sinema", fontSize = 10.5.sp) })
                }

                // Font Strip + Favorites (type.font.favorite / type.font.library) + Import .ttf/.otf
                var favoriteFonts by remember { mutableStateOf<Set<String>>(emptySet()) }
                var onlyFavFonts by remember { mutableStateOf(false) }
                LaunchedEffect(Unit) {
                    vm.listFavoriteFontsAsync { favoriteFonts = it }
                }
                val activeIsFav = favoriteFonts.any { it.equals(s.textFontFamily, ignoreCase = true) }
                val sortedFonts = remember(studioFonts, favoriteFonts, onlyFavFonts) {
                    val base = if (onlyFavFonts) {
                        studioFonts.filter { f -> favoriteFonts.any { it.equals(f.family, ignoreCase = true) } }
                    } else {
                        studioFonts
                    }
                    base.sortedByDescending { f -> favoriteFonts.any { it.equals(f.family, ignoreCase = true) } }
                }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    ProPill(selected = false, onClick = onImportFont, label = {
                        Text("+ Font", fontSize = 11.sp, color = StudioV2Colors.Amber, fontWeight = FontWeight.Bold)
                    })
                    ProPill(
                        selected = activeIsFav,
                        onClick = { vm.toggleFavoriteFontPro(s.textFontFamily) { favoriteFonts = it } },
                        label = { Text(if (activeIsFav) "★ Favori" else "☆ Favori", fontSize = 10.5.sp) }
                    )
                    if (favoriteFonts.isNotEmpty()) {
                        ProPill(
                            selected = onlyFavFonts,
                            onClick = { onlyFavFonts = !onlyFavFonts },
                            label = { Text("★ (${favoriteFonts.size})", fontSize = 10.5.sp) }
                        )
                    }
                    sortedFonts.forEach { f ->
                        val isFav = favoriteFonts.any { it.equals(f.family, ignoreCase = true) }
                        ProPill(
                            selected = s.textFontFamily.equals(f.family, true),
                            onClick = { s.textFontFamily = f.family },
                            label = { Text(if (isFav) "★ ${f.displayName}" else f.displayName, fontSize = 11.sp, fontFamily = f.composeFont) }
                        )
                    }
                }

                ColorSwatchRowV2(selectedHex = s.textColorHex, onSelect = { s.textColorHex = it })

                // Stiller & Araçlar (v2.9.62)
                var charStyles by remember { mutableStateOf<List<Pair<Int, String>>>(emptyList()) }
                var paraStyles by remember { mutableStateOf<List<Pair<Int, String>>>(emptyList()) }
                var showSaveStyleDialog by remember { mutableStateOf(false) }
                var styleNameInput by remember { mutableStateOf("") }
                var saveAsParagraph by remember { mutableStateOf(false) }
                fun reloadTextStyles() {
                    vm.listTextStylesPro(false) { charStyles = it }
                    vm.listTextStylesPro(true) { paraStyles = it }
                }
                LaunchedEffect(s.textEditLayerId) { reloadTextStyles() }

                Text("Stiller & Araçlar", fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold, color = StudioV2Colors.TextMuted)
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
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
                        onClick = { vm.pasteLoremIpsumPro() },
                        label = { Text("Lorem Ipsum", fontSize = 10.5.sp) }
                    )
                    TypographyTouchPill(
                        selected = false,
                        onClick = { vm.replaceAllMissingFontsPro() },
                        label = { Text("Eksik Fontları Düzelt", fontSize = 10.5.sp) }
                    )
                }

                if (charStyles.isNotEmpty() || paraStyles.isNotEmpty()) {
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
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

            // ================================================================
            // TAB 1: BİÇİM — ULTRA-COMPACT SINGLE-SLIDER DESIGN (Photo stays 78%+ visible!)
            // ================================================================
            1 -> {
                // Row 1: Style toggles
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    ProPill(selected = s.textBold, onClick = { s.textBold = !s.textBold }, label = { Text("K", fontWeight = FontWeight.ExtraBold, fontSize = 12.sp) })
                    ProPill(selected = s.textItalic, onClick = { s.textItalic = !s.textItalic }, label = { Text("İ", fontStyle = FontStyle.Italic, fontSize = 12.sp) })
                    ProPill(selected = s.textUnderline, onClick = { s.textUnderline = !s.textUnderline }, label = { Text("A̲", fontSize = 12.sp) })
                    ProPill(selected = s.textStrike, onClick = { s.textStrike = !s.textStrike }, label = { Text("S̶", fontSize = 12.sp) })
                    ProPill(selected = s.textCaps == "all", onClick = { s.textCaps = if (s.textCaps == "all") "normal" else "all" }, label = { Text("AA", fontSize = 11.sp) })
                    TypographyTouchPill(selected = s.textCaps == "small", onClick = { s.textCaps = if (s.textCaps == "small") "normal" else "small" }, label = { Text("aA", fontSize = 11.sp, fontWeight = FontWeight.SemiBold) })
                    TypographyTouchPill(selected = s.textBaselineMode == "superscript", onClick = { s.textBaselineMode = if (s.textBaselineMode == "superscript") "normal" else "superscript" }, label = { Text("X²", fontSize = 11.sp, fontWeight = FontWeight.SemiBold) })
                    TypographyTouchPill(selected = s.textBaselineMode == "subscript", onClick = { s.textBaselineMode = if (s.textBaselineMode == "subscript") "normal" else "subscript" }, label = { Text("X₂", fontSize = 11.sp, fontWeight = FontWeight.SemiBold) })
                    ProPill(selected = s.textVertical, onClick = { s.textVertical = !s.textVertical }, label = { Text("Dikey", fontSize = 11.sp) })
                    ProPill(selected = s.textAlign == "left", onClick = { s.textAlign = "left" }, label = { Icon(Icons.Default.FormatAlignLeft, null, modifier = Modifier.size(15.dp)) })
                    ProPill(selected = s.textAlign == "center", onClick = { s.textAlign = "center" }, label = { Icon(Icons.Default.FormatAlignCenter, null, modifier = Modifier.size(15.dp)) })
                    ProPill(selected = s.textAlign == "right", onClick = { s.textAlign = "right" }, label = { Icon(Icons.Default.FormatAlignRight, null, modifier = Modifier.size(15.dp)) })
                    ProPill(selected = s.textAlign == "justify", onClick = { s.textAlign = "justify" }, label = { Icon(Icons.Default.FormatAlignJustify, null, modifier = Modifier.size(15.dp)) })
                    ProPill(selected = s.textAlign == "justifyAll", onClick = { s.textAlign = "justifyAll" }, label = { Text("Tam Yasla", fontSize = 10.sp) })
                }

                // Row 2: Parameter selector pills (only 1 slider shows at a time!)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    listOf("Boyut", "Döndür", "Opaklık", "Harf Ara", "Satır Ara", "Kutu Gen.", "Paragraf", "Taban", "Karışım", "Esnet", "Tipografi", "OpenType").forEachIndexed { idx, lbl ->
                        if (idx >= 9) {
                            TypographyTouchPill(
                                selected = formatParam == idx,
                                onClick = { formatParam = idx },
                                label = { Text(lbl, fontSize = 11.sp) }
                            )
                        } else {
                            ProPill(
                                selected = formatParam == idx,
                                onClick = { formatParam = idx },
                                label = { Text(lbl, fontSize = 11.sp) }
                            )
                        }
                    }
                }

                // Row 3: Active single control
                val defSize = (docW * 0.055f).coerceIn(24f, 180f)
                when (formatParam) {
                    0 -> CompactSliderRow("Boyut", "${s.textSizePx.roundToInt()}px", s.textSizePx, 8f..420f, defSize) { s.textSizePx = it }
                    1 -> CompactSliderRow("Döndür", "${s.textRotationDeg.roundToInt()}°", s.textRotationDeg, -180f..180f, 0f) { s.textRotationDeg = it }
                    2 -> CompactSliderRow("Opaklık", "%${(s.textOpacity * 100).roundToInt()}", s.textOpacity, 0.05f..1f, 1f) { s.textOpacity = it }
                    3 -> CompactSliderRow("Harf Ara", "${s.textTracking.roundToInt()}", s.textTracking, -60f..360f, 0f) { s.textTracking = it }
                    4 -> CompactSliderRow("Satır Ara", String.format("%.2f", s.textLineHeight), s.textLineHeight, 0.8f..2.4f, 1.2f) { s.textLineHeight = it }
                    5 -> {
                        CompactSliderRow("Kutu Gen.", if (s.textBoxWidthNorm < 0.05f) "Serbest" else "%${(s.textBoxWidthNorm * 100).roundToInt()}", s.textBoxWidthNorm, 0f..0.95f, 0f) { s.textBoxWidthNorm = it }
                        if (s.textEditLayerId != null) {
                            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                ProPill(selected = false, onClick = { vm.convertTextShapePro(true) }, label = { Text("Paragrafa Çevir", fontSize = 10.sp) })
                                ProPill(selected = false, onClick = { vm.convertTextShapePro(false) }, label = { Text("Noktaya Çevir", fontSize = 10.sp) })
                            }
                        }
                    }
                    6 -> {
                        CompactSliderRow("İlk Satır Girintisi", "${s.textFirstLineIndent.roundToInt()}pt", s.textFirstLineIndent, 0f..120f, 0f) { s.textFirstLineIndent = it }
                        CompactSliderRow("Sol Girinti", "${s.textStartIndent.roundToInt()}pt", s.textStartIndent, 0f..120f, 0f) { s.textStartIndent = it }
                        CompactSliderRow("Sağ Girinti", "${s.textEndIndent.roundToInt()}pt", s.textEndIndent, 0f..120f, 0f) { s.textEndIndent = it }
                        CompactSliderRow("Paragraf Öncesi", "${s.textSpaceBefore.roundToInt()}pt", s.textSpaceBefore, 0f..100f, 0f) { s.textSpaceBefore = it }
                        CompactSliderRow("Paragraf Sonrası", "${s.textSpaceAfter.roundToInt()}pt", s.textSpaceAfter, 0f..100f, 0f) { s.textSpaceAfter = it }
                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            listOf("auto" to "Yön: Oto", "ltr" to "LTR →", "rtl" to "← RTL").forEach { (dirId, dirLbl) ->
                                ProPill(selected = s.textDirection == dirId, onClick = { s.textDirection = dirId }, label = { Text(dirLbl, fontSize = 10.sp) })
                            }
                            ProPill(
                                selected = s.textHyphenate,
                                onClick = { s.textHyphenate = !s.textHyphenate },
                                label = { Text(if (s.textHyphenate) "Heceleme: Açık" else "Heceleme: Kapalı", fontSize = 10.sp) }
                            )
                        }
                    }
                    7 -> CompactSliderRow("Taban", "${s.textBaselineShift.roundToInt()}px", s.textBaselineShift, -60f..60f, 0f) { s.textBaselineShift = it }
                    8 -> Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        TEXT_PRO_BLENDS.forEach { (id, lbl) ->
                            ProPill(selected = s.textBlendMode == id, onClick = { s.textBlendMode = id }, label = { Text(lbl, fontSize = 11.sp) })
                        }
                    }
                    9 -> {
                        CompactSliderRow("Yatay Ölçek", "%${s.textHScale.roundToInt()}", s.textHScale, 50f..200f, 100f) { s.textHScale = it }
                        CompactSliderRow("Dikey Ölçek", "%${s.textVScale.roundToInt()}", s.textVScale, 50f..200f, 100f) { s.textVScale = it }
                    }
                    10 -> {
                        CompactSliderRow(
                            "Ağırlık",
                            if (s.textWeight < 100) "Oto" else "${s.textWeight}",
                            s.textWeight.toFloat(),
                            0f..900f,
                            0f
                        ) { v -> s.textWeight = if (v < 100f) 0 else ((v / 100f).roundToInt() * 100).coerceIn(100, 900) }

                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            TypographyTouchPill(selected = s.textFauxBold, onClick = { s.textFauxBold = !s.textFauxBold }, label = { Text("Yapay Kalın", fontSize = 10.5.sp) })
                            TypographyTouchPill(selected = s.textFauxItalic, onClick = { s.textFauxItalic = !s.textFauxItalic }, label = { Text("Yapay İtalik", fontSize = 10.5.sp) })
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text("Kerning", fontSize = 10.sp, color = StudioV2Colors.TextMuted)
                            listOf("metrics" to "Metrik", "optical" to "Optik", "off" to "Kapalı").forEach { (id, lbl) ->
                                TypographyTouchPill(selected = s.textKerningMode == id, onClick = { s.textKerningMode = id }, label = { Text(lbl, fontSize = 10.5.sp) })
                            }
                        }

                        if (s.textEditLayerId != null && s.textSelectionStart >= 1) {
                            Row(
                                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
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

                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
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
                    }
                    else -> {
                        var activeOtFeatures by remember { mutableStateOf(setOf<String>()) }
                        var activeNumeralStyle by remember { mutableStateOf("default") }
                        val requireApplied: () -> Boolean = {
                            if (s.textEditLayerId == null) {
                                vm.showStatus("Önce 'Uygula' ile metni katmana ekleyin", 2200L)
                                false
                            } else true
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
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
                                val on = activeOtFeatures.contains(fid)
                                TypographyTouchPill(
                                    selected = on,
                                    onClick = {
                                        if (requireApplied()) {
                                            val next = !on
                                            activeOtFeatures = if (next) activeOtFeatures + fid else activeOtFeatures - fid
                                            vm.typeOpenTypeTogglePro(fid, next)
                                        }
                                    },
                                    label = { Text(lbl, fontSize = 10.5.sp) }
                                )
                            }
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text("Rakam", fontSize = 10.sp, color = StudioV2Colors.TextMuted)
                            listOf(
                                "default" to "Varsayılan",
                                "tabular" to "Tablo (Tabular)",
                                "lining" to "Hizalı (Lining)",
                                "oldstyle" to "Eski Stil",
                                "proportional" to "Orantılı"
                            ).forEach { (nid, lbl) ->
                                TypographyTouchPill(
                                    selected = activeNumeralStyle == nid,
                                    onClick = {
                                        if (requireApplied()) {
                                            activeNumeralStyle = nid
                                            vm.setTextNumeralsPro(nid, lbl)
                                        }
                                    },
                                    label = { Text(lbl, fontSize = 10.5.sp) }
                                )
                            }
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text("Set", fontSize = 10.sp, color = StudioV2Colors.TextMuted)
                            for (setIdx in 1..20) {
                                val fid = "set$setIdx"
                                val lbl = String.format("SS%02d", setIdx)
                                val on = activeOtFeatures.contains(fid)
                                TypographyTouchPill(
                                    selected = on,
                                    onClick = {
                                        if (requireApplied()) {
                                            val next = !on
                                            activeOtFeatures = if (next) activeOtFeatures + fid else activeOtFeatures - fid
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

            // ================================================================
            // TAB 2: EFEKTLER — COMPACT & 100% LIVE ON CANVAS
            // ================================================================
            2 -> {
                var fxSub by remember { mutableIntStateOf(0) }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    listOf(
                        "Kontur" + if (s.textStrokeWidth > 0.4f) " ●" else "",
                        "Gölge" + if (s.textShadowEnabled) " ●" else "",
                        "Neon" + if (s.textGlowSize > 0.4f) " ●" else "",
                        "Degrade" + if (s.textGradientEnabled) " ●" else "",
                        "Kutu" + if (s.textBgEnabled) " ●" else ""
                    ).forEachIndexed { idx, lbl ->
                        ProPill(selected = fxSub == idx, onClick = { fxSub = idx }, label = { Text(lbl, fontSize = 11.sp) })
                    }
                }

                when (fxSub) {
                    0 -> {
                        CompactSliderRow("Kalınlık", "${s.textStrokeWidth.roundToInt()}px", s.textStrokeWidth, 0f..36f, 0f) { s.textStrokeWidth = it }
                        ColorSwatchRowV2(selectedHex = s.textStrokeColor, onSelect = { s.textStrokeColor = it; if (s.textStrokeWidth < 1f) s.textStrokeWidth = 6f })
                    }
                    1 -> {
                        var shadowParam by remember { mutableIntStateOf(0) }
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                            ProPill(selected = s.textShadowEnabled, onClick = { s.textShadowEnabled = !s.textShadowEnabled }, label = { Text(if (s.textShadowEnabled) "Açık" else "Kapalı", fontSize = 11.sp) })
                            if (s.textShadowEnabled) {
                                ProPill(selected = shadowParam == 0, onClick = { shadowParam = 0 }, label = { Text("Mesafe", fontSize = 10.5.sp) })
                                ProPill(selected = shadowParam == 1, onClick = { shadowParam = 1 }, label = { Text("Bulanık", fontSize = 10.5.sp) })
                                ProPill(selected = shadowParam == 2, onClick = { shadowParam = 2 }, label = { Text("Açı", fontSize = 10.5.sp) })
                            }
                        }
                        if (s.textShadowEnabled) {
                            when (shadowParam) {
                                0 -> CompactSliderRow("Mesafe", "${s.textShadowDist.roundToInt()}px", s.textShadowDist, 0f..50f, 10f) { s.textShadowDist = it }
                                1 -> CompactSliderRow("Bulanık", "${s.textShadowBlur.roundToInt()}px", s.textShadowBlur, 0f..40f, 12f) { s.textShadowBlur = it }
                                else -> CompactSliderRow("Açı", "${s.textShadowAngle.roundToInt()}°", s.textShadowAngle, -180f..180f, 120f) { s.textShadowAngle = it }
                            }
                            ColorSwatchRowV2(selectedHex = s.textShadowColor, onSelect = { s.textShadowColor = it })
                        }
                    }
                    2 -> {
                        CompactSliderRow("Işıma", "${s.textGlowSize.roundToInt()}px", s.textGlowSize, 0f..60f, 0f) { s.textGlowSize = it }
                        ColorSwatchRowV2(selectedHex = s.textGlowColor, onSelect = { s.textGlowColor = it; if (s.textGlowSize < 1f) s.textGlowSize = 24f })
                    }
                    3 -> {
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                            ProPill(selected = s.textGradientEnabled, onClick = { s.textGradientEnabled = !s.textGradientEnabled }, label = { Text(if (s.textGradientEnabled) "Degrade: AÇIK" else "Degrade: KAPALI", fontSize = 11.sp) })
                        }
                        if (s.textGradientEnabled) {
                            CompactSliderRow("Açı", "${s.textGradientAngle.roundToInt()}°", s.textGradientAngle, -180f..180f, 90f) { s.textGradientAngle = it }
                            ColorSwatchRowV2(selectedHex = s.textGradientEndColor, onSelect = { s.textGradientEndColor = it })
                        }
                    }
                    4 -> {
                        var bgParam by remember { mutableIntStateOf(0) }
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                            ProPill(selected = s.textBgEnabled, onClick = { s.textBgEnabled = !s.textBgEnabled }, label = { Text(if (s.textBgEnabled) "Açık" else "Kapalı", fontSize = 11.sp) })
                            if (s.textBgEnabled) {
                                ProPill(selected = bgParam == 0, onClick = { bgParam = 0 }, label = { Text("Opaklık", fontSize = 10.5.sp) })
                                ProPill(selected = bgParam == 1, onClick = { bgParam = 1 }, label = { Text("Köşe", fontSize = 10.5.sp) })
                                ProPill(selected = bgParam == 2, onClick = { bgParam = 2 }, label = { Text("Boşluk", fontSize = 10.5.sp) })
                            }
                        }
                        if (s.textBgEnabled) {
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

            // ================================================================
            // TAB 3: BÜKME & YOL — WARP, YOL ÜSTÜ METİN, ŞEKİL İÇİ METİN & DÖNÜŞTÜR
            // ================================================================
            else -> {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    TEXT_WARP_STYLES.forEach { (id, lbl) ->
                        ProPill(selected = s.textWarpStyle == id, onClick = { s.textWarpStyle = id }, label = { Text(lbl, fontSize = 11.sp) })
                    }
                }
                if (s.textWarpStyle != "none") {
                    CompactSliderRow("Büküm", "${s.textWarpBend.roundToInt()}%", s.textWarpBend, -100f..100f, 0f) { s.textWarpBend = it }
                }

                // Yol & Şekil Metni
                Text("Yol & Şekil Metni", fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold, color = StudioV2Colors.TextMuted)
                if (s.textEditLayerId == null) {
                    Text(
                        "Önce 'Uygula' ile metni katmana ekleyin; ardından daireye sarabilir veya şeklin içine doldurabilirsiniz.",
                        fontSize = 10.sp,
                        color = StudioV2Colors.TextMuted
                    )
                }
                var pathPlacementDirty by remember { mutableStateOf(false) }
                LaunchedEffect(s.textPathStartPx, s.textPathFlip, pathPlacementDirty) {
                    if (pathPlacementDirty && s.textEditLayerId != null) {
                        kotlinx.coroutines.delay(180L)
                        vm.setTextPathPlacementPro(s.textPathStartPx, null, s.textPathFlip)
                        pathPlacementDirty = false
                    }
                }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    TypographyTouchPill(
                        selected = false,
                        onClick = {
                            if (s.textEditLayerId == null) vm.showStatus("Önce 'Uygula' ile metni katmana ekleyin", 2200L)
                            else vm.attachTextToCirclePathPro(s.textPathCircleRadiusNorm, s.textPathStartPx, s.textPathFlip)
                        },
                        label = { Text("Daireye Sar", fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold) }
                    )
                    TypographyTouchPill(
                        selected = false,
                        onClick = {
                            if (s.textEditLayerId == null) vm.showStatus("Önce 'Uygula' ile metni katmana ekleyin", 2200L)
                            else vm.typePathOrConvertPro("attachToPath", "Yola bağlama")
                        },
                        label = { Text("Yola Bağla", fontSize = 10.5.sp) }
                    )
                    TypographyTouchPill(
                        selected = false,
                        onClick = {
                            if (s.textEditLayerId == null) vm.showStatus("Önce 'Uygula' ile metni katmana ekleyin", 2200L)
                            else vm.fillTextInPathPro()
                        },
                        label = { Text("Şeklin İçine Doldur", fontSize = 10.5.sp) }
                    )
                    TypographyTouchPill(
                        selected = false,
                        onClick = {
                            if (s.textEditLayerId == null) vm.showStatus("Önce 'Uygula' ile metni katmana ekleyin", 2200L)
                            else vm.typePathOrConvertPro("detachFromPath", "Yoldan ayırma")
                        },
                        label = { Text("Yoldan Ayır", fontSize = 10.5.sp) }
                    )
                }

                if (s.textEditLayerId != null) {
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
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        TypographyTouchPill(
                            selected = s.textPathFlip,
                            onClick = {
                                s.textPathFlip = !s.textPathFlip
                                pathPlacementDirty = true
                            },
                            label = { Text(if (s.textPathFlip) "İç/Dış Çevir (Flip): Açık" else "İç/Dış Çevir (Flip)", fontSize = 10.5.sp) }
                        )
                    }
                }

                // Metinden Dönüştür
                Text("Metinden Dönüştür", fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold, color = StudioV2Colors.TextMuted)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    TypographyTouchPill(selected = false, onClick = onCreateSelection, label = { Text("Fotoğrafa Maskele", fontSize = 10.5.sp) })
                    TypographyTouchPill(selected = false, onClick = { vm.typePathOrConvertPro("convertToShape", "Vektör şekle çevirme") }, label = { Text("Vektör Şekle Çevir", fontSize = 10.5.sp) })
                    TypographyTouchPill(selected = false, onClick = { vm.typePathOrConvertPro("createWorkPath", "Çalışma yolu oluşturma") }, label = { Text("Çalışma Yolu", fontSize = 10.5.sp) })
                    TypographyTouchPill(selected = false, onClick = onRasterize, label = { Text("Rasterize Et", fontSize = 10.5.sp) })
                }
            }
        }
        }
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
        border = androidx.compose.foundation.BorderStroke(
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
        androidx.compose.ui.graphics.Brush.sweepGradient(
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
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        RainbowColorWheelTrigger(currentHex = selectedHex, sizeDp = 26.dp, onPickHex = onSelect)
        TEXT_PRO_SWATCHES.forEach { hex ->
            val col = remember(hex) { runCatching { Color(AndroidColor.parseColor(hex)) }.getOrDefault(Color.White) }
            val sel = selectedHex.equals(hex, ignoreCase = true)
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
                    .clickable { onSelect(hex) }
            )
        }
    }
}

internal fun wrapTextForBox(raw: String, maxCharsPerLine: Int): String {
    if (maxCharsPerLine <= 2) return raw
    val out = StringBuilder()
    raw.split("\n").forEachIndexed { lineIdx, para ->
        if (lineIdx > 0) out.append('\n')
        var curLen = 0
        para.split(" ").forEach { word ->
            if (curLen > 0 && curLen + 1 + word.length > maxCharsPerLine) {
                out.append('\n')
                curLen = 0
            } else if (curLen > 0) {
                out.append(' ')
                curLen += 1
            }
            out.append(word)
            curLen += word.length
        }
    }
    return out.toString()
}
