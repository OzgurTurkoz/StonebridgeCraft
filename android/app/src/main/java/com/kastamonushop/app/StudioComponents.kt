package com.kastamonushop.app

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.BitmapFactory
import android.graphics.Color as AndroidColor
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Redo
import androidx.compose.material.icons.automirrored.filled.RotateLeft
import androidx.compose.material.icons.automirrored.filled.RotateRight
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.Spring
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.viewmodel.compose.viewModel
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import com.kastamonushop.app.data.SavedPhotoItem
import com.kastamonushop.app.ui.canvas.RulerLinePreview
import com.kastamonushop.app.ui.canvas.VulkanCanvasView
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.kastamonushop_ffi.PuppetPinPoint
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.roundToInt

internal enum class BottomPanel {
    DOCK,
    DRAW_MENU,
    RETOUCH_MENU,
    SELECT_MENU,
    TEXT_EDIT,
    LIGHT_LIVE,
    COLOR_LIVE,
    LEVELS_LIVE,
    COLOR_BAL_LIVE,
    CURVES_LIVE,
    CROP_MENU,
    CROP_RATIO_EDIT,
    PERSPECTIVE_CROP_EDIT,
    BLUR_EDIT,
    SHARPEN_EDIT,
    MIRROR_EDIT,
    LAYER_TRANSFORM,
    LAYER_FX_EDIT,
    LAYER_MASK_EDIT,
    BLEND_IF_EDIT,
    LENS_CORRECTION_EDIT,
    LUT_IMPORT_EDIT,
    CAMERA_LIGHT_LIVE,
    GRADIENT_EDIT,
    SHAPE_EDIT,
    LIQUIFY_EDIT,
    AUTO_ENHANCE_MENU,
    CINEMA_LOOK_EDIT,
    MOTION_BLUR_EDIT,
    RADIAL_BLUR_EDIT,
    HSL_MIXER_LIVE,
    POSTER_THRESH_LIVE,
    FILTER_GALLERY_EDIT,
    LIGHT_DISTORT_EDIT,
    PUPPET_WARP_EDIT,
    IMAGE_RESIZE_EDIT,
    CONTENT_AWARE_FILL_EDIT,
    CONTENT_AWARE_MOVE_EDIT,
    CONTENT_AWARE_SCALE_EDIT,
    SELECT_COLOR_RANGE_EDIT,
    SELECT_SKY_EDIT,
    SELECT_FOCUS_AREA_EDIT,
    SELECT_MODIFY_EDIT,
    BW_PRO_EDIT,
    PHOTO_FILTER_EDIT,
    SELECTIVE_COLOR_EDIT,
    CHANNEL_MIXER_EDIT,
    GRADIENT_MAP_EDIT,
    WARP_PRO_EDIT,
    REFINE_EDGE_EDIT,
    TRANSFORM_SELECTION_EDIT,
    LAYER_MATTING_EDIT,
    CANVAS_SIZE_EDIT,
    STROKE_PRO_EDIT,
    FADE_PRO_EDIT,
    FILTER_STUDIO_PRO_EDIT,
    SHAPE_BOOLEAN_EDIT,
    ADJ_LAYER_PRO_EDIT,
    FRAME_PRO_EDIT,
    VECTOR_MASK_PRO_EDIT,
    RENDER_STUDIO_PRO_EDIT,
    PALETTE_STUDIO_PRO_EDIT,
    BRUSH_DYNAMICS_PRO_EDIT,
    PEN_PATH_PRO_EDIT,
    ACTIONS_GRID_PRO_EDIT,
    REMOVE_BG_PRO_EDIT,
    AI_BG_REMOVE_EDIT,
    VANISHING_POINT_EDIT,
    PHOTOMERGE_PRO_EDIT,
    HDR_PRO_EDIT,
    CROP_STRAIGHTEN_PRO_EDIT,
    SYMMETRY_PRO_EDIT,
    MESH_WARP_PRO_EDIT,
    FREE_DISTORT_PRO_EDIT,
    COLOR_TO_ALPHA_PRO_EDIT,
    CAST_SHADOW_WRAP_PRO_EDIT,
    TILT_IRIS_PRO_EDIT,
    LOCAL_LIGHT_MASK_PRO_EDIT,
    FREQ_SEP_PRO_EDIT,
    PATTERN_FILL_PRO_EDIT,
    TIMELINE_ANIM_PRO_EDIT,
    ARTBOARD_SLICE_PRO_EDIT,
    OPENTYPE_PRO_EDIT,
    VECTOR_NODE_PRO_EDIT,
    LOGO_GEOMETRY_PRO_EDIT,
    ACTIONS_RECORDER_PRO_EDIT,
    FACE_PORTRAIT_PRO_EDIT,
    COLOR_SAMPLERS_PRO_EDIT,
    NOTES_VARS_CHANNELS_PRO_EDIT,
    SHADOWS_HIGHLIGHTS_EDIT,
    REPLACE_COLOR_EDIT,
    MATCH_COLOR_EDIT,
    SMART_BLUR_EDIT,
    MORPH_MIN_MAX_EDIT,
    CUSTOM_KERNEL_EDIT,
    DISPLACE_EDIT,
    ADAPTIVE_WIDE_ANGLE_EDIT,
    MEZZOTINT_VIDEO_EDIT,
    QUICK_EFFECTS_EDIT,
    FILTER_GALLERY_PRO_EDIT,
    AUTO_ALIGN_BLEND_EDIT,
    PERSPECTIVE_WARP_EDIT,
    VECTOR_SHAPE_PATH_PRO_EDIT,
}

