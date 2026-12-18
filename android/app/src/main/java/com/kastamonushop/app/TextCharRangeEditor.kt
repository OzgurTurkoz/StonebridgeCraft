package com.kastamonushop.app

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Brush
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorViewModel
import java.util.TreeSet
import kotlin.math.abs
import kotlin.math.roundToInt

private val CHAR_RANGE_QUICK_COLORS = listOf(
    "#FACC15", "#FB7185", "#38BDF8", "#34D399", "#C084FC", "#FFFFFF", "#111827"
)

private fun buildCodePointToUtf16Table(text: String): IntArray {
    if (text.isEmpty()) return IntArray(1) { 0 }
    val cpCount = text.codePointCount(0, text.length)
    val table = IntArray(cpCount + 1)
    var utf16 = 0
    var cpIdx = 0
    while (utf16 < text.length && cpIdx < cpCount) {
        table[cpIdx] = utf16
        utf16 += Character.charCount(text.codePointAt(utf16))
        cpIdx++
    }
    table[cpCount] = text.length
    return table
}

private fun utf16OffsetToCodePoint(table: IntArray, utf16Offset: Int): Int {
    val maxCp = (table.size - 1).coerceAtLeast(0)
    if (maxCp == 0 || utf16Offset <= 0) return 0
    if (utf16Offset >= table[maxCp]) return maxCp
    var lo = 0
    var hi = maxCp
    while (lo < hi) {
        val mid = (lo + hi + 1) ushr 1
        if (table[mid] <= utf16Offset) lo = mid else hi = mid - 1
    }
    return lo.coerceIn(0, maxCp)
}

private fun sliceCodePoints(text: String, table: IntArray, start: Int, end: Int): String {
    val maxCp = (table.size - 1).coerceAtLeast(0)
    val s = start.coerceIn(0, maxCp)
    val e = end.coerceIn(s, maxCp)
    if (e <= s) return ""
    return text.substring(table[s], table[e])
}

private fun isRunStyleEmpty(r: TextRunOverride): Boolean =
    r.colorHex.isNullOrBlank() &&
        r.sizeScale == null &&
        r.bold == null &&
        r.italic == null &&
        r.underline == null &&
        r.strikethrough == null &&
        r.fontFamily.isNullOrBlank() &&
        r.weight == null &&
        r.tracking == null &&
        r.kerning == null &&
        r.baselineShift == null &&
        r.horizontalScale == null &&
        r.verticalScale == null &&
        r.caps.isNullOrBlank() &&
        r.baseline.isNullOrBlank()

private fun hasSameStyle(a: TextRunOverride, b: TextRunOverride): Boolean =
    a.colorHex == b.colorHex &&
        a.sizeScale == b.sizeScale &&
        a.bold == b.bold &&
        a.italic == b.italic &&
        a.underline == b.underline &&
        a.strikethrough == b.strikethrough &&
        a.fontFamily == b.fontFamily &&
        a.weight == b.weight &&
        a.tracking == b.tracking &&
        a.kerning == b.kerning &&
        a.baselineShift == b.baselineShift &&
        a.horizontalScale == b.horizontalScale &&
        a.verticalScale == b.verticalScale &&
        a.caps == b.caps &&
        a.baseline == b.baseline

private fun effectiveRunAt(runs: List<TextRunOverride>, start: Int, end: Int): TextRunOverride {
    val covering = runs.lastOrNull { start >= it.start && start < it.end }
    return covering?.copy(start = start, end = end) ?: TextRunOverride(start = start, end = end)
}

private fun copyStyleFieldsOnto(target: TextRunOverride, source: TextRunOverride): TextRunOverride =
    target.copy(
        colorHex = source.colorHex,
        sizeScale = source.sizeScale,
        bold = source.bold,
        italic = source.italic,
        underline = source.underline,
        strikethrough = source.strikethrough,
        fontFamily = source.fontFamily,
        weight = source.weight,
        tracking = source.tracking,
        kerning = source.kerning,
        baselineShift = source.baselineShift,
        horizontalScale = source.horizontalScale,
        verticalScale = source.verticalScale,
        caps = source.caps,
        baseline = source.baseline
    )

