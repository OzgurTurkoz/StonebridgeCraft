package com.kastamonushop.app

import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.ui.canvas.VulkanCanvasView
import uniffi.kastamonushop_ffi.LayerBoundsEntry
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

internal data class SmartGuideLine(
    val isVertical: Boolean,
    val docCoord: Float,
    val isCanvasCenter: Boolean
)

internal data class DirectSnapResult(
    val dx: Float,
    val dy: Float,
    val guides: List<SmartGuideLine>,
    val snappedX: Boolean,
    val snappedY: Boolean
)

/**
 * Computes Canva/Figma-style magnetic Smart Guides snapping an active layer's
 * left/center/right and top/center/bottom edges against both the canvas center/edges
 * and all other visible layers' edges/centers.
 */
internal fun computeDirectSmartSnap(
    active: LayerBoundsEntry,
    rawDx: Float,
    rawDy: Float,
    docW: Float,
    docH: Float,
    others: List<LayerBoundsEntry>,
    zoom: Float
): DirectSnapResult {
    val thresh = (9f / zoom.coerceAtLeast(0.15f)).coerceIn(3f, 28f)

    val xTargets = mutableListOf<Pair<Float, Boolean>>()
    xTargets.add(docW * 0.5f to true)
    xTargets.add(0f to false)
    xTargets.add(docW to false)
    for (o in others) {
        if (o.layerId == active.layerId) continue
        val ox0 = o.x0.toFloat()
        val ox1 = o.x1.toFloat()
        if (ox1 - ox0 < 2f) continue
        xTargets.add(ox0 to false)
        xTargets.add((ox0 + ox1) * 0.5f to false)
        xTargets.add(ox1 to false)
    }

    val yTargets = mutableListOf<Pair<Float, Boolean>>()
    yTargets.add(docH * 0.5f to true)
    yTargets.add(0f to false)
    yTargets.add(docH to false)
    for (o in others) {
        if (o.layerId == active.layerId) continue
        val oy0 = o.y0.toFloat()
        val oy1 = o.y1.toFloat()
        if (oy1 - oy0 < 2f) continue
        yTargets.add(oy0 to false)
        yTargets.add((oy0 + oy1) * 0.5f to false)
        yTargets.add(oy1 to false)
    }

    val aLeft = active.x0.toFloat() + rawDx
    val aCenterX = (active.x0 + active.x1) * 0.5f + rawDx
    val aRight = active.x1.toFloat() + rawDx
    val aAnchorsX = floatArrayOf(aCenterX, aLeft, aRight)

    var bestDxDelta = 0f
    var bestXDist = thresh + 1f
    var bestXGuide: SmartGuideLine? = null
    for (ax in aAnchorsX) {
        for ((tx, isCenter) in xTargets) {
            val d = abs(tx - ax)
            if (d <= thresh && d < bestXDist) {
                bestXDist = d
                bestDxDelta = tx - ax
                bestXGuide = SmartGuideLine(isVertical = true, docCoord = tx, isCanvasCenter = isCenter)
            }
        }
    }

    val aTop = active.y0.toFloat() + rawDy
    val aCenterY = (active.y0 + active.y1) * 0.5f + rawDy
    val aBottom = active.y1.toFloat() + rawDy
    val aAnchorsY = floatArrayOf(aCenterY, aTop, aBottom)

    var bestDyDelta = 0f
    var bestYDist = thresh + 1f
    var bestYGuide: SmartGuideLine? = null
    for (ay in aAnchorsY) {
        for ((ty, isCenter) in yTargets) {
            val d = abs(ty - ay)
            if (d <= thresh && d < bestYDist) {
                bestYDist = d
                bestDyDelta = ty - ay
                bestYGuide = SmartGuideLine(isVertical = false, docCoord = ty, isCanvasCenter = isCenter)
            }
        }
    }

    val guides = buildList {
        bestXGuide?.let { add(it) }
        bestYGuide?.let { add(it) }
    }
    return DirectSnapResult(
        dx = rawDx + bestDxDelta,
        dy = rawDy + bestDyDelta,
        guides = guides,
        snappedX = bestXGuide != null,
        snappedY = bestYGuide != null
    )
}

