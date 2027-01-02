@file:OptIn(InternalEditorVmApi::class)

package com.kastamonushop.app.viewmodel

import android.graphics.BitmapFactory
import android.util.Log
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.lifecycle.viewModelScope
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.kastamonushop_ffi.PaintStrokeFeelConfig
import uniffi.kastamonushop_ffi.PaintTelemetrySnapshot
import uniffi.kastamonushop_ffi.StrokeSample

private const val TAG_PAINT_PRO = "EditorPaintProActions"

fun EditorViewModel.renderBrushPresetPreviewAsync(
    presetName: String,
    width: Int = 280,
    height: Int = 56,
    onResult: (ImageBitmap?) -> Unit
) {
    viewModelScope.launch {
        val bmp = withContext(Dispatchers.Default) {
            try {
                val bytes = engine.renderBrushPresetPreviewPng(
                    presetName = presetName,
                    width = width.toUInt(),
                    height = height.toUInt()
                )
                if (bytes.isEmpty()) {
                    null
                } else {
                    BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.asImageBitmap()
                }
            } catch (e: Exception) {
                Log.w(TAG_PAINT_PRO, "renderBrushPresetPreviewPng failed for $presetName", e)
                null
            }
        }
        onResult(bmp)
    }
}

fun EditorViewModel.setPaintStrokeFeelPro(cfg: PaintStrokeFeelConfig) {
    viewModelScope.launch(Dispatchers.Default) {
        try {
            engine.setPaintStrokeFeel(cfg)
        } catch (e: Exception) {
            Log.w(TAG_PAINT_PRO, "setPaintStrokeFeel failed", e)
        }
    }
}

fun EditorViewModel.getPaintStrokeFeelAsync(onResult: (PaintStrokeFeelConfig) -> Unit) {
    viewModelScope.launch {
        val cfg = withContext(Dispatchers.Default) {
            try {
                engine.getPaintStrokeFeel()
            } catch (e: Exception) {
                Log.w(TAG_PAINT_PRO, "getPaintStrokeFeel failed", e)
                PaintStrokeFeelConfig(0.20f, 0f, 0f, 0f, 0f, false, true, 0.33f, 0.33f, 0.67f, 0.67f, false)
            }
        }
        onResult(cfg)
    }
}

fun EditorViewModel.trySnapQuickShapeLive(
    samples: List<StrokeSample>,
    onResult: (Boolean, String) -> Unit = { _, _ -> }
) {
    if (samples.size < 5) {
        onResult(false, "none")
        return
    }
    viewModelScope.launch(Dispatchers.Default) {
        var snapped = false
        var kind = "none"
        try {
            val feel = engine.getPaintStrokeFeel()
            if (feel.quickShapeEnabled) {
                val res = engine.detectAndSnapQuickShape(samples)
                if (res.kind != "none" && res.snappedPoints.size >= 2) {
                    engine.replaceLiveStrokeWithSamples(res.snappedPoints)
                    NativeSurfaceBridge.nativeRenderFrame()
                    snapped = true
                    kind = res.kind
                }
            }
        } catch (e: Exception) {
            Log.w(TAG_PAINT_PRO, "trySnapQuickShapeLive failed", e)
        }
        withContext(Dispatchers.Main) { onResult(snapped, kind) }
    }
}

fun EditorViewModel.applyPaintShapePro(
    kind: String,
    x0: Float,
    y0: Float,
    x1: Float,
    y1: Float,
    sides: Int,
    innerRatio: Float,
    fillEnabled: Boolean,
    strokeEnabled: Boolean,
    useActiveBrushStroke: Boolean,
    strokeWidthPx: Float = 4f
) {
    val st = uiState.value
    viewModelScope.launch(Dispatchers.Default) {
        try {
            val info = engine.applyPaintShapePro(
                kind = kind,
                x0 = x0,
                y0 = y0,
                x1 = x1,
                y1 = y1,
                sides = sides.coerceIn(3, 12).toUInt(),
                innerRatio = innerRatio.coerceIn(0.2f, 0.8f),
                fillEnabled = fillEnabled,
                strokeEnabled = strokeEnabled,
                useActiveBrushStroke = useActiveBrushStroke,
                strokeWidthPx = strokeWidthPx.coerceIn(1f, 120f),
                colorHex = st.colorHex,
                opacity = st.brushOpacity.coerceIn(0.05f, 1f)
            )
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(docInfo = info, statusMessage = "Şekil uygulandı") }
            refreshLayerThumbnails()
        } catch (e: Exception) {
            Log.w(TAG_PAINT_PRO, "applyPaintShapePro failed", e)
            _uiState.update { it.copy(statusMessage = "Şekil çizilemedi: ${e.message}") }
        }
    }
}

fun EditorViewModel.applyPaintSplinePro(
    points: List<Pair<Float, Float>>,
    closed: Boolean,
    fillEnabled: Boolean,
    strokeEnabled: Boolean,
    strokeWidthPx: Float? = null
) {
    if (points.size < 2) return
    val st = uiState.value
    val samples = points.mapIndexed { idx, (px, py) ->
        StrokeSample(px, py, 1f, 0f, 0f, 0f, idx * 8.0)
    }
    viewModelScope.launch(Dispatchers.Default) {
        try {
            val info = engine.applyPaintSplinePro(
                points = samples,
                closed = closed,
                fillEnabled = fillEnabled,
                strokeEnabled = strokeEnabled,
                strokeWidthPx = strokeWidthPx?.coerceIn(1f, 120f),
                colorHex = st.colorHex,
                opacity = st.brushOpacity.coerceIn(0.05f, 1f)
            )
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(docInfo = info, statusMessage = "Eğri uygulandı") }
            refreshLayerThumbnails()
        } catch (e: Exception) {
            Log.w(TAG_PAINT_PRO, "applyPaintSplinePro failed", e)
            _uiState.update { it.copy(statusMessage = "Eğri uygulanamadı: ${e.message}") }
        }
    }
}