internal fun mergeTextRunInterval(
    existing: List<TextRunOverride>,
    start: Int,
    end: Int,
    transform: (TextRunOverride) -> TextRunOverride
): List<TextRunOverride> {
    if (end <= start) return existing
    val cuts = TreeSet<Int>()
    cuts.add(start)
    cuts.add(end)
    existing.forEach { r ->
        if (r.end > r.start) {
            cuts.add(r.start)
            cuts.add(r.end)
        }
    }
    val points = cuts.toIntArray()
    val raw = ArrayList<TextRunOverride>(points.size)
    for (i in 0 until points.size - 1) {
        val segStart = points[i]
        val segEnd = points[i + 1]
        if (segEnd <= segStart) continue
        val base = effectiveRunAt(existing, segStart, segEnd)
        val inside = segStart >= start && segEnd <= end
        val resolved = if (inside) {
            transform(base).copy(start = segStart, end = segEnd)
        } else {
            base
        }
        if (!isRunStyleEmpty(resolved)) {
            raw.add(resolved)
        }
    }
    if (raw.isEmpty()) return emptyList()
    val merged = ArrayList<TextRunOverride>(raw.size)
    for (run in raw) {
        val prev = merged.lastOrNull()
        if (prev != null && prev.end == run.start && hasSameStyle(prev, run)) {
            merged[merged.lastIndex] = prev.copy(end = run.end)
        } else {
            merged.add(run)
        }
    }
    return merged
}

private fun buildLivePreviewAnnotatedString(
    text: String,
    cpToUtf16: IntArray,
    runs: List<TextRunOverride>,
    defaultColorHex: String,
    selStart: Int,
    selEnd: Int
): AnnotatedString {
    val charCount = (cpToUtf16.size - 1).coerceAtLeast(0)
    val baseColor = parseSafeColorHex(defaultColorHex, Color.White)
    val hasSel = selEnd > selStart
    return buildAnnotatedString {
        for (cpIdx in 0 until charCount) {
            val rawChar = text.substring(cpToUtf16[cpIdx], cpToUtf16[cpIdx + 1])
            val run = runs.lastOrNull { cpIdx >= it.start && cpIdx < it.end }
            val wantsCaps = run?.caps == "allCaps" || run?.caps == "smallCaps"
            val displayChar = when (rawChar) {
                "\n" -> "↵"
                "\t" -> " "
                else -> if (wantsCaps && rawChar.length == 1) {
                    val up = rawChar.uppercase()
                    if (up.length == rawChar.length) up else rawChar
                } else {
                    rawChar
                }
            }
            val fgColor = run?.colorHex?.takeIf { it.isNotBlank() }
                ?.let { parseSafeColorHex(it, baseColor) } ?: baseColor
            val decos = ArrayList<TextDecoration>(2)
            if (run?.underline == true) decos.add(TextDecoration.Underline)
            if (run?.strikethrough == true) decos.add(TextDecoration.LineThrough)
            val decoration = when (decos.size) {
                0 -> null
                1 -> decos[0]
                else -> TextDecoration.combine(decos)
            }
            val selectedBg = if (hasSel && cpIdx in selStart until selEnd) {
                StudioV2Colors.Amber.copy(alpha = 0.24f)
            } else {
                Color.Unspecified
            }
            val spanStart = length
            append(displayChar)
            addStyle(
                SpanStyle(
                    color = fgColor,
                    fontWeight = if (run?.bold == true) FontWeight.Bold else FontWeight.Medium,
                    fontStyle = if (run?.italic == true) FontStyle.Italic else FontStyle.Normal,
                    textDecoration = decoration,
                    background = selectedBg
                ),
                spanStart,
                length
            )
        }
    }
}

