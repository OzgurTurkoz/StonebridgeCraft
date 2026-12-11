package com.kastamonushop.app

import android.graphics.Color as AndroidColor
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import kotlin.math.PI
import kotlin.math.ln
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin

// ==================== PROCREATE-STYLE LEFT EDGE VERTICAL SIDEBAR ====================

@Composable
internal fun LeftBrushSidebar(
    vm: EditorViewModel,
    state: EditorUiState,
    bucketTolerance: Float,
    onBucketTolerance: (Float) -> Unit,
    onBrushSizePreview: () -> Unit,
    modifier: Modifier = Modifier
) {
    val tool = state.activeTool
    val showSize = tool != ActiveTool.NONE &&
        tool != ActiveTool.EYEDROPPER &&
        tool != ActiveTool.BUCKET &&
        tool != ActiveTool.PATCH &&
        tool != ActiveTool.RED_EYE &&
        tool != ActiveTool.MAGIC_ERASER &&
        tool != ActiveTool.SELECT_RECT &&
        tool != ActiveTool.SELECT_WAND &&
        tool != ActiveTool.SELECT_LASSO &&
        tool != ActiveTool.SELECT_MAGNETIC_LASSO &&
        tool != ActiveTool.SELECT_OBJECT

    val (secondaryLabel, secondaryNorm, secondaryReadout) = when (tool) {
        ActiveTool.BRUSH, ActiveTool.ERASER, ActiveTool.PAINT_ERASER, ActiveTool.CLONE_STAMP, ActiveTool.PENCIL, ActiveTool.ADJUST_BRUSH, ActiveTool.HISTORY_BRUSH, ActiveTool.ART_HISTORY_BRUSH, ActiveTool.HEALING_BRUSH ->
            Triple("Opaklık", ((state.brushOpacity - 0.05f) / 0.95f).coerceIn(0f, 1f), "%${(state.brushOpacity * 100f).roundToInt()}")
        ActiveTool.MIXER_BRUSH ->
            Triple("Islaklık", (state.mixerWet / 100f).coerceIn(0f, 1f), "%${state.mixerWet.roundToInt()}")
        ActiveTool.COLOR_REPLACE ->
            Triple("Tolerans", ((state.colorReplaceTolerance - 1f) / 99f).coerceIn(0f, 1f), "%${state.colorReplaceTolerance.roundToInt()}")
        ActiveTool.BUCKET ->
            Triple("Tolerans", (bucketTolerance / 200f).coerceIn(0f, 1f), "${bucketTolerance.roundToInt()}")
        ActiveTool.SELECT_WAND ->
            Triple("Tolerans", (state.wandTolerance / 120f).coerceIn(0f, 1f), "${state.wandTolerance.roundToInt()}")
        ActiveTool.RED_EYE ->
            Triple("Karartma", ((state.redEyeDarken - 10f) / 90f).coerceIn(0f, 1f), "%${state.redEyeDarken.roundToInt()}")
        ActiveTool.SMUDGE, ActiveTool.DODGE, ActiveTool.BURN,
        ActiveTool.SPONGE_SAT, ActiveTool.SPONGE_DESAT,
        ActiveTool.BLUR_BRUSH, ActiveTool.SHARPEN_BRUSH ->
            Triple("Güç", ((state.retouchStrength - 10f) / 90f).coerceIn(0f, 1f), "%${state.retouchStrength.roundToInt()}")
        else -> Triple("", 0f, "")
    }
    val showSecondary = secondaryLabel.isNotEmpty()
    if (!showSize && !showSecondary) return

    var activeDragBadge by remember { mutableStateOf<String?>(null) }

    // Logarithmic mapping for brush size: 1..250px feels silky at both small & large sizes
    val minLog = remember { ln(1f) }
    val maxLog = remember { ln(250f) }
    val sizeNorm = ((ln(state.brushSize.coerceIn(1f, 250f)) - minLog) / (maxLog - minLog)).coerceIn(0f, 1f)

    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        Surface(
            shape = RoundedCornerShape(18.dp),
            color = Color(0xCC17181E),
            tonalElevation = 6.dp,
            modifier = Modifier
                .width(34.dp)
                .border(1.dp, Color(0x44FFFFFF), RoundedCornerShape(18.dp))
        ) {
            Column(
                modifier = Modifier.padding(vertical = 10.dp, horizontal = 5.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                if (showSize) {
                    Text(
                        text = "${state.brushSize.roundToInt()}",
                        color = Color(0xFFDCE4F5),
                        fontSize = 9.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1
                    )
                    VerticalEdgeSlider(
                        fraction = sizeNorm,
                        accentColor = StudioV2Colors.Amber,
                        modifier = Modifier
                            .width(24.dp)
                            .height(104.dp),
                        onChange = { f ->
                            val px = kotlin.math.exp(minLog + f * (maxLog - minLog)).coerceIn(1f, 250f)
                            vm.updateBrush(size = px)
                            onBrushSizePreview()
                            activeDragBadge = "Boyut: ${px.roundToInt()}px"
                        },
                        onDragEnd = { activeDragBadge = null }
                    )
                }

                if (showSize && showSecondary) {
                    HorizontalDivider(
                        color = Color(0x33FFFFFF),
                        modifier = Modifier.width(18.dp)
                    )
                }

                if (showSecondary) {
                    VerticalEdgeSlider(
                        fraction = secondaryNorm,
                        accentColor = Color(0xFF8B7BFF),
                        modifier = Modifier
                            .width(24.dp)
                            .height(92.dp),
                        onChange = { f ->
                            when (tool) {
                                ActiveTool.BRUSH, ActiveTool.ERASER, ActiveTool.PAINT_ERASER, ActiveTool.CLONE_STAMP, ActiveTool.PENCIL, ActiveTool.ADJUST_BRUSH, ActiveTool.HISTORY_BRUSH, ActiveTool.ART_HISTORY_BRUSH, ActiveTool.HEALING_BRUSH -> {
                                    val op = (0.05f + f * 0.95f).coerceIn(0.05f, 1f)
                                    vm.updateBrush(opacity = op)
                                    activeDragBadge = "Opaklık: %${(op * 100f).roundToInt()}"
                                }
                                ActiveTool.MIXER_BRUSH -> {
                                    val wet = (f * 100f).coerceIn(0f, 100f)
                                    vm.updateMixerParams(wet = wet)
                                    activeDragBadge = "Islaklık: %${wet.roundToInt()}"
                                }
                                ActiveTool.COLOR_REPLACE -> {
                                    val tol = (1f + f * 99f).coerceIn(1f, 100f)
                                    vm.updateColorReplaceParams(tolerance = tol)
                                    activeDragBadge = "Tolerans: %${tol.roundToInt()}"
                                }
                                ActiveTool.BUCKET -> {
                                    val tol = (f * 200f).coerceIn(0f, 200f)
                                    onBucketTolerance(tol)
                                    activeDragBadge = "Tolerans: ${tol.roundToInt()}"
                                }
                                ActiveTool.SELECT_WAND -> {
                                    val tol = (f * 120f).coerceIn(1f, 120f)
                                    vm.updateWandTolerance(tol)
                                    activeDragBadge = "Tolerans: ${tol.roundToInt()}"
                                }
                                ActiveTool.RED_EYE -> {
                                    val dk = (10f + f * 90f).coerceIn(10f, 100f)
                                    vm.updateRedEyeParams(darken = dk)
                                    activeDragBadge = "Karartma: %${dk.roundToInt()}"
                                }
                                else -> {
                                    val str = (10f + f * 90f).coerceIn(10f, 100f)
                                    vm.updateRetouchStrength(str)
                                    activeDragBadge = "Güç: %${str.roundToInt()}"
                                }
                            }
                        },
                        onDragEnd = { activeDragBadge = null }
                    )
                    Text(
                        text = secondaryReadout,
                        color = Color(0xFFC5CBE0),
                        fontSize = 8.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1
                    )
                }
            }
        }

        activeDragBadge?.let { badge ->
            Surface(
                shape = RoundedCornerShape(12.dp),
                color = Color(0xEE14161D),
                tonalElevation = 6.dp
            ) {
                Text(
                    text = badge,
                    color = Color.White,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp)
                )
            }
        }
    }
}