internal data class BlendModeOption(
    val engineName: String,
    val labelTr: String,
    val hintTr: String
)

internal data class CropRatioPreset(
    val label: String,
    val ratio: Float?
)

internal data class MirrorModeOption(
    val id: String,
    val gpuId: Int,
    val label: String,
    val isVerticalAxis: Boolean
)

internal val MIRROR_MODES = listOf(
    MirrorModeOption("enine_auto", 1, "Enine (Sol→Sağ)", true),
    MirrorModeOption("enine_flip", 2, "Enine (Sağ→Sol)", true),
    MirrorModeOption("boyuna_auto", 3, "Boyuna (Üst→Alt)", false),
    MirrorModeOption("boyuna_flip", 4, "Boyuna (Alt→Üst)", false)
)

internal val CROP_PRESETS = listOf(
    CropRatioPreset("1:1", 1f),
    CropRatioPreset("4:5", 4f / 5f),
    CropRatioPreset("3:4", 3f / 4f),
    CropRatioPreset("16:9", 16f / 9f),
    CropRatioPreset("9:16", 9f / 16f),
    CropRatioPreset("Orijinal", null)
)

internal val BEGINNER_BLEND_MODES = listOf(
    BlendModeOption("Normal", "Normal", "Standart görünüm, üstteki alttakini örter"),
    BlendModeOption("Multiply", "Çoğalt (Multiply)", "Koyu tonları korur, gölge için ideal"),
    BlendModeOption("Screen", "Ekran (Screen)", "Parlak tonları korur, ışık ve parlama için ideal"),
    BlendModeOption("Overlay", "Kaplama (Overlay)", "Kontrastı artırır, renkleri canlandırır"),
    BlendModeOption("SoftLight", "Yumuşak Işık", "Fotoğrafa doğal ve yumuşak renk tonu verir")
)

internal fun hexToHsv(hex: String): FloatArray {
    val hsv = FloatArray(3)
    val c = runCatching { AndroidColor.parseColor(hex) }.getOrDefault(AndroidColor.RED)
    AndroidColor.colorToHSV(c, hsv)
    return hsv
}

internal fun computeCropRect(docW: Int, docH: Int, ratio: Float?, scale: Float): IntArray {
    val w = docW.coerceAtLeast(1).toFloat()
    val h = docH.coerceAtLeast(1).toFloat()
    val targetRatio = ratio ?: (w / h)
    var cw = w
    var ch = cw / targetRatio
    if (ch > h) {
        ch = h
        cw = ch * targetRatio
    }
    cw *= scale.coerceIn(0.35f, 1f)
    ch *= scale.coerceIn(0.35f, 1f)
    val x = ((w - cw) * 0.5f).roundToInt().coerceAtLeast(0)
    val y = ((h - ch) * 0.5f).roundToInt().coerceAtLeast(0)
    val rw = cw.roundToInt().coerceIn(1, docW - x)
    val rh = ch.roundToInt().coerceIn(1, docH - y)
    return intArrayOf(x, y, rw, rh)
}

