@file:OptIn(InternalEditorVmApi::class)

package com.kastamonushop.app.viewmodel

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import java.nio.ByteBuffer
import androidx.compose.ui.graphics.asImageBitmap
import androidx.lifecycle.viewModelScope
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.kastamonushop_ffi.CafSamplingStrokeInput
import uniffi.kastamonushop_ffi.StrokeSample
import uniffi.kastamonushop_ffi.PuppetPinPoint
import com.kastamonushop.app.viewmodel.EditorViewModel.ProxyJob

fun EditorViewModel.updateProxyPuppetWarp(
    pins: List<PuppetPinPoint>,
    mode: String,
    density: String = "normal",
    expansion: Float = 2f,
    includeMesh: Boolean = false
) {
    enqueueProxyJob(ProxyJob.PuppetWarp(pins, mode, density, expansion, includeMesh))
}

fun EditorViewModel.fetchPuppetMeshSegments(
    pins: List<PuppetPinPoint>,
    mode: String,
    density: String,
    expansion: Float,
    onResult: ((List<Float>) -> Unit)? = null
) {
    launchLatestProxy(markDirty = false) {
        val segs = runCatching {
            engine.getPuppetMeshSegments(pins, mode, density, expansion)
        }.onFailure { err ->
            android.util.Log.w("EditorDrawRetouchActions", "getPuppetMeshSegments failed", err)
        }.getOrDefault(emptyList())
        _puppetMeshSegments.value = segs
        if (onResult != null) {
            viewModelScope.launch(Dispatchers.Main) {
                onResult(segs)
            }
        }
    }
}

fun EditorViewModel.applyPuppetWarp(
    pins: List<PuppetPinPoint>,
    mode: String,
    density: String = "normal",
    expansion: Float = 2f,
    onApplied: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyPuppetWarp(pins, mode, density, expansion)
            val layers = engine.getLayers()
            _puppetMeshSegments.value = emptyList()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Kukla bükme uygulandı", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onApplied() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Kukla bükme hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateLoupe(docX: Float, docY: Float, halfExtentPx: Float) {
    pendingLoupeReq.set(Triple(docX, docY, halfExtentPx))
    if (loupeDrainScheduled.compareAndSet(false, true)) {
        paintExecutor.execute {
            while (true) {
                val req = pendingLoupeReq.getAndSet(null)
                if (req == null) {
                    loupeDrainScheduled.set(false)
                    if (pendingLoupeReq.get() == null) return@execute
                    if (!loupeDrainScheduled.compareAndSet(false, true)) return@execute
                    continue
                }
                runCatching {
                    val patch = engine.sampleLoupePatch(req.first, req.second, req.third, 64u)
                    if (patch != null) {
                        val w = patch.width.toInt()
                        val h = patch.height.toInt()
                        if (w > 0 && h > 0 && patch.rgba.size >= w * h * 4) {
                            val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
                            bmp.copyPixelsFromBuffer(ByteBuffer.wrap(patch.rgba))
                            _loupeBitmap.value = bmp.asImageBitmap()
                        }
                    }
                }
            }
        }
    }
}

fun EditorViewModel.hideLoupe() {
    pendingLoupeReq.set(null)
    _loupeBitmap.value = null
}

fun EditorViewModel.requestPickCloneSource() {
    _uiState.update { it.copy(activeTool = ActiveTool.CLONE_STAMP, pickingCloneSource = true) }
    showStatus("Klonlanacak kaynak noktasına dokun", 2400L)
}

fun EditorViewModel.setCloneSource(docX: Float, docY: Float) {
    _uiState.update { it.copy(cloneSourceDoc = docX to docY, pickingCloneSource = false) }
    showStatus(if (_uiState.value.activeTool == ActiveTool.HEALING_BRUSH) "Düzeltme kaynağı seçildi — şimdi onaracağın yere sürükle" else "Klon kaynağı seçildi — şimdi boyamak istediğin yere sürükle", 2200L)
}

fun EditorViewModel.applySelectionStroke(samples: List<StrokeSample>, enhanceEdge: Boolean = true) {
    if (samples.isEmpty()) return
    val s = _uiState.value
    val tool = s.activeTool
    val size = s.brushSize
    val sub = (tool == ActiveTool.SELECT_BRUSH_SUB) || (tool == ActiveTool.SELECT_QUICK && s.selectSubtractMode)
    if (tool == ActiveTool.SELECT_QUICK) {
        _uiState.update { it.copy(isBusy = true, busyProgress = null, busyLabel = "Seçim hesaplanıyor...") }
    }
    paintExecutor.execute {
        try {
        runCatching {
            val b = when (tool) {
                ActiveTool.SELECT_QUICK -> engine.selectQuickStrokePro(samples, size, sub, enhanceEdge)
                ActiveTool.SELECT_BRUSH_ADD -> engine.paintSelectionStroke(samples, size, false)
                ActiveTool.SELECT_BRUSH_SUB -> engine.paintSelectionStroke(samples, size, true)
                else -> return@runCatching
            }
            val info = engine.getDocumentInfo()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(docInfo = info, selectionBounds = b, isBusy = false, busyProgress = null, busyLabel = "İşleniyor...") }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false, busyProgress = null, busyLabel = "İşleniyor...") }
            showStatus("Seçim fırçası hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false, busyProgress = null, busyLabel = "İşleniyor...") }
        }
    }
}

fun EditorViewModel.contentAwareRemove() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.contentAwareRemove()
            val layers = engine.getLayers()
            val selBounds = readSelectionBoundsSafe("EditorDrawRetouchActions")
            _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = selBounds, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Nesne içeriğe duyarlı olarak silindi", 2200L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Nesne silme hatası: ${translateEngineErrorTr(err)}", 3800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.beginLiquify() {
    dismissCompareOriginal()
    invalidateProxyQueue()
    pendingLiquifyPt.set(null)
    paintExecutor.execute {
        runCatching {
            engine.beginLiquifySession()
            _uiState.update { it.copy(liquifyCanUndo = false, liquifyCanRedo = false) }
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus("Sıvılaştırma başlatılamadı: ${translateEngineErrorTr(err)}", 2600L)
        }
    }
}

fun EditorViewModel.onLiquifyMove(docX: Float, docY: Float) {
    pendingLiquifyPt.set(docX to docY)
    if (liquifyDrainScheduled.compareAndSet(false, true)) {
        paintExecutor.execute {
            while (true) {
                val pt = pendingLiquifyPt.getAndSet(null)
                if (pt == null) {
                    liquifyDrainScheduled.set(false)
                    if (pendingLiquifyPt.get() == null) return@execute
                    if (!liquifyDrainScheduled.compareAndSet(false, true)) return@execute
                    continue
                }
                runCatching {
                    engine.liquifyStrokeMove(pt.first, pt.second)
                    NativeSurfaceBridge.nativeRenderFrame()
                }
            }
        }
    }
}

fun EditorViewModel.onLiquifyEnd() {
    paintExecutor.execute {
        runCatching { engine.liquifyStrokeEnd() }
    }
}

