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
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.kastamonushop_ffi.StrokeSample
import androidx.compose.ui.graphics.ImageBitmap
import com.kastamonushop.app.data.QualitySettingsStore
import android.content.ContentResolver
import android.graphics.Matrix
import android.media.ExifInterface
import android.provider.OpenableColumns
import com.kastamonushop.app.data.QualityProfile
import uniffi.kastamonushop_ffi.getLastGpuError
import java.io.File
import uniffi.kastamonushop_ffi.LayerBoundsEntry
import com.kastamonushop.app.localizeStackModeTr
import com.kastamonushop.app.viewmodel.EditorViewModel.ProxyJob

fun EditorViewModel.refreshState() {
    paintExecutor.execute {
        runCatching {
            val info = engine.getDocumentInfo()
            val layers = engine.getLayers()
            val sel = engine.getSelectionBounds()
            _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = sel) }
            NativeSurfaceBridge.nativeRenderFrame()
            getLastGpuError()?.let { gpuErr -> showStatus(gpuErr, 6000L) }
        }.onFailure { err ->
            showStatus(err.message ?: "Bilinmeyen hata")
        }
    }
}

fun EditorViewModel.dismissCompareOriginal() {
    if (!_uiState.value.compareOriginal) return
    _uiState.update { it.copy(compareOriginal = false) }
    paintExecutor.execute {
        runCatching {
            engine.setCompareOriginal(false)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

// --- 60 FPS Exact Proxy Preview Engine ("Genel Güç") ---
internal fun EditorViewModel.runProxyBeginWithShield(block: (gen: Long) -> Unit) {
    dismissCompareOriginal()
    val gen = invalidateProxyQueue()
    proxyBusyJob?.cancel()
    val done = java.util.concurrent.atomic.AtomicBoolean(false)
    val busyJob = viewModelScope.launch(Dispatchers.Main.immediate) {
        delay(120L)
        if (!done.get() && gen == proxyGeneration.get()) {
            _uiState.update {
                if (!it.isBusy) it.copy(isBusy = true, busyProgress = null, busyLabel = "Önizleme hazırlanıyor...") else it
            }
        }
    }
    proxyBusyJob = busyJob
    paintExecutor.execute {
        try {
            if (gen != proxyGeneration.get()) return@execute
            runCatching {
                block(gen)
                if (gen == proxyGeneration.get()) NativeSurfaceBridge.nativeRenderFrame()
            }
        } finally {
            done.set(true)
            busyJob.cancel()
            viewModelScope.launch(Dispatchers.Main.immediate) {
                if (gen == proxyGeneration.get() || proxyBusyJob?.isActive != true) {
                    _uiState.update {
                        if (it.isBusy && it.busyLabel == "Önizleme hazırlanıyor...") {
                            it.copy(isBusy = false, busyProgress = null, busyLabel = "İşleniyor...")
                        } else {
                            it
                        }
                    }
                }
            }
        }
    }
}

fun EditorViewModel.beginLayerProxyPreview() {
    runProxyBeginWithShield { engine.beginLayerProxyPreview() }
}

fun EditorViewModel.beginProxyPreviewWithAdjustment(kind: String, paramsJson: String) {
    beginProxyPreview { engine.updateProxyAdjustment(kind, paramsJson) }
}

fun EditorViewModel.beginProxyPreviewWithCameraLight() {
    beginProxyPreview { engine.updateProxyCameraLight(0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f) }
}

fun EditorViewModel.updateProxyLayerEffect(kind: String, colorHex: String, size: Float, opacity: Float, distance: Float) {
    enqueueProxyJob(ProxyJob.LayerFx(kind, colorHex, size, opacity, distance))
}

fun EditorViewModel.updateProxyCameraLight(
    exposure: Float,
    shadows: Float,
    highlights: Float,
    vibrance: Float,
    temperature: Float,
    tint: Float,
    clarity: Float,
    dehaze: Float
) {
    enqueueProxyJob(ProxyJob.CameraLight(exposure, shadows, highlights, vibrance, temperature, tint, clarity, dehaze))
}

fun EditorViewModel.applyCameraLight(
    exposure: Float,
    shadows: Float,
    highlights: Float,
    vibrance: Float,
    temperature: Float,
    tint: Float,
    clarity: Float,
    dehaze: Float
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyCameraLight(
                exposure, shadows, highlights, vibrance, temperature, tint, clarity, dehaze
            )
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Kamera Işık uygulandı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Kamera Işık hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.smartRemoveBackground() {
    dismissCompareOriginal()
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.smartRemoveBackground()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = readSelectionBoundsSafe("EditorLayerActions"), isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Arka plan tek dokunuşla silindi", 2200L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus(err.message ?: "Arka plan silinemedi", 3000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.resetProxyPreview() {
    dismissCompareOriginal()
    _puppetMeshSegments.value = emptyList()
    val gen = invalidateProxyQueue()
    paintExecutor.execute {
        if (gen != proxyGeneration.get()) return@execute
        runCatching {
            engine.resetProxyPreview()
            if (gen == proxyGeneration.get()) NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.replayLastProxyPreview() {
    val job = lastReplayProxyJob
    val lambda = lastLambdaProxyBlock
    lastEnqueuedProxyJob = null
    if (job != null) {
        enqueueProxyJob(job)
    } else if (lambda != null) {
        launchLatestProxy(block = lambda)
    }
}

fun EditorViewModel.initQualityProfile(context: Context) {
    val loaded = QualitySettingsStore.load(context)
    val histLimit = QualitySettingsStore.loadHistoryLimit(context)
    _uiState.update { it.copy(qualityProfile = loaded, historyLimit = histLimit) }
    paintExecutor.execute {
        runCatching {
            engine.setProxyQuality(loaded.proxyMaxDim.toUInt())
            engine.setHistoryLimit(histLimit.toUInt())
        }
    }
}

fun EditorViewModel.setQualityProfile(context: Context, profile: QualityProfile) {
    QualitySettingsStore.save(context, profile)
    _uiState.update { it.copy(qualityProfile = profile) }
    paintExecutor.execute {
        runCatching { engine.setProxyQuality(profile.proxyMaxDim.toUInt()) }
    }
    showStatus("Önizleme kalitesi: ${profile.labelTr.substringBefore(" (")} (${profile.proxyMaxDim}px)", 2200L)
}

fun EditorViewModel.setCompareOriginalHold(active: Boolean) {
    if (_uiState.value.compareOriginal == active) return
    toggleCompareOriginal()
}

fun EditorViewModel.removeBackgroundPro(
    refine: Boolean,
    sampleAllLayers: Boolean,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching { engine.removeBackgroundPro(refine, sampleAllLayers) }
                .onSuccess { info ->
                    val layers = runCatching { engine.getLayers() }.getOrNull()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers ?: it.layers, allLayerBounds = bounds, isBusy = false) }
                    refreshLayerThumbnails(force = false)
                    showActionHud("Arka plan kaldırıldı (Maske)")
                    viewModelScope.launch(Dispatchers.Main) { onSuccess() }
                }
                .onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Arka plan kaldırılamadı: ${translateEngineErrorTr(err)}", 3600L)
                }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

internal fun EditorViewModel.copyUrisToTempFiles(
    context: android.content.Context,
    uris: List<android.net.Uri>,
    prefix: String,
    normalizeToFirstSize: Boolean = false,
    maxDim: Int = 2048
): List<java.io.File> {
    val dir = java.io.File(context.cacheDir, "parca10_in").apply { mkdirs() }
    val out = mutableListOf<java.io.File>()
    var targetW = 0
    var targetH = 0
    uris.forEachIndexed { idx, uri ->
        val rawBmp = runCatching {
            context.contentResolver.openInputStream(uri)?.use { android.graphics.BitmapFactory.decodeStream(it) }
        }.getOrNull() ?: return@forEachIndexed
        val w = rawBmp.width.coerceAtLeast(1)
        val h = rawBmp.height.coerceAtLeast(1)
        val scaled: android.graphics.Bitmap = if (normalizeToFirstSize && targetW > 0 && targetH > 0) {
            if (w != targetW || h != targetH) {
                android.graphics.Bitmap.createScaledBitmap(rawBmp, targetW, targetH, true)
            } else rawBmp
        } else {
            val maxSide = maxOf(w, h)
            if (maxSide > maxDim) {
                val ratio = maxDim.toFloat() / maxSide.toFloat()
                val nw = (w * ratio).toInt().coerceAtLeast(1)
                val nh = (h * ratio).toInt().coerceAtLeast(1)
                android.graphics.Bitmap.createScaledBitmap(rawBmp, nw, nh, true)
            } else rawBmp
        }
        if (targetW == 0) {
            targetW = scaled.width
            targetH = scaled.height
        }
        val f = java.io.File(dir, "${prefix}_${System.currentTimeMillis()}_${idx}.jpg")
        f.outputStream().use { os -> scaled.compress(android.graphics.Bitmap.CompressFormat.JPEG, 94, os) }
        if (scaled !== rawBmp) scaled.recycle()
        rawBmp.recycle()
        if (f.exists() && f.length() > 0L) out.add(f)
    }
    return out
}

internal fun EditorViewModel.buildMeshWarpJson(
    rect: List<Float>,
    cols: Int,
    rows: Int,
    points: List<Pair<Float, Float>>,
    interpolation: String
): String {
    // Convert user control grid (3x3 -> 2x2, 4x4 -> 3x3, 5x5 -> 4x4 cell-based patches)
    // Matches GPU drawBitmapMesh 1:1 with zero inner-point snap-back on apply.
    val patchC = (cols - 1).coerceAtLeast(1)
    val patchR = (rows - 1).coerceAtLeast(1)
    val bw = 3 * patchC + 1
    val bh = 3 * patchR + 1
    val bezPts = MutableList(bw * bh) { 0f to 0f }
    for (r in 0 until bh) {
        val cellR = (r / 3).coerceAtMost(patchR - 1)
        val tr = (r - cellR * 3) / 3f
        for (c in 0 until bw) {
            val cellC = (c / 3).coerceAtMost(patchC - 1)
            val tc = (c - cellC * 3) / 3f
            val p00 = points[cellR * cols + cellC]
            val p10 = points[cellR * cols + cellC + 1]
            val p01 = points[(cellR + 1) * cols + cellC]
            val p11 = points[(cellR + 1) * cols + cellC + 1]
            val topX = p00.first + (p10.first - p00.first) * tc
            val topY = p00.second + (p10.second - p00.second) * tc
            val botX = p01.first + (p11.first - p01.first) * tc
            val botY = p01.second + (p11.second - p01.second) * tc
            bezPts[r * bw + c] = (topX + (botX - topX) * tr) to (topY + (botY - topY) * tr)
        }
    }
    val us = org.json.JSONArray()
    for (i in 0..patchC) us.put(i.toDouble() / patchC.toDouble())
    val vs = org.json.JSONArray()
    for (i in 0..patchR) vs.put(i.toDouble() / patchR.toDouble())
    val ptsArr = org.json.JSONArray()
    bezPts.forEach { (x, y) -> ptsArr.put(org.json.JSONArray().put(x.toDouble()).put(y.toDouble())) }
    val rectArr = org.json.JSONArray()
    rect.forEach { rectArr.put(it.toDouble()) }
    val mesh = org.json.JSONObject().put("us", us).put("vs", vs).put("points", ptsArr)
    return org.json.JSONObject()
        .put("style", "custom")
        .put("rect", rectArr)
        .put("mesh", mesh)
        .put("interpolation", interpolation)
        .toString()
}

fun EditorViewModel.loadActiveLayerBoundsAsync(onResult: (FloatArray?) -> Unit) {
    paintExecutor.execute {
        val arr = runCatching {
            val b = engine.getActiveLayerBounds() ?: return@runCatching null
            floatArrayOf(b.x0.toFloat(), b.y0.toFloat(), b.x1.toFloat(), b.y1.toFloat())
        }.getOrNull()
        viewModelScope.launch(Dispatchers.Main) {
            onResult(arr)
        }
    }
}

fun EditorViewModel.refreshActiveLayerTransparencyAsync() {
    paintExecutor.execute {
        val hasAlpha = runCatching { engine.activeLayerHasTransparency() }.getOrDefault(true)
        _uiState.update { it.copy(activeLayerHasTransparency = hasAlpha) }
    }
}

fun EditorViewModel.listPatternsAsync(onResult: (List<Pair<String, String>>) -> Unit) {
    paintExecutor.execute {
        val list = runCatching {
            val raw = engine.listPatternsJson().trim()
            val arr = if (raw.startsWith("[")) {
                org.json.JSONArray(raw)
            } else {
                org.json.JSONObject(raw).optJSONArray("patterns") ?: org.json.JSONArray()
            }
            val items = mutableListOf<Pair<String, String>>()
            for (i in 0 until arr.length()) {
                val obj = arr.optJSONObject(i) ?: continue
                val id = obj.optString("id").ifBlank { obj.optString("name") }
                val name = obj.optString("name").ifBlank { id }
                if (id.isNotBlank()) items.add(id to name)
            }
            items
        }.getOrDefault(emptyList())
        viewModelScope.launch(Dispatchers.Main) { onResult(list) }
    }
}

fun EditorViewModel.definePatternPro(name: String, onDone: (String?) -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            val raw = engine.definePatternPro(name)
            val obj = runCatching { org.json.JSONObject(raw) }.getOrNull()
            val newId = obj?.optString("pattern")?.takeIf { it.isNotBlank() }
                ?: obj?.optString("id")?.takeIf { it.isNotBlank() }
                ?: name
            showStatus("'$name' deseni kütüphaneye kaydedildi", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onDone(newId) }
        }.onFailure { err ->
            showStatus("Desen tanımlama hatası: ${translateEngineErrorTr(err)}", 2800L)
            viewModelScope.launch(Dispatchers.Main) { onDone(null) }
        }
    }
}

fun EditorViewModel.deletePatternPro(patternId: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.deletePatternPro(patternId)
            showStatus("Desen silindi", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Desen silinemedi: ${translateEngineErrorTr(err)}", 2600L)
        }
    }
}

fun EditorViewModel.updateProxyPatternFillPro(
    patternId: String, scalePct: Float, angleDeg: Float,
    phaseX: Float, phaseY: Float, opacity: Float
) {
    launchLatestProxy(24L) {
        runCatching {
            engine.updateProxyPatternFillPro(patternId, scalePct, angleDeg, phaseX, phaseY, opacity)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.applyPatternFillPro(
    patternId: String, scalePct: Float, angleDeg: Float,
    phaseX: Float, phaseY: Float, opacity: Float,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyPatternFillPro(patternId, scalePct, angleDeg, phaseX, phaseY, opacity)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Desen dolgu katmanı eklendi", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Desen dolgu hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyRadialArrayPro(count: Int, radiusPx: Float, startAngleDeg: Float, rotateCopies: Boolean) {
    launchLatestProxy(0L) {
        runCatching {
            engine.updateProxyRadialArrayPro(count.coerceIn(2, 24).toUInt(), radiusPx, startAngleDeg, rotateCopies)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.applyRadialArrayPro(count: Int, radiusPx: Float, startAngleDeg: Float, rotateCopies: Boolean, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyRadialArrayPro(count.coerceIn(2, 24).toUInt(), radiusPx, startAngleDeg, rotateCopies)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Dairesel çoğaltma ($count parça) uygulandı", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Dairesel çoğaltma hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.refreshAllLayerBounds() {
    paintExecutor.execute {
        val bounds = runCatching { engine.getAllLayerBounds() }.getOrDefault(emptyList())
        _uiState.update { it.copy(allLayerBounds = bounds) }
    }
}

internal fun rgbaStraightToPremulBitmap(w: Int, h: Int, rgba: ByteArray): Bitmap {
    val count = w * h
    val premul = ByteArray(count * 4)
    val limit = minOf(rgba.size, premul.size)
    var i = 0
    while (i + 3 < limit) {
        val a = rgba[i + 3].toInt() and 0xFF
        when {
            a <= 1 -> {
                premul[i] = 0
                premul[i + 1] = 0
                premul[i + 2] = 0
                premul[i + 3] = 0
            }
            a == 255 -> {
                premul[i] = rgba[i]
                premul[i + 1] = rgba[i + 1]
                premul[i + 2] = rgba[i + 2]
                premul[i + 3] = -1
            }
            else -> {
                val r = rgba[i].toInt() and 0xFF
                val g = rgba[i + 1].toInt() and 0xFF
                val b = rgba[i + 2].toInt() and 0xFF
                premul[i] = ((r * a + 127) / 255).toByte()
                premul[i + 1] = ((g * a + 127) / 255).toByte()
                premul[i + 2] = ((b * a + 127) / 255).toByte()
                premul[i + 3] = a.toByte()
            }
        }
        i += 4
    }
    val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
    bmp.copyPixelsFromBuffer(ByteBuffer.wrap(premul))
    return bmp
}

fun EditorViewModel.loadActiveLayerPreview(hideOriginal: Boolean = true) {
    paintExecutor.execute {
        runCatching {
            val bounds = engine.getActiveLayerBounds()
            val active = engine.getLayers().firstOrNull { it.isActive }
            var bmpImg: ImageBitmap? = null
            if (active != null) {
                val thumb = runCatching { engine.getLayerBoundsPreview(active.id, 768u) }
                    .onFailure { err ->
                        android.util.Log.w("EditorLayerActions", "getLayerBoundsPreview failed", err)
                    }
                    .getOrNull()
                if (thumb != null) {
                    val w = thumb.width.toInt()
                    val h = thumb.height.toInt()
                    if (w > 0 && h > 0 && thumb.rgba.size >= w * h * 4) {
                        bmpImg = rgbaStraightToPremulBitmap(w, h, thumb.rgba).asImageBitmap()
                    }
                }
                if (hideOriginal) {
                    // Hide stationary original layer while dragging its crisp floating copy (zero ghost duplicate!)
                    engine.setTransformHiddenLayer(active.id)
                    NativeSurfaceBridge.nativeRenderFrame()
                }
            }
            if (bounds != null) {
                _activeLayerPreview.value = bounds to bmpImg
            } else {
                _activeLayerPreview.value = null
            }
        }.onFailure { err ->
            android.util.Log.w("EditorLayerActions", "loadActiveLayerPreview failed", err)
        }
    }
}

fun EditorViewModel.clearActiveLayerPreview() {
    _activeLayerPreview.value = null
    paintExecutor.execute {
        runCatching {
            engine.setTransformHiddenLayer(null)
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            android.util.Log.w("EditorLayerActions", "clearActiveLayerPreview failed", err)
        }
    }
}

fun EditorViewModel.transformActiveLayer(dx: Float, dy: Float, scalePct: Float, rotateDeg: Float, showBusyDialog: Boolean = false) {
    transformActiveLayerXY(dx, dy, scalePct, scalePct, rotateDeg, showBusyDialog)
}

fun EditorViewModel.transformActiveLayerXY(
    dx: Float,
    dy: Float,
    scaleXPct: Float,
    scaleYPct: Float,
    rotateDeg: Float,
    showBusyDialog: Boolean = false,
    onFinished: ((ULong?) -> Unit)? = null
) {
    if (!directTransformInFlight.compareAndSet(false, true)) {
        onFinished?.invoke(null)
        return
    }
    if (showBusyDialog) _uiState.update { it.copy(isBusy = true) }
    try {
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.transformActiveLayerXy(dx, dy, scaleXPct, scaleYPct, rotateDeg)
                    val layers = engine.getLayers()
                    val newActiveId = layers.firstOrNull { it.isActive }?.id
                    NativeSurfaceBridge.nativeRenderFrame()
                    _activeLayerPreview.value = null
                    val bounds = runCatching { engine.getAllLayerBounds() }
                        .onFailure { err ->
                            android.util.Log.w("EditorLayerActions", "getAllLayerBounds after transform failed", err)
                        }
                        .getOrNull()
                    if (bounds != null) {
                        _uiState.update {
                            it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false)
                        }
                        layerBoundsDirty.set(false)
                    } else {
                        layerBoundsDirty.set(true)
                        _uiState.update {
                            it.copy(docInfo = info, layers = layers, isBusy = false)
                        }
                    }
                    refreshLayerThumbnails(force = false)
                    showStatus("Katman taşındı / boyutlandırıldı", 1800L)
                    viewModelScope.launch(Dispatchers.Main) { onFinished?.invoke(newActiveId) }
                }.onFailure { err ->
                    runCatching { NativeSurfaceBridge.nativeRenderFrame() }
                        .onFailure { renderErr ->
                            android.util.Log.w(
                                "EditorLayerActions",
                                "nativeRenderFrame after transform failure failed",
                                renderErr
                            )
                        }
                    _activeLayerPreview.value = null
                    if (showBusyDialog) _uiState.update { it.copy(isBusy = false) }
                    showStatus("Katman dönüştürme hatası: ${translateEngineErrorTr(err)}", 3800L)
                    viewModelScope.launch(Dispatchers.Main) { onFinished?.invoke(null) }
                }
            } finally {
                directTransformInFlight.set(false)
                if (showBusyDialog) _uiState.update { it.copy(isBusy = false) }
            }
        }
    } catch (t: Throwable) {
        directTransformInFlight.set(false)
        if (showBusyDialog) _uiState.update { it.copy(isBusy = false) }
        android.util.Log.w("EditorLayerActions", "paintExecutor rejected transformActiveLayerXY", t)
        onFinished?.invoke(null)
    }
}

fun EditorViewModel.addLayer() {
    paintExecutor.execute {
        runCatching {
            val nextIndex = _uiState.value.layers.size + 1
            val layers = engine.addLayer("Katman $nextIndex")
            val info = engine.getDocumentInfo()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Katman $nextIndex eklendi", 2000L)
        }.onFailure { err -> showStatus(translateEngineErrorTr(err), 3000L) }
    }
}

fun EditorViewModel.deleteActiveLayer() {
    paintExecutor.execute {
        runCatching {
            val layers = engine.deleteActiveLayer()
            val info = engine.getDocumentInfo()
            val ids = layers.map { it.id }.toSet()
            _uiState.update {
                it.copy(
                    docInfo = info,
                    layers = layers,
                    bwLayerId = it.bwLayerId?.takeIf { id -> id in ids },
                    invertLayerId = it.invertLayerId?.takeIf { id -> id in ids }
                )
            }
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus("Katman silinemedi: ${translateEngineErrorTr(err)}")
        }
    }
}

fun EditorViewModel.toggleCompareOriginal() {
    val next = !_uiState.value.compareOriginal
    _uiState.update { it.copy(compareOriginal = next) }
    paintExecutor.execute {
        runCatching {
            engine.setCompareOriginal(next)
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (next) "Önce (Orijinal Fotoğraf)" else "Sonra (Düzenlenmiş)", 1400L)
        }
    }
}

fun EditorViewModel.moveLayerUp() {
    paintExecutor.execute {
        runCatching {
            val layers = engine.moveLayerUp()
            val info = engine.getDocumentInfo()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Katman yukarı taşındı", 1400L)
        }.onFailure { err -> showStatus("Yukarı taşınamadı: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.moveLayerDown() {
    paintExecutor.execute {
        runCatching {
            val layers = engine.moveLayerDown()
            val info = engine.getDocumentInfo()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Katman aşağı taşındı", 1400L)
        }.onFailure { err -> showStatus("Aşağı taşınamadı: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.duplicateActiveLayer() {
    paintExecutor.execute {
        runCatching {
            val layers = engine.duplicateActiveLayer()
            val info = engine.getDocumentInfo()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Katman çoğaltıldı", 1600L)
        }.onFailure { err -> showStatus("Çoğaltılamadı: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.mergeLayerDown() {
    paintExecutor.execute {
        runCatching {
            val layers = engine.mergeLayerDown()
            val info = engine.getDocumentInfo()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Alt katmanla birleştirildi", 1600L)
        }.onFailure { err -> showStatus("Birleştirilemedi: ${translateEngineErrorTr(err)}", 2600L) }
    }
}

fun EditorViewModel.layerViaCopy() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.layerViaCopy()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = readSelectionBoundsSafe("EditorLayerActions"), isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Seçim yeni katmana kopyalandı — artık bağımsız taşıyabilirsin", 2600L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Katmana kopyalanamadı: ${translateEngineErrorTr(err)}", 3000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applyLayerEffect(kind: String, colorHex: String, size: Float, opacity: Float, distance: Float) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyLayerEffect(kind, colorHex, size, opacity, distance)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Katman efekti uygulandı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Efekt hatası: ${translateEngineErrorTr(err)}", 3200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.clearLayerEffects() {
    paintExecutor.execute {
        runCatching {
            val info = engine.clearLayerEffects()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Katman efektleri temizlendi", 1800L)
        }.onFailure { err ->
            showStatus("Efekt temizlenemedi: ${translateEngineErrorTr(err)}", 2600L)
        }
    }
}

fun EditorViewModel.toggleLayerVisibility(layerId: ULong, visible: Boolean) {
    paintExecutor.execute {
        runCatching {
            engine.setLayerVisibility(layerId, visible)
            val layers = engine.getLayers()
            _uiState.update { it.copy(layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus("Katman görünürlük hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.setLayerOpacity(layerId: ULong, opacity: Float) {
    _uiState.update { st ->
        st.copy(layers = st.layers.map { if (it.id == layerId) it.copy(opacity = opacity) else it })
    }
    pendingOpacityUpdate.set(layerId to opacity)
    if (opacityDrainScheduled.compareAndSet(false, true)) {
        paintExecutor.execute { drainPendingOpacityUpdates() }
    }
}

fun EditorViewModel.setLayerBlendMode(layerId: ULong, blendMode: String) {
    paintExecutor.execute {
        runCatching {
            engine.setLayerBlendMode(layerId, blendMode)
            val layers = engine.getLayers()
            _uiState.update { it.copy(layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus("Karışım modu hatası: ${translateEngineErrorTr(err)}")
        }
    }
}

fun EditorViewModel.toggleLayerLocked(layerId: ULong, locked: Boolean) {
    paintExecutor.execute {
        runCatching {
            engine.setLayerLocked(layerId, locked)
            val layers = engine.getLayers()
            _uiState.update { it.copy(layers = layers) }
            showStatus(
                if (locked) "Orijinal fotoğraf kilitlendi (koruma açık)"
                else "Fotoğraf kilidi açıldı — artık düzenleyebilirsin",
                2500L
            )
        }.onFailure { err ->
            showStatus("Katman kilit hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.newBlankCanvas(width: Int = 2048, height: Int = 2048, title: String = "StonebridgeCraft Canvas") {
    currentSavedPhotoId = null
    currentSavedDisplayName = title
    val w = width.coerceIn(128, 4096).toUInt()
    val h = height.coerceIn(128, 4096).toUInt()
    paintExecutor.execute {
        runCatching {
            val info = engine.newDocument(title, w, h)
            val layers = engine.getLayers()
            _uiState.update {
                it.copy(
                    docInfo = info,
                    layers = layers,
                    bwLayerId = null,
                    invertLayerId = null,
                    symmetryMode = "off",
                    colorBlindnessMode = engine.getColorBlindnessProofPro(),
                        isolatedLayerIds = emptySet(),
                    rulerEnabled = false,
                    activeTool = ActiveTool.NONE,
                    fitCameraSignal = it.fitCameraSignal + 1
                )
            }
            invalidateFilterThumbCache()
        }.onFailure { err -> showStatus(translateEngineErrorTr(err), 3000L) }
    }
}

internal fun EditorViewModel.decodeHardwareSafeRgba(
    resolver: ContentResolver,
    uri: Uri,
    maxLongEdge: Int = 4096
): Triple<Int, Int, Pair<ByteArray, Boolean>>? {
    // 1. Read bounds only (0 pixel RAM allocated, ~2 ms)
    val boundsOpts = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    resolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, boundsOpts) }
    val origW = boundsOpts.outWidth
    val origH = boundsOpts.outHeight
    if (origW <= 0 || origH <= 0) return null

    // 2. Read EXIF orientation so portrait camera photos stay upright
    val exifOrientation = runCatching {
        resolver.openInputStream(uri)?.use {
            ExifInterface(it).getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)
        } ?: ExifInterface.ORIENTATION_NORMAL
    }.getOrDefault(ExifInterface.ORIENTATION_NORMAL)

    // 3. Safe OOM guard: subsample ONLY if photo exceeds 4096px (e.g. 48MP/64MP/108MP camera shots)
    var sample = 1
    var curMax = maxOf(origW, origH)
    while (curMax / sample > maxLongEdge) {
        sample *= 2
    }
    val wasDownscaled = sample > 1

    // 4. Hardware NEON SIMD decode (~90 ms for 12MP!)
    val decOpts = BitmapFactory.Options().apply {
        inSampleSize = sample
        inPreferredConfig = Bitmap.Config.ARGB_8888
        inPremultiplied = false
    }
    var bmp = resolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, decOpts) }
        ?: return null

    // If still slightly above maxLongEdge (e.g. 4200px), scale cleanly
    val decodedMax = maxOf(bmp.width, bmp.height)
    if (decodedMax > maxLongEdge) {
        val scale = maxLongEdge.toFloat() / decodedMax.toFloat()
        val nw = (bmp.width * scale).toInt().coerceAtLeast(1)
        val nh = (bmp.height * scale).toInt().coerceAtLeast(1)
        val scaled = Bitmap.createScaledBitmap(bmp, nw, nh, true)
        if (scaled != bmp) {
            bmp.recycle()
            bmp = scaled
        }
    }

    // Apply EXIF rotation/flip if needed
    val matrix = Matrix()
    when (exifOrientation) {
        ExifInterface.ORIENTATION_ROTATE_90 -> matrix.postRotate(90f)
        ExifInterface.ORIENTATION_ROTATE_180 -> matrix.postRotate(180f)
        ExifInterface.ORIENTATION_ROTATE_270 -> matrix.postRotate(270f)
        ExifInterface.ORIENTATION_FLIP_HORIZONTAL -> matrix.postScale(-1f, 1f)
        ExifInterface.ORIENTATION_FLIP_VERTICAL -> matrix.postScale(1f, -1f)
        ExifInterface.ORIENTATION_TRANSPOSE -> { matrix.postRotate(90f); matrix.postScale(-1f, 1f) }
        ExifInterface.ORIENTATION_TRANSVERSE -> { matrix.postRotate(270f); matrix.postScale(-1f, 1f) }
    }
    if (!matrix.isIdentity) {
        val rotated = Bitmap.createBitmap(bmp, 0, 0, bmp.width, bmp.height, matrix, true)
        if (rotated != bmp) {
            bmp.recycle()
            bmp = rotated
        }
    }

    val finalW = bmp.width
    val finalH = bmp.height
    val buf = ByteBuffer.allocate(finalW * finalH * 4)
    bmp.copyPixelsToBuffer(buf)
    bmp.recycle()
    return Triple(finalW, finalH, buf.array() to (wasDownscaled || decodedMax > maxLongEdge))
}

internal fun EditorViewModel.resolveDisplayName(resolver: ContentResolver, uri: Uri): String? {
    resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
        if (cursor.moveToFirst()) {
            val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
            if (idx >= 0) return cursor.getString(idx)
        }
    }
    return uri.lastPathSegment
}

fun EditorViewModel.addLayerMask(mode: String) {
    paintExecutor.execute {
        runCatching {
            val info = engine.addLayerMask(mode)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Katman maskesi eklendi", 1600L)
        }.onFailure { err -> showStatus("Maske eklenemedi: ${translateEngineErrorTr(err)}", 2600L) }
    }
}

fun EditorViewModel.toggleLayerMaskEnabled(layerId: ULong, enabled: Boolean) {
    paintExecutor.execute {
        runCatching {
            val info = engine.toggleLayerMaskEnabled(layerId, enabled)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (enabled) "Maske açıldı" else "Maske geçici kapatıldı", 1400L)
        }.onFailure { err -> showStatus("Maske değiştirilemedi: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.deleteActiveLayerMask() {
    paintExecutor.execute {
        runCatching {
            val info = engine.deleteActiveLayerMask()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, maskPaintMode = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Katman maskesi silindi", 1600L)
        }.onFailure { err -> showStatus("Maske silinemedi: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.applyActiveLayerMask() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyActiveLayerMask()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, maskPaintMode = false, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Maske katmana uygulandı", 1600L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Maske uygulanamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.toggleClippingMask() {
    paintExecutor.execute {
        runCatching {
            val info = engine.toggleClippingMask()
            val layers = engine.getLayers()
            val nowClipped = layers.firstOrNull { it.isActive }?.clipped == true
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (nowClipped) "Kırpma maskesi bağlandı (↳)" else "Kırpma maskesi bırakıldı", 1600L)
        }.onFailure { err -> showStatus("Kırpma maskesi: ${translateEngineErrorTr(err)}", 2600L) }
    }
}

fun EditorViewModel.groupActiveLayer() {
    paintExecutor.execute {
        runCatching {
            val grpNum = _uiState.value.layers.count { it.isGroup } + 1
            val info = engine.groupActiveLayer("Grup $grpNum")
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Katman gruba alındı", 1500L)
        }.onFailure { err -> showStatus("Gruplanamadı: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.ungroupActiveLayer() {
    paintExecutor.execute {
        runCatching {
            val info = engine.ungroupActiveLayer()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Grup dağıtıldı", 1500L)
        }.onFailure { err -> showStatus("Grup dağıtılamadı: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.updateProxyBlendIf(thisBlack: Int, thisWhite: Int, underBlack: Int, underWhite: Int, feather: Int) {
    enqueueProxyJob(ProxyJob.BlendIf(thisBlack, thisWhite, underBlack, underWhite, feather))
}

fun EditorViewModel.applyBlendIf(thisBlack: Int, thisWhite: Int, underBlack: Int, underWhite: Int, feather: Int) {
    paintExecutor.execute {
        runCatching {
            val info = engine.applyBlendIf(
                thisBlack.coerceIn(0, 255).toUByte(),
                thisWhite.coerceIn(0, 255).toUByte(),
                underBlack.coerceIn(0, 255).toUByte(),
                underWhite.coerceIn(0, 255).toUByte(),
                feather.coerceIn(0, 80).toUByte()
            )
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Ton Karışımı (Blend If) uygulandı", 1800L)
        }.onFailure { err -> showStatus("Blend If hatası: ${translateEngineErrorTr(err)}", 2600L) }
    }
}

fun EditorViewModel.resetBlendIf() {
    paintExecutor.execute {
        runCatching {
            val info = engine.resetBlendIf()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Ton Karışımı sıfırlandı", 1500L)
        }.onFailure { err -> showStatus(translateEngineErrorTr(err), 3000L) }
    }
}

fun EditorViewModel.updateProxyLayerStyleStack(effectsJson: String) {
    enqueueProxyJob(ProxyJob.LayerStyleStack(effectsJson))
}

fun EditorViewModel.applyLayerStyleStack(effectsJson: String) {
    invalidateProxyQueue()
    paintExecutor.execute {
        try {
        _uiState.update { it.copy(isBusy = true) }
        runCatching {
            val info = engine.applyLayerStyleStack(effectsJson)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Katman stilleri uygulandı")
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Stil hatası: ${translateEngineErrorTr(err)}")
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateRemoveToolSettings(closeLoops: Boolean? = null, sampleAllLayers: Boolean? = null, newLayer: Boolean? = null) {
    _uiState.update {
        it.copy(
            removeCloseLoops = closeLoops ?: it.removeCloseLoops,
            removeSampleAllLayers = sampleAllLayers ?: it.removeSampleAllLayers,
            removeNewLayer = newLayer ?: it.removeNewLayer
        )
    }
}

fun EditorViewModel.applyRemoveTool(samples: List<StrokeSample>) {
    if (samples.isEmpty()) return
    invalidateProxyQueue()
    val s = _uiState.value
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyRemoveTool(
                samples, s.brushSize, s.removeCloseLoops, s.removeSampleAllLayers, s.removeNewLayer
            )
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Nesne kaldırıldı", 1600L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Kaldırma hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateV183ToolSettings(
    magicTol: Float? = null,
    magicContiguous: Boolean? = null,
    magicSampleAll: Boolean? = null,
    bgTol: Float? = null,
    bgLimits: String? = null,
    bgProtectFg: Boolean? = null,
    adjKind: String? = null,
    adjSubtract: Boolean? = null,
    artStyle: String? = null,
    artArea: Float? = null,
    artTol: Float? = null,
    healingSampleAll: Boolean? = null
) {
    _uiState.update {
        it.copy(
            magicEraserTolerance = magicTol ?: it.magicEraserTolerance,
            magicEraserContiguous = magicContiguous ?: it.magicEraserContiguous,
            magicEraserSampleAll = magicSampleAll ?: it.magicEraserSampleAll,
            bgEraserTolerance = bgTol ?: it.bgEraserTolerance,
            bgEraserLimits = bgLimits ?: it.bgEraserLimits,
            bgEraserProtectFg = bgProtectFg ?: it.bgEraserProtectFg,
            adjBrushKind = adjKind ?: it.adjBrushKind,
            adjBrushSubtract = adjSubtract ?: it.adjBrushSubtract,
            artHistoryStyle = artStyle ?: it.artHistoryStyle,
            artHistoryArea = artArea ?: it.artHistoryArea,
            artHistoryTolerance = artTol ?: it.artHistoryTolerance,
            healingSampleAll = healingSampleAll ?: it.healingSampleAll
        )
    }
}

fun EditorViewModel.setLayerFillOpacity(layerId: ULong, fillOpacity: Float) {
    paintExecutor.execute {
        runCatching {
            val info = engine.setLayerFillOpacity(layerId, fillOpacity)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err -> showStatus(translateEngineErrorTr(err), 3000L) }
    }
}

fun EditorViewModel.setLayerLock(layerId: ULong, lockKey: String, locked: Boolean) {
    paintExecutor.execute {
        runCatching {
            val info = engine.setLayerLock(layerId, lockKey, locked)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            val label = when (lockKey) {
                "transparency" -> if (locked) "Alfa Kilidi açıldı" else "Alfa Kilidi kapatıldı"
                "pixels" -> if (locked) "Piksel Kilidi açıldı" else "Piksel Kilidi kapatıldı"
                "position" -> if (locked) "Konum Kilidi açıldı" else "Konum Kilidi kapatıldı"
                else -> if (locked) "Katman kilitlendi" else "Kilit kaldırıldı"
            }
            showStatus(label, 1600L)
        }.onFailure { err -> showStatus("Kilit hatası: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.setLayerLabelColor(layerId: ULong, color: String) {
    paintExecutor.execute {
        runCatching {
            val info = engine.setLayerLabelColor(layerId, color)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
        }.onFailure { err -> showStatus(translateEngineErrorTr(err), 3000L) }
    }
}

fun EditorViewModel.arrangeLayerExtreme(layerId: ULong, toFront: Boolean) {
    paintExecutor.execute {
        runCatching {
            val info = engine.arrangeLayerExtreme(layerId, toFront)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (toFront) "En üste taşındı" else "En alta taşındı", 1500L)
        }.onFailure { err -> showStatus("Sıralama hatası: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.alignActiveLayer(edge: String, alignTo: String = "canvas") {
    paintExecutor.execute {
        runCatching {
            val info = engine.alignActiveLayer(edge, alignTo)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Katman hizalandı", 1400L)
        }.onFailure { err -> showStatus("Hizalama hatası: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.mergeGroupLayer() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.mergeGroupLayer()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Grup birleştirildi", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Grup birleştirilemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.flattenImage() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.flattenImage()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, maskViewMode = "off", isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Tüm katmanlar düzleştirildi", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Düzleştirme hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.addSolidColorLayer(hexColor: String) {
    paintExecutor.execute {
        runCatching {
            val info = engine.addSolidColorLayer(hexColor)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Renk dolgu katmanı eklendi", 1600L)
        }.onFailure { err -> showStatus("Dolgu katmanı hatası: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.toggleIsolateActiveLayer() {
    paintExecutor.execute {
        runCatching {
            val iso = engine.toggleIsolateActiveLayer()
            _uiState.update { it.copy(layersIsolated = iso) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (iso) "Katman izole edildi" else "İzolasyon kapatıldı", 1600L)
        }.onFailure { err -> showStatus("İzolasyon hatası: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.updateProxyMaskProps(densityPct: Float, featherPx: Float) {
    enqueueProxyJob(ProxyJob.MaskProps(densityPct, featherPx))
}

fun EditorViewModel.applyLayerMaskProps(densityPct: Float, featherPx: Float, onDone: (() -> Unit)? = null) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyLayerMaskProps(densityPct, featherPx)
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            showStatus("Maske ayarları uygulandı", 1600L)
            if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Maske hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.setMaskViewMode(mode: String) {
    paintExecutor.execute {
        runCatching {
            val active = engine.setMaskViewMode(mode)
            _uiState.update { it.copy(maskViewMode = active) }
            NativeSurfaceBridge.nativeRenderFrame()
            val msg = when (active) {
                "overlay" -> "Kırmızı Rubylith maske kaplaması açık"
                "gray" -> "Siyah-Beyaz maske görünümü açık"
                else -> "Normal görünüm"
            }
            showStatus(msg, 1500L)
        }.onFailure { err -> showStatus("Maske görünümü: ${translateEngineErrorTr(err)}", 2200L) }
    }
}

fun EditorViewModel.maskAllObjects() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.maskAllObjects()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Tüm nesneler maskelendi", 2000L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Nesne maskeleme: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.maskFromTransparency() {
    paintExecutor.execute {
        runCatching {
            val info = engine.maskFromTransparency()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Şeffaflıktan maske oluşturuldu", 1600L)
        }.onFailure { err -> showStatus("Maske hatası: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.updateProxyTransformPro(
    dx: Float, dy: Float, scaleXPct: Float, scaleYPct: Float, rotateDeg: Float,
    skewXDeg: Float, skewYDeg: Float, perspX: Float, perspY: Float,
    flipH: Boolean, flipV: Boolean, reference: String, interpolation: String
) {
    enqueueProxyJob(ProxyJob.TransformPro(
        dx, dy, scaleXPct, scaleYPct, rotateDeg, skewXDeg, skewYDeg,
        perspX, perspY, flipH, flipV, reference, interpolation
    ))
}

fun EditorViewModel.applyTransformPro(
    dx: Float, dy: Float, scaleXPct: Float, scaleYPct: Float, rotateDeg: Float,
    skewXDeg: Float, skewYDeg: Float, perspX: Float, perspY: Float,
    flipH: Boolean, flipV: Boolean, reference: String, interpolation: String,
    onSuccess: () -> Unit = {}
) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyTransformPro(
                dx, dy, scaleXPct, scaleYPct, rotateDeg, skewXDeg, skewYDeg,
                perspX, perspY, flipH, flipV, reference, interpolation
            )
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Dönüştürme uygulandı", 1600L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Dönüştürme hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyFrameLayerPro(x: Int, y: Int, width: Int, height: Int, shape: String) {
    enqueueProxyJob(ProxyJob.FrameLayerPro(x, y, width, height, shape))
}

fun EditorViewModel.createFrameLayerPro(x: Int, y: Int, width: Int, height: Int, shape: String, name: String = "", onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.createFrameLayerPro(x, y, width, height, shape, name)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Çerçeve katmanı eklendi", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Çerçeve hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.convertActiveLayerToFrame(name: String = "", onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.convertActiveLayerToFrame(name)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Katman çerçeveye dönüştürüldü", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Çerçeveye dönüştürme hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.fitActiveFrameContent(mode: String, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.fitActiveFrameContent(mode)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Çerçeve sığdırıldı", 1600L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Çerçeve sığdırma hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.distributeLayersPro(mode: String, layerIds: List<ULong> = emptyList()) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.distributeLayersPro(mode, layerIds)
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
            _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
            refreshLayerThumbnails(force = false)
            showStatus("Katmanlar eşit dağıtıldı", 1600L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Dağıtma hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.alignLayersMultiPro(edge: String, layerIds: List<ULong>) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.alignLayersMultiPro(edge, layerIds)
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
            _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
            showStatus("Seçili katmanlar hizalandı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Hizalama hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.groupLayersMultiPro(layerIds: List<ULong>, name: String = "Grup", onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.groupLayersMultiPro(layerIds, name)
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
            _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
            refreshLayerThumbnails(force = false)
            showStatus("${layerIds.size} katman gruplandı", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Gruplama hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.copyActiveLayerStyle(layerId: ULong? = null) {
    paintExecutor.execute {
        runCatching {
            val targetId = layerId ?: _uiState.value.layers.firstOrNull { it.isActive }?.id ?: 0uL
            val srcName = _uiState.value.layers.firstOrNull { it.id == targetId }?.name ?: "Katman"
            engine.getLayerEffectsJson(targetId)
            _uiState.update { it.copy(hasCopiedStyle = true) }
            showStatus("'$srcName' stili kopyalandı — başka katmana yapıştırabilirsin", 2400L)
        }.onFailure { err ->
            showStatus("Stil kopyalanamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

internal fun EditorViewModel.parseColorSamplersListJson(raw: String): List<com.kastamonushop.app.ColorSamplerPinUi> {
    val out = mutableListOf<com.kastamonushop.app.ColorSamplerPinUi>()
    val root = org.json.JSONObject(raw)
    val arr = root.optJSONArray("samplers") ?: return out
    for (i in 0 until arr.length()) {
        val s = arr.optJSONObject(i) ?: continue
        val pos = s.optJSONArray("position") ?: continue
        val rgbArr = s.optJSONArray("rgb")
        val rgbObj = if (rgbArr == null) s.optJSONObject("rgb") else null
        val r = (rgbArr?.optInt(0, 0) ?: rgbObj?.optInt("r", 0) ?: 0).coerceIn(0, 255)
        val g = (rgbArr?.optInt(1, 0) ?: rgbObj?.optInt("g", 0) ?: 0).coerceIn(0, 255)
        val b = (rgbArr?.optInt(2, 0) ?: rgbObj?.optInt("b", 0) ?: 0).coerceIn(0, 255)
        val cmykArr = s.optJSONArray("cmyk")
        val cmykObj = if (cmykArr == null) s.optJSONObject("cmyk") else null
        val cVal = (cmykArr?.optInt(0, 0) ?: cmykObj?.optInt("c", 0) ?: 0).coerceIn(0, 100)
        val mVal = (cmykArr?.optInt(1, 0) ?: cmykObj?.optInt("m", 0) ?: 0).coerceIn(0, 100)
        val yVal = (cmykArr?.optInt(2, 0) ?: cmykObj?.optInt("y", 0) ?: 0).coerceIn(0, 100)
        val kVal = (cmykArr?.optInt(3, 0) ?: cmykObj?.optInt("k", 0) ?: 0).coerceIn(0, 100)
        val hex = String.format("#%02X%02X%02X", r, g, b)
        out.add(
            com.kastamonushop.app.ColorSamplerPinUi(
                index = s.optInt("index", i),
                number = s.optInt("number", i + 1),
                x = pos.optDouble(0, 0.0).toFloat(),
                y = pos.optDouble(1, 0.0).toFloat(),
                r = r,
                g = g,
                b = b,
                hex = hex,
                c = cVal,
                m = mVal,
                yk = yVal,
                k = kVal
            )
        )
    }
    return out
}

fun EditorViewModel.colorSamplersListAsync(sampleSize: Int, onResult: (List<com.kastamonushop.app.ColorSamplerPinUi>) -> Unit) {
    paintExecutor.execute {
        val out = mutableListOf<com.kastamonushop.app.ColorSamplerPinUi>()
        runCatching {
            out.addAll(parseColorSamplersListJson(engine.colorSamplersListJson(sampleSize.toUInt())))
        }.onFailure { err ->
            showStatus("Renk pinleri okunamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
        viewModelScope.launch(Dispatchers.Main) { onResult(out) }
    }
}

fun EditorViewModel.colorSamplersAddPro(x: Float, y: Float, sampleSize: Int, onResult: (List<com.kastamonushop.app.ColorSamplerPinUi>) -> Unit) {
    paintExecutor.execute {
        runCatching {
            engine.colorSamplersAddJson(x, y, sampleSize.toUInt())
            val list = parseColorSamplersListJson(engine.colorSamplersListJson(sampleSize.toUInt()))
            showStatus("Renk pini #${list.size} eklendi", 1600L)
            viewModelScope.launch(Dispatchers.Main) { onResult(list) }
        }.onFailure { err ->
            showStatus("Renk pini eklenemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.colorSamplersMovePro(index: Int, x: Float, y: Float, sampleSize: Int, silent: Boolean = false, onResult: (List<com.kastamonushop.app.ColorSamplerPinUi>) -> Unit) {
    paintExecutor.execute {
        runCatching {
            engine.colorSamplersMoveJson(index.toUInt(), x, y, sampleSize.toUInt())
            val list = parseColorSamplersListJson(engine.colorSamplersListJson(sampleSize.toUInt()))
            if (!silent) showStatus("Pin #${index + 1} taşındı", 1600L)
            viewModelScope.launch(Dispatchers.Main) { onResult(list) }
        }.onFailure { err ->
            showStatus("Renk pini taşınamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.colorSamplersDeletePro(index: Int, sampleSize: Int, onResult: (List<com.kastamonushop.app.ColorSamplerPinUi>) -> Unit) {
    paintExecutor.execute {
        runCatching {
            engine.colorSamplersDeleteJson(index.toUInt())
            val list = parseColorSamplersListJson(engine.colorSamplersListJson(sampleSize.toUInt()))
            showStatus("Pin silindi", 1600L)
            viewModelScope.launch(Dispatchers.Main) { onResult(list) }
        }.onFailure { err ->
            showStatus("Pin silinemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.colorSamplersClearPro(onResult: (List<com.kastamonushop.app.ColorSamplerPinUi>) -> Unit) {
    paintExecutor.execute {
        runCatching {
            engine.colorSamplersClearJson()
            showStatus("Tüm renk pinleri temizlendi", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onResult(emptyList()) }
        }.onFailure { err ->
            showStatus("Pinler temizlenemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.quickFillPro(mode: String) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            invalidateProxyQueue()
            runCatching {
                engine.setDualColorsPro(_uiState.value.colorHex, _uiState.value.bgColorHex)
                val info = engine.quickFillPro(mode)
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                val lbl = when (mode) {
                    "fg" -> "Ön plan rengiyle dolduruldu"
                    "bg" -> "Arka plan rengiyle dolduruldu"
                    "fg_preserve" -> "Ön planla (şeffaflık korumalı) dolduruldu"
                    "bg_preserve" -> "Arka planla (şeffaflık korumalı) dolduruldu"
                    else -> "Geçmişten dolduruldu"
                }
                showStatus(lbl, 2200L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Hızlı doldurma hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.listStylePresetsAsync(onResult: (List<Pair<String, List<String>>>) -> Unit) {
    paintExecutor.execute {
        val out = mutableListOf<Pair<String, List<String>>>()
        runCatching {
            val root = org.json.JSONObject(engine.listStylePresetsJson())
            val gArr = root.optJSONArray("groups")
            if (gArr != null) {
                for (i in 0 until gArr.length()) {
                    val gObj = gArr.optJSONObject(i) ?: continue
                    val gName = gObj.optString("name", "Stiller")
                    val pArr = gObj.optJSONArray("presets")
                    val names = mutableListOf<String>()
                    if (pArr != null) {
                        for (j in 0 until pArr.length()) {
                            val nm = pArr.optJSONObject(j)?.optString("name", "")?.trim().orEmpty()
                            if (nm.isNotBlank()) names.add(nm)
                        }
                    }
                    if (names.isNotEmpty()) out.add(gName to names)
                }
            }
        }.onFailure { err ->
            showStatus("Stil kütüphanesi okunamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
        viewModelScope.launch(Dispatchers.Main) { onResult(out) }
    }
}

fun EditorViewModel.applyEngineStylePresetPro(presetName: String, groupName: String = "", additive: Boolean = false, onDone: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            invalidateProxyQueue()
            runCatching {
                val info = engine.applyStylePresetPro(presetName, groupName, additive)
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Motor stili uygulandı: '$presetName'", 2000L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Stil uygulanamadı: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.saveEngineStylePresetPro(name: String, groupName: String = "", onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.saveStylePresetPro(name, groupName)
            showStatus("Aktif katman stili kaydedildi: '$name'", 2200L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Stil kaydedilemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.resetEngineStylePresetsPro(onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.resetStylePresetsPro()
            showStatus("Stil kütüphanesi varsayılanlara sıfırlandı", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Stiller sıfırlanamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.listStyleContoursAsync(onResult: (List<String>) -> Unit) {
    paintExecutor.execute {
        val out = mutableListOf<String>()
        runCatching {
            val root = org.json.JSONObject(engine.listStyleContoursJson())
            val arr = root.optJSONArray("contours")
            if (arr != null) {
                for (i in 0 until arr.length()) {
                    val nm = arr.optJSONObject(i)?.optString("name", "")?.trim().orEmpty()
                    if (nm.isNotBlank()) out.add(nm)
                }
            }
        }.onFailure { err ->
            showStatus("Kontur listesi okunamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
        viewModelScope.launch(Dispatchers.Main) { onResult(out) }
    }
}

fun EditorViewModel.newStyleContourPro(name: String, curveKind: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.newStyleContourPro(name, curveKind)
            showStatus("Özel kontur eklendi: '$name'", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Kontur eklenemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.deleteStyleContourPro(name: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.deleteStyleContourPro(name)
            showStatus("Kontur silindi: '$name'", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Kontur silinemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.renamePatternPro(patternId: String, newName: String, onDone: () -> Unit = {}) {
    if (patternId.isBlank() || newName.isBlank()) return
    paintExecutor.execute {
        runCatching {
            engine.renamePatternPro(patternId, newName.trim())
            showStatus("Desen yeniden adlandırıldı: '${newName.trim()}'", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Desen yeniden adlandırılamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.newSmartObjectViaCopy() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.newSmartObjectViaCopy()
            val layers = engine.getLayers()
            val sfs = engine.getActiveSmartFilters()
            _uiState.update { it.copy(docInfo = info, layers = layers, activeSmartFilters = sfs, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Bağımsız Akıllı Nesne kopyalandı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Kopyalama hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.listNotesAsync(onResult: (List<NoteItem>) -> Unit) {
    paintExecutor.execute {
        val list = runCatching {
            val raw = engine.listNotesJson()
            val arr = org.json.JSONObject(raw).optJSONArray("notes") ?: return@runCatching emptyList()
            buildList {
                for (i in 0 until arr.length()) {
                    val o = arr.optJSONObject(i) ?: continue
                    add(NoteItem(o.optInt("index", i), o.optString("text", ""), o.optString("author", "")))
                }
            }
        }.onFailure { err ->
            showStatus("Notlar yüklenemedi: ${translateEngineErrorTr(err)}", 3600L)
        }.getOrDefault(emptyList())
        viewModelScope.launch(Dispatchers.Main) { onResult(list) }
    }
}

fun EditorViewModel.addNotePro(x: Float, y: Float, text: String, author: String, colorHex: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.addNotePro(x, y, text, author, colorHex)
            NativeSurfaceBridge.nativeRenderFrame()
            showActionHud("Belge notu eklendi")
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Not eklenemedi: ${translateEngineErrorTr(err)}", 3600L)
        }
    }
}

fun EditorViewModel.updateNotePro(index: Int, text: String, author: String, colorHex: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.updateNotePro(index.toUInt(), text, author, colorHex)
            NativeSurfaceBridge.nativeRenderFrame()
            showActionHud("Not güncellendi")
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Not güncellenemedi: ${translateEngineErrorTr(err)}", 3600L)
        }
    }
}

fun EditorViewModel.deleteNotePro(index: Int?, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.deleteNotePro(index?.toUInt())
            NativeSurfaceBridge.nativeRenderFrame()
            showActionHud(if (index == null) "Tüm notlar temizlendi" else "Not silindi")
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Not silinemedi: ${translateEngineErrorTr(err)}", 3600L)
        }
    }
}

fun EditorViewModel.listVariablesAsync(onResult: (List<VariableDefItem>, List<String>) -> Unit) {
    paintExecutor.execute {
        var defs = emptyList<VariableDefItem>()
        var sets = emptyList<String>()
        runCatching {
            val root = org.json.JSONObject(engine.listVariablesJson())
            val dArr = root.optJSONArray("defs")
            if (dArr != null) {
                defs = buildList {
                    for (i in 0 until dArr.length()) {
                        val o = dArr.optJSONObject(i) ?: continue
                        add(VariableDefItem(o.optString("name", ""), o.optString("type", "textReplacement")))
                    }
                }
            }
            val sArr = root.optJSONArray("dataSets")
            if (sArr != null) {
                sets = buildList {
                    for (i in 0 until sArr.length()) {
                        val o = sArr.optJSONObject(i) ?: continue
                        val nm = o.optString("name", "")
                        if (nm.isNotEmpty()) add(nm)
                    }
                }
            }
        }.onFailure { err ->
            showStatus("Değişkenler yüklenemedi: ${translateEngineErrorTr(err)}", 3600L)
        }
        viewModelScope.launch(Dispatchers.Main) { onResult(defs, sets) }
    }
}

fun EditorViewModel.defineVariablePro(varName: String, layerId: ULong, varType: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.defineVariablePro(varName, layerId, varType)
            showActionHud("Değişken tanımlandı: $varName")
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Değişken tanımlanamadı: ${translateEngineErrorTr(err)}", 3600L)
        }
    }
}

fun EditorViewModel.applyVariableDatasetPro(datasetName: String) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyVariableDatasetPro(datasetName)
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showActionHud("Veri kümesi uygulandı: $datasetName")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Veri kümesi uygulanamadı: ${translateEngineErrorTr(err)}", 3600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.listChannelsAsync(onResult: (List<ChannelItem>) -> Unit) {
    paintExecutor.execute {
        val list = runCatching {
            val root = org.json.JSONObject(engine.listChannelsJson())
            buildList {
                val comps = root.optJSONArray("colors") ?: root.optJSONArray("components") ?: root.optJSONArray("channels")
                if (comps != null) {
                    for (i in 0 until comps.length()) {
                        val o = comps.optJSONObject(i) ?: continue
                        val nm = o.optString("name", "")
                        if (nm.isBlank()) continue
                        val rawKind = o.optString("kind", "")
                        val kind = if (rawKind.isBlank()) "Renk Kanalı" else rawKind
                        val del = kind.equals("alpha", true) || kind.equals("spot", true) || o.optBoolean("alpha", false)
                        add(ChannelItem(nm, kind, o.optBoolean("visible", true), del))
                    }
                }
                val alphas = root.optJSONArray("alpha") ?: root.optJSONArray("extra")
                if (alphas != null) {
                    for (i in 0 until alphas.length()) {
                        val o = alphas.optJSONObject(i) ?: continue
                        val nm = o.optString("name", "")
                        if (nm.isBlank()) continue
                        val isSpot = !o.isNull("spot")
                        val k = if (isSpot) "Spot Kanal" else "Alfa Kanalı"
                        add(ChannelItem(nm, k, o.optBoolean("visible", false), true))
                    }
                }
            }
        }.onFailure { err ->
            showStatus("Kanallar yüklenemedi: ${translateEngineErrorTr(err)}", 3600L)
        }.getOrDefault(emptyList())
        viewModelScope.launch(Dispatchers.Main) { onResult(list) }
    }
}

fun EditorViewModel.newAlphaChannelPro(name: String, fromSelection: Boolean, onDone: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.newAlphaChannelPro(name, fromSelection)
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, isBusy = false) }
                showActionHud("Alfa kanalı oluşturuldu")
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Alfa kanalı oluşturulamadı: ${translateEngineErrorTr(err)}", 3600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.newSpotChannelPro(name: String, colorHex: String, solidity: Float, onDone: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.newSpotChannelPro(name, colorHex, solidity)
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, isBusy = false) }
                showActionHud("Spot kanal oluşturuldu")
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Spot kanal oluşturulamadı: ${translateEngineErrorTr(err)}", 3600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.deleteChannelPro(name: String, onDone: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.deleteChannelPro(name)
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, isBusy = false) }
                showActionHud("Kanal silindi: $name")
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kanal silinemedi: ${translateEngineErrorTr(err)}", 3600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.toggleChannelVisiblePro(name: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            val info = engine.toggleChannelVisiblePro(name)
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(docInfo = info) }
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Kanal görünürlüğü değiştirilemedi: ${translateEngineErrorTr(err)}", 3600L)
        }
    }
}

fun EditorViewModel.splitChannelsPro(onDone: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.splitChannelsPro()
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrDefault(emptyList())
                val docs = parseOpenDocumentsLocked()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        allLayerBounds = bounds,
                        openDocuments = docs,
                        colorBlindnessMode = engine.getColorBlindnessProofPro(),
                        isolatedLayerIds = emptySet(),
                        fitCameraSignal = it.fitCameraSignal + 1,
                        isBusy = false
                    )
                }
                refreshLayerThumbnails(force = false)
                showActionHud("Kanallar ayrı sekmelere bölündü")
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kanallar bölünemedi: ${translateEngineErrorTr(err)}", 3800L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.convertMultichannelPro(onDone: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.convertMultichannelPro()
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showActionHud("Çoklu Kanal (Multichannel) moduna geçildi")
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Çoklu Kanal dönüşümü başarısız: ${translateEngineErrorTr(err)}", 3800L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.toggleLayerMaskLinkedPro() {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.toggleLayerMaskLinkedPro()
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                showActionHud("Maske zinciri değiştirildi")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Maske zincir hatası: ${translateEngineErrorTr(err)}", 3400L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.moveLayerMaskToPro(targetLayerId: ULong, copy: Boolean) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.moveLayerMaskToPro(targetLayerId, copy)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showActionHud(if (copy) "Maske hedef katmana kopyalandı" else "Maske hedef katmana taşındı")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Maske aktarım hatası: ${translateEngineErrorTr(err)}", 3400L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.setColorBlindnessProofPro(mode: String) {
    paintExecutor.execute {
        runCatching {
            val active = engine.setColorBlindnessProofPro(mode)
            _uiState.update { it.copy(colorBlindnessMode = active) }
            NativeSurfaceBridge.nativeRenderFrame()
            val msg = when (active) {
                "protanopia" -> "Renk körlüğü önizleme: Protanopi (Kırmızı-Yeşil)"
                "deuteranopia" -> "Renk körlüğü önizleme: Döteranopi (Yeşil)"
                else -> "Renk körlüğü önizleme kapatıldı"
            }
            showActionHud(msg)
        }.onFailure { err ->
            showStatus("Renk körlüğü önizleme ayarlanamadı: ${translateEngineErrorTr(err)}", 3200L)
        }
    }
}

fun EditorViewModel.toggleIsolateActiveLayerPro() {
    paintExecutor.execute {
        runCatching {
            val ids = engine.toggleIsolateActiveLayerPro().toSet()
            _uiState.update { it.copy(isolatedLayerIds = ids) }
            showActionHud(if (ids.isEmpty()) "Tüm katmanlar gösteriliyor" else "Aktif katman izole edildi (${ids.size})")
        }.onFailure { err ->
            showStatus("Katman izole edilemedi: ${translateEngineErrorTr(err)}", 3000L)
        }
    }
}

fun EditorViewModel.hitTestAndSelectLayer(docX: Float, docY: Float, onResult: (LayerBoundsEntry?) -> Unit) {
    paintExecutor.execute {
        val hitId = runCatching { engine.hitTestLayerAt(docX, docY) }
            .onFailure { err ->
                android.util.Log.w("EditorLayerActions", "hitTestLayerAt failed", err)
            }
            .getOrNull()
        if (hitId != null) {
            runCatching { engine.selectLayer(hitId) }
                .onFailure { err ->
                    android.util.Log.w("EditorLayerActions", "selectLayer failed", err)
                }
            val layers = runCatching { engine.getLayers() }
                .onFailure { err ->
                    android.util.Log.w("EditorLayerActions", "getLayers failed", err)
                }
                .getOrNull()
            val cachedEntry = if (!layerBoundsDirty.get()) {
                _uiState.value.allLayerBounds.firstOrNull { it.layerId == hitId }
            } else {
                null
            }
            val entry = if (cachedEntry != null) {
                if (layers != null) {
                    _uiState.update { it.copy(layers = layers) }
                }
                cachedEntry
            } else {
                val bounds = runCatching { engine.getAllLayerBounds() }
                    .onFailure { err ->
                        android.util.Log.w("EditorLayerActions", "getAllLayerBounds failed", err)
                    }
                    .getOrNull()
                if (bounds != null) {
                    _uiState.update {
                        it.copy(
                            layers = layers ?: it.layers,
                            allLayerBounds = bounds
                        )
                    }
                    layerBoundsDirty.set(false)
                    bounds.firstOrNull { it.layerId == hitId }
                } else {
                    if (layers != null) {
                        _uiState.update { it.copy(layers = layers) }
                    }
                    null
                }
            }
            viewModelScope.launch(Dispatchers.Main) { onResult(entry) }
        } else {
            viewModelScope.launch(Dispatchers.Main) { onResult(null) }
        }
    }
}

fun EditorViewModel.selectLayer(layerId: ULong) {
    lastEnqueuedProxyJob = null
    paintExecutor.execute {
        runCatching {
            engine.selectLayer(layerId)
            val info = engine.getDocumentInfo()
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update {
                it.copy(
                    docInfo = info,
                    layers = layers,
                    effectTargetChangeTick = it.effectTargetChangeTick + 1
                )
            }
        }
    }
}

fun EditorViewModel.invertActiveLayerMask() {
    paintExecutor.execute {
        runCatching {
            val info = engine.invertActiveLayerMask()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Maske ters çevrildi", 1500L)
        }.onFailure { err -> showStatus("Ters çevrilemedi: ${translateEngineErrorTr(err)}", 2400L) }
    }
}


fun EditorViewModel.mergeVisibleLayersPro() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.mergeVisibleLayersPro()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Görünür katmanlar birleştirildi", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Birleştirilemedi: ${translateEngineErrorTr(err)}", 2800L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.deleteHiddenLayersPro() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.deleteHiddenLayersPro()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Gizli katmanlar silindi", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Silinemedi: ${translateEngineErrorTr(err)}", 2800L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateSmartFilterPro(
    index: UInt,
    blendMode: String,
    opacityPct: Float,
    paramsJson: String,
    replace: Boolean = false,
    onSuccess: () -> Unit = {}
) {
    paintExecutor.execute {
        runCatching {
            val info = engine.updateSmartFilterPro(index, blendMode, opacityPct, paramsJson, replace)
            val layers = engine.getLayers()
            val sfs = engine.getActiveSmartFilters()
            _uiState.update { it.copy(docInfo = info, layers = layers, activeSmartFilters = sfs) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Akıllı filtre güncellendi", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            showStatus("Akıllı filtre güncellenemedi: ${translateEngineErrorTr(err)}", 2800L)
        }
    }
}

fun EditorViewModel.setSmartObjectStackModePro(mode: String) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.setSmartObjectStackModePro(mode)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Yığın modu uygulandı: ${localizeStackModeTr(mode)}", 2000L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Yığın modu hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.autoAlignLayersPro(layerIds: List<ULong>, projection: String) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.autoAlignLayersPro(layerIds, projection)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Katmanlar otomatik hizalandı", 2000L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Hizalama hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.autoBlendLayersPro(
    layerIds: List<ULong>,
    method: String,
    seamlessTones: Boolean,
    haloControl: Float
) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.autoBlendLayersPro(layerIds, method, seamlessTones, haloControl)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Katmanlar otomatik harmanlandı", 2000L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Harmanlama hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyPerspectiveWarpPro(
    srcFlat: List<Float>,
    dstFlat: List<Float>,
    straighten: String,
    markDirty: Boolean = true
) {
    launchLatestProxy(36L, markDirty = markDirty) {
        runCatching {
            engine.updateProxyPerspectiveWarpPro(srcFlat, dstFlat, straighten)
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus("Perspektif önizleme hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.applyPerspectiveWarpPro(
    srcFlat: List<Float>,
    dstFlat: List<Float>,
    straighten: String,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyPerspectiveWarpPro(srcFlat, dstFlat, straighten)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Perspektif bükme uygulandı", 2000L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Perspektif bükme hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.replaceSmartObjectContentsFromUri(
    contentResolver: android.content.ContentResolver,
    uri: android.net.Uri
) {
    viewModelScope.launch(Dispatchers.IO) {
        try {
            _uiState.update { it.copy(isBusy = true) }
            runCatching {
                val bytes = readUriBytesBounded(
                    contentResolver = contentResolver,
                    uri = uri,
                    maxBytes = 64 * 1024 * 1024,
                    label = "Akıllı Nesne görseli"
                )
                val mime = contentResolver.getType(uri)?.lowercase().orEmpty()
                val ext = when {
                    mime.contains("jpeg") || mime.contains("jpg") -> "jpg"
                    mime.contains("webp") -> "webp"
                    mime.contains("psd") -> "psd"
                    else -> "png"
                }
                val (info, layers) = runOnEngineBlocking {
                    val i = engine.replaceSmartObjectContentsBytes(bytes, ext)
                    val l = engine.getLayers()
                    NativeSurfaceBridge.nativeRenderFrame()
                    Pair(i, l)
                }
                layerBoundsDirty.set(true)
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                refreshLayerThumbnails(force = false)
                showStatus("Akıllı Nesne içeriği güncellendi", 2200L)
            }.onFailure { err ->
                android.util.Log.w("EditorLayerActions", "replaceSmartObjectContentsFromUri failed", err)
                showStatus("Akıllı Nesne içerik hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}
