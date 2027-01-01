package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.StudioDesignTokens
import kotlin.math.hypot

@Composable
internal fun PaintPressureCurveEditor(
    x1: Float,
    y1: Float,
    x2: Float,
    y2: Float,
    onCurveChange: (Float, Float, Float, Float) -> Unit,
    modifier: Modifier = Modifier
) {
    val curX1 by rememberUpdatedState(x1)
    val curY1 by rememberUpdatedState(y1)
    val curX2 by rememberUpdatedState(x2)
    val curY2 by rememberUpdatedState(y2)
    var activeHandle by remember { mutableIntStateOf(0) }

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(
            text = "Basınç Tepki Eğrisi (Kalem)",
            color = StudioDesignTokens.TextSecondary,
            fontSize = 10.sp,
            fontWeight = FontWeight.Medium
        )
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(140.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(Color(0xFF10131A))
                .border(1.dp, StudioDesignTokens.HairlineBorder, RoundedCornerShape(10.dp))
                .pointerInput(Unit) {
                    detectDragGestures(
                        onDragStart = { pos ->
                            val w = size.width.toFloat().coerceAtLeast(1f)
                            val h = size.height.toFloat().coerceAtLeast(1f)
                            val d1 = hypot((pos.x - curX1 * w).toDouble(), (pos.y - (1f - curY1) * h).toDouble())
                            val d2 = hypot((pos.x - curX2 * w).toDouble(), (pos.y - (1f - curY2) * h).toDouble())
                            activeHandle = if (d1 <= d2) 1 else 2
                        },
                        onDragEnd = { activeHandle = 0 },
                        onDragCancel = { activeHandle = 0 },
                        onDrag = { change, _ ->
                            change.consume()
                            val w = size.width.toFloat().coerceAtLeast(1f)
                            val h = size.height.toFloat().coerceAtLeast(1f)
                            val nx = (change.position.x / w).coerceIn(0.02f, 0.98f)
                            val ny = (1f - change.position.y / h).coerceIn(0f, 1f)
                            if (activeHandle == 1) {
                                onCurveChange(nx, ny, curX2, curY2)
                            } else if (activeHandle == 2) {
                                onCurveChange(curX1, curY1, nx, ny)
                            }
                        }
                    )
                }
        ) {
            val w = size.width
            val h = size.height
            val gridColor = Color.White.copy(alpha = 0.08f)
            for (i in 1..3) {
                val fx = w * (i / 4f)
                val fy = h * (i / 4f)
                drawLine(gridColor, Offset(fx, 0f), Offset(fx, h), strokeWidth = 1f)
                drawLine(gridColor, Offset(0f, fy), Offset(w, fy), strokeWidth = 1f)
            }
            drawLine(Color.White.copy(alpha = 0.18f), Offset(0f, h), Offset(w, 0f), strokeWidth = 1.5f)
            val p1 = Offset(x1 * w, (1f - y1) * h)
            val p2 = Offset(x2 * w, (1f - y2) * h)
            drawLine(Color(0x66F59E0B), Offset(0f, h), p1, strokeWidth = 1.5f)
            drawLine(Color(0x66F59E0B), Offset(w, 0f), p2, strokeWidth = 1.5f)
            val path = Path().apply {
                moveTo(0f, h)
                cubicTo(p1.x, p1.y, p2.x, p2.y, w, 0f)
            }
            drawPath(path, color = StudioDesignTokens.Accent, style = Stroke(width = 3.2f, cap = StrokeCap.Round))
            drawCircle(Color(0xFFF59E0B), radius = 9f, center = p1)
            drawCircle(Color(0xFF10131A), radius = 4f, center = p1)
            drawCircle(Color(0xFFF59E0B), radius = 9f, center = p2)
            drawCircle(Color(0xFF10131A), radius = 4f, center = p2)
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            PressurePresetChip("Doğrusal", Modifier.weight(1f)) { onCurveChange(0.33f, 0.33f, 0.67f, 0.67f) }
            PressurePresetChip("Yumuşak", Modifier.weight(1f)) { onCurveChange(0.20f, 0.65f, 0.55f, 0.92f) }
            PressurePresetChip("Sert", Modifier.weight(1f)) { onCurveChange(0.55f, 0.08f, 0.85f, 0.35f) }
        }
    }
}

@Composable
private fun PressurePresetChip(label: String, modifier: Modifier, onClick: () -> Unit) {
    Text(
        text = label,
        color = StudioDesignTokens.TextPrimary,
        fontSize = 10.sp,
        fontWeight = FontWeight.Medium,
        modifier = modifier
            .clip(RoundedCornerShape(8.dp))
            .background(Color(0xFF1A1E29))
            .border(1.dp, StudioDesignTokens.HairlineBorder, RoundedCornerShape(8.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 5.dp)
    )
}