@Composable
private fun VerticalEdgeSlider(
    fraction: Float,
    accentColor: Color,
    modifier: Modifier = Modifier,
    onChange: (Float) -> Unit,
    onDragEnd: () -> Unit
) {
    val latestOnChange by rememberUpdatedState(onChange)
    val latestOnEnd by rememberUpdatedState(onDragEnd)
    Canvas(
        modifier = modifier
            .pointerInput(Unit) {
                detectTapGestures { pos ->
                    val h = size.height.toFloat().coerceAtLeast(1f)
                    latestOnChange((1f - pos.y / h).coerceIn(0f, 1f))
                    latestOnEnd()
                }
            }
            .pointerInput(Unit) {
                detectDragGestures(
                    onDragStart = { pos ->
                        val h = size.height.toFloat().coerceAtLeast(1f)
                        latestOnChange((1f - pos.y / h).coerceIn(0f, 1f))
                    },
                    onDrag = { change, _ ->
                        change.consume()
                        val h = size.height.toFloat().coerceAtLeast(1f)
                        latestOnChange((1f - change.position.y / h).coerceIn(0f, 1f))
                    },
                    onDragEnd = { latestOnEnd() },
                    onDragCancel = { latestOnEnd() }
                )
            }
    ) {
        val trackW = 6.dp.toPx()
        val trackX = (size.width - trackW) * 0.5f
        val r = CornerRadius(trackW * 0.5f, trackW * 0.5f)
        // Background track
        drawRoundRect(
            color = Color(0xFF343846),
            topLeft = Offset(trackX, 0f),
            size = Size(trackW, size.height),
            cornerRadius = r
        )
        // Active fill from bottom
        val fillH = (fraction.coerceIn(0f, 1f) * size.height)
        drawRoundRect(
            color = accentColor,
            topLeft = Offset(trackX, size.height - fillH),
            size = Size(trackW, fillH),
            cornerRadius = r
        )
        // Thumb knob
        val thumbMinY = 7.dp.toPx()
        val thumbY = (size.height - fillH).coerceIn(thumbMinY, (size.height - thumbMinY).coerceAtLeast(thumbMinY))
        drawCircle(
            color = Color.White,
            radius = 7.dp.toPx(),
            center = Offset(size.width * 0.5f, thumbY)
        )
        drawCircle(
            color = accentColor,
            radius = 4.dp.toPx(),
            center = Offset(size.width * 0.5f, thumbY)
        )
    }
}

