package com.kastamonushop.app.paintstudio

import android.graphics.Color as AndroidColor
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.AutoFixHigh
import androidx.compose.material.icons.filled.Backspace
import androidx.compose.material.icons.filled.BlurOn
import androidx.compose.material.icons.filled.Brush
import androidx.compose.material.icons.filled.CleaningServices
import androidx.compose.material.icons.filled.ColorLens
import androidx.compose.material.icons.filled.Colorize
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.Create
import androidx.compose.material.icons.filled.DarkMode
import androidx.compose.material.icons.filled.Details
import androidx.compose.material.icons.filled.FormatColorFill
import androidx.compose.material.icons.filled.Gesture
import androidx.compose.material.icons.filled.GridOn
import androidx.compose.material.icons.filled.Healing
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.InvertColors
import androidx.compose.material.icons.filled.Opacity
import androidx.compose.material.icons.filled.Palette
import androidx.compose.material.icons.filled.Pattern
import androidx.compose.material.icons.filled.RemoveRedEye
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material.icons.filled.WaterDrop
import androidx.compose.material.icons.filled.WbSunny
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import com.kastamonushop.app.StudioToolIcons
import com.kastamonushop.app.viewmodel.ActiveTool

internal data class PaintStudioCallbacks(
    val onOpenColorWheel: () -> Unit,
    val onOpenBrushPro: () -> Unit,
    val onOpenSymmetryPro: () -> Unit,
    val onOpenPenPath: () -> Unit = {},
    val onOpenVectorNodes: () -> Unit = {},
    val onOpenLiquify: () -> Unit = {},
    val onOpenFacePortrait: () -> Unit = {},
    val onOpenContentAwareFill: () -> Unit = {},
    val onOpenContentAwareMove: () -> Unit = {},
    val onOpenPuppetWarp: () -> Unit = {},
    val onOpenGradientEdit: () -> Unit = {},
    val onOpenPatternPro: () -> Unit = {},
    val onClose: () -> Unit
)

internal data class PaintToolItem(
    val tool: ActiveTool,
    val label: String,
    val icon: ImageVector
)

internal val paintDrawTools: List<PaintToolItem> = listOf(
    PaintToolItem(ActiveTool.BRUSH, "Fırça", Icons.Default.Brush),
    PaintToolItem(ActiveTool.PENCIL, "Kalem", Icons.Default.Create),
    PaintToolItem(ActiveTool.ERASER, "Silgi", Icons.Default.CleaningServices),
    PaintToolItem(ActiveTool.PAINT_ERASER, "Boya Silgi", Icons.Default.CleaningServices),
    PaintToolItem(ActiveTool.BG_ERASER, "Arka Silgi", Icons.Default.AutoFixHigh),
    PaintToolItem(ActiveTool.MAGIC_ERASER, "Sihirli Sil", Icons.Default.AutoAwesome),
    PaintToolItem(ActiveTool.BUCKET, "Boya Kovası", Icons.Default.FormatColorFill),
    PaintToolItem(ActiveTool.EYEDROPPER, "Damlalık", Icons.Default.Colorize),
    PaintToolItem(ActiveTool.COLOR_REPLACE, "Renk Değ.", Icons.Default.ColorLens),
    PaintToolItem(ActiveTool.ADJUST_BRUSH, "Ayar Fırça", Icons.Default.Tune),
    PaintToolItem(ActiveTool.HISTORY_BRUSH, "Geçmiş", Icons.Default.History),
    PaintToolItem(ActiveTool.ART_HISTORY_BRUSH, "Sanat Geç.", Icons.Default.Palette),
    PaintToolItem(ActiveTool.PATTERN_STAMP, "Desen Damga", Icons.Default.Pattern),
    PaintToolItem(ActiveTool.SHAPE_DRAW, "Şekiller", StudioToolIcons.ShapeGeoThin),
    PaintToolItem(ActiveTool.SPLINE_CURVE, "Eğri/Spline", StudioToolIcons.SplineCurveThin),
    PaintToolItem(ActiveTool.GRADIENT_DRAW, "Gradyan", StudioToolIcons.GradientBarThin),
    PaintToolItem(ActiveTool.LASSO_FILL, "Kement Dolgu", StudioToolIcons.LassoFillThin)
)

internal val paintRetouchTools: List<PaintToolItem> = listOf(
    PaintToolItem(ActiveTool.SPOT_HEAL, "Nokta Onar", Icons.Default.Healing),
    PaintToolItem(ActiveTool.REMOVE_TOOL, "Kaldır", Icons.Default.Backspace),
    PaintToolItem(ActiveTool.CLONE_STAMP, "Klon", Icons.Default.ContentCopy),
    PaintToolItem(ActiveTool.HEALING_BRUSH, "Onarım", Icons.Default.Healing),
    PaintToolItem(ActiveTool.PATCH, "Yama", Icons.Default.GridOn),
    PaintToolItem(ActiveTool.SMUDGE, "Dağıt", Icons.Default.Gesture),
    PaintToolItem(ActiveTool.BLUR_BRUSH, "Bulanık", Icons.Default.BlurOn),
    PaintToolItem(ActiveTool.SHARPEN_BRUSH, "Keskin", Icons.Default.Details),
    PaintToolItem(ActiveTool.DODGE, "Aydınlat", Icons.Default.WbSunny),
    PaintToolItem(ActiveTool.BURN, "Koyulaştır", Icons.Default.DarkMode),
    PaintToolItem(ActiveTool.SPONGE_SAT, "Sünger +", Icons.Default.InvertColors),
    PaintToolItem(ActiveTool.SPONGE_DESAT, "Sünger -", Icons.Default.Opacity),
    PaintToolItem(ActiveTool.RED_EYE, "Kırmızı Göz", Icons.Default.RemoveRedEye)
)

internal fun paintActiveToolMeta(tool: ActiveTool): Pair<ImageVector, String> {
    if (tool == ActiveTool.MIXER_BRUSH) return Icons.Default.WaterDrop to "Karıştırıcı"
    paintDrawTools.firstOrNull { it.tool == tool }?.let { return it.icon to it.label }
    paintRetouchTools.firstOrNull { it.tool == tool }?.let { return it.icon to it.label }
    return Icons.Default.Brush to "Fırça"
}

internal fun parseHexColorSafe(hex: String, fallback: Color = Color.White): Color {
    return try {
        Color(AndroidColor.parseColor(hex))
    } catch (_: IllegalArgumentException) {
        fallback
    }
}