private fun computeGlyphBoundaryX(
    layout: TextLayoutResult?,
    cpToUtf16: IntArray,
    fallbackStepPx: Float
): FloatArray {
    val charCount = (cpToUtf16.size - 1).coerceAtLeast(0)
    val boundaries = FloatArray(charCount + 1)
    if (charCount == 0) return boundaries
    val textLen = layout?.layoutInput?.text?.length ?: 0
    if (layout == null || textLen <= 0) {
        for (i in 0..charCount) boundaries[i] = i * fallbackStepPx
        return boundaries
    }
    for (i in 0 until charCount) {
        val utf16 = cpToUtf16[i].coerceIn(0, textLen - 1)
        boundaries[i] = layout.getBoundingBox(utf16).left
    }
    val lastUtf16 = cpToUtf16[charCount - 1].coerceIn(0, textLen - 1)
    boundaries[charCount] = layout.getBoundingBox(lastUtf16).right
    return boundaries
}

private fun nearestBoundaryIndex(boundaries: FloatArray, xPx: Float, minIdx: Int, maxIdx: Int): Int {
    val lo = minIdx.coerceIn(0, (boundaries.size - 1).coerceAtLeast(0))
    val hi = maxIdx.coerceIn(lo, (boundaries.size - 1).coerceAtLeast(0))
    var bestIdx = lo
    var bestDist = Float.MAX_VALUE
    for (i in lo..hi) {
        val d = abs(boundaries[i] - xPx)
        if (d < bestDist) {
            bestDist = d
            bestIdx = i
        }
    }
    return bestIdx
}

@Composable
internal fun TextCharRangeEditor(
    s: StudioSessionState,
    studioFonts: List<EditorViewModel.StudioFontOption>,
    wordSpans: List<Triple<String, Int, Int>>
) {
    if (s.textDraft.isBlank()) return

    val cpToUtf16 = remember(s.textDraft) { buildCodePointToUtf16Table(s.textDraft) }
    val charCount = (cpToUtf16.size - 1).coerceAtLeast(0)
    if (charCount == 0) return

    var rangeMode by remember(charCount >= 80) {
        mutableIntStateOf(if (charCount >= 80) 1 else 0)
    }
    var showFineTypo by remember { mutableStateOf(false) }
    var copiedBrushStyle by remember { mutableStateOf<TextRunOverride?>(null) }

    val selStart = s.textSelectionStart.coerceIn(0, charCount)
    val selEnd = s.textSelectionEnd.coerceIn(0, charCount)
    val hasSelection = selEnd > selStart
    val activeRun = remember(s.textStyleRuns, selStart, selEnd) {
        effectiveRunAt(s.textStyleRuns, selStart, selEnd)
    }
    val applyToSelection: ((TextRunOverride) -> TextRunOverride) -> Unit = { transform ->
        s.textStyleRuns = mergeTextRunInterval(s.textStyleRuns, selStart, selEnd, transform)
    }

    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(5.dp)
    ) {
        CharRangeModeBar(
            s = s,
            charCount = charCount,
            rangeMode = rangeMode,
            hasSelection = hasSelection,
            selStart = selStart,
            selEnd = selEnd,
            copiedBrushStyle = copiedBrushStyle,
            onRangeModeChange = { rangeMode = it },
            onToggleBrush = {
                copiedBrushStyle = if (copiedBrushStyle != null) {
                    null
                } else if (hasSelection) {
                    effectiveRunAt(s.textStyleRuns, selStart, selEnd)
                } else {
                    null
                }
            }
        )

        if (rangeMode == 0) {
            BoxlessLiveTextRangePicker(
                s = s,
                cpToUtf16 = cpToUtf16,
                selStart = selStart,
                selEnd = selEnd,
                copiedBrushStyle = copiedBrushStyle
            )
        } else {
            CharRangeWordPicker(
                s = s,
                wordSpans = wordSpans,
                selStart = selStart,
                selEnd = selEnd,
                copiedBrushStyle = copiedBrushStyle
            )
        }

        if (hasSelection) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(Color(0xFF141821))
                    .padding(horizontal = 8.dp, vertical = 6.dp),
                verticalArrangement = Arrangement.spacedBy(5.dp)
            ) {
                CharRangeStyleControls(
                    s = s,
                    cpToUtf16 = cpToUtf16,
                    selStart = selStart,
                    selEnd = selEnd,
                    activeRun = activeRun,
                    studioFonts = studioFonts,
                    onTransformRun = applyToSelection
                )
                CharRangeFineTypographySection(
                    activeRun = activeRun,
                    expanded = showFineTypo,
                    onToggleExpanded = { showFineTypo = !showFineTypo },
                    onTransformRun = applyToSelection
                )
            }
        }
    }
}