@Composable
internal fun TopBarButton(
    icon: ImageVector,
    label: String,
    selected: Boolean = false,
    enabled: Boolean = true,
    compact: Boolean = false,
    onClick: () -> Unit
) {
    val bg = if (selected) StudioV2Colors.AmberSoft else Color.Transparent
    val tint = when {
        !enabled -> Color(0xFF5D6170)
        selected -> StudioV2Colors.Amber
        else -> StudioV2Colors.TextPrimary
    }
    if (compact) {
        Row(
            modifier = Modifier
                .heightIn(min = 44.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(bg)
                .clickable(enabled = enabled, onClick = onClick)
                .padding(horizontal = 10.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp)
        ) {
            Icon(icon, contentDescription = label, tint = tint, modifier = Modifier.size(16.dp))
            Text(text = label, color = tint, fontSize = 10.5.sp, fontWeight = FontWeight.Medium, maxLines = 1)
        }
    } else {
        Column(
            modifier = Modifier
                .clip(RoundedCornerShape(10.dp))
                .background(bg)
                .clickable(enabled = enabled, onClick = onClick)
                .padding(horizontal = 4.dp, vertical = 5.dp),
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            Icon(icon, contentDescription = label, tint = tint, modifier = Modifier.size(18.dp))
            Spacer(modifier = Modifier.height(2.dp))
            Text(text = label, color = tint, fontSize = 9.sp, fontWeight = FontWeight.Medium, maxLines = 1)
        }
    }
}

@Composable
internal fun CircularDockButton(
    icon: ImageVector,
    label: String,
    selected: Boolean = false,
    accentDot: Color? = null,
    onClick: () -> Unit
) {
    val circleBg = if (selected) MaterialTheme.colorScheme.primary else StudioDesignTokens.Surface2
    val iconTint = if (selected) Color(0xFF0E1117) else Color.White
    val textTint = if (selected) MaterialTheme.colorScheme.primary else StudioDesignTokens.TextSecondary

    Column(
        modifier = Modifier
            .width(68.dp)
            .clickable(onClick = onClick)
            .padding(vertical = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Box(
            modifier = Modifier
                .size(46.dp)
                .clip(CircleShape)
                .background(circleBg)
                .border(
                    width = if (selected) 2.dp else 1.dp,
                    color = if (selected) Color.White else StudioDesignTokens.HairlineBorder,
                    shape = CircleShape
                ),
            contentAlignment = Alignment.Center
        ) {
            Icon(icon, contentDescription = label, tint = iconTint, modifier = Modifier.size(21.dp))
            if (accentDot != null) {
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(4.dp)
                        .size(11.dp)
                        .clip(CircleShape)
                        .background(accentDot)
                        .border(1.5.dp, Color.White, CircleShape)
                )
            }
        }
        Spacer(modifier = Modifier.height(4.dp))
        Text(text = label, color = textTint, fontSize = 10.sp, fontWeight = FontWeight.Medium, maxLines = 1, textAlign = TextAlign.Center, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
internal fun ProPill(
    selected: Boolean,
    onClick: () -> Unit,
    label: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    minHeight: Dp = 32.dp
) {
    Surface(
        shape = RoundedCornerShape(11.dp),
        color = if (selected) StudioV2Colors.AmberSoft else Color(0x16FFFFFF),
        border = androidx.compose.foundation.BorderStroke(
            width = 1.dp,
            color = if (selected) StudioV2Colors.AmberBorder else Color(0x1CFFFFFF)
        ),
        modifier = modifier
            .then(if (minHeight > 32.dp) Modifier.heightIn(min = minHeight) else Modifier.height(32.dp))
            .clickable(onClick = onClick)
    ) {
        Box(
            modifier = Modifier.padding(horizontal = 11.dp),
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
internal fun ProSleekTrackSlider(
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    defaultValue: Float = range.start,
    onChange: (Float) -> Unit,
    modifier: Modifier = Modifier
) {
    val span = (range.endInclusive - range.start).coerceAtLeast(1e-5f)
    val fraction = ((value - range.start) / span).coerceIn(0f, 1f)
    val anchorFrac = if (range.start < 0f && range.endInclusive > 0f) {
        ((0f - range.start) / span).coerceIn(0f, 1f)
    } else {
        0f
    }
    val haptic = androidx.compose.ui.platform.LocalHapticFeedback.current
    var wasAtDefault by remember { mutableStateOf(kotlin.math.abs(value - defaultValue) < span * 0.015f) }
    val latestOnChange by rememberUpdatedState(onChange)
    androidx.compose.foundation.Canvas(
        modifier = modifier
            .height(28.dp)
            .pointerInput(range) {
                fun emitX(x: Float) {
                    val pad = 9.dp.toPx()
                    val usable = (size.width - pad * 2f).coerceAtLeast(1f)
                    val f = ((x - pad) / usable).coerceIn(0f, 1f)
                    val next = range.start + f * span
                    val nearDefault = kotlin.math.abs(next - defaultValue) < span * 0.015f
                    if (nearDefault && !wasAtDefault) {
                        haptic.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                    }
                    wasAtDefault = nearDefault
                    latestOnChange(next)
                }
                detectTapGestures { pos -> emitX(pos.x) }
            }
            .pointerInput(range) {
                fun emitX(x: Float) {
                    val pad = 9.dp.toPx()
                    val usable = (size.width - pad * 2f).coerceAtLeast(1f)
                    val f = ((x - pad) / usable).coerceIn(0f, 1f)
                    val next = range.start + f * span
                    val nearDefault = kotlin.math.abs(next - defaultValue) < span * 0.015f
                    if (nearDefault && !wasAtDefault) {
                        haptic.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                    }
                    wasAtDefault = nearDefault
                    latestOnChange(next)
                }
                detectDragGestures(
                    onDragStart = { pos -> emitX(pos.x) },
                    onDrag = { change, _ ->
                        change.consume()
                        emitX(change.position.x)
                    }
                )
            }
    ) {
        val pad = 9.dp.toPx()
        val usable = (size.width - pad * 2f).coerceAtLeast(1f)
        val cy = size.height * 0.5f
        val tickCount = 24
        val x0 = pad + minOf(anchorFrac, fraction) * usable
        val x1 = pad + maxOf(anchorFrac, fraction) * usable

        // Studio v2.0 Fluted DSLR Ruler Ticks
        for (i in 0..tickCount) {
            val tf = i.toFloat() / tickCount.toFloat()
            val tx = pad + tf * usable
            val isMajor = i % 6 == 0
            val inActive = tx >= x0 - 1f && tx <= x1 + 1f
            val halfH = if (isMajor) 6.5.dp.toPx() else 3.5.dp.toPx()
            drawLine(
                color = when {
                    inActive -> StudioDesignTokens.Accent
                    isMajor -> Color(0x66FFFFFF)
                    else -> Color(0x2EFFFFFF)
                },
                start = Offset(tx, cy - halfH),
                end = Offset(tx, cy + halfH),
                strokeWidth = if (isMajor) 1.5.dp.toPx() else 1.dp.toPx()
            )
        }

        // Center zero detent tick for bipolar ranges (-100..100, -3..3)
        if (range.start < 0f && range.endInclusive > 0f) {
            val zx = pad + anchorFrac * usable
            drawLine(
                color = StudioDesignTokens.Accent,
                start = Offset(zx, cy - 8.5.dp.toPx()),
                end = Offset(zx, cy + 8.5.dp.toPx()),
                strokeWidth = 2.dp.toPx()
            )
        }

        // Active amber range bar
        val trackH = 2.5.dp.toPx()
        val r = CornerRadius(trackH * 0.5f, trackH * 0.5f)
        if (x1 - x0 > 0.5f) {
            drawRoundRect(
                color = StudioDesignTokens.Accent,
                topLeft = Offset(x0, cy - trackH * 0.5f),
                size = Size(x1 - x0, trackH),
                cornerRadius = r
            )
        }

        // Tactile DSLR needle thumb
        val thumbX = pad + fraction * usable
        drawCircle(
            color = StudioDesignTokens.Accent.copy(alpha = 0.27f),
            radius = 9.5.dp.toPx(),
            center = Offset(thumbX, cy)
        )
        drawCircle(
            color = Color.White,
            radius = 6.dp.toPx(),
            center = Offset(thumbX, cy)
        )
        drawCircle(
            color = StudioDesignTokens.Accent,
            radius = 2.6.dp.toPx(),
            center = Offset(thumbX, cy)
        )
    }
}

@Composable
internal fun CompactSliderRow(
    label: String,
    valueText: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    defaultValue: Float,
    forceResetEnabled: Boolean = false,
    onReset: (() -> Unit)? = null,
    onChange: (Float) -> Unit
) {
    val isModified = forceResetEnabled || abs(value - defaultValue) > ((range.endInclusive - range.start) * 0.004f)
    var showExactInput by remember { mutableStateOf(false) }
    var exactDraft by remember { mutableStateOf("") }

    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            text = label,
            color = StudioDesignTokens.TextSecondary,
            fontSize = 11.sp,
            lineHeight = 13.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.width(68.dp)
        )
        ProSleekTrackSlider(
            value = value,
            range = range,
            defaultValue = defaultValue,
            onChange = onChange,
            modifier = Modifier.weight(1f)
        )
        // Tap value to type exact numeric value via keyboard (NN/G precision rule)
        Box(
            modifier = Modifier
                .width(48.dp)
                .clip(RoundedCornerShape(StudioDesignTokens.RadiusSm))
                .clickable {
                    exactDraft = if (range.endInclusive - range.start <= 10f) {
                        String.format(java.util.Locale.US, "%.2f", value)
                    } else {
                        value.roundToInt().toString()
                    }
                    showExactInput = true
                }
                .padding(horizontal = 4.dp, vertical = 6.dp),
            contentAlignment = Alignment.CenterEnd
        ) {
            Text(
                text = valueText,
                color = if (isModified) StudioDesignTokens.Accent else StudioDesignTokens.TextPrimary,
                style = MaterialTheme.typography.labelSmall,
                fontWeight = FontWeight.SemiBold,
                textAlign = TextAlign.End,
                maxLines = 1
            )
        }
        Box(
            modifier = Modifier
                .size(34.dp)
                .clip(CircleShape)
                .background(if (isModified) StudioDesignTokens.AccentSoft else Color.Transparent)
                .clickable(enabled = isModified) { if (onReset != null) onReset() else onChange(defaultValue) },
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = StudioToolIcons.ResetThin,
                contentDescription = "Sıfırla",
                tint = if (isModified) StudioDesignTokens.Accent else StudioDesignTokens.TextMuted.copy(alpha = 0.45f),
                modifier = Modifier.size(16.dp)
            )
        }
    }

    if (showExactInput) {
        AlertDialog(
            onDismissRequest = { showExactInput = false },
            containerColor = StudioDesignTokens.Surface1,
            title = {
                Text(
                    text = "$label · Kesin Değer",
                    color = StudioDesignTokens.TextPrimary,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold
                )
            },
            text = {
                Column(modifier = Modifier.imePadding(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(
                        text = "Aralık: ${range.start.roundToInt()} – ${range.endInclusive.roundToInt()}",
                        color = StudioDesignTokens.TextMuted,
                        fontSize = 11.sp
                    )
                    OutlinedTextField(
                        value = exactDraft,
                        onValueChange = { s -> exactDraft = s.filter { it.isDigit() || it == '.' || it == '-' || it == ',' }.take(10) },
                        singleLine = true,
                        keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(
                            keyboardType = androidx.compose.ui.text.input.KeyboardType.Decimal
                        ),
                        modifier = Modifier.fillMaxWidth()
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = {
                    val parsed = exactDraft.replace(',', '.').toFloatOrNull()
                    if (parsed != null) {
                        onChange(parsed.coerceIn(range.start, range.endInclusive))
                    }
                    showExactInput = false
                }) {
                    Text("Uygula", color = StudioDesignTokens.Accent, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { showExactInput = false }) {
                    Text("İptal", color = StudioDesignTokens.TextMuted)
                }
            }
        )
    }
}


@Composable
internal fun BrushSizeSliderRow(
    label: String,
    sizePx: Float,
    minPx: Float = 1f,
    maxPx: Float = 250f,
    defaultPx: Float = 28f,
    onChange: (Float) -> Unit
) {
    // Quadratic precision curve: gives 1..16px fine-detail brushes ~25% of slider travel while still reaching 250px
    val span = (maxPx - minPx).coerceAtLeast(1f)
    val clamped = sizePx.coerceIn(minPx, maxPx)
    val norm = kotlin.math.sqrt(((clamped - minPx) / span).coerceIn(0f, 1f))
    val defaultNorm = kotlin.math.sqrt(((defaultPx.coerceIn(minPx, maxPx) - minPx) / span).coerceIn(0f, 1f))
    CompactSliderRow(
        label = label,
        valueText = "${clamped.roundToInt()}px",
        value = norm,
        range = 0f..1f,
        defaultValue = defaultNorm,
        onChange = { t ->
            val mapped = (minPx + span * t * t).roundToInt().toFloat().coerceIn(minPx, maxPx)
            onChange(mapped)
        }
    )
}

@Composable
internal fun BottomEditorHeader(
    title: String,
    subtitle: String,
    applyLabel: String? = null,
    onClose: () -> Unit,
    onApply: (() -> Unit)? = null,
    secondaryActionLabel: String? = null,
    secondaryActionIcon: androidx.compose.ui.graphics.vector.ImageVector? = null,
    onSecondaryAction: (() -> Unit)? = null
) {
    Column(modifier = Modifier.fillMaxWidth()) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f).padding(end = 8.dp)) {
            IconButton(onClick = onClose, modifier = Modifier.size(44.dp)) {
                Icon(StudioToolIcons.ArrowBackThin, contentDescription = "Geri", tint = Color.White, modifier = Modifier.size(18.dp))
            }
            Column(modifier = Modifier.padding(start = 4.dp)) {
                Text(title, color = Color.White, fontWeight = FontWeight.SemiBold, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(subtitle, color = Color(0xFF9EA4B8), fontSize = 10.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            if (secondaryActionLabel != null && onSecondaryAction != null) {
                OutlinedButton(
                    onClick = onSecondaryAction,
                    shape = RoundedCornerShape(20.dp),
                    border = androidx.compose.foundation.BorderStroke(1.dp, StudioV2Colors.Amber.copy(alpha = 0.85f)),
                    colors = ButtonDefaults.outlinedButtonColors(
                        containerColor = Color(0xFF1A1D26),
                        contentColor = Color.White
                    ),
                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                    modifier = Modifier.height(36.dp)
                ) {
                    if (secondaryActionIcon != null) {
                        Icon(secondaryActionIcon, contentDescription = null, tint = StudioV2Colors.Amber, modifier = Modifier.size(14.dp))
                        Spacer(Modifier.width(4.dp))
                    }
                    Text(secondaryActionLabel, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
                }
            }
            if (applyLabel != null && onApply != null) {
                Button(
                    onClick = onApply,
                    shape = RoundedCornerShape(20.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = StudioV2Colors.Amber,
                        contentColor = Color(0xFF0A0B0E)
                    ),
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 4.dp),
                    modifier = Modifier.height(36.dp)
                ) {
                    Text(applyLabel, fontSize = 12.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                }
            }
        }
    }
    HorizontalDivider(thickness = 0.5.dp, color = StudioDesignTokens.HairlineBorder)
    }
}


@Composable
internal fun FloatingLoupeOverlay(
    fingerScreenPos: Offset,
    loupeBitmap: ImageBitmap,
    isEyedropper: Boolean,
    eyedropperColorHex: String,
    canvasView: com.kastamonushop.app.ui.canvas.VulkanCanvasView? = null,
    loupeDocPos: Offset? = null,
    loupeHalfExtDocPx: Float = 20f,
    trailPointsScreen: List<Offset> = emptyList(),
    activeTool: com.kastamonushop.app.viewmodel.ActiveTool = com.kastamonushop.app.viewmodel.ActiveTool.NONE,
    brushSizeDocPx: Float = 0f,
    topHudOffset: Dp = 70.dp
) {
    val density = androidx.compose.ui.platform.LocalDensity.current
    val config = androidx.compose.ui.platform.LocalConfiguration.current
    val screenW = with(density) { config.screenWidthDp.dp.toPx() }
    val loupeSizeDp = 112.dp
    val loupePx = with(density) { loupeSizeDp.toPx() }
    val topY = with(density) { (topHudOffset + 12.dp).toPx() }
    val marginPx = with(density) { 12.dp.toPx() }
    val dangerPad = with(density) { 36.dp.toPx() }
    val leftX = marginPx
    val rightX = (screenW - loupePx - marginPx).coerceAtLeast(marginPx)

    var loupeOnRight by remember { mutableStateOf(false) }
    SideEffect {
        val inTopBand = fingerScreenPos.y < topY + loupePx + dangerPad
        if (inTopBand && fingerScreenPos.x < leftX + loupePx + dangerPad) {
            loupeOnRight = true
        } else if (inTopBand && fingerScreenPos.x > rightX - dangerPad) {
            loupeOnRight = false
        }
    }
    val animatedX by animateFloatAsState(
        targetValue = if (loupeOnRight) rightX else leftX,
        animationSpec = spring(stiffness = Spring.StiffnessMediumLow, dampingRatio = Spring.DampingRatioNoBouncy),
        label = "loupeCornerX"
    )
    val ringColor = remember(isEyedropper, eyedropperColorHex) {
        if (isEyedropper) {
            runCatching { Color(AndroidColor.parseColor(eyedropperColorHex)) }.getOrDefault(Color.White)
        } else StudioV2Colors.Amber
    }
    val rotDeg = canvasView?.getCurrentRotationDeg()?.toFloat() ?: 0f

    Column(
        modifier = Modifier
            .statusBarsPadding()
            .offset { IntOffset(animatedX.roundToInt(), topY.roundToInt()) },
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Box(
            modifier = Modifier
                .size(loupeSizeDp)
                .clip(CircleShape)
                .background(Color(0xFF1A1B22))
                .border(3.dp, ringColor, CircleShape)
                .border(1.dp, Color.White, CircleShape)
        ) {
            Canvas(modifier = Modifier.fillMaxSize().imePadding()) {
                drawLoupeCanvasContent(loupeBitmap, rotDeg, isEyedropper, canvasView, loupeDocPos, loupeHalfExtDocPx, trailPointsScreen, activeTool, brushSizeDocPx)
            }
        }
        if (isEyedropper) {
            Spacer(modifier = Modifier.height(4.dp))
            Surface(shape = RoundedCornerShape(10.dp), color = Color(0xEE14151B)) {
                Text(
                    text = eyedropperColorHex.uppercase(),
                    color = Color.White,
                    style = MaterialTheme.typography.labelSmall,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.padding(horizontal = 8.dp, vertical = 2.dp)
                )
            }
        }
    }
}

private fun DrawScope.drawLoupeCanvasContent(
    loupeBitmap: ImageBitmap,
    rotDeg: Float,
    isEyedropper: Boolean,
    canvasView: com.kastamonushop.app.ui.canvas.VulkanCanvasView?,
    loupeDocPos: Offset?,
    loupeHalfExtDocPx: Float,
    trailPointsScreen: List<Offset>,
    activeTool: com.kastamonushop.app.viewmodel.ActiveTool,
    brushSizeDocPx: Float
) {
    val cx = size.width * 0.5f
    val cy = size.height * 0.5f
    val overScale = 1.42f
    val drawW = (size.width * overScale).roundToInt()
    val drawH = (size.height * overScale).roundToInt()
    val offX = ((size.width - drawW) * 0.5f).roundToInt()
    val offY = ((size.height - drawH) * 0.5f).roundToInt()
    val scale = if (loupeHalfExtDocPx > 0.5f) (size.width * 0.5f * overScale) / loupeHalfExtDocPx else 1f

    rotate(degrees = rotDeg, pivot = Offset(cx, cy)) {
        drawImage(
            image = loupeBitmap,
            dstOffset = IntOffset(offX, offY),
            dstSize = IntSize(drawW, drawH),
            filterQuality = FilterQuality.None
        )
        if (trailPointsScreen.isNotEmpty() && canvasView != null && loupeDocPos != null && loupeHalfExtDocPx > 0.5f) {
            val trailCol = when (activeTool) {
                com.kastamonushop.app.viewmodel.ActiveTool.SELECT_QUICK -> Color(0x882ED573)
                com.kastamonushop.app.viewmodel.ActiveTool.SELECT_BRUSH_SUB,
                com.kastamonushop.app.viewmodel.ActiveTool.SELECT_AI_ERASER -> Color(0x88FF4D4F)
                com.kastamonushop.app.viewmodel.ActiveTool.SELECT_LASSO -> Color(0xCC00E5FF)
                com.kastamonushop.app.viewmodel.ActiveTool.SELECT_MAGNETIC_LASSO -> Color(0xCCFFD600)
                else -> Color(0x884F9CFF)
            }
            val strokeW = (brushSizeDocPx * scale).coerceIn(2.5f, size.width * 0.65f)
            val path = Path()
            var drawing = false
            var lastPt: Offset? = null
            for (pt in trailPointsScreen) {
                val (dx, dy) = canvasView.screenToDoc(pt.x, pt.y)
                val lx = cx + (dx - loupeDocPos.x) * scale
                val ly = cy + (dy - loupeDocPos.y) * scale
                if (kotlin.math.abs(lx - cx) <= size.width && kotlin.math.abs(ly - cy) <= size.height) {
                    if (!drawing) {
                        path.moveTo(lx, ly)
                        drawing = true
                    } else {
                        path.lineTo(lx, ly)
                    }
                    lastPt = Offset(lx, ly)
                } else {
                    drawing = false
                }
            }
            if (trailPointsScreen.size == 1 && lastPt != null) {
                drawCircle(trailCol, radius = strokeW * 0.5f, center = lastPt)
            } else if (lastPt != null) {
                drawPath(
                    path = path,
                    color = trailCol,
                    style = Stroke(width = strokeW, cap = StrokeCap.Round, join = StrokeJoin.Round)
                )
            }
        }
    }

    if (!isEyedropper && brushSizeDocPx > 0f && loupeHalfExtDocPx > 0.5f) {
        val r = (brushSizeDocPx * 0.5f * scale).coerceIn(3f, size.width * 0.45f)
        drawCircle(color = Color.Black.copy(alpha = 0.60f), radius = r + 1f, center = Offset(cx, cy), style = Stroke(width = 1.6f))
        drawCircle(color = Color.White.copy(alpha = 0.90f), radius = r, center = Offset(cx, cy), style = Stroke(width = 1.2f))
    }
    val arm = 12f
    drawLine(Color.Black.copy(alpha = 0.75f), Offset(cx - arm, cy), Offset(cx + arm, cy), strokeWidth = 3.5f)
    drawLine(Color.Black.copy(alpha = 0.75f), Offset(cx, cy - arm), Offset(cx, cy + arm), strokeWidth = 3.5f)
    drawLine(Color.White, Offset(cx - arm + 1f, cy), Offset(cx + arm - 1f, cy), strokeWidth = 1.6f)
    drawLine(Color.White, Offset(cx, cy - arm + 1f), Offset(cx, cy + arm - 1f), strokeWidth = 1.6f)
}

internal fun parseSafeColorHex(hex: String, fallback: Color = Color.Gray): Color =
    runCatching { Color(android.graphics.Color.parseColor(if (hex.startsWith("#")) hex else "#$hex")) }
        .getOrDefault(fallback)