// ==================== SLIM 1-ROW CANVAS-FIRST DRAW & RETOUCH BARS ====================

@Composable
internal fun SlimToolChip(
    icon: ImageVector,
    label: String,
    selected: Boolean,
    onClick: () -> Unit
) {
    val haptic = androidx.compose.ui.platform.LocalHapticFeedback.current
    Surface(
        shape = RoundedCornerShape(13.dp),
        color = if (selected) StudioV2Colors.AmberSoft else Color(0x16FFFFFF),
        border = androidx.compose.foundation.BorderStroke(
            width = 1.dp,
            color = if (selected) StudioV2Colors.AmberBorder else Color(0x1EFFFFFF)
        ),
        modifier = Modifier
            .height(38.dp)
            .clickable {
                haptic.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                onClick()
            }
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 11.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Icon(
                imageVector = icon,
                contentDescription = label,
                tint = if (selected) StudioV2Colors.Amber else StudioV2Colors.TextMuted,
                modifier = Modifier.size(16.dp)
            )
            Text(
                text = label,
                color = if (selected) StudioV2Colors.Amber else StudioV2Colors.TextPrimary,
                fontSize = 11.5.sp,
                fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                maxLines = 1
            )
        }
    }
}

// ==================== FLOATING BRUSH / TOOL SETTINGS POPOVER (AUTO-CLOSES ON DRAW) ====================

@Composable
private fun VisualBrushStrokeItem(
    name: String,
    hardness: Float,
    isSampled: Boolean,
    selected: Boolean,
    onClick: () -> Unit
) {
    Surface(
        shape = RoundedCornerShape(10.dp),
        color = if (selected) Color(0xFF2B436E) else Color(0xFF232632),
        modifier = Modifier
            .fillMaxWidth()
            .height(44.dp)
            .border(
                width = if (selected) 1.5.dp else 1.dp,
                color = if (selected) Color(0xFF6BB5FF) else Color(0xFF323646),
                shape = RoundedCornerShape(10.dp)
            )
            .clickable { onClick() }
    ) {
        Row(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            // Live stylized stroke-wave preview (Photoshop/PhotoCraft style)
            Canvas(
                modifier = Modifier
                    .width(96.dp)
                    .height(26.dp)
            ) {
                val path = Path()
                val steps = 28
                for (i in 0..steps) {
                    val t = i.toFloat() / steps
                    val x = 6f + t * (size.width - 12f)
                    val y = size.height * 0.5f + sin(t * 2.0 * PI).toFloat() * (size.height * 0.28f)
                    if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
                }
                if (isSampled) {
                    // Textured / sampled brush wave
                    drawPath(
                        path = path,
                        color = Color(0x66DDE6FF),
                        style = Stroke(width = 10.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round)
                    )
                    for (i in 0..14) {
                        val t = i / 14f
                        val x = 6f + t * (size.width - 12f)
                        val y = size.height * 0.5f + sin(t * 2.0 * PI).toFloat() * (size.height * 0.28f)
                        drawCircle(Color.White, radius = (2.5f + (i % 3) * 1.2f).dp.toPx(), center = Offset(x, y))
                    }
                } else {
                    val softHalo = (1f - hardness.coerceIn(0f, 1f))
                    if (softHalo > 0.1f) {
                        drawPath(
                            path = path,
                            color = Color.White.copy(alpha = 0.22f * softHalo),
                            style = Stroke(width = (10f + softHalo * 6f).dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round)
                        )
                        drawPath(
                            path = path,
                            color = Color.White.copy(alpha = 0.45f),
                            style = Stroke(width = (7f + softHalo * 2f).dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round)
                        )
                    }
                    drawPath(
                        path = path,
                        color = Color.White,
                        style = Stroke(width = (5f + hardness * 3f).dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round)
                    )
                }
            }

            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = name,
                    color = Color.White,
                    fontSize = 11.sp,
                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Text(
                    text = if (isSampled) "Örnekli Uç (.abr)" else "Sertlik %${(hardness * 100f).roundToInt()}",
                    color = Color(0xFF9EA5BA),
                    fontSize = 9.sp,
                    maxLines = 1
                )
            }
        }
    }
}