@Composable
private fun CharRangeModeBar(
    s: StudioSessionState,
    charCount: Int,
    rangeMode: Int,
    hasSelection: Boolean,
    selStart: Int,
    selEnd: Int,
    copiedBrushStyle: TextRunOverride?,
    onRangeModeChange: (Int) -> Unit,
    onToggleBrush: () -> Unit
) {
    val brushActive = copiedBrushStyle != null
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        FadedHorizontalRow(spacedBy = 5.dp) {
            TypographyTouchPill(
                selected = rangeMode == 0,
                onClick = { onRangeModeChange(0) },
                label = { Text("Harf", fontSize = 10.5.sp, fontWeight = if (rangeMode == 0) FontWeight.Bold else FontWeight.Medium) }
            )
            TypographyTouchPill(
                selected = rangeMode == 1,
                onClick = { onRangeModeChange(1) },
                label = { Text("Kelime", fontSize = 10.5.sp, fontWeight = if (rangeMode == 1) FontWeight.Bold else FontWeight.Medium) }
            )
            if (brushActive || hasSelection) {
                TypographyTouchPill(
                    selected = brushActive,
                    onClick = onToggleBrush,
                    label = {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Icon(
                                imageVector = Icons.Default.Brush,
                                contentDescription = "Stil Eşitle",
                                modifier = Modifier.size(13.dp)
                            )
                            Text(
                                text = if (brushActive) "Fırça Açık · Kapat" else "Stil Eşitle",
                                fontSize = 10.sp,
                                fontWeight = if (brushActive) FontWeight.Bold else FontWeight.Medium
                            )
                        }
                    }
                )
            }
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
        if (brushActive) {
            Text(
                text = "Stil fırçası aktif: Eşitlemek istediğin harfe veya kelimeye dokun",
                color = StudioV2Colors.Amber,
                fontSize = 10.sp,
                fontWeight = FontWeight.Medium,
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(7.dp))
                    .background(StudioV2Colors.AmberSoft)
                    .padding(horizontal = 8.dp, vertical = 4.dp)
            )
        }
    }
}