fun EditorViewModel.resetLiquify() {
    pendingLiquifyPt.set(null)
    paintExecutor.execute {
        runCatching {
            engine.resetLiquifySession()
            val hs = engine.getLiquifyHistoryState()
            _uiState.update { it.copy(liquifyCanUndo = hs.canUndo, liquifyCanRedo = hs.canRedo) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Sıvılaştırma sıfırlandı", 1400L)
        }
    }
}

fun EditorViewModel.commitLiquify() {
    pendingLiquifyPt.set(null)
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.commitLiquifySession()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, liquifyCanUndo = false, liquifyCanRedo = false, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Sıvılaştırma uygulandı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Sıvılaştırma hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.liquifyUndo() {
    pendingLiquifyPt.set(null)
    paintExecutor.execute {
        runCatching {
            val hs = engine.liquifyUndo()
            _uiState.update { it.copy(liquifyCanUndo = hs.canUndo, liquifyCanRedo = hs.canRedo) }
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.liquifyRedo() {
    pendingLiquifyPt.set(null)
    paintExecutor.execute {
        runCatching {
            val hs = engine.liquifyRedo()
            _uiState.update { it.copy(liquifyCanUndo = hs.canUndo, liquifyCanRedo = hs.canRedo) }
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.cancelLiquify() {
    pendingLiquifyPt.set(null)
    _uiState.update { it.copy(liquifyCanUndo = false, liquifyCanRedo = false) }
    paintExecutor.execute {
        runCatching {
            engine.cancelLiquifySession()
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.applyPaintBucket(docX: Float, docY: Float, tolerance: Int, contiguous: Boolean) {
    dismissCompareOriginal()
    val hex = _uiState.value.colorHex
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyPaintBucket(docX.toInt(), docY.toInt(), hex, tolerance.coerceIn(0, 255).toUInt(), contiguous)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Boya kovası uygulandı", 1400L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Boya kovası hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyCastShadowPro(angleDeg: Float, lengthPct: Float, blurPx: Float, opacity: Float, offsetYPx: Float) {
    launchLatestProxy(26L) {
        runCatching {
            engine.updateProxyCastShadowPro(angleDeg, lengthPct, blurPx, opacity, offsetYPx)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.applyCastShadowPro(
    angleDeg: Float,
    lengthPct: Float,
    blurPx: Float,
    opacity: Float,
    offsetYPx: Float,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyCastShadowPro(angleDeg, lengthPct, blurPx, opacity, offsetYPx)
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
            showActionHud("Zemin gölgesi katmanı eklendi")
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { e ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Zemin gölgesi eklenemedi (önce arka planı kaldırılmış bir katman seçin): ${translateEngineErrorTr(e)}", 3200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applySymmetryPro(
    mode: String,
    centerX: Float,
    centerY: Float,
    rotationDeg: Float,
    segments: Int
) {
    paintExecutor.execute {
        runCatching {
            val active = engine.setSymmetryPro(mode, centerX, centerY, rotationDeg, segments.toUInt())
            _uiState.update { it.copy(symmetryMode = active) }
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { e ->
            showStatus("Simetri hatası: ${translateEngineErrorTr(e)}", 2200L)
        }
    }
}

fun EditorViewModel.cycleSymmetry() {
    val order = listOf("off", "vertical", "horizontal", "dual")
    val curIdx = order.indexOf(_uiState.value.symmetryMode).coerceAtLeast(0)
    val nextMode = order[(curIdx + 1) % order.size]
    setSymmetry(nextMode)
}

fun EditorViewModel.setSymmetry(mode: String) {
    _uiState.update { it.copy(symmetryMode = mode) }
    paintExecutor.execute {
        runCatching {
            engine.setSymmetry(mode)
            val label = when (mode) {
                "vertical" -> "Ayna: Dikey simetri açık"
                "horizontal" -> "Ayna: Yatay simetri açık"
                "dual" -> "Ayna: Dörtlü (Mandala) simetri açık"
                else -> "Ayna simetrisi kapatıldı"
            }
            showStatus(label, 2000L)
        }.onFailure { err ->
            showStatus("Simetri hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
    }
}

fun EditorViewModel.updateBrush(
    size: Float = _uiState.value.brushSize,
    hardness: Float = _uiState.value.brushHardness,
    opacity: Float = _uiState.value.brushOpacity,
    flow: Float = _uiState.value.brushFlow,
    colorHex: String = _uiState.value.colorHex
) {
    _uiState.update {
        it.copy(
            brushSize = size.coerceIn(1f, 500f),
            brushHardness = hardness.coerceIn(0f, 1f),
            brushOpacity = opacity.coerceIn(0.01f, 1f),
            brushFlow = flow.coerceIn(0.01f, 1f),
            colorHex = colorHex
        )
    }
    syncBrushToEngine()
}

internal fun EditorViewModel.syncBrushToEngine() {
    val s = _uiState.value
    paintExecutor.execute {
        runCatching {
            engine.setBrush(s.brushSize, s.brushHardness, s.brushOpacity, s.brushFlow, s.colorHex)
        }
    }
}

internal fun EditorViewModel.isLiveDabTool(tool: ActiveTool): Boolean =
    tool == ActiveTool.SMUDGE ||
        tool == ActiveTool.DODGE ||
        tool == ActiveTool.BURN ||
        tool == ActiveTool.SPONGE_SAT ||
        tool == ActiveTool.SPONGE_DESAT ||
        tool == ActiveTool.BLUR_BRUSH ||
        tool == ActiveTool.SHARPEN_BRUSH ||
        tool == ActiveTool.COLOR_REPLACE ||
        tool == ActiveTool.BG_ERASER

internal fun EditorViewModel.dabToolKey(tool: ActiveTool): String = when (tool) {
    ActiveTool.SMUDGE -> "smudge"
    ActiveTool.DODGE -> "dodge"
    ActiveTool.BURN -> "burn"
    ActiveTool.SPONGE_SAT -> "sponge_saturate"
    ActiveTool.SPONGE_DESAT -> "sponge_desaturate"
    ActiveTool.BLUR_BRUSH -> "blur_brush"
    ActiveTool.SHARPEN_BRUSH -> "sharpen_brush"
    else -> ""
}

fun EditorViewModel.beginLiveStroke(sample: StrokeSample) {
    val s = _uiState.value
    val isBrushOrEraser = s.activeTool == ActiveTool.BRUSH || s.activeTool == ActiveTool.PENCIL || s.activeTool == ActiveTool.ERASER
    val isMixer = s.activeTool == ActiveTool.MIXER_BRUSH
    val isColorReplace = s.activeTool == ActiveTool.COLOR_REPLACE
    val isDab = isLiveDabTool(s.activeTool)
    val isClone = s.activeTool == ActiveTool.CLONE_STAMP && !s.pickingCloneSource
    val isPaintEraser = s.activeTool == ActiveTool.PAINT_ERASER
    if (!isBrushOrEraser && !isMixer && !isDab && !isClone && !isPaintEraser) return

    if (isBrushOrEraser || isPaintEraser) {
        val activeLayer = s.layers.firstOrNull { it.isActive }
        if (activeLayer?.locked == true) {
            triggerPaintRecoveryHint("Aktif katman kilitli — üstüne yeni çizim katmanı ekleyebilirsin")
            return
        }
        if (activeLayer != null && !s.maskPaintMode && (activeLayer.isText || activeLayer.isGroup || activeLayer.isSmartObject)) {
            val isEraser = s.activeTool == ActiveTool.ERASER || s.activeTool == ActiveTool.PAINT_ERASER
            val hint = when {
                activeLayer.isGroup -> "Aktif katman bir grup (${activeLayer.name}) — üstüne çizim katmanı aç"
                isEraser -> "Aktif katman piksel değil (${activeLayer.name}) — silmek için piksele çevir veya maske kullan"
                else -> "Aktif katman piksel değil (${activeLayer.name}) — düzenlemek için piksele çevir veya üstüne katman aç"
            }
            triggerPaintRecoveryHint(hint)
            return
        }
    }

    synchronized(pendingLock) { pendingSamples.clear() }
    lastDispatchedSample = sample
    paintExecutor.execute {
        runCatching {
            when {
                isPaintEraser -> {
                    engine.beginLivePaintEraser(sample, s.brushSize, s.brushHardness, s.brushOpacity)
                }
                isClone -> {
                    val src = s.cloneSourceDoc ?: (sample.x to sample.y)
                    engine.beginLiveClone(sample, src.first, src.second, s.brushSize, s.brushHardness, s.brushOpacity)
                }
                isMixer -> {
                    engine.beginLiveMixer(
                        sample, s.brushSize, s.brushHardness,
                        s.mixerWet, s.mixerLoad, s.mixerMix, s.mixerFlow,
                        s.colorHex, s.mixerSampleAll
                    )
                }
                isColorReplace -> {
                    engine.beginLiveColorReplacement(
                        sample, s.brushSize, s.brushHardness,
                        s.colorHex, s.colorReplaceMode, s.colorReplaceTolerance
                    )
                }
                s.activeTool == ActiveTool.BG_ERASER -> {
                    engine.beginLiveBackgroundEraser(
                        sample, s.brushSize, s.brushHardness, s.bgEraserTolerance, s.bgEraserLimits, s.bgEraserProtectFg
                    )
                }
                isDab -> {
                    engine.beginLiveDab(dabToolKey(s.activeTool), sample, s.brushSize, s.brushHardness, s.retouchStrength)
                }
                s.activeTool == ActiveTool.PENCIL -> {
                    engine.beginLivePencil(sample, s.colorHex)
                }
                else -> {
                    engine.beginLiveStroke(sample, s.colorHex, s.activeTool == ActiveTool.ERASER)
                }
            }
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            val msg = translateEngineErrorTr(err)
            if (isPaintEraser && msg.contains("Düz JPG")) {
                showStatus(msg, 3400L)
            } else {
                showStatus("Araç hatası: $msg")
            }
        }
    }
}

fun EditorViewModel.pushLiveStroke(samples: List<StrokeSample>) {
    val tool = _uiState.value.activeTool
    val ok = tool == ActiveTool.BRUSH || tool == ActiveTool.PENCIL || tool == ActiveTool.ERASER || tool == ActiveTool.MIXER_BRUSH ||
        tool == ActiveTool.PAINT_ERASER || isLiveDabTool(tool) || (tool == ActiveTool.CLONE_STAMP && !_uiState.value.pickingCloneSource)
    if (!ok || samples.isEmpty()) return
    synchronized(pendingLock) {
        pendingSamples.addAll(samples)
    }
    if (drainScheduled.compareAndSet(false, true)) {
        paintExecutor.execute { drainPendingSamples() }
    }
}

fun EditorViewModel.finishLiveStroke() {
    val tool = _uiState.value.activeTool
    val isDab = isLiveDabTool(tool)
    val isClone = tool == ActiveTool.CLONE_STAMP && !_uiState.value.pickingCloneSource
    val isMixer = tool == ActiveTool.MIXER_BRUSH
    val isPaintEraser = tool == ActiveTool.PAINT_ERASER
    if (tool != ActiveTool.BRUSH && tool != ActiveTool.PENCIL && tool != ActiveTool.ERASER && !isDab && !isClone && !isMixer && !isPaintEraser) return
    paintExecutor.execute {
        drainPendingSamples()
        runCatching {
            val info = when {
                isPaintEraser -> engine.finishLivePaintEraser()
                isClone -> engine.finishLiveClone()
                isMixer -> engine.finishLiveMixer()
                isDab -> engine.finishLiveDab()
                else -> engine.finishLiveStroke()
            }
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus("Kayıt hatası: ${translateEngineErrorTr(err)}")
        }
    }
}

fun EditorViewModel.cancelLiveStroke() {
    synchronized(pendingLock) { pendingSamples.clear() }
    paintExecutor.execute {
        runCatching {
            engine.cancelLiveStroke()
            engine.cancelLiveDab()
            engine.cancelLiveClone()
            engine.cancelLivePaintEraser()
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

// One-shot CPU bake after 60 FPS GPU Mirror preview
fun EditorViewModel.updateRetouchStrength(strength: Float) {
    _uiState.update { it.copy(retouchStrength = strength.coerceIn(5f, 100f)) }
}

fun EditorViewModel.applyRetouchStroke(samples: List<StrokeSample>) {
    val s = _uiState.value
    val toolKey = when (s.activeTool) {
        ActiveTool.SPOT_HEAL -> "spot_heal"
        ActiveTool.SMUDGE -> "smudge"
        ActiveTool.DODGE -> "dodge"
        ActiveTool.BURN -> "burn"
        else -> return
    }
    if (samples.isEmpty()) return
    if (toolKey == "spot_heal" && !spotHealInFlight.compareAndSet(false, true)) {
        return
    }
    paintExecutor.execute {
        try {
            runCatching {
                val info = if (toolKey == "spot_heal") {
                    engine.applySpotHealingPro(samples, s.brushSize, s.brushHardness, s.spotHealType, s.spotHealSampleAll)
                } else {
                    engine.applyRetouchPro(
                        toolKey, samples, s.brushSize, s.brushHardness, s.retouchStrength,
                        s.retouchRange, s.retouchProtectTones, s.smudgeFingerPainting,
                        s.sharpenProtectDetail, s.retouchSampleAll
                    )
                }
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
            }.onFailure { err ->
                showStatus("Rötuş hatası: ${translateEngineErrorTr(err)}", 3500L)
            }
        } finally {
            if (toolKey == "spot_heal") {
                spotHealInFlight.set(false)
            }
        }
    }
}

fun EditorViewModel.enterMaskPaintMode(hideWithBlack: Boolean = true) {
    paintExecutor.execute {
        runCatching {
            val cur = engine.getLayers().firstOrNull { it.isActive }
            if (cur != null && !cur.hasMask) {
                engine.addLayerMask("revealAll")
            }
            engine.setMaskPaintMode(true)
            val info = engine.getDocumentInfo()
            val layers = engine.getLayers()
            val hex = if (hideWithBlack) "#000000" else "#FFFFFF"
            _uiState.update {
                it.copy(
                    docInfo = info,
                    layers = layers,
                    maskPaintMode = true,
                    activeTool = ActiveTool.BRUSH,
                    colorHex = hex
                )
            }
            syncBrushToEngine()
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (hideWithBlack) "Maske Modu: Siyah ile gizle" else "Maske Modu: Beyaz ile göster", 2000L)
        }.onFailure { err -> showStatus("Maske modu açılamadı: ${translateEngineErrorTr(err)}", 2600L) }
    }
}

fun EditorViewModel.exitMaskPaintMode() {
    paintExecutor.execute {
        runCatching {
            engine.setMaskPaintMode(false)
            _uiState.update { it.copy(maskPaintMode = false) }
        }
    }
}

fun EditorViewModel.updateBrushDynamics(
    spacing: Float = _uiState.value.brushSpacing,
    scatter: Float = _uiState.value.brushScatter,
    sizeJitter: Float = _uiState.value.brushSizeJitter,
    angleJitter: Float = _uiState.value.brushAngleJitter,
    opacityJitter: Float = _uiState.value.brushOpacityJitter
) {
    _uiState.update {
        it.copy(
            brushSpacing = spacing,
            brushScatter = scatter,
            brushSizeJitter = sizeJitter,
            brushAngleJitter = angleJitter,
            brushOpacityJitter = opacityJitter
        )
    }
    paintExecutor.execute {
        runCatching {
            engine.setBrushDynamics(spacing, scatter, sizeJitter, angleJitter, opacityJitter)
        }
    }
}

fun EditorViewModel.loadBrushPresets() {
    viewModelScope.launch(Dispatchers.IO) {
        runCatching { engine.getBrushPresets() }.onSuccess { list ->
            _uiState.update { it.copy(brushPresets = list) }
        }
    }
}

fun EditorViewModel.selectBrushPreset(name: String) {
    paintExecutor.execute {
        runCatching { engine.selectBrushPreset(name) }.onSuccess { summary ->
            _uiState.update {
                it.copy(
                    activeBrushPresetName = summary.name,
                    brushHardness = summary.hardness.coerceIn(0f, 1f),
                    brushSpacing = summary.spacing.coerceIn(0.05f, 2f)
                )
            }
            showStatus("Fırça seçildi: ${summary.name}")
        }.onFailure { err ->
            showStatus("Fırça seçilemedi: ${translateEngineErrorTr(err)}")
        }
    }
}

fun EditorViewModel.resetBrushToRound() {
    paintExecutor.execute {
        runCatching { engine.resetBrushToRound() }.onSuccess {
            _uiState.update {
                it.copy(
                    activeBrushPresetName = null,
                    brushSpacing = 0.15f,
                    brushScatter = 0f,
                    brushSizeJitter = 0f,
                    brushAngleJitter = 0f,
                    brushOpacityJitter = 0f
                )
            }
            showStatus("Yuvarlak fırçaya dönüldü")
        }.onFailure { err -> showStatus(translateEngineErrorTr(err), 3000L) }
    }
}

fun EditorViewModel.updateMixerParams(
    wet: Float = _uiState.value.mixerWet,
    load: Float = _uiState.value.mixerLoad,
    mix: Float = _uiState.value.mixerMix,
    flow: Float = _uiState.value.mixerFlow,
    sampleAll: Boolean = _uiState.value.mixerSampleAll
) {
    _uiState.update {
        it.copy(
            mixerWet = wet,
            mixerLoad = load,
            mixerMix = mix,
            mixerFlow = flow,
            mixerSampleAll = sampleAll
        )
    }
}

fun EditorViewModel.updateColorReplaceParams(
    mode: String = _uiState.value.colorReplaceMode,
    tolerance: Float = _uiState.value.colorReplaceTolerance
) {
    _uiState.update {
        it.copy(
            colorReplaceMode = mode,
            colorReplaceTolerance = tolerance
        )
    }
}

fun EditorViewModel.updatePatchMode(mode: String) {
    _uiState.update { it.copy(patchMode = mode) }
}

fun EditorViewModel.updateRedEyeParams(
    pupilSize: Float = _uiState.value.redEyePupilSize,
    darken: Float = _uiState.value.redEyeDarken
) {
    _uiState.update {
        it.copy(
            redEyePupilSize = pupilSize,
            redEyeDarken = darken
        )
    }
}

fun EditorViewModel.applyPatchTool(dx: Int, dy: Int) {
    val s = _uiState.value
    if (s.selectionBounds == null) {
        showStatus("Önce Seçim aracıyla yamalanacak alanı seç, sonra Yama ile kaynak dokuya sürükle", 3400L)
        return
    }
    if (dx == 0 && dy == 0) return
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyPatchToolPro(dx, dy, s.patchMode, s.patchContentAware, s.patchStructure.toUInt(), s.patchColor.toUInt(), s.patchSampleAll)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                showStatus("Yama uygulandı")
            }.onFailure { err ->
                showStatus("Yama hatası: ${translateEngineErrorTr(err)}")
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applyRedEye(docX: Float, docY: Float) {
    val s = _uiState.value
    paintExecutor.execute {
        runCatching {
            val info = engine.applyRedEye(docX, docY, s.redEyePupilSize, s.redEyeDarken)
            _uiState.update { it.copy(docInfo = info) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Kırmızı göz giderildi")
        }.onFailure { err ->
            showStatus("Kırmızı göz: ${translateEngineErrorTr(err)}")
        }
    }
}

fun EditorViewModel.updateProxyContentAwareFill(
    sampling: String,
    colorAdaptation: String,
    rotationAdaptation: String,
    scale: Boolean,
    mirror: Boolean,
    sampleAllLayers: Boolean,
    output: String
) {
    enqueueProxyJob(
        ProxyJob.ContentAwareFill(sampling, colorAdaptation, rotationAdaptation, scale, mirror, sampleAllLayers, output)
    )
}

fun EditorViewModel.applyContentAwareFill(
    sampling: String,
    colorAdaptation: String,
    rotationAdaptation: String,
    scale: Boolean,
    mirror: Boolean,
    sampleAllLayers: Boolean,
    output: String
) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyContentAwareFill(
                sampling, colorAdaptation, rotationAdaptation, scale, mirror, sampleAllLayers, output
            )
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("İçerik duyarlı dolgu uygulandı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("İçerik dolgu: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applyContentAwareMove(
    dx: Float,
    dy: Float,
    mode: String,
    structure: Int,
    color: Int,
    scalePct: Float,
    rotateDeg: Float,
    sampleAllLayers: Boolean
, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyContentAwareMove(
                dx, dy, mode,
                structure.coerceIn(1, 7).toUByte(),
                color.coerceIn(0, 10).toUByte(),
                scalePct, scalePct, rotateDeg, sampleAllLayers
            )
            val layers = engine.getLayers()
            val bounds = readSelectionBoundsSafe("EditorDrawRetouchActions")
            _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = bounds, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus(if (mode == "extend") "İçerik duyarlı çoğaltıldı" else "İçerik duyarlı taşındı", 1800L)
                        viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Akıllı taşıma: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyContentAwareScale(scaleX: Float, scaleY: Float, amount: Float, protectSkinTones: Boolean) {
    enqueueProxyJob(
        ProxyJob.ContentAwareScale(
            kotlin.math.round(scaleX),
            kotlin.math.round(scaleY),
            kotlin.math.round(amount),
            protectSkinTones
        )
    )
}

fun EditorViewModel.applyContentAwareScale(scaleX: Float, scaleY: Float, amount: Float, protectSkinTones: Boolean) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyContentAwareScale(scaleX, scaleY, amount, protectSkinTones)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("İçerik duyarlı ölçekleme uygulandı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Akıllı ölçekleme: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyContentAwareMove(
    dx: Float,
    dy: Float,
    mode: String,
    structure: Int,
    color: Int,
    scalePct: Float,
    rotateDeg: Float,
    sampleAllLayers: Boolean
) {
    enqueueProxyJob(
        ProxyJob.ContentAwareMove(
            kotlin.math.round(dx),
            kotlin.math.round(dy),
            mode,
            structure.coerceIn(1, 7),
            color.coerceIn(0, 10),
            kotlin.math.round(scalePct),
            kotlin.math.round(rotateDeg),
            sampleAllLayers
        )
    )
}

fun EditorViewModel.setSymmetryMode(mode: String, rotationDeg: Float = 0f) {
    paintExecutor.execute {
        runCatching {
            val active = engine.setSymmetryMode(mode, rotationDeg)
            _uiState.update { it.copy(symmetryMode = active) }
            NativeSurfaceBridge.nativeRenderFrame()
            val lbl = when (active) {
                "vertical" -> "Simetri: Dikey"
                "horizontal" -> "Simetri: Yatay"
                "dual" -> "Simetri: Çift Eksen"
                "diagonal" -> "Simetri: Çapraz"
                else -> "Simetri kapatıldı"
            }
            showStatus(lbl, 1500L)
        }.onFailure { err ->
            showStatus("Simetri hatası: ${translateEngineErrorTr(err)}", 2200L)
        }
    }
}

fun EditorViewModel.applyMagicEraser(docX: Float, docY: Float) {
    val s = _uiState.value
    paintExecutor.execute {
        runCatching {
            val info = engine.applyMagicEraser(
                docX, docY, s.magicEraserTolerance, s.magicEraserContiguous, s.magicEraserSampleAll, s.brushOpacity
            )
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Sihirli silgi uygulandı", 1400L)
        }.onFailure { err ->
            showStatus("Sihirli silgi: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.applyBackgroundEraser(samples: List<StrokeSample>) {
    if (samples.isEmpty()) return
    val s = _uiState.value
    paintExecutor.execute {
        runCatching {
            val info = engine.applyBackgroundEraser(
                samples, s.brushSize, s.brushHardness, s.bgEraserTolerance, s.bgEraserLimits, s.bgEraserProtectFg
            )
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
        }.onFailure { err ->
            showStatus("Arka plan silgisi: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.applyAdjustmentBrush(samples: List<StrokeSample>) {
    if (samples.isEmpty()) return
    val s = _uiState.value
    paintExecutor.execute {
        runCatching {
            val info = engine.applyAdjustmentBrush(
                samples, s.adjBrushKind, s.adjBrushSubtract, s.brushSize, s.brushHardness, s.brushOpacity
            )
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus(if (s.adjBrushSubtract) "Ayar maskesinden silindi" else "Ayar fırçası uygulandı", 1400L)
        }.onFailure { err ->
            showStatus("Ayar fırçası: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.applyHistoryBrush(samples: List<StrokeSample>) {
    if (samples.isEmpty()) return
    val s = _uiState.value
    paintExecutor.execute {
        runCatching {
            val info = engine.applyHistoryBrush(samples, s.brushSize, s.brushHardness, s.brushOpacity)
            _uiState.update { it.copy(docInfo = info) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
        }.onFailure { err ->
            showStatus("Geçmiş fırçası: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.applyArtHistoryBrush(samples: List<StrokeSample>) {
    if (samples.isEmpty()) return
    val s = _uiState.value
    paintExecutor.execute {
        runCatching {
            val info = engine.applyArtHistoryBrush(
                samples, s.brushSize, s.brushHardness, s.brushOpacity,
                s.artHistoryStyle, s.artHistoryArea, s.artHistoryTolerance
            )
            _uiState.update { it.copy(docInfo = info) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
        }.onFailure { err ->
            showStatus("Sanat geçmişi: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.startPickHealingSource() {
    _uiState.update { it.copy(activeTool = ActiveTool.HEALING_BRUSH, pickingCloneSource = true) }
    showStatus("Kaynak doku noktasına dokun", 2000L)
}

fun EditorViewModel.applyHealingBrush(samples: List<StrokeSample>) {
    if (samples.isEmpty()) return
    val s = _uiState.value
    val src = s.cloneSourceDoc
    if (src == null) {
        _uiState.update { it.copy(pickingCloneSource = true) }
        showStatus("Önce fotoğraf üzerinde kaynak doku noktasına dokun", 2200L)
        return
    }
    paintExecutor.execute {
        runCatching {
            val info = engine.applyHealingBrushPro(samples, s.brushSize, s.brushHardness, src.first, src.second, s.healingAligned, s.healingSampleLayer, s.healingMode)
            _uiState.update { it.copy(docInfo = info) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
        }.onFailure { err ->
            showStatus("Düzeltme fırçası: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.onLiquifyStartPro(tool: String, size: Float, pressure: Float, density: Float, rate: Float, docX: Float, docY: Float) {
    paintExecutor.execute {
        runCatching {
            engine.liquifyStrokeBeginPro(tool, size, pressure, density, rate, docX, docY)
            val hist = engine.getLiquifyHistoryState()
            _uiState.update { it.copy(liquifyCanUndo = hist.canUndo, liquifyCanRedo = hist.canRedo) }
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.setLiquifyPinEdges(pin: Boolean) {
    paintExecutor.execute {
        runCatching {
            engine.setLiquifyPinEdges(pin)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.liquifyMaskAction(action: String) {
    paintExecutor.execute {
        runCatching {
            val hist = engine.liquifyMaskAction(action)
            _uiState.update { it.copy(liquifyCanUndo = hist.canUndo, liquifyCanRedo = hist.canRedo) }
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.liquifyReconstructAll(amountPct: Float) {
    paintExecutor.execute {
        runCatching {
            val hist = engine.liquifyReconstructAll(amountPct)
            _uiState.update { it.copy(liquifyCanUndo = hist.canUndo, liquifyCanRedo = hist.canRedo) }
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.liquifyLassoMask(points: List<StrokeSample>, freeze: Boolean) {
    if (points.size < 3) return
    paintExecutor.execute {
        runCatching {
            val hist = engine.liquifyLassoMask(points, freeze)
            _uiState.update { it.copy(liquifyCanUndo = hist.canUndo, liquifyCanRedo = hist.canRedo) }
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.updateCloneSourcePro(
    slot: Int = _uiState.value.cloneSlot,
    scale: Float = _uiState.value.cloneScale,
    angle: Float = _uiState.value.cloneAngle,
    flipH: Boolean = _uiState.value.cloneFlipH,
    flipV: Boolean = _uiState.value.cloneFlipV,
    overlay: Boolean = _uiState.value.cloneOverlay,
    aligned: Boolean = _uiState.value.cloneAligned,
    sampleLayer: String = _uiState.value.cloneSampleLayer,
    blendMode: String = _uiState.value.cloneBlendMode
) {
    _uiState.update {
        it.copy(
            cloneSlot = slot.coerceIn(0, 4),
            cloneScale = scale.coerceIn(25f, 300f),
            cloneAngle = angle.coerceIn(-180f, 180f),
            cloneFlipH = flipH,
            cloneFlipV = flipV,
            cloneOverlay = overlay,
            cloneAligned = aligned,
            cloneSampleLayer = sampleLayer,
            cloneBlendMode = blendMode
        )
    }
    paintExecutor.execute {
        runCatching {
            engine.configureCloneSource(slot.toUInt(), scale, scale, angle, flipH, flipV, overlay, 50f)
        }
    }
}

fun EditorViewModel.resetCloneSourceTransform() {
    val slot = _uiState.value.cloneSlot
    _uiState.update { it.copy(cloneScale = 100f, cloneAngle = 0f, cloneFlipH = false, cloneFlipV = false) }
    paintExecutor.execute {
        runCatching { engine.resetCloneSourceTransform(slot.toUInt()) }
    }
}

fun EditorViewModel.updateHealingPro(aligned: Boolean = _uiState.value.healingAligned, sampleLayer: String = _uiState.value.healingSampleLayer, mode: String = _uiState.value.healingMode) {
    _uiState.update { it.copy(healingAligned = aligned, healingSampleLayer = sampleLayer, healingMode = mode, healingSampleAll = sampleLayer != "current") }
}

fun EditorViewModel.updateSpotHealPro(type: String = _uiState.value.spotHealType, sampleAll: Boolean = _uiState.value.spotHealSampleAll) {
    _uiState.update { it.copy(spotHealType = type, spotHealSampleAll = sampleAll) }
}

fun EditorViewModel.updatePatchPro(contentAware: Boolean = _uiState.value.patchContentAware, structure: Int = _uiState.value.patchStructure, color: Int = _uiState.value.patchColor, sampleAll: Boolean = _uiState.value.patchSampleAll) {
    _uiState.update { it.copy(patchContentAware = contentAware, patchStructure = structure.coerceIn(1, 7), patchColor = color.coerceIn(0, 10), patchSampleAll = sampleAll) }
}

fun EditorViewModel.updateRetouchPro(
    range: String = _uiState.value.retouchRange,
    protectTones: Boolean = _uiState.value.retouchProtectTones,
    fingerPainting: Boolean = _uiState.value.smudgeFingerPainting,
    protectDetail: Boolean = _uiState.value.sharpenProtectDetail,
    sampleAll: Boolean = _uiState.value.retouchSampleAll
) {
    _uiState.update {
        it.copy(
            retouchRange = range,
            retouchProtectTones = protectTones,
            smudgeFingerPainting = fingerPainting,
            sharpenProtectDetail = protectDetail,
            retouchSampleAll = sampleAll
        )
    }
}

fun EditorViewModel.updateProxyContentAwareFillPro(
    sampling: String, colorAdaptation: String, rotationAdaptation: String,
    scale: Boolean, mirror: Boolean, sampleAllLayers: Boolean,
    strokes: List<CafSamplingStrokeInput>
) {
    enqueueProxyJob(ProxyJob.ContentAwareFillPro(sampling, colorAdaptation, rotationAdaptation, scale, mirror, sampleAllLayers, strokes))
}

fun EditorViewModel.applyContentAwareFillPro(
    sampling: String, colorAdaptation: String, rotationAdaptation: String,
    scale: Boolean, mirror: Boolean, sampleAllLayers: Boolean, output: String,
    strokes: List<CafSamplingStrokeInput>
, onSuccess: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyContentAwareFillPro(sampling, colorAdaptation, rotationAdaptation, scale, mirror, sampleAllLayers, output, strokes)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("İçeriğe Uygun Dolgu uygulandı", 2200L)
                        viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Dolgu hatası: ${translateEngineErrorTr(err)}", 3200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyContentAwareScalePro(
    scaleX: Float, scaleY: Float, amount: Float, protectSkinTones: Boolean,
    protectStrokes: List<CafSamplingStrokeInput>
) {
    enqueueProxyJob(ProxyJob.ContentAwareScalePro(scaleX, scaleY, amount, protectSkinTones, protectStrokes))
}

fun EditorViewModel.applyContentAwareScalePro(
    scaleX: Float, scaleY: Float, amount: Float, protectSkinTones: Boolean,
    protectStrokes: List<CafSamplingStrokeInput>
, onSuccess: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyContentAwareScalePro(scaleX, scaleY, amount, protectSkinTones, protectStrokes)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("İçeriğe Uygun Ölçek uygulandı", 2200L)
                        viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Ölçekleme hatası: ${translateEngineErrorTr(err)}", 3200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applyStrokePro(
    widthPx: Float, colorHex: String, location: String,
    opacityPct: Float, blendMode: String,
    onSuccess: () -> Unit = {}
) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyStrokePro(widthPx, colorHex, location, opacityPct, blendMode)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Kontur (${widthPx.toInt()} px) uygulandı", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Kontur hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyStrokePro(widthPx: Float, colorHex: String, location: String, opacityPct: Float, blendMode: String) {
    enqueueProxyJob(ProxyJob.StrokePro(widthPx, colorHex, location, opacityPct, blendMode))
}

fun EditorViewModel.importBrushAbrFromUri(context: Context, uri: Uri, onDone: () -> Unit = {}) {
    viewModelScope.launch(Dispatchers.IO) {
        try {
            _uiState.update { it.copy(isBusy = true) }
            runCatching {
                val bytes = readUriBytesBounded(
                    contentResolver = context.contentResolver,
                    uri = uri,
                    maxBytes = 32 * 1024 * 1024,
                    label = ".abr fırça dosyası"
                )
                val fileName = uri.lastPathSegment?.substringAfterLast('/')?.ifBlank { "custom.abr" } ?: "custom.abr"
                val imported = runOnEngineBlocking { engine.importAbrBytes(fileName, bytes) }
                _uiState.update { it.copy(brushPresets = imported) }
                showStatus(".abr fırça paketi yüklendi (${imported.size} fırça)", 2800L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                android.util.Log.w("EditorDrawRetouchActions", "importBrushAbrFromUri failed", err)
                showStatus(".abr yükleme hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.listBrushPresetsAsync(onResult: (List<Triple<String, Boolean, String>>) -> Unit) {
    paintExecutor.execute {
        val out = mutableListOf<Triple<String, Boolean, String>>()
        runCatching {
            val root = org.json.JSONObject(engine.listBrushPresetsJson())
            val arr = root.optJSONArray("presets")
            if (arr != null) {
                for (i in 0 until arr.length()) {
                    val obj = arr.optJSONObject(i) ?: continue
                    val nm = obj.optString("name", "").trim()
                    val builtin = obj.optBoolean("builtin", true)
                    val tip = obj.optString("tip", "round")
                    if (nm.isNotBlank()) out.add(Triple(nm, builtin, tip))
                }
            }
        }.onFailure { err ->
            showStatus("Fırça listesi okunamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
        val ordered = out.filter { !it.second } + out.filter { it.second }
        viewModelScope.launch(Dispatchers.Main) { onResult(ordered) }
    }
}

internal fun EditorViewModel.syncBrushUiFromJson(
    obj: org.json.JSONObject,
    presetName: String? = null,
    clearPreset: Boolean = false,
    switchToBrush: Boolean = false
) {
    val brushObj = obj.optJSONObject("brush") ?: obj
    _uiState.update { cur ->
        val sz = if (brushObj.has("size")) brushObj.optDouble("size", cur.brushSize.toDouble()).toFloat().coerceIn(1f, 1000f) else cur.brushSize
        val hd = if (brushObj.has("hardness")) brushObj.optDouble("hardness", cur.brushHardness.toDouble()).toFloat().coerceIn(0f, 1f) else cur.brushHardness
        val op = if (brushObj.has("opacity")) {
            val r = brushObj.optDouble("opacity", cur.brushOpacity.toDouble()).toFloat()
            (if (r > 1.0f) r / 100f else r).coerceIn(0.01f, 1f)
        } else cur.brushOpacity
        val fl = if (brushObj.has("flow")) {
            val r = brushObj.optDouble("flow", cur.brushFlow.toDouble()).toFloat()
            (if (r > 1.0f) r / 100f else r).coerceIn(0.01f, 1f)
        } else cur.brushFlow
        val sp = if (brushObj.has("spacing")) brushObj.optDouble("spacing", cur.brushSpacing.toDouble()).toFloat().coerceIn(0.05f, 2.0f) else cur.brushSpacing

        val scatObj = brushObj.optJSONObject("scattering")
        val sc = when {
            scatObj?.optBoolean("enabled", true) == false -> 0f
            scatObj?.optJSONObject("scatter")?.has("jitter") == true ->
                scatObj.optJSONObject("scatter")!!.optDouble("jitter", cur.brushScatter.toDouble()).toFloat().coerceIn(0f, 5f)
            scatObj?.has("scatter") == true ->
                scatObj.optDouble("scatter", cur.brushScatter.toDouble()).toFloat().coerceIn(0f, 5f)
            else -> cur.brushScatter
        }
        val shapeObj = brushObj.optJSONObject("shapeDynamics")
        val szJit = if (shapeObj?.optBoolean("enabled", true) == false) 0f else shapeObj?.optJSONObject("size")?.let {
            if (it.has("jitter")) it.optDouble("jitter", cur.brushSizeJitter.toDouble()).toFloat().coerceIn(0f, 1f) else null
        } ?: cur.brushSizeJitter
        val angJit = if (shapeObj?.optBoolean("enabled", true) == false) 0f else shapeObj?.optJSONObject("angle")?.let {
            if (it.has("jitter")) it.optDouble("jitter", cur.brushAngleJitter.toDouble()).toFloat().coerceIn(0f, 1f) else null
        } ?: cur.brushAngleJitter
        val transferObj = brushObj.optJSONObject("transfer")
        val opJit = if (transferObj?.optBoolean("enabled", true) == false) 0f else transferObj?.optJSONObject("opacity")?.let {
            if (it.has("jitter")) it.optDouble("jitter", cur.brushOpacityJitter.toDouble()).toFloat().coerceIn(0f, 1f) else null
        } ?: cur.brushOpacityJitter

        val nextTool = if (switchToBrush && cur.activeTool != ActiveTool.BRUSH && cur.activeTool != ActiveTool.ERASER) {
            ActiveTool.BRUSH
        } else cur.activeTool

        val nextPreset = when {
            clearPreset -> null
            presetName != null -> presetName
            else -> cur.activeBrushPresetName
        }

        cur.copy(
            brushSize = sz,
            brushHardness = hd,
            brushOpacity = op,
            brushFlow = fl,
            brushSpacing = sp,
            brushScatter = sc,
            brushSizeJitter = szJit,
            brushAngleJitter = angJit,
            brushOpacityJitter = opJit,
            activeTool = nextTool,
            activeBrushPresetName = nextPreset
        )
    }
}

fun EditorViewModel.selectBrushPresetPro(name: String, onSynced: ((org.json.JSONObject) -> Unit)? = null) {
    if (name.isBlank()) return
    paintExecutor.execute {
        runCatching {
            val raw = engine.selectBrushPresetPro(name)
            val obj = runCatching { org.json.JSONObject(raw) }.getOrNull()
                ?: runCatching { org.json.JSONObject(engine.getBrushSettingsJson()) }.getOrNull()
                ?: org.json.JSONObject()
            syncBrushUiFromJson(obj, presetName = name, switchToBrush = true)
            showStatus("Fırça seçildi: '$name'", 1800L)
            if (onSynced != null) {
                viewModelScope.launch(Dispatchers.Main) { onSynced(obj) }
            }
        }.onFailure { err ->
            showStatus("Fırça seçilemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.importBrushImageFromUri(context: Context, uri: Uri, onDone: () -> Unit = {}) {
    viewModelScope.launch(Dispatchers.IO) {
        _uiState.update { it.copy(isBusy = true) }
        runCatching {
            val decoded = context.contentResolver.openInputStream(uri)?.use {
                android.graphics.BitmapFactory.decodeStream(it)
            } ?: error("Fırça görseli açılamadı")
            val maxSide = 1024
            val scaled = if (decoded.width > maxSide || decoded.height > maxSide) {
                val scale = maxSide.toFloat() / maxOf(decoded.width, decoded.height).toFloat()
                val nw = (decoded.width * scale).toInt().coerceAtLeast(1)
                val nh = (decoded.height * scale).toInt().coerceAtLeast(1)
                val sBmp = android.graphics.Bitmap.createScaledBitmap(decoded, nw, nh, true)
                if (sBmp !== decoded) decoded.recycle()
                sBmp
            } else {
                decoded
            }
            val bytes = try {
                java.io.ByteArrayOutputStream().use { bos ->
                    scaled.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, bos)
                    bos.toByteArray()
                }
            } finally {
                scaled.recycle()
            }
            val fut = java.util.concurrent.CompletableFuture<Pair<String, String?>>()
            paintExecutor.execute {
                try {
                    val importedRaw = engine.importBrushImageBytes(bytes, "custom_brush.png", "Görsel Fırça")
                    val brushRaw = runCatching { engine.getBrushSettingsJson() }.getOrNull()
                    fut.complete(importedRaw to brushRaw)
                } catch (t: Throwable) {
                    fut.completeExceptionally(t)
                }
            }
            val (raw, brushRaw) = try { fut.get() } catch (e: java.util.concurrent.ExecutionException) { throw (e.cause ?: e) }
            val nm = runCatching { org.json.JSONObject(raw).optString("name", "Görsel Fırça") }.getOrDefault("Görsel Fırça")
            if (!brushRaw.isNullOrBlank()) {
                runCatching { org.json.JSONObject(brushRaw) }.getOrNull()?.let { obj ->
                    syncBrushUiFromJson(obj, presetName = nm, switchToBrush = true)
                }
            }
            _uiState.update { it.copy(isBusy = false, activeBrushPresetName = nm) }
            showStatus("Görselden fırça ucu oluşturuldu: '$nm'", 2600L)
            withContext(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Görsel fırça hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.rotateBrushTipPro(degrees: Float) {
    paintExecutor.execute {
        runCatching {
            engine.rotateBrushTipPro(degrees)
            showStatus("Fırça ucu ${if (degrees >= 0) "+" else ""}${degrees.toInt()}° döndürüldü", 1600L)
        }.onFailure { err ->
            showStatus("Fırça döndürülemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.applyPatternStampStroke(
    samples: List<StrokeSample>,
    patternId: String,
    scale: Float,
    angle: Float,
    aligned: Boolean,
    impressionist: Boolean
) {
    if (samples.isEmpty()) return
    val cur = _uiState.value
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            invalidateProxyQueue()
            runCatching {
                val info = engine.applyPatternStampStroke(
                    samples,
                    patternId,
                    scale,
                    angle,
                    aligned,
                    impressionist,
                    cur.brushSize,
                    cur.brushHardness,
                    cur.brushOpacity,
                    "normal"
                )
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Desen damgası hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.stampVisiblePro() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            invalidateProxyQueue()
            runCatching {
                val info = engine.stampVisiblePro()
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Görünür katmanlar yeni katmana damgalandı (Stamp Visible)", 2400L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Görünürleri damgalama hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.stampDownPro() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            invalidateProxyQueue()
            runCatching {
                val info = engine.stampDownPro()
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Aktif katman alta damgalandı (Stamp Down)", 2200L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Alta damgalama hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.listCloneSourcesAsync(onResult: (List<CloneSourceSlotInfo>) -> Unit) {
    paintExecutor.execute {
        val list = runCatching {
            val raw = engine.listCloneSourcesJson()
            val root = org.json.JSONObject(raw)
            val activeIdx = root.optInt("active", _uiState.value.cloneSlot)
            val arr = root.optJSONArray("sources") ?: return@runCatching emptyList()
            buildList {
                for (i in 0 until arr.length()) {
                    val o = arr.optJSONObject(i) ?: continue
                    val scArr = o.optJSONArray("scale")
                    val scX = scArr?.optDouble(0, 100.0)?.toInt() ?: o.optDouble("width", 100.0).toInt()
                    val rot = o.optDouble("rotation", 0.0).toInt()
                    val hasOff = !o.isNull("offset") || scX != 100 || rot != 0 || o.optBoolean("flipH", false) || o.optBoolean("flipV", false)
                    add(
                        CloneSourceSlotInfo(
                            index = i,
                            hasOffset = hasOff,
                            scaleX = scX.coerceIn(10, 400),
                            rotationDeg = rot.coerceIn(-180, 180),
                            isActive = i == activeIdx
                        )
                    )
                }
            }
        }.onFailure { err ->
            showStatus("Klon kaynakları okunamadı: ${translateEngineErrorTr(err)}", 3600L)
        }.getOrDefault(emptyList())
        viewModelScope.launch(Dispatchers.Main) { onResult(list) }
    }
}

fun EditorViewModel.dismissPaintRecoveryHint() {
    _uiState.update { it.copy(paintRecoveryHint = null) }
}

fun EditorViewModel.triggerPaintRecoveryHint(reason: String) {
    _uiState.update { it.copy(paintRecoveryHint = reason) }
}

fun EditorViewModel.applyPaintEraserStroke(samples: List<StrokeSample>) {
    if (samples.isEmpty()) return
    invalidateProxyQueue()
    val s = _uiState.value
    _uiState.update { it.copy(isBusy = true, paintRecoveryHint = null) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyPaintEraserStroke(samples, s.brushSize, s.brushHardness, s.brushOpacity)
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
            }.onFailure { err ->
                val msg = translateEngineErrorTr(err)
                _uiState.update {
                    it.copy(
                        isBusy = false,
                        paintRecoveryHint = if (msg.contains("kilitli", true) || msg.contains("raster", true)) msg else it.paintRecoveryHint
                    )
                }
                showStatus("Boya silgisi uygulanamadı: $msg", 3600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.mixerBrushLoadColorPro(colorHex: String? = null) {
    paintExecutor.execute {
        runCatching {
            engine.mixerBrushLoadColorPro(colorHex)
            showActionHud("Karıştırıcı fırçaya boya yüklendi")
        }.onFailure { err ->
            showStatus("Karıştırıcı boya yükleme hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
    }
}

fun EditorViewModel.mixerBrushLoadFromCanvasPro(x: Float, y: Float, sampleAllLayers: Boolean = true) {
    paintExecutor.execute {
        runCatching {
            engine.mixerBrushLoadFromCanvasPro(x, y, sampleAllLayers)
            showActionHud("Tuvalden boya alındı")
        }.onFailure { err ->
            showStatus("Tuvalden boya alma hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
    }
}

fun EditorViewModel.mixerBrushCleanPro() {
    paintExecutor.execute {
        runCatching {
            engine.mixerBrushCleanPro()
            showActionHud("Karıştırıcı fırça temizlendi")
        }.onFailure { err ->
            showStatus("Fırça temizleme hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
    }
}

fun EditorViewModel.mixerBrushSampleStrokePro(samples: List<StrokeSample>, size: Float, sampleAllLayers: Boolean = true) {
    if (samples.isEmpty()) return
    paintExecutor.execute {
        runCatching {
            engine.mixerBrushSampleStrokePro(samples, size, sampleAllLayers)
            showActionHud("Fırça dokusu tuvalden örneklendi")
        }.onFailure { err ->
            showStatus("Karıştırıcı örnekleme hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
    }
}

fun EditorViewModel.mixerBrushTogglePro(setting: String, on: Boolean? = null, onResult: ((Boolean) -> Unit)? = null) {
    paintExecutor.execute {
        runCatching {
            val nextVal = engine.mixerBrushTogglePro(setting, on)
            if (onResult != null) {
                viewModelScope.launch(Dispatchers.Main) { onResult(nextVal) }
            }
        }.onFailure { err ->
            showStatus("Karıştırıcı ayar hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
    }
}

fun EditorViewModel.saveBrushPresetPro(
    name: String,
    captureSize: Boolean = true,
    toolSettings: Boolean = true,
    captureColor: Boolean = false,
    onDone: (() -> Unit)? = null
) {
    paintExecutor.execute {
        runCatching {
            engine.saveBrushPresetPro(name, captureSize, toolSettings, captureColor)
            showActionHud("Fırça önayarı kaydedildi: $name")
            if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Fırça kaydetme hatası: ${translateEngineErrorTr(err)}", 3200L)
        }
    }
}

fun EditorViewModel.updateBrushPresetPro(name: String? = null, onDone: (() -> Unit)? = null) {
    paintExecutor.execute {
        runCatching {
            engine.updateBrushPresetPro(name)
            showActionHud("Fırça önayarı güncellendi")
            if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Fırça güncelleme hatası: ${translateEngineErrorTr(err)}", 3200L)
        }
    }
}

fun EditorViewModel.renameBrushPresetPro(name: String, newName: String, onDone: (() -> Unit)? = null) {
    paintExecutor.execute {
        runCatching {
            engine.renameBrushPresetPro(name, newName)
            showActionHud("Fırça yeniden adlandırıldı: $newName")
            if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Fırça adlandırma hatası: ${translateEngineErrorTr(err)}", 3200L)
        }
    }
}

fun EditorViewModel.deleteBrushPresetPro(name: String, onDone: (() -> Unit)? = null) {
    paintExecutor.execute {
        runCatching {
            engine.deleteBrushPresetPro(name)
            showActionHud("Fırça önayarı silindi")
            if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Fırça silme hatası: ${translateEngineErrorTr(err)}", 3200L)
        }
    }
}

fun EditorViewModel.moveBrushPresetPro(
    name: String,
    targetGroup: String? = null,
    beforeName: String? = null,
    onDone: (() -> Unit)? = null
) {
    paintExecutor.execute {
        runCatching {
            engine.moveBrushPresetPro(name, targetGroup, beforeName)
            showActionHud("Fırça taşındı")
            if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Fırça taşıma hatası: ${translateEngineErrorTr(err)}", 3200L)
        }
    }
}

fun EditorViewModel.brushPresetGroupActionPro(
    action: String,
    group: String,
    newNameOrTarget: String? = null,
    onDone: (() -> Unit)? = null
) {
    paintExecutor.execute {
        runCatching {
            engine.brushPresetGroupActionPro(action, group, newNameOrTarget)
            showActionHud("Fırça grubu güncellendi")
            if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Fırça grubu hatası: ${translateEngineErrorTr(err)}", 3200L)
        }
    }
}

fun EditorViewModel.getBrushSettingsJsonAsync(onResult: (String) -> Unit) {
    paintExecutor.execute {
        runCatching {
            val json = engine.getBrushSettingsJson()
            viewModelScope.launch(Dispatchers.Main) { onResult(json) }
        }.onFailure { err ->
            showStatus("Fırça okuma hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
    }
}

fun EditorViewModel.resetBrushSettingsPro(onResult: ((String) -> Unit)? = null) {
    paintExecutor.execute {
        runCatching {
            val json = engine.resetBrushSettingsPro()
            runCatching { org.json.JSONObject(json) }.getOrNull()?.let { obj ->
                syncBrushUiFromJson(obj, clearPreset = true)
            }
            showActionHud("Fırça varsayılana sıfırlandı")
            if (onResult != null) viewModelScope.launch(Dispatchers.Main) { onResult(json) }
        }.onFailure { err ->
            showStatus("Fırça sıfırlama hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
    }
}

fun EditorViewModel.nextUniqueStampBrushName(base: String = "İmza Damga"): String {
    stampBrushSeq += 1
    val ts = java.text.SimpleDateFormat("HHmmss", java.util.Locale.US).format(java.util.Date())
    return "$base $ts-$stampBrushSeq"
}

fun EditorViewModel.defineBrushFromSelectionPro(name: String, onDefined: (String) -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val savedName = engine.defineBrushFromSelectionPro(name)
                val brushRaw = runCatching { engine.getBrushSettingsJson() }.getOrNull()
                if (!brushRaw.isNullOrBlank()) {
                    runCatching { org.json.JSONObject(brushRaw) }.getOrNull()?.let { obj ->
                        syncBrushUiFromJson(obj, presetName = savedName, switchToBrush = true)
                    }
                }
                _uiState.update {
                    it.copy(
                        activeBrushPresetName = savedName,
                        isBusy = false
                    )
                }
                showActionHud("Fırça/damga oluşturuldu: $savedName")
                viewModelScope.launch(Dispatchers.Main) { onDefined(savedName) }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Seçimden fırça oluşturulamadı: ${translateEngineErrorTr(err)}", 3400L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateBrushProEngineDynamics(
    smoothing: Float,
    pulledString: Boolean,
    roundness: Float,
    wetEdges: Boolean,
    noise: Boolean,
    hueJitter: Float,
    satJitter: Float,
    brightJitter: Float,
    dualEnabled: Boolean,
    dualSize: Float,
    dualScatter: Float
) {
    paintExecutor.execute {
        runCatching {
            engine.setBrushProEngineDynamics(
                smoothing = smoothing.coerceIn(0f, 1f),
                pulledString = pulledString,
                roundness = roundness.coerceIn(0.05f, 1f),
                wetEdges = wetEdges,
                noise = noise,
                hueJitter = hueJitter.coerceIn(0f, 1f),
                saturationJitter = satJitter.coerceIn(0f, 1f),
                brightnessJitter = brightJitter.coerceIn(0f, 1f),
                dualBrushEnabled = dualEnabled,
                dualBrushSize = dualSize.coerceIn(2f, 200f),
                dualBrushScatter = dualScatter.coerceIn(0f, 5f)
            )
        }.onFailure { err ->
            showStatus("Fırça motoru güncellenemedi: ${translateEngineErrorTr(err)}", 2800L)
        }
    }
}

fun EditorViewModel.setBrushTexturePatternPro(patternId: String, scale: Float, enabled: Boolean, silent: Boolean = false) {
    paintExecutor.execute {
        runCatching {
            engine.setBrushTexturePatternPro(patternId, scale, enabled)
            if (!silent) showStatus(if (enabled) "Fırça doku deseni aktif (%${scale.toInt()})" else "Fırça doku deseni kapatıldı", 2000L)
        }.onFailure { err ->
            showStatus("Fırça dokusu ayarlanamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.swapDualColorsPro() {
    paintExecutor.execute {
        runCatching {
            engine.setDualColorsPro(_uiState.value.colorHex, _uiState.value.bgColorHex)
            val root = org.json.JSONObject(engine.swapDualColorsPro())
            val fg = root.optString("foreground", _uiState.value.colorHex)
            val bg = root.optString("background", _uiState.value.bgColorHex)
            _uiState.update { it.copy(colorHex = fg, bgColorHex = bg) }
            showStatus("Ön / Arka renk değiştirildi ($fg / $bg)", 1800L)
        }.onFailure { err ->
            showStatus("Renk değiştirilemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.defaultDualColorsPro() {
    paintExecutor.execute {
        runCatching {
            val root = org.json.JSONObject(engine.defaultDualColorsPro())
            val fg = root.optString("foreground", "#000000")
            val bg = root.optString("background", "#FFFFFF")
            _uiState.update { it.copy(colorHex = fg, bgColorHex = bg) }
            showStatus("Varsayılan renkler: Siyah / Beyaz", 1800L)
        }.onFailure { err ->
            showStatus("Varsayılan renk hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}
