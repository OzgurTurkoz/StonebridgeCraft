package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.platform.LocalContext
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.StudioDesignTokens
import com.kastamonushop.app.StudioSessionState
import com.kastamonushop.app.StudioV2Colors
import com.kastamonushop.app.ui.canvas.PredictedCursorPoint
import com.kastamonushop.app.ui.canvas.StylusHoverState
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.discardStrokeWalAsync
import com.kastamonushop.app.viewmodel.initStrokeWalAsync
import com.kastamonushop.app.viewmodel.initTimelapseDirAsync
import com.kastamonushop.app.viewmodel.renderCurrentDocumentPreviewAsync
import com.kastamonushop.app.viewmodel.replayStrokeWalAsync
import com.kastamonushop.app.viewmodel.setPerspectiveGuidePro
import java.io.File
import com.kastamonushop.app.viewmodel.getPaintTelemetryAsync
import kotlinx.coroutines.delay
import uniffi.kastamonushop_ffi.PaintTelemetrySnapshot
import java.util.Locale
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

@Composable
internal fun PaintHoverCursorOverlay(
    hover: StylusHoverState?,
    predicted: PredictedCursorPoint?,
    brushSizePx: Float,
    zoom: Float,
    modifier: Modifier = Modifier
) {
    if ((hover == null || !hover.active) && (predicted == null || !predicted.active)) return
    Canvas(modifier = modifier.fillMaxSize()) {
        if (hover != null && hover.active) {
            val radius = ((brushSizePx * zoom) * 0.5f).coerceIn(6f, 220f)
            val center = Offset(hover.screenX, hover.screenY)
            val ringColor = if (hover.isEraser) Color(0xCCFB7185) else Color(0xCCFFFFFF)
            drawCircle(color = Color(0x88000000), radius = radius + 1.5f, center = center, style = Stroke(width = 2.5f))
            drawCircle(color = ringColor, radius = radius, center = center, style = Stroke(width = 1.6f))
            drawCircle(color = ringColor, radius = 2.2f, center = center)
            if (hover.tiltRad > 0.08f) {
                val len = (radius * (hover.tiltRad / 1.57f).coerceIn(0.2f, 1.0f)).coerceAtLeast(10f)
                val tx = center.x + sin(hover.orientationRad) * len
                val ty = center.y - cos(hover.orientationRad) * len
                drawLine(color = Color(0xCCF59E0B), start = center, end = Offset(tx, ty), strokeWidth = 2f)
            }
        }
        if (predicted != null && predicted.active) {
            drawCircle(
                color = StudioDesignTokens.Accent.copy(alpha = 0.55f),
                radius = 4f,
                center = Offset(predicted.screenX, predicted.screenY),
                style = Stroke(width = 1.5f)
            )
        }
    }
}

@Composable
internal fun PaintTelemetryHud(
    vm: EditorViewModel,
    enabled: Boolean,
    inputLatencyMs: Float,
    modifier: Modifier = Modifier
) {
    if (!enabled) return
    var snap by remember {
        mutableStateOf(PaintTelemetrySnapshot(0f, 0f, 0f, 0f, 0f, 0u, 0u))
    }
    LaunchedEffect(enabled) {
        while (enabled) {
            vm.getPaintTelemetryAsync { snap = it }
            delay(450L)
        }
    }
    val fps = snap.fpsEstimate.roundToInt().coerceIn(0, 240)
    val inMs = if (inputLatencyMs > 0.01f) inputLatencyMs else snap.lastInputLatencyMs
    val label = String.format(
        Locale.US,
        "%d FPS · CPU %.1fms · GPU %.1fms · In %.1fms",
        fps,
        snap.avgCpuDabMs,
        snap.avgGpuUploadMs,
        inMs
    )
    Text(
        text = label,
        color = Color(0xFFE2E8F0),
        fontSize = 10.sp,
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Medium,
        modifier = modifier
            .clip(RoundedCornerShape(8.dp))
            .background(Color(0xCC0D1017))
            .border(1.dp, StudioDesignTokens.HairlineBorder, RoundedCornerShape(8.dp))
            .padding(horizontal = 8.dp, vertical = 4.dp)
    )
}