@Composable
internal fun DirectManipulationOverlay(
    canvasView: VulkanCanvasView?,
    cameraRev: Int,
    activeBounds: LayerBoundsEntry?,
    docWidth: Int,
    docHeight: Int,
    isDragging: Boolean,
    dragDx: Float,
    dragDy: Float,
    dragPreviewBitmap: ImageBitmap?,
    smartGuides: List<SmartGuideLine>,
    showFloatingBar: Boolean,
    isTextLayer: Boolean,
    isLocked: Boolean,
    canDelete: Boolean,
    onEdit: () -> Unit,
    onDuplicate: () -> Unit,
    onToggleLock: () -> Unit,
    onBringForward: () -> Unit,
    onDelete: () -> Unit,
    modifier: Modifier = Modifier
) {
    if (canvasView == null || activeBounds == null) return
    @Suppress("UNUSED_VARIABLE")
    val rev = cameraRev

    val bx0 = activeBounds.x0.toFloat() + if (isDragging) dragDx else 0f
    val by0 = activeBounds.y0.toFloat() + if (isDragging) dragDy else 0f
    val bx1 = activeBounds.x1.toFloat() + if (isDragging) dragDx else 0f
    val by1 = activeBounds.y1.toFloat() + if (isDragging) dragDy else 0f

    if (bx1 - bx0 < 2f || by1 - by0 < 2f) return

    val (s0x, s0y) = canvasView.docToScreen(bx0, by0)
    val (s1x, s1y) = canvasView.docToScreen(bx1, by0)
    val (s2x, s2y) = canvasView.docToScreen(bx1, by1)
    val (s3x, s3y) = canvasView.docToScreen(bx0, by1)

    val minX = min(min(s0x, s1x), min(s2x, s3x))
    val maxX = max(max(s0x, s1x), max(s2x, s3x))
    val minY = min(min(s0y, s1y), min(s2y, s3y))
    val maxY = max(max(s0y, s1y), max(s2y, s3y))

    val density = LocalDensity.current

    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
        val viewW = with(density) { maxWidth.toPx() }
        val viewH = with(density) { maxHeight.toPx() }

        // 1. Live dragged layer bitmap preview (60 FPS smooth direct move, rotation-aware)
        if (isDragging && dragPreviewBitmap != null) {
            val screenW = hypot((s1x - s0x).toDouble(), (s1y - s0y).toDouble()).toFloat().coerceAtLeast(4f)
            val screenH = hypot((s3x - s0x).toDouble(), (s3y - s0y).toDouble()).toFloat().coerceAtLeast(4f)
            val (scx, scy) = canvasView.docToScreen((bx0 + bx1) * 0.5f, (by0 + by1) * 0.5f)
            val rotDeg = Math.toDegrees(canvasView.getRotationRad().toDouble()).toFloat()
            Image(
                bitmap = dragPreviewBitmap,
                contentDescription = null,
                contentScale = ContentScale.FillBounds,
                modifier = Modifier
                    .offset {
                        IntOffset(
                            (scx - screenW * 0.5f).roundToInt(),
                            (scy - screenH * 0.5f).roundToInt()
                        )
                    }
                    .size(
                        width = with(density) { screenW.toDp() },
                        height = with(density) { screenH.toDp() }
                    )
                    .graphicsLayer { rotationZ = rotDeg }
            )
        }

        // 2. Smart Guides + Crisp Selection Bounding Box + Corner Handles
        Canvas(modifier = Modifier.fillMaxSize()) {
            // Smart Guides (magenta for canvas center, cyan for layer-to-layer alignment)
            val dash = PathEffect.dashPathEffect(floatArrayOf(10f, 6f), 0f)
            for (g in smartGuides) {
                val guideColor = if (g.isCanvasCenter) Color(0xFFFF3B9A) else Color(0xFF22D3EE)
                if (g.isVertical) {
                    val (gx0, gy0) = canvasView.docToScreen(g.docCoord, 0f)
                    val (gx1, gy1) = canvasView.docToScreen(g.docCoord, docHeight.toFloat())
                    drawLine(
                        color = guideColor,
                        start = Offset(gx0, gy0),
                        end = Offset(gx1, gy1),
                        strokeWidth = 2.2f,
                        pathEffect = if (g.isCanvasCenter) null else dash
                    )
                } else {
                    val (gx0, gy0) = canvasView.docToScreen(0f, g.docCoord)
                    val (gx1, gy1) = canvasView.docToScreen(docWidth.toFloat(), g.docCoord)
                    drawLine(
                        color = guideColor,
                        start = Offset(gx0, gy0),
                        end = Offset(gx1, gy1),
                        strokeWidth = 2.2f,
                        pathEffect = if (g.isCanvasCenter) null else dash
                    )
                }
            }

            // Selection bounding polygon (supports canvas rotation cleanly)
            val accent = if (isLocked) StudioDesignTokens.TextMuted else StudioDesignTokens.Accent
            val corners = listOf(
                Offset(s0x, s0y),
                Offset(s1x, s1y),
                Offset(s2x, s2y),
                Offset(s3x, s3y)
            )
            for (i in 0..3) {
                val a = corners[i]
                val b = corners[(i + 1) % 4]
                drawLine(color = Color(0x88000000), start = a, end = b, strokeWidth = 3.5f)
                drawLine(color = accent, start = a, end = b, strokeWidth = 1.8f)
            }
            // Crisp corner handles
            val hSize = 14f
            for (c in corners) {
                drawRect(
                    color = Color.White,
                    topLeft = Offset(c.x - hSize * 0.5f, c.y - hSize * 0.5f),
                    size = Size(hSize, hSize)
                )
                drawRect(
                    color = accent,
                    topLeft = Offset(c.x - hSize * 0.5f, c.y - hSize * 0.5f),
                    size = Size(hSize, hSize),
                    style = Stroke(width = 2.2f)
                )
            }
        }

        // 3. Floating Contextual Action Bar above (or below) the selected layer
        if (showFloatingBar && !isDragging) {
            val barWpx = with(density) { 276.dp.toPx() }
            val barHpx = with(density) { 42.dp.toPx() }
            val marginPx = with(density) { 12.dp.toPx() }
            val topSafePx = with(density) { 78.dp.toPx() }
            val bottomSafePx = viewH - with(density) { 150.dp.toPx() }

            val centerX = (minX + maxX) * 0.5f
            val barX = (centerX - barWpx * 0.5f).coerceIn(marginPx, (viewW - barWpx - marginPx).coerceAtLeast(marginPx))
            val preferredAboveY = minY - barHpx - marginPx
            val barY = if (preferredAboveY >= topSafePx) {
                preferredAboveY
            } else {
                (maxY + marginPx).coerceIn(topSafePx, bottomSafePx.coerceAtLeast(topSafePx))
            }

            Surface(
                modifier = Modifier
                    .offset { IntOffset(barX.roundToInt(), barY.roundToInt()) },
                shape = RoundedCornerShape(StudioDesignTokens.RadiusPill),
                color = StudioDesignTokens.Surface1.copy(alpha = 0.96f),
                shadowElevation = 8.dp
            ) {
                Row(
                    modifier = Modifier
                        .border(
                            width = 1.dp,
                            color = StudioDesignTokens.HairlineBorder,
                            shape = RoundedCornerShape(StudioDesignTokens.RadiusPill)
                        )
                        .padding(horizontal = 6.dp, vertical = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    FloatingContextActionButton(
                        icon = if (isTextLayer) Icons.Default.Edit else Icons.Default.OpenWith,
                        label = if (isTextLayer) "Yazı" else "Dönüştür",
                        tint = StudioDesignTokens.Accent,
                        onClick = onEdit
                    )
                    FloatingContextActionButton(
                        icon = Icons.Default.ContentCopy,
                        label = "Çoğalt",
                        tint = StudioDesignTokens.TextPrimary,
                        onClick = onDuplicate
                    )
                    FloatingContextActionButton(
                        icon = if (isLocked) Icons.Default.Lock else Icons.Default.LockOpen,
                        label = if (isLocked) "Aç" else "Kilitle",
                        tint = if (isLocked) StudioDesignTokens.Accent else StudioDesignTokens.TextPrimary,
                        onClick = onToggleLock
                    )
                    FloatingContextActionButton(
                        icon = Icons.Default.FlipToFront,
                        label = "Öne",
                        tint = StudioDesignTokens.TextPrimary,
                        onClick = onBringForward
                    )
                    if (canDelete) {
                        FloatingContextActionButton(
                            icon = Icons.Default.DeleteOutline,
                            label = "Sil",
                            tint = StudioDesignTokens.Danger,
                            onClick = onDelete
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun FloatingContextActionButton(
    icon: ImageVector,
    label: String,
    tint: Color,
    onClick: () -> Unit
) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(StudioDesignTokens.RadiusPill))
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        Icon(
            imageVector = icon,
            contentDescription = label,
            tint = tint,
            modifier = Modifier.size(16.dp)
        )
        Text(
            text = label,
            color = tint,
            fontSize = 11.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1
        )
    }
}
