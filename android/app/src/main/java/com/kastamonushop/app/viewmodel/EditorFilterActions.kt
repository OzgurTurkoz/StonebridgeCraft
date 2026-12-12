@file:OptIn(InternalEditorVmApi::class)

package com.kastamonushop.app.viewmodel

import android.graphics.Bitmap
import java.nio.ByteBuffer
import androidx.compose.ui.graphics.asImageBitmap
import androidx.lifecycle.viewModelScope
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import androidx.compose.ui.graphics.ImageBitmap
import uniffi.kastamonushop_ffi.AutoLevelsResult
import com.kastamonushop.app.viewmodel.EditorViewModel.ProxyJob

fun EditorViewModel.loadLightDistortThumbs() {
    paintExecutor.execute {
        runCatching {
            val raw = engine.renderLightDistortThumbs(80u)
            val out = ArrayList<ImageBitmap>(raw.size)
            for (t in raw) {
                val w = t.width.toInt()
                val h = t.height.toInt()
                if (w > 0 && h > 0 && t.rgba.size >= w * h * 4) {
                    val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
                    bmp.copyPixelsFromBuffer(ByteBuffer.wrap(t.rgba))
                    out.add(bmp.asImageBitmap())
                }
            }
            _lightDistortThumbs.value = out
        }
    }
}

fun EditorViewModel.updateProxyLightDistort(
    kind: String,
    amount: Float,
    detail: Float,
    paramX: Float,
    paramY: Float,
    variant: String
) {
    enqueueProxyJob(ProxyJob.LightDistort(kind, amount, detail, paramX, paramY, variant))
}