@Composable
internal fun PaintWalRecoveryBanner(
    visible: Boolean,
    onRestore: () -> Unit,
    onDiscard: () -> Unit,
    modifier: Modifier = Modifier
) {
    if (!visible) return
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(12.dp),
        color = StudioV2Colors.GlassBar,
        border = BorderStroke(1.dp, Color(0x88F59E0B)),
        tonalElevation = 8.dp
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Text(
                text = "Önceki oturumdan kurtarılmamış çizim bulundu",
                color = StudioDesignTokens.TextPrimary,
                fontSize = 11.sp,
                fontWeight = FontWeight.Medium
            )
            Text(
                text = "Geri Yükle",
                color = Color(0xFF0E1117),
                fontSize = 11.sp,
                fontWeight = FontWeight.Bold,
                modifier = Modifier
                    .clip(RoundedCornerShape(8.dp))
                    .background(Color(0xFFF59E0B))
                    .clickable(onClick = onRestore)
                    .padding(horizontal = 8.dp, vertical = 4.dp)
            )
            Text(
                text = "Sil",
                color = StudioDesignTokens.TextSecondary,
                fontSize = 11.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier
                    .clip(RoundedCornerShape(8.dp))
                    .background(Color(0xFF1F2430))
                    .clickable(onClick = onDiscard)
                    .padding(horizontal = 8.dp, vertical = 4.dp)
            )
        }
    }
}


@Composable
internal fun BoxScope.PaintStudioV466HostEffects(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState
) {
    val context = LocalContext.current
    val p4 = s.paintPhase4

    LaunchedEffect(p4.walInitialized) {
        if (!p4.walInitialized) {
            p4.walInitialized = true
            val walDir = File(context.filesDir, "paint_wal").absolutePath
            vm.initStrokeWalAsync(walDir) { pending -> p4.hasPendingWal = pending }
        }
    }

    LaunchedEffect(p4.timelapseInitialized) {
        if (!p4.timelapseInitialized) {
            p4.timelapseInitialized = true
            val tlDir = File(context.filesDir, "paint_timelapse").absolutePath
            vm.initTimelapseDirAsync(tlDir)
            if (p4.beforeArtworkBitmap == null) {
                vm.renderCurrentDocumentPreviewAsync { p4.beforeArtworkBitmap = it }
            }
        }
    }

    DisposableEffect(s.canvasViewRef) {
        val cv = s.canvasViewRef
        cv?.onHoverStateChanged = { p4.stylusHover = it }
        cv?.onPredictedCursorChanged = { pt ->
            p4.predictedCursor = pt
            p4.lastInputLatencyMs = cv?.getLastInputLatencyMs() ?: 0f
        }
        onDispose {
            cv?.onHoverStateChanged = null
            cv?.onPredictedCursorChanged = null
            p4.stylusHover = null
            p4.predictedCursor = null
        }
    }

    PaintPerspectiveOverlay(
        mode = p4.perspectiveMode,
        assistEnabled = p4.perspectiveAssist,
        vp1 = p4.vp1,
        vp2 = p4.vp2,
        vp3 = p4.vp3,
        onMoveVp = { idx, nx, ny ->
            when (idx) {
                0 -> p4.vp1 = nx to ny
                1 -> p4.vp2 = nx to ny
                2 -> p4.vp3 = nx to ny
            }
            val dw = state.docInfo?.width?.toFloat() ?: 1080f
            val dh = state.docInfo?.height?.toFloat() ?: 1080f
            vm.setPerspectiveGuidePro(
                p4.perspectiveMode,
                p4.perspectiveAssist,
                listOf(p4.vp1.first * dw to p4.vp1.second * dh, p4.vp2.first * dw to p4.vp2.second * dh, p4.vp3.first * dw to p4.vp3.second * dh)
            )
        }
    )

    PaintHoverCursorOverlay(
        hover = p4.stylusHover,
        predicted = p4.predictedCursor,
        brushSizePx = state.brushSize,
        zoom = s.canvasViewRef?.getCurrentZoom() ?: 1f
    )

    PaintTelemetryHud(
        vm = vm,
        enabled = p4.showTelemetryHud,
        inputLatencyMs = p4.lastInputLatencyMs,
        modifier = Modifier.align(Alignment.TopStart).statusBarsPadding().padding(top = 56.dp, start = 8.dp)
    )

    PaintWalRecoveryBanner(
        visible = p4.hasPendingWal,
        onRestore = {
            p4.hasPendingWal = false
            vm.replayStrokeWalAsync()
        },
        onDiscard = {
            p4.hasPendingWal = false
            vm.discardStrokeWalAsync()
        },
        modifier = Modifier.align(Alignment.TopCenter).statusBarsPadding().padding(top = 56.dp, start = 10.dp, end = 10.dp)
    )
}