@Composable
private fun BoxlessLiveTextRangePicker(
    s: StudioSessionState,
    cpToUtf16: IntArray,
    selStart: Int,
    selEnd: Int,
    copiedBrushStyle: TextRunOverride?
) {
    val charCount = (cpToUtf16.size - 1).coerceAtLeast(0)
    val hasSelection = selEnd > selStart
    val brushActive = copiedBrushStyle != null
    val haptic = LocalHapticFeedback.current
    val density = LocalDensity.current
    val handleSizeDp = 44.dp
    val halfHandlePx = with(density) { (handleSizeDp / 2).toPx() }
    val fallbackStepPx = with(density) { 11.dp.toPx() }
    var textLayout by remember(s.textDraft) { mutableStateOf<TextLayoutResult?>(null) }

    val annotated = remember(s.textDraft, cpToUtf16, s.textStyleRuns, s.textColorHex, selStart, selEnd) {
        buildLivePreviewAnnotatedString(s.textDraft, cpToUtf16, s.textStyleRuns, s.textColorHex, selStart, selEnd)
    }
    val boundaryX = remember(textLayout, cpToUtf16, fallbackStepPx) {
        computeGlyphBoundaryX(textLayout, cpToUtf16, fallbackStepPx)
    }
    val latestBrush by rememberUpdatedState(copiedBrushStyle)
    val latestLayout by rememberUpdatedState(textLayout)
    val scrollModifier = if (charCount > 28) Modifier.horizontalScroll(rememberScrollState()) else Modifier

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(Color(0xFF11151E))
            .border(1.dp, if (brushActive) StudioV2Colors.Amber else Color(0x28FFFFFF), RoundedCornerShape(12.dp))
            .padding(horizontal = 10.dp, vertical = 6.dp),
        contentAlignment = if (charCount > 28) Alignment.CenterStart else Alignment.Center
    ) {
        Column(modifier = scrollModifier) {
            Box(
                modifier = Modifier
                    .padding(horizontal = handleSizeDp / 2)
                    .heightIn(min = 44.dp)
                    .pointerInput(s.textDraft, charCount) {
                        detectTapGestures { offset ->
                            val layout = latestLayout ?: return@detectTapGestures
                            val utf16 = layout.getOffsetForPosition(offset)
                            val cpIdx = utf16OffsetToCodePoint(cpToUtf16, utf16).coerceIn(0, (charCount - 1).coerceAtLeast(0))
                            val brush = latestBrush
                            if (brush != null) {
                                s.textStyleRuns = mergeTextRunInterval(s.textStyleRuns, cpIdx, cpIdx + 1) {
                                    copyStyleFieldsOnto(it, brush)
                                }
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            }
                            s.textSelectionStart = cpIdx
                            s.textSelectionEnd = cpIdx + 1
                        }
                    },
                contentAlignment = Alignment.CenterStart
            ) {
                Text(
                    text = annotated,
                    fontSize = 18.sp,
                    maxLines = 1,
                    softWrap = false,
                    onTextLayout = { textLayout = it }
                )
            }

            BoxlessLiveTextRangeRail(
                s = s,
                charCount = charCount,
                hasSelection = hasSelection,
                selStart = selStart,
                selEnd = selEnd,
                boundaryX = boundaryX,
                fallbackStepPx = fallbackStepPx,
                halfHandlePx = halfHandlePx
            )
        }
    }
}

@Composable
private fun BoxlessLiveTextRangeRail(
    s: StudioSessionState,
    charCount: Int,
    hasSelection: Boolean,
    selStart: Int,
    selEnd: Int,
    boundaryX: FloatArray,
    fallbackStepPx: Float,
    halfHandlePx: Float
) {
    val haptic = LocalHapticFeedback.current
    val density = LocalDensity.current
    val handleSizeDp = 44.dp
    val latestBoundaryX by rememberUpdatedState(boundaryX)
    val latestSelStart by rememberUpdatedState(selStart)
    val latestSelEnd by rememberUpdatedState(selEnd)
    val totalWidthPx = (boundaryX.lastOrNull() ?: (charCount * fallbackStepPx)).coerceAtLeast(fallbackStepPx)
    val totalWidthDp = with(density) { totalWidthPx.toDp() }
    Box(
        modifier = Modifier
            .width(totalWidthDp + handleSizeDp)
            .height(44.dp),
        contentAlignment = Alignment.CenterStart
    ) {
        if (!hasSelection) {
            Text(
                text = "Düzenlemek için bir harfe dokun",
                color = StudioV2Colors.TextMuted,
                fontSize = 10.5.sp,
                modifier = Modifier.align(Alignment.Center)
            )
        } else {
            val startX = boundaryX[selStart.coerceIn(0, charCount)]
            val endX = boundaryX[selEnd.coerceIn(0, charCount)]
            Box(
                modifier = Modifier
                    .padding(horizontal = handleSizeDp / 2)
                    .width(totalWidthDp)
                    .height(4.dp)
                    .clip(RoundedCornerShape(2.dp))
                    .background(Color(0x28FFFFFF))
            )
            Box(
                modifier = Modifier
                    .offset { IntOffset((halfHandlePx + startX).roundToInt(), 0) }
                    .width(with(density) { (endX - startX).coerceAtLeast(4f).toDp() })
                    .height(4.dp)
                    .clip(RoundedCornerShape(2.dp))
                    .background(StudioV2Colors.Amber)
            )
            RangeBoundaryHandle(
                glyphLabel = "◀",
                centerX = halfHandlePx + startX,
                halfHandlePx = halfHandlePx,
                currentBoundaryX = { latestBoundaryX[latestSelStart.coerceIn(0, charCount)] },
                onDragBy = { startDragX, deltaX ->
                    val nextX = startDragX + deltaX
                    val nextIdx = nearestBoundaryIndex(latestBoundaryX, nextX, 0, latestSelEnd - 1)
                    if (nextIdx != latestSelStart) {
                        s.textSelectionStart = nextIdx
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    }
                    nextX
                }
            )
            RangeBoundaryHandle(
                glyphLabel = "▶",
                centerX = halfHandlePx + endX,
                halfHandlePx = halfHandlePx,
                currentBoundaryX = { latestBoundaryX[latestSelEnd.coerceIn(0, charCount)] },
                onDragBy = { startDragX, deltaX ->
                    val nextX = startDragX + deltaX
                    val nextIdx = nearestBoundaryIndex(latestBoundaryX, nextX, latestSelStart + 1, charCount)
                    if (nextIdx != latestSelEnd) {
                        s.textSelectionEnd = nextIdx
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    }
                    nextX
                }
            )
        }
    }
}