fun EditorViewModel.applyLightDistort(
    kind: String,
    amount: Float,
    detail: Float,
    paramX: Float,
    paramY: Float,
    variant: String,
    label: String
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyLightDistort(kind, amount, detail, paramX, paramY, variant)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("$label uygulandı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Efekt hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyGalleryFilter(kind: String, amount: Float, detail: Float) {
    enqueueProxyJob(ProxyJob.GalleryFilter(kind, amount, detail))
}

fun EditorViewModel.applyGalleryFilter(kind: String, amount: Float, detail: Float, label: String) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyGalleryFilter(kind, amount, detail)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("$label uygulandı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Filtre hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.loadCinemaThumbs() {
    paintExecutor.execute {
        runCatching {
            val raw = engine.renderCinemaLookThumbs(88u)
            val out = ArrayList<ImageBitmap>(raw.size)
            for (t in raw) {
                val w = t.width.toInt()
                val h = t.height.toInt()
                if (w > 0 && h > 0 && t.rgba.size >= w * h * 4) {
                    val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
                    bmp.copyPixelsFromBuffer(ByteBuffer.wrap(t.rgba))
                    out.add(bmp.asImageBitmap())
                }
            }
            _cinemaThumbs.value = out
        }
    }
}

fun EditorViewModel.updateProxyAdjustment(kind: String, paramsJson: String) {
    enqueueProxyJob(ProxyJob.Adjust(kind, paramsJson))
}

fun EditorViewModel.updateProxyBlur(radius: Float) {
    enqueueProxyJob(ProxyJob.Blur(radius))
}

fun EditorViewModel.applyAutoEnhance(mode: String, label: String) {
    dismissCompareOriginal()
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyAutoEnhance(mode)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("$label uygulandı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Oto İyileştirme hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyCinemaLook(preset: String, intensity: Float, vignette: Float, grain: Float) {
    enqueueProxyJob(ProxyJob.CinemaLook(preset, intensity, vignette, grain))
}

fun EditorViewModel.applyCinemaLook(preset: String, intensity: Float, vignette: Float, grain: Float) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyCinemaLook(preset, intensity, vignette, grain)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Sinema stili uygulandı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Sinema stili hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyMotionBlur(angle: Float, distance: Float) {
    enqueueProxyJob(ProxyJob.MotionBlur(angle, distance))
}

fun EditorViewModel.applyMotionBlur(angle: Float, distance: Float) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyMotionBlur(angle, distance)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Hareket bulanıklığı uygulandı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Hareket bulanıklığı hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyRadialBlur(amount: Float, method: String) {
    enqueueProxyJob(ProxyJob.RadialBlur(amount, method))
}

fun EditorViewModel.applyRadialBlur(amount: Float, method: String) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyRadialBlur(amount, method)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Radyal bulanıklık uygulandı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Radyal bulanıklık hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.smartPortraitBlur(radius: Float = 18f) {
    dismissCompareOriginal()
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.smartPortraitBlur(radius)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = null, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Portre arka plan bulanıklığı uygulandı", 2200L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus(err.message ?: "Portre bulanıklığı uygulanamadı", 3000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.computeAutoLevels(onResult: (AutoLevelsResult) -> Unit) {
    paintExecutor.execute {
        val res = runCatching { engine.computeAutoLevels() }.getOrNull()
        if (res != null) {
            viewModelScope.launch(Dispatchers.Main) { onResult(res) }
        }
    }
}

suspend fun EditorViewModel.loadFilterProThumbnail(cmdId: String, paramsJson: String = "{}"): ImageBitmap? {
    val doc = _uiState.value.docInfo ?: return null
    val rev = filterThumbRevision.get()
    val key = "${rev}_${doc.name}_${doc.width}x${doc.height}_${doc.layerCount}_${cmdId}_${paramsJson}"
    synchronized(filterThumbCache) {
        filterThumbCache[key]?.let { return it }
    }
    return withContext(Dispatchers.IO) {
        runCatching {
            val thumb = runOnEngineBlocking { engine.renderFilterProThumbnail(cmdId, paramsJson, 88u) }
            val w = thumb.width.toInt().coerceAtLeast(1)
            val h = thumb.height.toInt().coerceAtLeast(1)
            val pixels = IntArray(w * h)
            val bytes = thumb.rgba
            for (i in 0 until w * h) {
                val o = i * 4
                val r = bytes[o].toInt() and 0xFF
                val g = bytes[o + 1].toInt() and 0xFF
                val b = bytes[o + 2].toInt() and 0xFF
                val a = bytes[o + 3].toInt() and 0xFF
                pixels[i] = (a shl 24) or (r shl 16) or (g shl 8) or b
            }
            val bmp = Bitmap.createBitmap(pixels, w, h, Bitmap.Config.ARGB_8888).asImageBitmap()
            if (filterThumbRevision.get() == rev) {
                synchronized(filterThumbCache) {
                    filterThumbCache[key] = bmp
                }
            }
            bmp
        }.getOrNull()
    }
}

internal fun EditorViewModel.buildVanishingPointJson(
    corners: List<Pair<Float, Float>>,
    tearOffEnabled: Boolean,
    tearOffEdge: String,
    tearOffAngle: Float,
    tearOffDepth: Float,
    mode: String,
    pasteLayerId: ULong?,
    pastePlane: Int,
    pasteU: Float,
    pasteV: Float,
    pasteWidth: Float,
    cloneSource: Pair<Float, Float>?,
    cloneStrokes: List<List<Pair<Float, Float>>>,
    cloneSize: Float,
    cloneHardness: Float,
    cloneOpacity: Float,
    newLayer: Boolean
): String {
    val planesArr = org.json.JSONArray()
    val cornersArr = org.json.JSONArray()
    corners.forEach { (x, y) ->
        cornersArr.put(org.json.JSONArray().put(x.toDouble()).put(y.toDouble()))
    }
    planesArr.put(org.json.JSONObject().put("corners", cornersArr))
    if (tearOffEnabled) {
        planesArr.put(
            org.json.JSONObject()
                .put("from", 0)
                .put("edge", tearOffEdge)
                .put("angle", tearOffAngle.toDouble())
                .put("depth", tearOffDepth.toDouble())
        )
    }
    val body = org.json.JSONObject()
        .put("planes", planesArr)
        .put("newLayer", newLayer)
    if (mode == "paste" && pasteLayerId != null) {
        val pasteItem = org.json.JSONObject()
            .put("plane", pastePlane)
            .put("layer", pasteLayerId.toLong())
            .put("at", org.json.JSONArray().put(pasteU.toDouble()).put(pasteV.toDouble()))
            .put("width", pasteWidth.toDouble())
        body.put("paste", org.json.JSONArray().put(pasteItem))
    } else if (mode == "clone" && cloneSource != null && cloneStrokes.isNotEmpty()) {
        val clonesArr = org.json.JSONArray()
        cloneStrokes.filter { it.isNotEmpty() }.forEach { stroke ->
            val ptsArr = org.json.JSONArray()
            stroke.forEach { (x, y) ->
                ptsArr.put(org.json.JSONArray().put(x.toDouble()).put(y.toDouble()))
            }
            clonesArr.put(
                org.json.JSONObject()
                    .put("source", org.json.JSONArray().put(cloneSource.first.toDouble()).put(cloneSource.second.toDouble()))
                    .put("points", ptsArr)
                    .put("size", cloneSize.toDouble())
                    .put("hardness", cloneHardness.toDouble())
                    .put("opacity", cloneOpacity.toDouble())
            )
        }
        if (clonesArr.length() > 0) body.put("clone", clonesArr)
    }
    return body.toString()
}

fun EditorViewModel.updateProxyVanishingPointPro(
    corners: List<Pair<Float, Float>>,
    tearOffEnabled: Boolean,
    tearOffEdge: String,
    tearOffAngle: Float,
    tearOffDepth: Float,
    mode: String,
    pasteLayerId: ULong?,
    pastePlane: Int,
    pasteU: Float,
    pasteV: Float,
    pasteWidth: Float,
    cloneSource: Pair<Float, Float>?,
    cloneStrokes: List<List<Pair<Float, Float>>>,
    cloneSize: Float,
    cloneHardness: Float,
    cloneOpacity: Float,
    newLayer: Boolean
) {
    if (corners.size != 4) return
    val paramsJson = buildVanishingPointJson(
        corners, tearOffEnabled, tearOffEdge, tearOffAngle, tearOffDepth,
        mode, pasteLayerId, pastePlane, pasteU, pasteV, pasteWidth,
        cloneSource, cloneStrokes, cloneSize, cloneHardness, cloneOpacity, newLayer
    )
    launchLatestProxy(24L) {
        runCatching {
            engine.updateProxyVanishingPoint(paramsJson)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.updateProxyLocalLightMaskPro(
    mode: String, x0: Float, y0: Float, x1: Float, y1: Float,
    feather: Float, invert: Boolean,
    exposure: Float, contrast: Float, warmth: Float, saturation: Float, clarity: Float
) {
    launchLatestProxy(24L) {
        runCatching {
            engine.updateProxyLocalLightMaskPro(
                mode, x0, y0, x1, y1, feather, invert,
                exposure, contrast, warmth, saturation, clarity
            )
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.applyLocalLightMaskPro(
    mode: String, x0: Float, y0: Float, x1: Float, y1: Float,
    feather: Float, invert: Boolean,
    exposure: Float, contrast: Float, warmth: Float, saturation: Float, clarity: Float,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyLocalLightMaskPro(
                mode, x0, y0, x1, y1, feather, invert,
                exposure, contrast, warmth, saturation, clarity
            )
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Bölgesel ışık maskesi katmanı eklendi", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Bölgesel ışık hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyFrequencySeparationPro(radiusPx: Float, previewMode: String) {
    launchLatestProxy(28L) {
        runCatching {
            engine.updateProxyFrequencySeparationPro(radiusPx, previewMode)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.applyFrequencySeparationPro(radiusPx: Float, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyFrequencySeparationPro(radiusPx)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Frekans Ayrıştırma (Düşük + Yüksek Frekans) katmanları oluşturuldu", 2400L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Frekans ayrıştırma hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyMeshWarpPro(
    rect: List<Float>,
    cols: Int,
    rows: Int,
    points: List<Pair<Float, Float>>,
    interpolation: String
) {
    if (rect.size != 4 || points.size != cols * rows) return
    val jsonStr = buildMeshWarpJson(rect, cols, rows, points, interpolation)
    launchLatestProxy(24L) {
        runCatching {
            engine.updateProxyMeshWarpPro(jsonStr)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.applyMeshWarpPro(
    rect: List<Float>,
    cols: Int,
    rows: Int,
    points: List<Pair<Float, Float>>,
    interpolation: String,
    onSuccess: () -> Unit = {}
) {
    if (rect.size != 4 || points.size != cols * rows) return
    val jsonStr = buildMeshWarpJson(rect, cols, rows, points, interpolation)
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyMeshWarpPro(jsonStr)
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
            showActionHud("Kafes bükme uygulandı")
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { e ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Kafes bükme uygulanamadı: ${translateEngineErrorTr(e)}", 3000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

internal fun EditorViewModel.buildFreeDistortJson(rect: List<Float>, quad: List<Pair<Float, Float>>, interpolation: String): String {
    val rectArr = org.json.JSONArray().apply { rect.forEach { put(it.toDouble()) } }
    val quadArr = org.json.JSONArray().apply {
        quad.forEach { (x, y) -> put(org.json.JSONArray().put(x.toDouble()).put(y.toDouble())) }
    }
    return org.json.JSONObject()
        .put("rect", rectArr)
        .put("quad", quadArr)
        .put("interpolation", interpolation)
        .toString()
}

fun EditorViewModel.updateProxyFreeDistortPro(rect: List<Float>, quad: List<Pair<Float, Float>>, interpolation: String) {
    if (rect.size != 4 || quad.size != 4) return
    val jsonStr = buildFreeDistortJson(rect, quad, interpolation)
    launchLatestProxy(24L) {
        runCatching {
            engine.updateProxyFreeDistortPro(jsonStr)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.applyFreeDistortPro(
    rect: List<Float>,
    quad: List<Pair<Float, Float>>,
    interpolation: String,
    onSuccess: () -> Unit = {}
) {
    if (rect.size != 4 || quad.size != 4) return
    val jsonStr = buildFreeDistortJson(rect, quad, interpolation)
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyFreeDistortPro(jsonStr)
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
            showActionHud("Serbest çarpıtma uygulandı")
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { e ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Serbest çarpıtma uygulanamadı (kilitli arka planı önce katmana çevirin): ${translateEngineErrorTr(e)}", 3200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyColorToAlphaPro(colorHex: String, transThresh: Float, opacThresh: Float) {
    launchLatestProxy(24L) {
        runCatching {
            engine.updateProxyColorToAlphaPro(colorHex, transThresh, opacThresh)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.applyColorToAlphaPro(colorHex: String, transThresh: Float, opacThresh: Float, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyColorToAlphaPro(colorHex, transThresh, opacThresh)
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
            showActionHud("Renk şeffaflığa çevrildi")
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { e ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Renkten şeffaflığa uygulanamadı: ${translateEngineErrorTr(e)}", 3000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyLightWrapPro(radiusPx: Float, strength: Float) {
    launchLatestProxy(26L) {
        runCatching {
            engine.updateProxyLightWrapPro(radiusPx, strength)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.applyLightWrapPro(radiusPx: Float, strength: Float, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyLightWrapPro(radiusPx, strength)
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
            showActionHud("Işık sarma uygulandı")
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { e ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Işık sarma uygulanamadı: ${translateEngineErrorTr(e)}", 3000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyTiltIrisPro(
    mode: String,
    cx: Float,
    cy: Float,
    radiusX: Float,
    radiusY: Float,
    angleDeg: Float,
    blurPx: Float,
    feather: Float
) {
    launchLatestProxy(28L) {
        runCatching {
            engine.updateProxyTiltIrisPro(mode, cx, cy, radiusX, radiusY, angleDeg, blurPx, feather)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.applyTiltIrisPro(
    mode: String,
    cx: Float,
    cy: Float,
    radiusX: Float,
    radiusY: Float,
    angleDeg: Float,
    blurPx: Float,
    feather: Float,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyTiltIrisPro(mode, cx, cy, radiusX, radiusY, angleDeg, blurPx, feather)
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
            showActionHud("Optik alan derinliği uygulandı")
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { e ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Alan derinliği uygulanamadı: ${translateEngineErrorTr(e)}", 3000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applyVanishingPointPro(
    corners: List<Pair<Float, Float>>,
    tearOffEnabled: Boolean,
    tearOffEdge: String,
    tearOffAngle: Float,
    tearOffDepth: Float,
    mode: String,
    pasteLayerId: ULong?,
    pastePlane: Int,
    pasteU: Float,
    pasteV: Float,
    pasteWidth: Float,
    cloneSource: Pair<Float, Float>?,
    cloneStrokes: List<List<Pair<Float, Float>>>,
    cloneSize: Float,
    cloneHardness: Float,
    cloneOpacity: Float,
    newLayer: Boolean,
    onSuccess: () -> Unit = {}
) {
    if (corners.size != 4) return
    val planesArr = org.json.JSONArray()
    val cornersArr = org.json.JSONArray()
    corners.forEach { (x, y) ->
        cornersArr.put(org.json.JSONArray().put(x.toDouble()).put(y.toDouble()))
    }
    planesArr.put(org.json.JSONObject().put("corners", cornersArr))
    if (tearOffEnabled) {
        planesArr.put(
            org.json.JSONObject()
                .put("from", 0)
                .put("edge", tearOffEdge)
                .put("angle", tearOffAngle.toDouble())
                .put("depth", tearOffDepth.toDouble())
        )
    }
    val body = org.json.JSONObject()
        .put("planes", planesArr)
        .put("newLayer", newLayer)
    if (mode == "paste" && pasteLayerId != null) {
        val pasteItem = org.json.JSONObject()
            .put("plane", pastePlane)
            .put("layer", pasteLayerId.toLong())
            .put("at", org.json.JSONArray().put(pasteU.toDouble()).put(pasteV.toDouble()))
            .put("width", pasteWidth.toDouble())
        body.put("paste", org.json.JSONArray().put(pasteItem))
    } else if (mode == "clone" && cloneSource != null && cloneStrokes.isNotEmpty()) {
        val clonesArr = org.json.JSONArray()
        cloneStrokes.filter { it.isNotEmpty() }.forEach { stroke ->
            val ptsArr = org.json.JSONArray()
            stroke.forEach { (x, y) ->
                ptsArr.put(org.json.JSONArray().put(x.toDouble()).put(y.toDouble()))
            }
            clonesArr.put(
                org.json.JSONObject()
                    .put("source", org.json.JSONArray().put(cloneSource.first.toDouble()).put(cloneSource.second.toDouble()))
                    .put("points", ptsArr)
                    .put("size", cloneSize.toDouble())
                    .put("hardness", cloneHardness.toDouble())
                    .put("opacity", cloneOpacity.toDouble())
            )
        }
        if (clonesArr.length() > 0) body.put("clone", clonesArr)
    }
    val paramsJson = body.toString()

    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyVanishingPointPro(paramsJson)
                val layers = runCatching { engine.getLayers() }.getOrNull()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers ?: it.layers, isBusy = false) }
                showActionHud(if (mode == "paste") "3D Perspektife yapıştırıldı" else "3D Klonlama uygulandı")
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                showStatus("3D Perspektif hatası: ${translateEngineErrorTr(err)}", 3400L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.extractDominantPalette(count: Int = 6, onResult: (List<String>) -> Unit) {
    viewModelScope.launch(Dispatchers.IO) {
        val cols = runCatching { runOnEngineBlocking { engine.extractDominantPalette(count.toUInt()) } }.getOrDefault(emptyList())
        withContext(Dispatchers.Main) { onResult(cols) }
    }
}

fun EditorViewModel.updateProxyPhotoMirror(mode: String, axisRatio: Float) {
    launchLatestProxy(0L) {
        runCatching {
            engine.updateProxyPhotoMirror(mode, axisRatio)
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus("Ayna önizleme: ${translateEngineErrorTr(err)}", 2500L)
        }
    }
}

fun EditorViewModel.applyPhotoMirror(mode: String, axisRatio: Float, onSuccess: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyPhotoMirror(mode, axisRatio)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Ayna efekti uygulandı", 2000L)
            viewModelScope.launch { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Ayna hatası: ${translateEngineErrorTr(err)}", 3500L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

// One-shot native adjustment bake after 60 FPS GPU preview
fun EditorViewModel.applyAdjustmentOnce(kind: String, paramsJson: String, labelTr: String) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyAdjustmentOnce(kind, paramsJson)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("$labelTr uygulandı", 2000L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("$labelTr hatası: ${translateEngineErrorTr(err)}", 3500L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

// One-shot low-memory Blur bake
fun EditorViewModel.applyBlurFast(radius: Float) {
    if (radius < 0.5f) {
        NativeSurfaceBridge.nativeRenderFrame()
        return
    }
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyBlurFast(radius)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Bulanıklaştırma uygulandı", 2000L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Bulanıklaştırma hatası: ${translateEngineErrorTr(err)}", 3500L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

// Coalesced, undo-clean real-time live adjustment preview
fun EditorViewModel.beginLiveAdjustment(kind: String, initialParamsJson: String) {
    pendingAdjParams.set(null)
    paintExecutor.execute {
        runCatching {
            val id = engine.beginLiveAdjustment(kind, initialParamsJson)
            liveAdjustmentLayerId = id
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus("Önizleme hatası: ${translateEngineErrorTr(err)}")
        }
    }
}

fun EditorViewModel.updateLiveAdjustment(paramsJson: String) {
    pendingAdjParams.set(paramsJson)
    if (adjDrainScheduled.compareAndSet(false, true)) {
        paintExecutor.execute { drainPendingAdjustments() }
    }
}

fun EditorViewModel.commitLiveAdjustment(labelTr: String) {
    paintExecutor.execute {
        drainPendingAdjustments()
        liveAdjustmentLayerId = null
        runCatching {
            engine.commitLiveAdjustment()
            val info = engine.getDocumentInfo()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            invalidateFilterThumbCache()
            showStatus("$labelTr uygulandı", 2000L)
        }.onFailure { err -> showStatus(translateEngineErrorTr(err), 3000L) }
    }
}

fun EditorViewModel.cancelLiveAdjustment() {
    pendingAdjParams.set(null)
    paintExecutor.execute {
        liveAdjustmentLayerId = null
        runCatching {
            engine.cancelLiveAdjustment()
            val info = engine.getDocumentInfo()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

// Coalesced real-time live pixel filter preview
fun EditorViewModel.beginLiveFilter() {
    pendingFilterUpdate.set(null)
    paintExecutor.execute {
        runCatching {
            engine.beginLiveFilter()
        }.onFailure { err ->
            showStatus("Filtre başlatılamadı: ${translateEngineErrorTr(err)}", 3500L)
        }
    }
}

fun EditorViewModel.updateLiveFilter(commandId: String, paramsJson: String) {
    pendingFilterUpdate.set(commandId to paramsJson)
    if (filterDrainScheduled.compareAndSet(false, true)) {
        paintExecutor.execute { drainPendingFilterUpdates() }
    }
}

fun EditorViewModel.commitLiveFilter(labelTr: String) {
    paintExecutor.execute {
        drainPendingFilterUpdates()
        runCatching {
            engine.commitLiveFilter()
            val info = engine.getDocumentInfo()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            invalidateFilterThumbCache()
            showStatus("$labelTr uygulandı", 2000L)
        }.onFailure { err ->
            showStatus("$labelTr hatası: ${translateEngineErrorTr(err)}", 3500L)
        }
    }
}

fun EditorViewModel.cancelLiveFilter() {
    pendingFilterUpdate.set(null)
    paintExecutor.execute {
        runCatching {
            engine.cancelLiveFilter()
            val info = engine.getDocumentInfo()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.toggleInvert() {
    val existingId = _uiState.value.invertLayerId
    paintExecutor.execute {
        runCatching {
            if (existingId != null) {
                runCatching { engine.deleteLayerById(existingId) }
                val info = engine.getDocumentInfo()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, invertLayerId = null) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Negatif kapatıldı", 1800L)
            } else {
                val newId = engine.beginLiveAdjustment("invert", "{}")
                val info = engine.getDocumentInfo()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, invertLayerId = newId) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Negatif açıldı", 1800L)
            }
        }.onFailure { err ->
            showStatus("Negatif hatası: ${translateEngineErrorTr(err)}")
        }
    }
}

fun EditorViewModel.updateProxyCameraRawJson(paramsJson: String) {
    enqueueProxyJob(ProxyJob.CameraRawJson(paramsJson))
}

fun EditorViewModel.applyCameraRawJson(paramsJson: String) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyCameraRawJson(paramsJson)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Kamera RAW Pro uygulandı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Kamera RAW hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyLensCorrection(
    distortion: Float,
    vignetteAmount: Float,
    redCyan: Float,
    blueYellow: Float,
    vertical: Float,
    horizontal: Float
) {
    // Quantize to integer steps matching UI display so sub-pixel slider jitter never floods Rust
    enqueueProxyJob(
        ProxyJob.LensCorrection(
            kotlin.math.round(distortion),
            kotlin.math.round(vignetteAmount),
            kotlin.math.round(redCyan),
            kotlin.math.round(blueYellow),
            kotlin.math.round(vertical),
            kotlin.math.round(horizontal)
        )
    )
}

fun EditorViewModel.applyLensCorrection(
    distortion: Float,
    vignetteAmount: Float,
    redCyan: Float,
    blueYellow: Float,
    vertical: Float,
    horizontal: Float
, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyLensCorrection(distortion, vignetteAmount, redCyan, blueYellow, vertical, horizontal)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Lens düzeltmesi uygulandı", 1800L)
                        viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Lens düzeltme hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyColorLookup(fileName: String, lutText: String, opacityPct: Float) {
    val op = (kotlin.math.round(opacityPct) / 100f).coerceIn(0f, 1f)
    enqueueProxyJob(ProxyJob.ColorLookup(fileName, lutText, op))
}

fun EditorViewModel.applyColorLookup(fileName: String, lutText: String, opacityPct: Float) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyColorLookup(fileName, lutText, (opacityPct / 100f).coerceIn(0f, 1f))
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("3D LUT uygulandı: $fileName", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("3D LUT hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyWarpPro(style: String, bend: Float, hDistort: Float, vDistort: Float, vertical: Boolean, interpolation: String) {
    enqueueProxyJob(ProxyJob.WarpPro(style, bend, hDistort, vDistort, vertical, interpolation))
}

fun EditorViewModel.applyWarpPro(style: String, bend: Float, hDistort: Float, vDistort: Float, vertical: Boolean, interpolation: String, onSuccess: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyWarpPro(style, bend, hDistort, vDistort, vertical, interpolation)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Bükme (Warp) uygulandı", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Bükme hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applyFadeLastEdit(opacityPct: Float, blendMode: String, onSuccess: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyFadeLastEdit(opacityPct, blendMode)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Son işlem yumuşatıldı (%${opacityPct.toInt()})", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Fade uygulanamadı: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.getArtFilterGalleryCatalog(
    onLoaded: (Map<String, com.kastamonushop.app.ArtGalleryFilterMeta>) -> Unit
) {
    cachedArtGalleryCatalog?.let { onLoaded(it); return }
    paintExecutor.execute {
        val parsed = runCatching {
            com.kastamonushop.app.parseArtFilterGalleryCatalogJson(
                engine.getArtFilterGalleryCatalogJson()
            )
        }.getOrDefault(emptyMap())
        if (parsed.isNotEmpty()) cachedArtGalleryCatalog = parsed
        viewModelScope.launch(Dispatchers.Main) { onLoaded(parsed) }
    }
}

fun EditorViewModel.updateProxyFilterPro(cmdId: String, paramsJson: String) {
    enqueueProxyJob(ProxyJob.FilterPro(cmdId, paramsJson))
}

fun EditorViewModel.applyFilterPro(
    cmdId: String,
    paramsJson: String,
    labelTr: String = "Filtre",
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyFilterPro(cmdId, paramsJson)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("$labelTr uygulandı", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("$labelTr hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyFadeLastEdit(opacityPct: Float, blendMode: String) {
    enqueueProxyJob(ProxyJob.FadeLastEdit(opacityPct, blendMode))
}

fun EditorViewModel.updateProxyAdjustmentLayerPro(kind: String, paramsJson: String) {
    enqueueProxyJob(ProxyJob.AdjustmentLayerPro(kind, paramsJson))
}

fun EditorViewModel.createAdjustmentLayerPro(kind: String, paramsJson: String, labelTr: String = "Ayar", onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.createAdjustmentLayerPro(kind, paramsJson)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("$labelTr ayar katmanı eklendi", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Ayar katmanı hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.detectFacesAsync(
    minScore: Float = 0.5f,
    sampleAllLayers: Boolean = true,
    onResult: (List<com.kastamonushop.app.DetectedFaceUi>) -> Unit
) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        val out = mutableListOf<com.kastamonushop.app.DetectedFaceUi>()
        try {
            runCatching {
                val root = org.json.JSONObject(engine.detectFacesJson(minScore, sampleAllLayers))
                val arr = root.optJSONArray("faces")
                if (arr != null) {
                    for (i in 0 until arr.length()) {
                        val f = arr.optJSONObject(i) ?: continue
                        val score = f.optDouble("score", 0.0).toFloat()
                        val r = f.optJSONArray("rect") ?: continue
                        val lm = f.optJSONObject("landmarks") ?: continue
                        fun pt(key: String): Pair<Float, Float> {
                            val a = lm.optJSONArray(key)
                            return if (a != null && a.length() >= 2) {
                                a.optDouble(0, 0.0).toFloat() to a.optDouble(1, 0.0).toFloat()
                            } else 0f to 0f
                        }
                        out.add(
                            com.kastamonushop.app.DetectedFaceUi(
                                score = score,
                                x = r.optDouble(0, 0.0).toFloat(),
                                y = r.optDouble(1, 0.0).toFloat(),
                                w = r.optDouble(2, 0.0).toFloat(),
                                h = r.optDouble(3, 0.0).toFloat(),
                                rightEye = pt("rightEye"),
                                leftEye = pt("leftEye"),
                                nose = pt("nose"),
                                mouthRight = pt("mouthRight"),
                                mouthLeft = pt("mouthLeft")
                            )
                        )
                    }
                }
                showStatus(
                    if (out.isEmpty()) "Yüz bulunamadı — güven eşiğini %30'a düşürüp tekrar dene"
                    else "${out.size} yüz algılandı (5 anatomik nokta hazır)",
                    2600L
                )
            }.onFailure { err ->
                showStatus("Yüz algılama hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
        viewModelScope.launch(Dispatchers.Main) { onResult(out) }
    }
}

fun EditorViewModel.updateProxyFacePortraitPro(
    face: com.kastamonushop.app.DetectedFaceUi,
    skinSmooth: Float,
    eyeBright: Float,
    teethWhiten: Float,
    faceLight: Float
) {
    val rect = listOf(face.x, face.y, face.w, face.h)
    val lm = listOf(
        face.rightEye.first, face.rightEye.second,
        face.leftEye.first, face.leftEye.second,
        face.nose.first, face.nose.second,
        face.mouthRight.first, face.mouthRight.second,
        face.mouthLeft.first, face.mouthLeft.second
    )
    launchLatestProxy(48L) {
        runCatching {
            engine.updateProxyFacePortraitPro(rect, lm, skinSmooth, eyeBright, teethWhiten, faceLight)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.applyFacePortraitPro(
    face: com.kastamonushop.app.DetectedFaceUi,
    skinSmooth: Float,
    eyeBright: Float,
    teethWhiten: Float,
    faceLight: Float,
    onDone: () -> Unit = {}
) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            invalidateProxyQueue()
            runCatching {
                val rect = listOf(face.x, face.y, face.w, face.h)
                val lm = listOf(
                    face.rightEye.first, face.rightEye.second,
                    face.leftEye.first, face.leftEye.second,
                    face.nose.first, face.nose.second,
                    face.mouthRight.first, face.mouthRight.second,
                    face.mouthLeft.first, face.mouthLeft.second
                )
                val info = engine.applyFacePortraitPro(rect, lm, skinSmooth, eyeBright, teethWhiten, faceLight)
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        allLayerBounds = bounds,
                        isBusy = false
                    )
                }
                refreshLayerThumbnails(force = false)
                showStatus("Yüz portre rötuşu katman olarak uygulandı (tek Geri Al)", 2600L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Portre rötuş hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.blackWhiteAutoAsync(onResult: (List<Float>) -> Unit) {
    paintExecutor.execute {
        runCatching {
            val root = org.json.JSONObject(engine.blackWhiteAutoJson())
            val vals = listOf(
                root.optDouble("reds", 40.0).toFloat(),
                root.optDouble("yellows", 60.0).toFloat(),
                root.optDouble("greens", 40.0).toFloat(),
                root.optDouble("cyans", 60.0).toFloat(),
                root.optDouble("blues", 20.0).toFloat(),
                root.optDouble("magentas", 80.0).toFloat()
            )
            showStatus("Otomatik Siyah-Beyaz karışımı hesaplandı", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onResult(vals) }
        }.onFailure { err ->
            showStatus("Otomatik S&B hesaplanamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.listBuiltinColorLookupsAsync(onResult: (List<Pair<String, String>>) -> Unit) {
    paintExecutor.execute {
        val out = mutableListOf<Pair<String, String>>()
        runCatching {
            val arr = org.json.JSONArray(engine.listBuiltinColorLookupsJson())
            for (i in 0 until arr.length()) {
                val obj = arr.optJSONObject(i) ?: continue
                val id = obj.optString("id", "")
                val lbl = obj.optString("label", id)
                if (id.isNotBlank()) out.add(id to lbl)
            }
        }.onFailure { err ->
            showStatus("Yerleşik LUT listesi yüklenemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
        viewModelScope.launch(Dispatchers.Main) { onResult(out) }
    }
}

fun EditorViewModel.updateProxyBuiltinColorLookup(lookId: String, opacity: Float) {
    if (lookId.isBlank()) return
    paintExecutor.execute {
        runCatching {
            engine.updateProxyBuiltinColorLookup(lookId, opacity)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.applyBuiltinColorLookupPro(lookId: String, opacity: Float, onDone: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            invalidateProxyQueue()
            runCatching {
                val info = engine.applyBuiltinColorLookupPro(lookId, opacity)
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Yerleşik LUT uygulandı: $lookId", 2200L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Yerleşik LUT hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.repeatLastFilterPro() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            invalidateProxyQueue()
            runCatching {
                val info = engine.repeatLastFilterPro()
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Son filtre tekrar uygulandı", 2200L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Son filtre tekrarlanamadı: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applySmartWarpPro(style: String, bend: Float, hDist: Float, vDist: Float, vertical: Boolean, interp: String = "bicubic") {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            invalidateProxyQueue()
            runCatching {
                val info = engine.applySmartWarpPro(style, bend, hDist, vDist, vertical, interp)
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Tahribatsız Akıllı Nesne bükmesi uygulandı", 2400L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Akıllı bükme hatası (önce katmanı Akıllı Nesneye çevir): ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.refreshActiveSmartFilters() {
    paintExecutor.execute {
        runCatching {
            val list = engine.getActiveSmartFilters()
            _uiState.update { it.copy(activeSmartFilters = list) }
        }
    }
}

fun EditorViewModel.setSmartFilterVisible(index: UInt, visible: Boolean) {
    paintExecutor.execute {
        runCatching {
            val info = engine.setSmartFilterVisible(index, visible)
            val layers = engine.getLayers()
            val sfs = engine.getActiveSmartFilters()
            _uiState.update { it.copy(docInfo = info, layers = layers, activeSmartFilters = sfs) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
        }.onFailure { err ->
            showStatus("Akıllı filtre hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.deleteSmartFilter(index: UInt) {
    paintExecutor.execute {
        runCatching {
            val info = engine.deleteSmartFilter(index)
            val layers = engine.getLayers()
            val sfs = engine.getActiveSmartFilters()
            _uiState.update { it.copy(docInfo = info, layers = layers, activeSmartFilters = sfs) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Akıllı filtre silindi", 1400L)
        }.onFailure { err ->
            showStatus("Silme hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.moveSmartFilter(fromIndex: UInt, toIndex: UInt) {
    paintExecutor.execute {
        runCatching {
            val info = engine.moveSmartFilter(fromIndex, toIndex)
            val sfs = engine.getActiveSmartFilters()
            _uiState.update { it.copy(docInfo = info, activeSmartFilters = sfs) }
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus("Sıralama hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.clearSmartFilters() {
    paintExecutor.execute {
        runCatching {
            val info = engine.clearSmartFilters()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, activeSmartFilters = emptyList()) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Tüm akıllı filtreler temizlendi", 1600L)
        }.onFailure { err ->
            showStatus("Temizleme hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.applyTrapPro(widthPx: Int) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyTrapPro(widthPx.coerceIn(1, 20).toUInt())
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, isBusy = false) }
                showActionHud("CMYK Trap uygulandı (${widthPx}px)")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Trap uygulanamadı (CMYK modu gerekli): ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyHslMixer(h: List<Float>, s: List<Float>, l: List<Float>) {
    enqueueProxyJob(ProxyJob.HslMixer(h, s, l))
}

fun EditorViewModel.applyHslMixer(h: List<Float>, s: List<Float>, l: List<Float>) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyHslMixer(h, s, l)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("HSL Renk Mikseri uygulandı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("HSL hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

// =========================================================================
// Phase 6 (v3.1.0): Shadows/Highlights, Replace/Match Color, Equalize,
// Desaturate & Direct Color Lookup
// =========================================================================

fun EditorViewModel.updateProxyShadowsHighlights(
    shadowAmount: Float,
    shadowTone: Float,
    shadowRadius: Float,
    highlightAmount: Float,
    highlightTone: Float,
    highlightRadius: Float,
    color: Float,
    midtone: Float,
    blackClip: Float,
    whiteClip: Float,
    markDirty: Boolean = true
) {
    launchLatestProxy(24L, markDirty = markDirty) {
        runCatching {
            engine.updateProxyShadowsHighlights(
                shadowAmount, shadowTone, shadowRadius,
                highlightAmount, highlightTone, highlightRadius,
                color, midtone, blackClip, whiteClip
            )
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus(translateEngineErrorTr(err), 1800L)
        }
    }
}

fun EditorViewModel.applyShadowsHighlights(
    shadowAmount: Float,
    shadowTone: Float,
    shadowRadius: Float,
    highlightAmount: Float,
    highlightTone: Float,
    highlightRadius: Float,
    color: Float,
    midtone: Float,
    blackClip: Float,
    whiteClip: Float,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyShadowsHighlights(
                    shadowAmount, shadowTone, shadowRadius,
                    highlightAmount, highlightTone, highlightRadius,
                    color, midtone, blackClip, whiteClip
                )
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Gölgeler & Parlaklıklar uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Gölgeler/Parlaklıklar hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyReplaceColor(
    colorHex: String,
    fuzziness: Float,
    hue: Float,
    saturation: Float,
    lightness: Float,
    localized: Boolean,
    range: Float,
    sampleX: Float,
    sampleY: Float,
    addPointsXy: List<Float> = emptyList(),
    subtractPointsXy: List<Float> = emptyList(),
    sampleOrder: List<String> = emptyList()
) {
    launchLatestProxy(24L) {
        runCatching {
            engine.updateProxyReplaceColor(
                colorHex, fuzziness, hue, saturation, lightness,
                localized, range, sampleX, sampleY,
                addPointsXy, subtractPointsXy, sampleOrder
            )
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus(translateEngineErrorTr(err), 1800L)
        }
    }
}

fun EditorViewModel.applyReplaceColor(
    colorHex: String,
    fuzziness: Float,
    hue: Float,
    saturation: Float,
    lightness: Float,
    localized: Boolean,
    range: Float,
    sampleX: Float,
    sampleY: Float,
    addPointsXy: List<Float> = emptyList(),
    subtractPointsXy: List<Float> = emptyList(),
    sampleOrder: List<String> = emptyList(),
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyReplaceColor(
                    colorHex, fuzziness, hue, saturation, lightness,
                    localized, range, sampleX, sampleY,
                    addPointsXy, subtractPointsXy, sampleOrder
                )
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Renk Değiştir uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Renk Değiştir hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyMatchColor(
    sourceLayerId: Long,
    luminance: Float,
    intensity: Float,
    fade: Float,
    neutralize: Boolean,
    useSelectionInSource: Boolean = false,
    useSelectionInTarget: Boolean = false
) {
    launchLatestProxy(24L) {
        runCatching {
            engine.updateProxyMatchColor(
                sourceLayerId, luminance, intensity, fade, neutralize,
                useSelectionInSource, useSelectionInTarget
            )
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus(translateEngineErrorTr(err), 1800L)
        }
    }
}

fun EditorViewModel.applyMatchColor(
    sourceLayerId: Long,
    luminance: Float,
    intensity: Float,
    fade: Float,
    neutralize: Boolean,
    useSelectionInSource: Boolean = false,
    useSelectionInTarget: Boolean = false,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyMatchColor(
                    sourceLayerId, luminance, intensity, fade, neutralize,
                    useSelectionInSource, useSelectionInTarget
                )
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Renk Eşleştir uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Renk Eşleştir hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applyEqualize(selectedAreaOnly: Boolean = true) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyEqualize(selectedAreaOnly)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Histogram Eşitle uygulandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Histogram Eşitle hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applyDesaturate() {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyDesaturate()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Doygunluk kaldırıldı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Doygunluk Kaldır hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applyDirectColorLookup(
    lookId: String,
    fileName: String,
    lutText: String,
    opacityPct: Float = 100f,
    onDone: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyDirectColorLookup(lookId, fileName, lutText, opacityPct)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Doğrudan 3D LUT uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Doğrudan 3D LUT hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}


// =========================================================================
// Phase 7 (v3.2.0): Smart Filters Conversion, Quick Filters v2, Smart Blur,
// Morph Min/Max, Custom 5x5 Kernel, Displace, Adaptive Wide Angle,
// Mezzotint, HSB/HSL & Video De-Interlace
// =========================================================================

fun EditorViewModel.convertForSmartFilters(onDone: () -> Unit = {}) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.convertForSmartFilters()
                val layers = engine.getLayers()
                val sfs = runCatching { engine.getActiveSmartFilters() }.getOrDefault(emptyList())
                _uiState.update { it.copy(docInfo = info, layers = layers, activeSmartFilters = sfs, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Akıllı Filtrelere dönüştürüldü", 2000L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Akıllı Filtre dönüşüm hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

private val QUICK_EFFECT_THUMB_IDS = listOf(
    "original",
    "filter.sharpen.sharpen",
    "filter.sharpen.sharpenMore",
    "filter.sharpen.sharpenEdges",
    "filter.blur.blur",
    "filter.blur.blurMore",
    "filter.blur.average",
    "filter.pixelate.facet",
    "filter.pixelate.fragment",
    "filter.noise.despeckle",
    "filter.video.ntscColors"
)

fun EditorViewModel.loadQuickEffectThumbs() {
    quickEffectThumbsJob?.cancel()
    quickEffectThumbsJob = viewModelScope.launch(Dispatchers.Default) {
        val out = LinkedHashMap<String, ImageBitmap>(QUICK_EFFECT_THUMB_IDS.size)
        for (cmdId in QUICK_EFFECT_THUMB_IDS) {
            ensureActive()
            val bmp = loadFilterProThumbnail(cmdId, "{}")
            ensureActive()
            if (bmp != null) {
                out[cmdId] = bmp
                _quickEffectThumbs.value = LinkedHashMap(out)
            }
        }
    }
}

fun EditorViewModel.updateProxyQuickFilterV2(
    filterId: String,
    markDirty: Boolean = true
) {
    launchLatestProxy(24L, markDirty = markDirty) {
        runCatching {
            engine.updateProxyQuickFilterV2(filterId)
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus(translateEngineErrorTr(err), 1800L)
        }
    }
}

fun EditorViewModel.applyQuickFilterV2(filterId: String, labelTr: String, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyQuickFilterV2(filterId)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("$labelTr uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("$labelTr hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxySmartBlur(
    radius: Float,
    threshold: Float,
    quality: String,
    mode: String,
    markDirty: Boolean = true
) {
    launchLatestProxy(24L, markDirty = markDirty) {
        runCatching {
            engine.updateProxySmartBlur(radius, threshold, quality, mode)
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus(translateEngineErrorTr(err), 1800L)
        }
    }
}

fun EditorViewModel.applySmartBlur(
    radius: Float,
    threshold: Float,
    quality: String,
    mode: String,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applySmartBlur(radius, threshold, quality, mode)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Akıllı Bulanıklık uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Akıllı Bulanıklık hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyMorphFilter(
    kind: String,
    radius: Float,
    preserve: String,
    markDirty: Boolean = true
) {
    launchLatestProxy(24L, markDirty = markDirty) {
        runCatching {
            engine.updateProxyMorphFilter(kind, radius, preserve)
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus(translateEngineErrorTr(err), 1800L)
        }
    }
}

fun EditorViewModel.applyMorphFilter(
    kind: String,
    radius: Float,
    preserve: String,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    val label = if (kind == "maximum") "Maksimum (Genişlet)" else "Minimum (Aşındır)"
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyMorphFilter(kind, radius, preserve)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("$label uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("$label hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyCustomKernel(
    kernel: List<Float>,
    scale: Float,
    offset: Float,
    markDirty: Boolean = true
) {
    launchLatestProxy(24L, markDirty = markDirty) {
        runCatching {
            engine.updateProxyCustomKernel(kernel, scale, offset)
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus(translateEngineErrorTr(err), 1800L)
        }
    }
}

fun EditorViewModel.applyCustomKernel(
    kernel: List<Float>,
    scale: Float,
    offset: Float,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyCustomKernel(kernel, scale, offset)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Özel 5×5 Çekirdek uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Özel 5×5 Çekirdek hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyDisplace(
    horizontal: Float,
    vertical: Float,
    fit: String,
    undefinedAreas: String,
    mapLayerId: Long,
    markDirty: Boolean = true
) {
    launchLatestProxy(24L, markDirty = markDirty) {
        runCatching {
            engine.updateProxyDisplace(horizontal, vertical, fit, undefinedAreas, mapLayerId)
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus(translateEngineErrorTr(err), 1800L)
        }
    }
}

fun EditorViewModel.applyDisplace(
    horizontal: Float,
    vertical: Float,
    fit: String,
    undefinedAreas: String,
    mapLayerId: Long,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyDisplace(horizontal, vertical, fit, undefinedAreas, mapLayerId)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Yer Değiştir (Displace) uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Yer Değiştir hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyAdaptiveWideAngle(
    model: String,
    focalLength: Float,
    cropFactor: Float,
    scalePct: Float,
    constraintsXy: List<Float>,
    constraintOrientations: List<String>,
    markDirty: Boolean = true
) {
    launchLatestProxy(32L, markDirty = markDirty) {
        runCatching {
            engine.updateProxyAdaptiveWideAngle(
                model, focalLength, cropFactor, scalePct, constraintsXy, constraintOrientations
            )
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus(translateEngineErrorTr(err), 1800L)
        }
    }
}

fun EditorViewModel.applyAdaptiveWideAngle(
    model: String,
    focalLength: Float,
    cropFactor: Float,
    scalePct: Float,
    constraintsXy: List<Float>,
    constraintOrientations: List<String>,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyAdaptiveWideAngle(
                    model, focalLength, cropFactor, scalePct, constraintsXy, constraintOrientations
                )
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Geniş Açı Düzeltme uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Geniş Açı Düzeltme hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyMezzotint(
    mezzotintType: String,
    seed: Int,
    markDirty: Boolean = true
) {
    launchLatestProxy(24L, markDirty = markDirty) {
        runCatching {
            engine.updateProxyMezzotint(mezzotintType, seed.coerceAtLeast(0).toUInt())
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus(translateEngineErrorTr(err), 1800L)
        }
    }
}

fun EditorViewModel.applyMezzotint(
    mezzotintType: String,
    seed: Int,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyMezzotint(mezzotintType, seed.coerceAtLeast(0).toUInt())
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Mezzotint uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Mezzotint hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyHsbHsl(
    inputMode: String,
    rowOrder: String,
    markDirty: Boolean = true
) {
    launchLatestProxy(24L, markDirty = markDirty) {
        runCatching {
            engine.updateProxyHsbHsl(inputMode, rowOrder)
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus(translateEngineErrorTr(err), 1800L)
        }
    }
}

fun EditorViewModel.applyHsbHsl(
    inputMode: String,
    rowOrder: String,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyHsbHsl(inputMode, rowOrder)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("HSB / HSL dönüşümü uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("HSB / HSL hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyDeInterlace(
    eliminate: String,
    createBy: String,
    markDirty: Boolean = true
) {
    launchLatestProxy(24L, markDirty = markDirty) {
        runCatching {
            engine.updateProxyDeinterlace(eliminate, createBy)
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus(translateEngineErrorTr(err), 1800L)
        }
    }
}

fun EditorViewModel.applyDeinterlace(
    eliminate: String,
    createBy: String,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyDeinterlace(eliminate, createBy)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Taramayı Kaldır (De-Interlace) uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("De-Interlace hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.loadFilterGalleryCatalog() {
    if (_filterGalleryCatalog.value.isNotEmpty()) return
    viewModelScope.launch(Dispatchers.Default) {
        val list = runCatching { engine.getFilterGalleryCatalog() }.getOrDefault(emptyList())
        if (list.isNotEmpty()) {
            _filterGalleryCatalog.value = list
        }
    }
}

fun EditorViewModel.loadFilterGalleryCategoryThumbs(categoryKeys: List<String>, maxDim: UInt = 88u) {
    filterGalleryThumbsJob?.cancel()
    val rev = filterThumbRevision.get()
    val existing = _filterGalleryThumbs.value
    val missing = (listOf("original") + categoryKeys).distinct().filter { !existing.containsKey(it) }
    if (missing.isEmpty()) return
    filterGalleryThumbsJob = viewModelScope.launch(Dispatchers.Default) {
        for (chunk in missing.chunked(8)) {
            ensureActive()
            val entries = runCatching {
                runOnEngineBlocking { engine.renderGalleryThumbnailsBatch(chunk, maxDim) }
            }.getOrNull() ?: continue
            ensureActive()
            if (filterThumbRevision.get() != rev) return@launch
            val decoded = LinkedHashMap<String, ImageBitmap>(entries.size)
            for (entry in entries) {
                val w = entry.width.toInt().coerceAtLeast(1)
                val h = entry.height.toInt().coerceAtLeast(1)
                val bytes = entry.rgba
                if (bytes.size < w * h * 4) continue
                val pixels = IntArray(w * h)
                for (i in 0 until w * h) {
                    val o = i * 4
                    val r = bytes[o].toInt() and 0xFF
                    val g = bytes[o + 1].toInt() and 0xFF
                    val b = bytes[o + 2].toInt() and 0xFF
                    val a = bytes[o + 3].toInt() and 0xFF
                    pixels[i] = (a shl 24) or (r shl 16) or (g shl 8) or b
                }
                decoded[entry.key] = Bitmap.createBitmap(pixels, w, h, Bitmap.Config.ARGB_8888).asImageBitmap()
            }
            if (decoded.isNotEmpty() && filterThumbRevision.get() == rev) {
                val merged = LinkedHashMap(_filterGalleryThumbs.value)
                merged.putAll(decoded)
                _filterGalleryThumbs.value = merged
            }
        }
    }
}

fun EditorViewModel.updateProxyFilterGallery(
    filterKey: String,
    paramsJson: String,
    markDirty: Boolean = true
) {
    launchLatestProxy(24L, markDirty = markDirty) {
        runCatching {
            engine.updateProxyFilterGallery(filterKey, paramsJson)
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus(translateEngineErrorTr(err), 1800L)
        }
    }
}

fun EditorViewModel.applyFilterGallery(
    filterKey: String,
    paramsJson: String,
    labelTr: String,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyFilterGallery(filterKey, paramsJson)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                invalidateFilterThumbCache()
                showStatus("$labelTr uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("$labelTr hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}
