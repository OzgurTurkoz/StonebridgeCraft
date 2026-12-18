package com.kastamonushop.app

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorViewModel
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

private val CHAR_RANGE_QUICK_COLORS = listOf(
    "#FACC15", "#FB7185", "#38BDF8", "#34D399", "#C084FC", "#FFFFFF", "#111827"
)

private fun splitUnicodeCodePoints(text: String): List<String> {
    if (text.isEmpty()) return emptyList()
    val out = ArrayList<String>(text.length)
    var i = 0
    while (i < text.length) {
        val cp = text.codePointAt(i)
        val count = Character.charCount(cp)
        out.add(text.substring(i, i + count))
        i += count
    }
    return out
}

@Composable
internal fun TextCharRangeEditor(
    s: StudioSessionState,
    studioFonts: List<EditorViewModel.StudioFontOption>,
    wordSpans: List<Triple<String, Int, Int>>
) {
    if (s.textDraft.isBlank()) return

    val chars = remember(s.textDraft) { splitUnicodeCodePoints(s.textDraft) }
    val charCount = chars.size
    var rangeMode by remember(charCount >= 80) {
        mutableIntStateOf(if (charCount >= 80) 1 else 0)
    }
    var showFineTypo by remember { mutableStateOf(false) }

    val selStart = s.textSelectionStart.coerceIn(0, charCount)
    val selEnd = s.textSelectionEnd.coerceIn(0, charCount)
    val hasSelection = selEnd > selStart

    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(5.dp)
    ) {
        // Mode switch + quick range actions
        FadedHorizontalRow(spacedBy = 5.dp) {
            Text("Aralık:", color = StudioV2Colors.TextMuted, fontSize = 10.sp)
            TypographyTouchPill(
                selected = rangeMode == 0,
                onClick = { rangeMode = 0 },
                label = { Text("Harf", fontSize = 10.5.sp, fontWeight = if (rangeMode == 0) FontWeight.Bold else FontWeight.Medium) }
            )
            TypographyTouchPill(
                selected = rangeMode == 1,
                onClick = { rangeMode = 1 },
                label = { Text("Kelime", fontSize = 10.5.sp, fontWeight = if (rangeMode == 1) FontWeight.Bold else FontWeight.Medium) }
            )
            TypographyTouchPill(
                selected = hasSelection && selStart == 0 && selEnd == charCount,
                onClick = {
                    s.textSelectionStart = 0
                    s.textSelectionEnd = charCount
                },
                label = { Text("Tümünü Seç", fontSize = 10.sp) }
            )
            if (hasSelection) {
                TypographyTouchPill(
                    selected = false,
                    onClick = {
                        s.textSelectionStart = 0
                        s.textSelectionEnd = 0
                    },
                    label = { Text("Seçimi Temizle", fontSize = 10.sp) }
                )
            }
            if (s.textStyleRuns.isNotEmpty()) {
                TypographyTouchPill(
                    selected = false,
                    onClick = {
                        s.textStyleRuns = emptyList()
                        s.textSelectionStart = 0
                        s.textSelectionEnd = 0
                    },
                    label = { Text("Stilleri Sıfırla", fontSize = 10.sp, color = Color(0xFFFF8A8A)) }
                )
            }
        }

        if (rangeMode == 0) {
            // 60 FPS Virtualized Character Strip
            LazyRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                itemsIndexed(chars) { idx, ch ->
                    val isSelected = hasSelection && idx in selStart until selEnd
                    val coveringRun = s.textStyleRuns.lastOrNull { idx >= it.start && idx < it.end }
                    val indicatorColor = coveringRun?.let { run ->
                        run.colorHex?.takeIf { it.isNotBlank() }?.let { parseSafeColorHex(it, StudioV2Colors.Amber) }
                            ?: StudioV2Colors.Amber
                    }
                    val displayChar = when (ch) {
                        " " -> "␣"
                        "\n" -> "↵"
                        "\t" -> "⇥"
                        else -> ch
                    }
                    Box(
                        modifier = Modifier
                            .widthIn(min = 30.dp)
                            .height(36.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(if (isSelected) StudioV2Colors.AmberSoft else Color(0xFF141821))
                            .border(
                                width = if (isSelected) 1.5.dp else 1.dp,
                                color = if (isSelected) StudioV2Colors.Amber else Color(0x28FFFFFF),
                                shape = RoundedCornerShape(8.dp)
                            )
                            .clickable {
                                when {
                                    selEnd <= selStart -> {
                                        s.textSelectionStart = idx
                                        s.textSelectionEnd = idx + 1
                                    }
                                    selEnd - selStart == 1 && idx != selStart -> {
                                        s.textSelectionStart = min(selStart, idx)
                                        s.textSelectionEnd = max(selStart, idx) + 1
                                    }
                                    idx in selStart until selEnd -> {
                                        s.textSelectionStart = 0
                                        s.textSelectionEnd = 0
                                    }
                                    else -> {
                                        s.textSelectionStart = idx
                                        s.textSelectionEnd = idx + 1
                                    }
                                }
                            }
                            .padding(horizontal = 6.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = displayChar,
                            color = if (isSelected) StudioV2Colors.Amber else Color.White,
                            fontSize = 12.sp,
                            fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Medium
                        )
                        if (indicatorColor != null) {
                            Box(
                                modifier = Modifier
                                    .align(Alignment.BottomCenter)
                                    .padding(bottom = 3.dp)
                                    .width(16.dp)
                                    .height(2.5.dp)
                                    .clip(RoundedCornerShape(2.dp))
                                    .background(indicatorColor)
                            )
                        }
                    }
                }
            }
        } else {
            FadedHorizontalRow(spacedBy = 5.dp) {
                wordSpans.forEach { (word, cpS, cpE) ->
                    val isSelWord = selStart == cpS && selEnd == cpE
                    val hasRun = s.textStyleRuns.any { it.start == cpS && it.end == cpE }
                    TypographyTouchPill(
                        selected = isSelWord || hasRun,
                        onClick = {
                            if (isSelWord) {
                                s.textSelectionStart = 0
                                s.textSelectionEnd = 0
                            } else {
                                s.textSelectionStart = cpS
                                s.textSelectionEnd = cpE
                            }
                        },
                        label = {
                            Text(
                                text = if (hasRun) "✦ $word" else word,
                                fontSize = 10.5.sp,
                                fontWeight = if (isSelWord) FontWeight.Bold else FontWeight.Medium
                            )
                        }
                    )
                }
            }
        }

        if (hasSelection) {
            val activeRun = s.textStyleRuns.find { it.start == selStart && it.end == selEnd }
                ?: TextRunOverride(start = selStart, end = selEnd)
            val upsertRun: (TextRunOverride) -> Unit = { updated ->
                val rest = s.textStyleRuns.filterNot { it.start == selStart && it.end == selEnd }
                s.textStyleRuns = rest + updated
            }
            val currentRunColorHex = activeRun.colorHex?.takeIf { it.isNotBlank() } ?: s.textColorHex

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(Color(0xFF141821))
                    .padding(horizontal = 8.dp, vertical = 6.dp),
                verticalArrangement = Arrangement.spacedBy(5.dp)
            ) {
                // Color row with RainbowColorWheelTrigger
                FadedHorizontalRow(spacedBy = 4.dp) {
                    Text(
                        text = "[$selStart–$selEnd]",
                        color = StudioV2Colors.Amber,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                    RainbowColorWheelTrigger(
                        currentHex = currentRunColorHex,
                        sizeDp = 26.dp,
                        onPickHex = { hex -> upsertRun(activeRun.copy(colorHex = hex)) }
                    )
                    CHAR_RANGE_QUICK_COLORS.forEach { hex ->
                        val isCol = activeRun.colorHex.equals(hex, ignoreCase = true)
                        Box(
                            modifier = Modifier
                                .size(38.dp)
                                .clip(CircleShape)
                                .clickable { upsertRun(activeRun.copy(colorHex = hex)) },
                            contentAlignment = Alignment.Center
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(22.dp)
                                    .clip(CircleShape)
                                    .background(parseSafeColorHex(hex, Color.White))
                                    .border(
                                        width = if (isCol) 2.5.dp else 1.dp,
                                        color = if (isCol) StudioV2Colors.Amber else Color(0x66FFFFFF),
                                        shape = CircleShape
                                    )
                            )
                        }
                    }
                }

                // Quick format pills: B, I, U, S, x², x₂, AA, Aa
                FadedHorizontalRow(spacedBy = 4.dp) {
                    TypographyTouchPill(
                        selected = activeRun.bold == true,
                        onClick = { upsertRun(activeRun.copy(bold = !(activeRun.bold == true))) },
                        label = { Text("B", fontWeight = FontWeight.ExtraBold, fontSize = 11.sp) }
                    )
                    TypographyTouchPill(
                        selected = activeRun.italic == true,
                        onClick = { upsertRun(activeRun.copy(italic = !(activeRun.italic == true))) },
                        label = { Text("I", fontStyle = FontStyle.Italic, fontSize = 11.sp) }
                    )
                    TypographyTouchPill(
                        selected = activeRun.underline == true,
                        onClick = { upsertRun(activeRun.copy(underline = !(activeRun.underline == true))) },
                        label = { Text("U", fontSize = 11.sp, textDecoration = TextDecoration.Underline) }
                    )
                    TypographyTouchPill(
                        selected = activeRun.strikethrough == true,
                        onClick = { upsertRun(activeRun.copy(strikethrough = !(activeRun.strikethrough == true))) },
                        label = { Text("S", fontSize = 11.sp, textDecoration = TextDecoration.LineThrough) }
                    )
                    TypographyTouchPill(
                        selected = activeRun.baseline == "superscript",
                        onClick = {
                            val next = if (activeRun.baseline == "superscript") null else "superscript"
                            upsertRun(activeRun.copy(baseline = next))
                        },
                        label = { Text("x²", fontSize = 11.sp) }
                    )
                    TypographyTouchPill(
                        selected = activeRun.baseline == "subscript",
                        onClick = {
                            val next = if (activeRun.baseline == "subscript") null else "subscript"
                            upsertRun(activeRun.copy(baseline = next))
                        },
                        label = { Text("x₂", fontSize = 11.sp) }
                    )
                    TypographyTouchPill(
                        selected = activeRun.caps == "allCaps",
                        onClick = {
                            val next = if (activeRun.caps == "allCaps") null else "allCaps"
                            upsertRun(activeRun.copy(caps = next))
                        },
                        label = { Text("AA", fontSize = 10.5.sp, fontWeight = FontWeight.Bold) }
                    )
                    TypographyTouchPill(
                        selected = activeRun.caps == "smallCaps",
                        onClick = {
                            val next = if (activeRun.caps == "smallCaps") null else "smallCaps"
                            upsertRun(activeRun.copy(caps = next))
                        },
                        label = { Text("Aa", fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold) }
                    )
                }

                // Extended Size Scale slider: 40%..300%
                val runScalePct = ((activeRun.sizeScale ?: 1f) * 100f).coerceIn(40f, 300f)
                CompactSliderRow(
                    label = "Aralık Boyutu",
                    valueText = "%${runScalePct.roundToInt()}",
                    value = runScalePct,
                    range = 40f..300f,
                    defaultValue = 100f,
                    onChange = { upsertRun(activeRun.copy(sizeScale = it / 100f)) }
                )

                // Per-range Font selector chips
                if (studioFonts.isNotEmpty()) {
                    FadedHorizontalRow(spacedBy = 4.dp) {
                        Text("Font:", color = StudioV2Colors.TextMuted, fontSize = 10.sp)
                        TypographyTouchPill(
                            selected = activeRun.fontFamily.isNullOrBlank(),
                            onClick = { upsertRun(activeRun.copy(fontFamily = null)) },
                            label = { Text("Ana Font", fontSize = 10.sp) }
                        )
                        studioFonts.take(24).forEach { fontOpt ->
                            val isSelFont = activeRun.fontFamily.equals(fontOpt.family, ignoreCase = true)
                            TypographyTouchPill(
                                selected = isSelFont,
                                onClick = { upsertRun(activeRun.copy(fontFamily = fontOpt.family)) },
                                label = { Text(fontOpt.displayName, fontSize = 10.sp) }
                            )
                        }
                    }
                }

                // Collapsible Fine Typography section
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 36.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(Color(0x14FFFFFF))
                        .clickable { showFineTypo = !showFineTypo }
                        .padding(horizontal = 8.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(
                        text = "İnce Tipografi",
                        color = StudioV2Colors.TextPrimary,
                        fontSize = 10.5.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                    Icon(
                        imageVector = if (showFineTypo) Icons.Default.KeyboardArrowUp else Icons.Default.KeyboardArrowDown,
                        contentDescription = if (showFineTypo) "Gizle" else "Göster",
                        tint = StudioV2Colors.TextMuted,
                        modifier = Modifier.size(16.dp)
                    )
                }

                if (showFineTypo) {
                    val trk = (activeRun.tracking ?: 0f).coerceIn(-100f, 300f)
                    CompactSliderRow(
                        label = "Harf Aralığı",
                        valueText = "${trk.roundToInt()}",
                        value = trk,
                        range = -100f..300f,
                        defaultValue = 0f,
                        onChange = { upsertRun(activeRun.copy(tracking = it)) }
                    )
                    val krn = (activeRun.kerning ?: 0f).coerceIn(-200f, 200f)
                    CompactSliderRow(
                        label = "Çift Kerning",
                        valueText = "${krn.roundToInt()}",
                        value = krn,
                        range = -200f..200f,
                        defaultValue = 0f,
                        onChange = { upsertRun(activeRun.copy(kerning = it)) }
                    )
                    val bsh = (activeRun.baselineShift ?: 0f).coerceIn(-40f, 40f)
                    CompactSliderRow(
                        label = "Taban Kaydırma",
                        valueText = "${bsh.roundToInt()}pt",
                        value = bsh,
                        range = -40f..40f,
                        defaultValue = 0f,
                        onChange = { upsertRun(activeRun.copy(baselineShift = it)) }
                    )
                    val hsc = (activeRun.horizontalScale ?: 100f).coerceIn(50f, 200f)
                    CompactSliderRow(
                        label = "Yatay Ölçek",
                        valueText = "%${hsc.roundToInt()}",
                        value = hsc,
                        range = 50f..200f,
                        defaultValue = 100f,
                        onChange = { upsertRun(activeRun.copy(horizontalScale = it)) }
                    )
                    val vsc = (activeRun.verticalScale ?: 100f).coerceIn(50f, 200f)
                    CompactSliderRow(
                        label = "Dikey Ölçek",
                        valueText = "%${vsc.roundToInt()}",
                        value = vsc,
                        range = 50f..200f,
                        defaultValue = 100f,
                        onChange = { upsertRun(activeRun.copy(verticalScale = it)) }
                    )
                }
            }
        }
    }
}