fun EditorViewModel.applyLassoFillPro(samples: List<StrokeSample>) {
    if (samples.size < 3) return
    val st = uiState.value
    viewModelScope.launch(Dispatchers.Default) {
        try {
            val info = engine.applyLassoFillPro(
                points = samples,
                colorHex = st.colorHex,
                opacity = st.brushOpacity.coerceIn(0.05f, 1f)
            )
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(docInfo = info, statusMessage = "Kement dolgu uygulandı") }
            refreshLayerThumbnails()
        } catch (e: Exception) {
            Log.w(TAG_PAINT_PRO, "applyLassoFillPro failed", e)
            _uiState.update { it.copy(statusMessage = "Kement dolgu hatası: ${e.message}") }
        }
    }
}

fun EditorViewModel.applyReferenceFloodFillPro(
    x: Int,
    y: Int,
    tolerance: Int,
    gapClosingPx: Int,
    expandPx: Int,
    referenceLayerId: String?,
    patternName: String?
) {
    val st = uiState.value
    viewModelScope.launch(Dispatchers.Default) {
        try {
            val info = engine.applyReferenceFloodFillPro(
                x = x,
                y = y,
                colorHex = st.colorHex,
                opacity = st.brushOpacity.coerceIn(0.05f, 1f),
                tolerance = tolerance.coerceIn(0, 255).toUInt(),
                gapClosingPx = gapClosingPx.coerceIn(0, 8).toUInt(),
                expandPx = expandPx.coerceIn(0, 4).toUInt(),
                referenceLayerId = referenceLayerId,
                patternName = patternName
            )
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(docInfo = info, statusMessage = "Akıllı dolgu uygulandı") }
            refreshLayerThumbnails()
        } catch (e: Exception) {
            Log.w(TAG_PAINT_PRO, "applyReferenceFloodFillPro failed", e)
            _uiState.update { it.copy(statusMessage = "Dolgu hatası: ${e.message}") }
        }
    }
}

fun EditorViewModel.applyPaintGradientQuick(
    x0: Float,
    y0: Float,
    x1: Float,
    y1: Float,
    style: String,
    endHex: String
) {
    val st = uiState.value
    val stopsJson = """[{"position":0.0,"color":"${st.colorHex}"},{"position":1.0,"color":"$endHex"}]"""
    viewModelScope.launch(Dispatchers.Default) {
        try {
            val info = engine.paintGradientPro(
                x0 = x0,
                y0 = y0,
                x1 = x1,
                y1 = y1,
                style = style,
                stopsJson = stopsJson,
                reverse = false,
                dither = true,
                opacityPct = (st.brushOpacity * 100f).coerceIn(1f, 100f),
                blendMode = "normal",
                target = "pixels"
            )
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(docInfo = info, statusMessage = "Gradyan uygulandı") }
            refreshLayerThumbnails()
        } catch (e: Exception) {
            Log.w(TAG_PAINT_PRO, "applyPaintGradientQuick failed", e)
            _uiState.update { it.copy(statusMessage = "Gradyan hatası: ${e.message}") }
        }
    }
}


fun EditorViewModel.initStrokeWalAsync(dirPath: String, onHasPending: (Boolean) -> Unit) {
    viewModelScope.launch {
        val pending = withContext(Dispatchers.IO) {
            try {
                engine.initStrokeWal(dirPath)
                engine.hasPendingStrokeWal()
            } catch (e: Exception) {
                Log.w(TAG_PAINT_PRO, "initStrokeWal failed", e)
                false
            }
        }
        onHasPending(pending)
    }
}

fun EditorViewModel.replayStrokeWalAsync(onDone: (Int) -> Unit = {}) {
    viewModelScope.launch {
        val count = withContext(Dispatchers.Default) {
            try {
                val replayed = engine.replayAndClearStrokeWal().toInt()
                if (replayed > 0) {
                    NativeSurfaceBridge.nativeRenderFrame()
                    val info = engine.getDocumentInfo()
                    _uiState.update { it.copy(docInfo = info, statusMessage = "$replayed çizim vuruşu kurtarıldı") }
                    refreshLayerThumbnails()
                }
                replayed
            } catch (e: Exception) {
                Log.w(TAG_PAINT_PRO, "replayAndClearStrokeWal failed", e)
                0
            }
        }
        onDone(count)
    }
}

fun EditorViewModel.discardStrokeWalAsync() {
    viewModelScope.launch(Dispatchers.IO) {
        try {
            engine.discardStrokeWal()
        } catch (e: Exception) {
            Log.w(TAG_PAINT_PRO, "discardStrokeWal failed", e)
        }
    }
}

fun EditorViewModel.getPaintTelemetryAsync(onResult: (PaintTelemetrySnapshot) -> Unit) {
    viewModelScope.launch {
        val snap = withContext(Dispatchers.Default) {
            try {
                engine.getPaintTelemetry()
            } catch (e: Exception) {
                Log.w(TAG_PAINT_PRO, "getPaintTelemetry failed", e)
                PaintTelemetrySnapshot(0f, 0f, 0f, 0f, 0f, 0u, 0u)
            }
        }
        onResult(snap)
    }
}