@Composable
private fun RangeBoundaryHandle(
    glyphLabel: String,
    centerX: Float,
    halfHandlePx: Float,
    currentBoundaryX: () -> Float,
    onDragBy: (Float, Float) -> Float
) {
    val latestCurrentX by rememberUpdatedState(currentBoundaryX)
    val latestOnDrag by rememberUpdatedState(onDragBy)
    Box(
        modifier = Modifier
            .offset { IntOffset((centerX - halfHandlePx).roundToInt(), 0) }
            .size(44.dp)
            .pointerInput(glyphLabel) {
                var dragX = 0f
                detectHorizontalDragGestures(
                    onDragStart = { dragX = latestCurrentX() },
                    onHorizontalDrag = { change, dragAmount ->
                        change.consume()
                        dragX = latestOnDrag(dragX, dragAmount)
                    }
                )
            },
        contentAlignment = Alignment.Center
    ) {
        Box(
            modifier = Modifier
                .size(20.dp)
                .clip(CircleShape)
                .background(StudioV2Colors.Amber)
                .border(1.5.dp, Color(0xFF11151E), CircleShape),
            contentAlignment = Alignment.Center
        ) {
            Text(text = glyphLabel, color = Color(0xFF11151E), fontSize = 9.sp, fontWeight = FontWeight.ExtraBold)
        }
    }
}

