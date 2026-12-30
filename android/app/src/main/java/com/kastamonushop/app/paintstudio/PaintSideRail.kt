package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Colorize
import androidx.compose.material.icons.filled.SwapHoriz
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.StudioDesignTokens
import com.kastamonushop.app.StudioSessionState
import com.kastamonushop.app.StudioV2Colors
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.updateBrush
import kotlin.math.abs
import kotlin.math.roundToInt

@Composable
internal fun PaintSideRail(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    modifier: Modifier = Modifier
) {
    val isEyedropper = state.activeTool == ActiveTool.EYEDROPPER
    val sizeNorm = ((state.brushSize - 1f) / 299f).coerceIn(0f, 1f)
    val opacityNorm = state.brushOpacity.coerceIn(0.01f, 1f)

    Surface(
        modifier = modifier.width(46.dp),
        shape = RoundedCornerShape(22.dp),
        color = StudioV2Colors.GlassBar,
        border = BorderStroke(1.dp, StudioV2Colors.GlassBorder),
        tonalElevation = 8.dp
    ) {
        Column(
            modifier = Modifier.padding(vertical = 8.dp, horizontal = 5.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Text(
                text = "${state.brushSize.roundToInt()}",
                style = MaterialTheme.typography.labelSmall,
                color = StudioDesignTokens.Accent,
                fontWeight = FontWeight.Bold,
                fontSize = 10.sp,
                maxLines = 1
            )
            FineScrubVerticalTrack(
                value = sizeNorm,
                accent = StudioDesignTokens.Accent,
                onValueChange = { norm ->
                    val nextSize = (1f + norm * 299f).coerceIn(1f, 300f)
                    vm.updateBrush(size = nextSize)
                    s.brushSizePreviewTick++
                }
            )
            Box(
                modifier = Modifier
                    .size(32.dp)
                    .clip(CircleShape)
                    .background(if (isEyedropper) StudioDesignTokens.AccentSoft else StudioDesignTokens.Surface2)
                    .border(1.dp, if (isEyedropper) StudioDesignTokens.Accent else StudioDesignTokens.HairlineBorder, CircleShape)
                    .clickable {
                        vm.setTool(if (isEyedropper) ActiveTool.BRUSH else ActiveTool.EYEDROPPER)
                    },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    Icons.Default.Colorize,
                    contentDescription = "Damlalık",
                    tint = if (isEyedropper) StudioDesignTokens.Accent else StudioDesignTokens.TextPrimary,
                    modifier = Modifier.size(16.dp)
                )
            }
            FineScrubVerticalTrack(
                value = opacityNorm,
                accent = StudioDesignTokens.TextPrimary,
                onValueChange = { norm ->
                    vm.updateBrush(opacity = norm.coerceIn(0.01f, 1f))
                }
            )
            Text(
                text = "${(opacityNorm * 100f).roundToInt()}%",
                style = MaterialTheme.typography.labelSmall,
                color = StudioDesignTokens.TextSecondary,
                fontWeight = FontWeight.Medium,
                fontSize = 9.5.sp,
                maxLines = 1
            )
            Box(
                modifier = Modifier
                    .size(28.dp)
                    .clip(CircleShape)
                    .clickable { s.paintRailOnRight = !s.paintRailOnRight },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    Icons.Default.SwapHoriz,
                    contentDescription = "Ray Tarafı",
                    tint = StudioDesignTokens.TextMuted,
                    modifier = Modifier.size(15.dp)
                )
            }
        }
    }
}

@Composable
private fun FineScrubVerticalTrack(
    value: Float,
    accent: Color,
    onValueChange: (Float) -> Unit
) {
    val density = LocalDensity.current
    val currentVal by rememberUpdatedState(value)
    val onChange by rememberUpdatedState(onValueChange)
    var fineMultiplier by remember { mutableFloatStateOf(1f) }
    var activeDrag by remember { mutableStateOf(false) }

    val trackHeightDp = 104.dp
    val trackHeightPx = with(density) { trackHeightDp.toPx() }
    val medThresholdPx = with(density) { 48.dp.toPx() }
    val fineThresholdPx = with(density) { 110.dp.toPx() }

    Box(
        modifier = Modifier
            .width(34.dp)
            .height(trackHeightDp)
            .clip(RoundedCornerShape(14.dp))
            .background(StudioDesignTokens.Surface2)
            .pointerInput(Unit) {
                var accumX = 0f
                var workingVal = 0f
                detectDragGestures(
                    onDragStart = {
                        accumX = 0f
                        workingVal = currentVal
                        fineMultiplier = 1f
                        activeDrag = true
                    },
                    onDragEnd = {
                        activeDrag = false
                        fineMultiplier = 1f
                    },
                    onDragCancel = {
                        activeDrag = false
                        fineMultiplier = 1f
                    },
                    onDrag = { change, dragAmount ->
                        change.consume()
                        accumX += dragAmount.x
                        val absDx = abs(accumX)
                        fineMultiplier = when {
                            absDx > fineThresholdPx -> 0.12f
                            absDx > medThresholdPx -> 0.35f
                            else -> 1.0f
                        }
                        val deltaNorm = (-dragAmount.y / trackHeightPx) * fineMultiplier
                        workingVal = (workingVal + deltaNorm).coerceIn(0f, 1f)
                        onChange(workingVal)
                    }
                )
            },
        contentAlignment = Alignment.BottomCenter
    ) {
        val fillFrac = value.coerceIn(0.04f, 1f)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(trackHeightDp * fillFrac)
                .clip(RoundedCornerShape(14.dp))
                .background(
                    if (activeDrag && fineMultiplier < 1f) {
                        StudioDesignTokens.Accent.copy(alpha = 0.85f)
                    } else {
                        accent.copy(alpha = 0.45f)
                    }
                )
        )
    }
}