@Composable
private fun CharRangeWordPicker(
    s: StudioSessionState,
    wordSpans: List<Triple<String, Int, Int>>,
    selStart: Int,
    selEnd: Int,
    copiedBrushStyle: TextRunOverride?
) {
    val haptic = LocalHapticFeedback.current
    FadedHorizontalRow(spacedBy = 5.dp) {
        wordSpans.forEach { (word, cpS, cpE) ->
            val isSelWord = selStart == cpS && selEnd == cpE
            val hasRun = s.textStyleRuns.any { it.start < cpE && it.end > cpS }
            TypographyTouchPill(
                selected = isSelWord || hasRun,
                onClick = {
                    if (copiedBrushStyle != null) {
                        s.textStyleRuns = mergeTextRunInterval(s.textStyleRuns, cpS, cpE) {
                            copyStyleFieldsOnto(it, copiedBrushStyle)
                        }
                        s.textSelectionStart = cpS
                        s.textSelectionEnd = cpE
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    } else if (isSelWord) {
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

@Composable
private fun CharRangeStyleControls(
    s: StudioSessionState,
    cpToUtf16: IntArray,
    selStart: Int,
    selEnd: Int,
    activeRun: TextRunOverride,
    studioFonts: List<EditorViewModel.StudioFontOption>,
    onTransformRun: ((TextRunOverride) -> TextRunOverride) -> Unit
) {
    val currentRunColorHex = activeRun.colorHex?.takeIf { it.isNotBlank() } ?: s.textColorHex
    val selCount = (selEnd - selStart).coerceAtLeast(0)
    val previewSnippet = remember(s.textDraft, cpToUtf16, selStart, selEnd) {
        val raw = sliceCodePoints(s.textDraft, cpToUtf16, selStart, selEnd).replace("\n", "↵")
        if (selCount > 8) {
            val head = sliceCodePoints(s.textDraft, cpToUtf16, selStart, selStart + 8).replace("\n", "↵")
            "\"$head…\" ($selCount)"
        } else {
            "\"$raw\""
        }
    }

    FadedHorizontalRow(spacedBy = 4.dp) {
        Text(
            text = previewSnippet,
            color = StudioV2Colors.Amber,
            fontSize = 10.5.sp,
            fontWeight = FontWeight.SemiBold
        )
        RainbowColorWheelTrigger(
            currentHex = currentRunColorHex,
            sizeDp = 28.dp,
            onPickHex = { hex -> onTransformRun { it.copy(colorHex = hex) } }
        )
        CHAR_RANGE_QUICK_COLORS.forEach { hex ->
            val isCol = activeRun.colorHex.equals(hex, ignoreCase = true)
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(CircleShape)
                    .clickable { onTransformRun { it.copy(colorHex = hex) } },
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

    CharRangeFormatPillsRow(activeRun = activeRun, onTransformRun = onTransformRun)

    val runScalePct = ((activeRun.sizeScale ?: 1f) * 100f).coerceIn(40f, 300f)
    CompactSliderRow(
        label = "Aralık Boyutu",
        valueText = "%${runScalePct.roundToInt()}",
        value = runScalePct,
        range = 40f..300f,
        defaultValue = 100f,
        onChange = { pct -> onTransformRun { it.copy(sizeScale = pct / 100f) } }
    )

    if (studioFonts.isNotEmpty()) {
        FadedHorizontalRow(spacedBy = 4.dp) {
            Text("Font:", color = StudioV2Colors.TextMuted, fontSize = 10.sp)
            TypographyTouchPill(
                selected = activeRun.fontFamily.isNullOrBlank(),
                onClick = { onTransformRun { it.copy(fontFamily = null) } },
                label = { Text("Ana Font", fontSize = 10.sp) }
            )
            studioFonts.take(24).forEach { fontOpt ->
                val isSelFont = activeRun.fontFamily.equals(fontOpt.family, ignoreCase = true)
                TypographyTouchPill(
                    selected = isSelFont,
                    onClick = { onTransformRun { it.copy(fontFamily = fontOpt.family) } },
                    label = { Text(fontOpt.displayName, fontSize = 10.sp) }
                )
            }
        }
    }
}

@Composable
private fun CharRangeFormatPillsRow(
    activeRun: TextRunOverride,
    onTransformRun: ((TextRunOverride) -> TextRunOverride) -> Unit
) {
    FadedHorizontalRow(spacedBy = 4.dp) {
        TypographyTouchPill(
            selected = activeRun.bold == true,
            onClick = { val next = if (activeRun.bold == true) null else true; onTransformRun { it.copy(bold = next) } },
            label = { Text("B", fontWeight = FontWeight.ExtraBold, fontSize = 11.sp) }
        )
        TypographyTouchPill(
            selected = activeRun.italic == true,
            onClick = { val next = if (activeRun.italic == true) null else true; onTransformRun { it.copy(italic = next) } },
            label = { Text("I", fontStyle = FontStyle.Italic, fontSize = 11.sp) }
        )
        TypographyTouchPill(
            selected = activeRun.underline == true,
            onClick = { val next = if (activeRun.underline == true) null else true; onTransformRun { it.copy(underline = next) } },
            label = { Text("U", fontSize = 11.sp, textDecoration = TextDecoration.Underline) }
        )
        TypographyTouchPill(
            selected = activeRun.strikethrough == true,
            onClick = { val next = if (activeRun.strikethrough == true) null else true; onTransformRun { it.copy(strikethrough = next) } },
            label = { Text("S", fontSize = 11.sp, textDecoration = TextDecoration.LineThrough) }
        )
        TypographyTouchPill(
            selected = activeRun.baseline == "superscript",
            onClick = { val next = if (activeRun.baseline == "superscript") null else "superscript"; onTransformRun { it.copy(baseline = next) } },
            label = { Text("x²", fontSize = 11.sp) }
        )
        TypographyTouchPill(
            selected = activeRun.baseline == "subscript",
            onClick = { val next = if (activeRun.baseline == "subscript") null else "subscript"; onTransformRun { it.copy(baseline = next) } },
            label = { Text("x₂", fontSize = 11.sp) }
        )
        TypographyTouchPill(
            selected = activeRun.caps == "allCaps",
            onClick = { val next = if (activeRun.caps == "allCaps") null else "allCaps"; onTransformRun { it.copy(caps = next) } },
            label = { Text("AA", fontSize = 10.5.sp, fontWeight = FontWeight.Bold) }
        )
        TypographyTouchPill(
            selected = activeRun.caps == "smallCaps",
            onClick = { val next = if (activeRun.caps == "smallCaps") null else "smallCaps"; onTransformRun { it.copy(caps = next) } },
            label = { Text("Aa", fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold) }
        )
    }
}

@Composable
private fun CharRangeFineTypographySection(
    activeRun: TextRunOverride,
    expanded: Boolean,
    onToggleExpanded: () -> Unit,
    onTransformRun: ((TextRunOverride) -> TextRunOverride) -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 44.dp)
            .clip(RoundedCornerShape(8.dp))
            .background(Color(0x14FFFFFF))
            .clickable(onClick = onToggleExpanded)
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
            imageVector = if (expanded) Icons.Default.KeyboardArrowUp else Icons.Default.KeyboardArrowDown,
            contentDescription = if (expanded) "Gizle" else "Göster",
            tint = StudioV2Colors.TextMuted,
            modifier = Modifier.size(16.dp)
        )
    }

    if (expanded) {
        Spacer(Modifier.height(2.dp))
        val trk = (activeRun.tracking ?: 0f).coerceIn(-100f, 300f)
        CompactSliderRow(
            label = "Harf Aralığı",
            valueText = "${trk.roundToInt()}",
            value = trk,
            range = -100f..300f,
            defaultValue = 0f,
            onChange = { v -> onTransformRun { it.copy(tracking = v) } }
        )
        val krn = (activeRun.kerning ?: 0f).coerceIn(-200f, 200f)
        CompactSliderRow(
            label = "Çift Kerning",
            valueText = "${krn.roundToInt()}",
            value = krn,
            range = -200f..200f,
            defaultValue = 0f,
            onChange = { v -> onTransformRun { it.copy(kerning = v) } }
        )
        val bsh = (activeRun.baselineShift ?: 0f).coerceIn(-40f, 40f)
        CompactSliderRow(
            label = "Taban Kaydırma",
            valueText = "${bsh.roundToInt()}pt",
            value = bsh,
            range = -40f..40f,
            defaultValue = 0f,
            onChange = { v -> onTransformRun { it.copy(baselineShift = v) } }
        )
        val hsc = (activeRun.horizontalScale ?: 100f).coerceIn(50f, 200f)
        CompactSliderRow(
            label = "Yatay Ölçek",
            valueText = "%${hsc.roundToInt()}",
            value = hsc,
            range = 50f..200f,
            defaultValue = 100f,
            onChange = { v -> onTransformRun { it.copy(horizontalScale = v) } }
        )
        val vsc = (activeRun.verticalScale ?: 100f).coerceIn(50f, 200f)
        CompactSliderRow(
            label = "Dikey Ölçek",
            valueText = "%${vsc.roundToInt()}",
            value = vsc,
            range = 50f..200f,
            defaultValue = 100f,
            onChange = { v -> onTransformRun { it.copy(verticalScale = v) } }
        )
    }
}
