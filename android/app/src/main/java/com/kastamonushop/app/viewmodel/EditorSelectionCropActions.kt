@file:OptIn(InternalEditorVmApi::class)

package com.kastamonushop.app.viewmodel

import androidx.lifecycle.viewModelScope
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.kastamonushop_ffi.StrokeSample
import com.kastamonushop.app.viewmodel.EditorViewModel.ProxyJob

fun EditorViewModel.resizeImage(width: Int, height: Int, resample: String, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.resizeImage(width.coerceIn(16, 8192).toUInt(), height.coerceIn(16, 8192).toUInt(), resample)
            val layers = engine.getLayers()
            layerBoundsDirty.set(true)
            _uiState.update {
                it.copy(
                    docInfo = info,
                    layers = layers,
                    allLayerBounds = emptyList(),
                    isBusy = false,
                    fitCameraSignal = it.fitCameraSignal + 1
                )
            }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Boyutlandırıldı: ${info.width}×${info.height} px", 2000L)
                        viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Boyutlandırma hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.setSelectCombineMode(mode: String) {
    _uiState.update {
        it.copy(
            selectAddMode = mode == "add",
            selectSubtractMode = mode == "subtract"
        )
    }
}

fun EditorViewModel.toggleSelectEllipse() {
    _uiState.update { it.copy(selectEllipse = !it.selectEllipse) }
}

fun EditorViewModel.updateWandTolerance(tol: Float) {
    val clamped = tol.coerceIn(0f, 150f)
    _uiState.update { it.copy(wandTolerance = clamped) }
    if (!_uiState.value.wandSmartMode && lastWandTapDoc != null) {
        pendingWandTol.set(clamped)
        if (wandTolDrainScheduled.compareAndSet(false, true)) {
            paintExecutor.execute { drainPendingWandTolerance() }
        }
    }
}

fun EditorViewModel.selectSubject() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val b = engine.selectSubject()
            val info = engine.getDocumentInfo()
            _uiState.update { it.copy(docInfo = info, selectionBounds = b, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (b != null) "Ana konu otomatik seçildi" else "Konu bulunamadı — Akıllı Fırça veya Elle Ekle kullanabilirsin", 2400L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Konu seçim hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.selectRect(x: Int, y: Int, width: Int, height: Int) {
    val s = _uiState.value
    val mode = when { s.selectSubtractMode -> "subtract"; s.selectAddMode -> "add"; else -> "replace" }
    paintExecutor.execute {
        runCatching {
            val b = engine.selectRect(x, y, width.coerceAtLeast(1).toUInt(), height.coerceAtLeast(1).toUInt(), s.selectEllipse, mode)
            val infoSel = runCatching { engine.getDocumentInfo() }.getOrNull()
            _uiState.update { it.copy(docInfo = infoSel ?: it.docInfo, selectionBounds = b) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (s.selectEllipse) "Elips alan seçildi" else "Dikdörtgen alan seçildi", 1600L)
        }.onFailure { err ->
            showStatus("Seçim hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
    }
}

fun EditorViewModel.selectMagicWand(docX: Float, docY: Float) {
    lastWandTapDoc = docX to docY
    val s = _uiState.value
    val tol = s.wandTolerance.toInt().coerceIn(0, 255).toUInt()
    val mode = when { s.selectSubtractMode -> "subtract"; s.selectAddMode -> "add"; else -> "replace" }
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val b = if (s.wandSmartMode) {
                engine.selectObjectAtPoint(docX.toInt(), docY.toInt(), mode)
            } else {
                engine.selectMagicWand(docX.toInt(), docY.toInt(), tol, s.wandContiguous, mode)
            }
            _uiState.update { it.copy(selectionBounds = b, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(
                if (b != null) {
                    if (s.wandSmartMode) "Nesne seçildi" else "Renk alanı seçildi"
                } else "Seçilecek alan bulunamadı",
                1600L
            )
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Değnek hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.selectInverse() {
    paintExecutor.execute {
        runCatching {
            val b = engine.selectInverse()
            val infoSel = runCatching { engine.getDocumentInfo() }.getOrNull()
            _uiState.update { it.copy(docInfo = infoSel ?: it.docInfo, selectionBounds = b) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Seçim tersine çevrildi", 1800L)
        }.onFailure { err ->
            showStatus("Ters seçim hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
    }
}

fun EditorViewModel.deselect() {
    paintExecutor.execute {
        runCatching {
            val info = engine.selectDeselect()
            _uiState.update { it.copy(docInfo = info, selectionBounds = readSelectionBoundsSafe("EditorSelectionCropActions")) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Seçim kaldırıldı", 1500L)
        }
    }
}

fun EditorViewModel.clearSelection() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.clearSelectionPixels()
                val layers = engine.getLayers()
                val selBounds = readSelectionBoundsSafe("EditorSelectionCropActions")
                layerBoundsDirty.set(true)
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        selectionBounds = selBounds,
                        isBusy = false
                    )
                }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Seçili alan silindi", 1800L)
            }.onFailure { err ->
                android.util.Log.w("EditorSelectionCropActions", "clearSelection failed", err)
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Silme hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.fillSelectionWithColor(colorHex: String) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.fillSelectionPixels(colorHex)
                val layers = engine.getLayers()
                val selBounds = readSelectionBoundsSafe("EditorSelectionCropActions")
                layerBoundsDirty.set(true)
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        selectionBounds = selBounds,
                        isBusy = false
                    )
                }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Seçili alan renkle dolduruldu", 1800L)
            }.onFailure { err ->
                android.util.Log.w("EditorSelectionCropActions", "fillSelectionWithColor failed", err)
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Doldurma hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.revealSelectionMask() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.revealSelectionMask()
            val layers = engine.getLayers()
            val sel = engine.getSelectionBounds()
            _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = sel, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Seçim katman maskesine dönüştürüldü", 2200L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Maske hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.perspectiveCrop(
    tlX: Float, tlY: Float,
    trX: Float, trY: Float,
    brX: Float, brY: Float,
    blX: Float, blY: Float
) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.perspectiveCrop(tlX, tlY, trX, trY, brX, brY, blX, blY)
            val layers = engine.getLayers()
            _uiState.update {
                it.copy(
                    docInfo = info,
                    layers = layers,
                    selectionBounds = readSelectionBoundsSafe("EditorSelectionCropActions"),
                    isBusy = false,
                    fitCameraSignal = it.fitCameraSignal + 1
                )
            }
            showStatus("Perspektif düzeltildi (${info.width}×${info.height})", 2200L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Perspektif hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applyPerspectiveCropPro(
    corners: List<Pair<Float, Float>>,
    width: Int?,
    height: Int?,
    interpolation: String,
    flattenUnsupported: Boolean,
    onSuccess: () -> Unit = {}
) {
    if (corners.size != 4) return
    val jsonCorners = corners.joinToString(prefix = "[", postfix = "]") { (x, y) ->
        String.format(java.util.Locale.US, "[%.2f,%.2f]", x, y)
    }
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                engine.applyPerspectiveCropPro(
                    jsonCorners,
                    width?.toUInt(),
                    height?.toUInt(),
                    interpolation,
                    flattenUnsupported
                )
            }.onSuccess { info ->
                val layers = runCatching { engine.getLayers() }.getOrNull()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers ?: it.layers,
                        allLayerBounds = bounds,
                        isBusy = false,
                        fitCameraSignal = it.fitCameraSignal + 1
                    )
                }
                refreshLayerThumbnails(force = false)
                showActionHud("Perspektif kırpıldı (${info.width}×${info.height})")
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                val msg = err.message ?: ""
                if (msg.contains("unsupported layers", ignoreCase = true)) {
                    showStatus("Metin/Akıllı Nesne katmanı var — 'Metin/SO Birleştir' seçeneğini açıp tekrar dene", 4200L)
                } else {
                    showStatus("Perspektif kırpma hatası: ${translateEngineErrorTr(err)}", 3400L)
                }
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.runCropAndStraightenPro(onSuccess: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true, statusMessage = "Fotoğraflar taranıp düzeltiliyor...") }
    paintExecutor.execute {
        try {
        runCatching {
            val count = engine.cropAndStraightenPro()
            val info = engine.getDocumentInfo()
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
            showStatus("$count fotoğraf kırpılıp düzeltildi", 2600L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { e ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Ayrılacak fotoğraf bulunamadı. Beyaz veya tekdüze arka planlı taranmış bir görsel kullanın.", 3800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

// One-shot CPU bake after 60 FPS GPU Rotate/Flip preview
fun EditorViewModel.applyTransformBatch(quarterTurnsCw: Int, flipH: Boolean, flipV: Boolean, onSuccess: () -> Unit = {}) {
    val turns = ((quarterTurnsCw % 4) + 4) % 4
    if (turns == 0 && !flipH && !flipV) {
        NativeSurfaceBridge.nativeSetFlipPreview(false, false)
        _uiState.update { it.copy(fitCameraSignal = it.fitCameraSignal + 1) }
        return
    }
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyCanvasTransformBatch(turns, flipH, flipV)
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeSetFlipPreview(false, false)
            _uiState.update {
                it.copy(
                    docInfo = info,
                    layers = layers,
                    isBusy = false,
                    fitCameraSignal = it.fitCameraSignal + 1
                )
            }
            showStatus("Dönüştürme uygulandı", 1800L)
                        viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            NativeSurfaceBridge.nativeSetFlipPreview(false, false)
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Döndürme hatası: ${translateEngineErrorTr(err)}", 3500L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.cropCanvas(x: Int, y: Int, width: Int, height: Int) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.cropCanvas(x, y, width, height)
            val layers = engine.getLayers()
            _uiState.update {
                it.copy(
                    docInfo = info,
                    layers = layers,
                    isBusy = false,
                    fitCameraSignal = it.fitCameraSignal + 1
                )
            }
            showStatus("Kırpıldı (${info.width}×${info.height})", 2200L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Kırpma hatası: ${translateEngineErrorTr(err)}", 3500L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.featherSelection(radius: Float = 6f) {
    paintExecutor.execute {
        runCatching {
            val b = engine.featherSelection(radius)
            val infoSel = runCatching { engine.getDocumentInfo() }.getOrNull()
            _uiState.update { it.copy(docInfo = infoSel ?: it.docInfo, selectionBounds = b) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Seçim kenarı yumuşatıldı (${radius.toInt()}px)", 1600L)
        }.onFailure { err ->
            showStatus("Yumuşatma hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
    }
}

fun EditorViewModel.applyLassoSelection(samples: List<StrokeSample>, magnetic: Boolean = false) {
    if (samples.size < 3) {
        showStatus("Kement için en az 3 nokta çizin", 1800L)
        return
    }
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = if (magnetic) {
                engine.selectMagneticLasso(samples, 12f, 12f, "replace", 0f)
            } else {
                engine.selectLasso(samples, "replace", 0f)
            }
            val bounds = readSelectionBoundsSafe("EditorSelectionCropActions")
            _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (magnetic) "Manyetik kement seçildi" else "Kement seçildi", 1500L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Kement hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyImageResize(width: Int, height: Int, resample: String) {
    enqueueProxyJob(ProxyJob.ImageResize(width.coerceIn(16, 8192), height.coerceIn(16, 8192), resample))
}

fun EditorViewModel.updateProxyModifySelection(op: String, radius: Float) {
    enqueueProxyJob(ProxyJob.ModifySelection(op, kotlin.math.round(radius)))
}

fun EditorViewModel.updateProxySelectSky(threshold: Float, softness: Float, mode: String, sampleAllLayers: Boolean) {
    enqueueProxyJob(ProxyJob.SelectSky(kotlin.math.round(threshold), kotlin.math.round(softness), mode, sampleAllLayers))
}

fun EditorViewModel.applySelectSky(threshold: Float, softness: Float, mode: String, sampleAllLayers: Boolean, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            engine.endProxyPreview()
            val info = engine.selectSky(threshold, softness, mode, sampleAllLayers)
            val bounds = readSelectionBoundsSafe("EditorSelectionCropActions")
            _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (bounds != null) "Gökyüzü seçildi" else "Gökyüzü bulunamadı", 1800L)
                        viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Gökyüzü seç: ${translateEngineErrorTr(err)}", 2400L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyColorRange(preset: String, colorHex: String, fuzziness: Float, invert: Boolean, mode: String, sampleAllLayers: Boolean) {
    enqueueProxyJob(ProxyJob.ColorRange(preset, colorHex, kotlin.math.round(fuzziness), invert, mode, sampleAllLayers))
}

fun EditorViewModel.applyColorRange(preset: String, colorHex: String, fuzziness: Float, invert: Boolean, mode: String, sampleAllLayers: Boolean, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            engine.endProxyPreview()
            val info = engine.selectColorRange(preset, colorHex, fuzziness, invert, mode, sampleAllLayers)
            val bounds = readSelectionBoundsSafe("EditorSelectionCropActions")
            _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (bounds != null) "Renk aralığı seçildi" else "Eşleşen renk bulunamadı", 1800L)
                        viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Renk aralığı: ${translateEngineErrorTr(err)}", 2400L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyFocusArea(rangePct: Float, noisePct: Float, mode: String, sampleAllLayers: Boolean) {
    enqueueProxyJob(ProxyJob.FocusArea(kotlin.math.round(rangePct), kotlin.math.round(noisePct), mode, sampleAllLayers))
}

fun EditorViewModel.applyFocusArea(rangePct: Float, noisePct: Float, mode: String, sampleAllLayers: Boolean, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            engine.endProxyPreview()
            val info = engine.selectFocusArea(rangePct, noisePct, mode, sampleAllLayers)
            val bounds = readSelectionBoundsSafe("EditorSelectionCropActions")
            _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (bounds != null) "Odak alanı seçildi" else "Odak alanı bulunamadı", 1800L)
                        viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Odak alanı: ${translateEngineErrorTr(err)}", 2400L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applyModifySelection(op: String, radius: Float, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            engine.endProxyPreview()
            val info = engine.modifySelection(op, radius)
            val bounds = readSelectionBoundsSafe("EditorSelectionCropActions")
            _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            val lbl = when (op) {
                "expand" -> "Seçim genişletildi"
                "contract" -> "Seçim daraltıldı"
                "border" -> "Kenarlık seçimi oluşturuldu"
                "smooth" -> "Seçim pürüzsüzleştirildi"
                else -> "Seçim yumuşatıldı"
            }
            showStatus(lbl, 1600L)
                        viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Seçim değiştir: ${translateEngineErrorTr(err)}", 2400L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applyGrowOrSimilarSelection(similar: Boolean, tolerance: Float, sampleAllLayers: Boolean = true, onSuccess: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.growOrSimilarSelection(similar, tolerance, sampleAllLayers)
            val bounds = readSelectionBoundsSafe("EditorSelectionCropActions")
            _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (similar) "Benzer renkler seçildi" else "Komşu benzer alan büyütüldü", 1600L)
                        viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Seçim hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.toggleQuickMaskMode(on: Boolean? = null) {
    val target = on ?: !_uiState.value.quickMaskMode
    paintExecutor.execute {
        runCatching {
            val active = engine.toggleQuickMaskMode(target)
            val bounds = readSelectionBoundsSafe("EditorSelectionCropActions")
            _uiState.update {
                it.copy(
                    quickMaskMode = active,
                    selectionBounds = bounds,
                    activeTool = if (active) ActiveTool.BRUSH else ActiveTool.NONE
                )
            }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (active) "Hızlı Maske AÇIK — Siyah/Beyaz fırçayla maskeyi boya" else "Hızlı Maske seçime dönüştürüldü", 2200L)
        }.onFailure { err ->
            showStatus("Hızlı Maske: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.maskHideSelection() {
    paintExecutor.execute {
        runCatching {
            val info = engine.maskHideSelection()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Seçim maskeyle gizlendi", 1600L)
        }.onFailure { err -> showStatus("Maske hatası: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.updateProxyRefineEdge(
    radius: Float, smartRadius: Boolean, smooth: Float, feather: Float,
    contrast: Float, shiftEdge: Float, decontaminate: Boolean, decontaminateAmount: Float,
    output: String, viewMode: String = "overlay"
) {
    enqueueProxyJob(ProxyJob.RefineEdgePro(
        radius, smartRadius, smooth, feather, contrast, shiftEdge, decontaminate, decontaminateAmount, output, viewMode
    ))
}

fun EditorViewModel.applyRefineEdgePro(
    radius: Float, smartRadius: Boolean, smooth: Float, feather: Float,
    contrast: Float, shiftEdge: Float, decontaminate: Boolean, decontaminateAmount: Float, output: String,
    onSuccess: () -> Unit = {}
) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyRefineEdgePro(
                radius, smartRadius, smooth, feather, contrast, shiftEdge, decontaminate, decontaminateAmount, output
            )
            val layers = engine.getLayers()
            val bounds = engine.getSelectionBounds()
            layerBoundsDirty.set(true)
            _uiState.update {
                it.copy(
                    docInfo = info,
                    layers = layers,
                    allLayerBounds = emptyList(),
                    selectionBounds = bounds,
                    isBusy = false
                )
            }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Kenar İnceltme uygulandı", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Kenar İnceltme hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.selectObjectAt(x: Float, y: Float, mode: String = "replace") {
    val hardEdge = _uiState.value.objectSelectHardEdge
    val sampleAll = _uiState.value.objectSelectSampleAll
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.selectObjectAt(x, y, mode, sampleAll, hardEdge)
            val bounds = engine.getSelectionBounds()
            _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (bounds != null) "Nesne seçildi" else "Nesne bulunamadı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Nesne seçimi: ${translateEngineErrorTr(err)}", 2400L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.selectObjectRect(x: Float, y: Float, w: Float, h: Float, mode: String = "replace") {
    val hardEdge = _uiState.value.objectSelectHardEdge
    val sampleAll = _uiState.value.objectSelectSampleAll
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.selectObjectRect(x, y, w, h, mode, sampleAll, hardEdge)
            val bounds = engine.getSelectionBounds()
            _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (bounds != null) "Nesne seçildi" else "Nesne bulunamadı", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Nesne seçimi: ${translateEngineErrorTr(err)}", 2400L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.selectAllCanvas() {
    paintExecutor.execute {
        runCatching {
            val info = engine.selectAllCanvas()
            val bounds = engine.getSelectionBounds()
            _uiState.update { it.copy(docInfo = info, selectionBounds = bounds) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Tüm tuval seçildi", 1400L)
        }.onFailure { err -> showStatus("Seçim hatası: ${translateEngineErrorTr(err)}", 2200L) }
    }
}

fun EditorViewModel.updateProxyTransformSelection(
    dx: Float, dy: Float, scaleXPct: Float, scaleYPct: Float, rotateDeg: Float,
    skewXDeg: Float, skewYDeg: Float, perspX: Float, perspY: Float,
    flipH: Boolean, flipV: Boolean, reference: String
) {
    enqueueProxyJob(ProxyJob.TransformSelection(
        dx, dy, scaleXPct, scaleYPct, rotateDeg, skewXDeg, skewYDeg,
        perspX, perspY, flipH, flipV, reference
    ))
}

fun EditorViewModel.applyTransformSelection(
    dx: Float, dy: Float, scaleXPct: Float, scaleYPct: Float, rotateDeg: Float,
    skewXDeg: Float, skewYDeg: Float, perspX: Float, perspY: Float,
    flipH: Boolean, flipV: Boolean, reference: String,
    onSuccess: () -> Unit = {}
) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyTransformSelection(
                dx, dy, scaleXPct, scaleYPct, rotateDeg, skewXDeg, skewYDeg,
                perspX, perspY, flipH, flipV, reference
            )
            val bounds = engine.getSelectionBounds()
            _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Seçim çerçevesi dönüştürüldü", 1600L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Seçim dönüştürme hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.cropCanvasWithAngle(
    x: Int,
    y: Int,
    width: Int,
    height: Int,
    angleDeg: Float,
    onSuccess: () -> Unit = {}
) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.cropCanvasWithAngle(x, y, width, height, angleDeg)
            val layers = engine.getLayers()
            val bounds = engine.getSelectionBounds()
            _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = bounds, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Kırpıldı (${info.width}×${info.height})", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Kırpma hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.canvasSizePro(
    width: Int,
    height: Int,
    anchor: String,
    extension: String,
    colorHex: String,
    onSuccess: () -> Unit = {}
) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.canvasSizePro(width.coerceIn(16, 16384).toUInt(), height.coerceIn(16, 16384).toUInt(), anchor, extension, colorHex)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Tuval boyutu: ${info.width}×${info.height}", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Tuval boyutu hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.trimCanvas(basedOn: String = "transparent", onSuccess: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.trimCanvas(basedOn)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Boşluklar kırpıldı (${info.width}×${info.height})", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Kırpma (Trim) hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.revealAllCanvas(onSuccess: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.revealAllCanvas()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Tüm taşan alanlar açıldı (${info.width}×${info.height})", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Tümünü göster hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.rotateCanvasArbitrary(angleDeg: Float, onSuccess: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.rotateCanvasArbitrary(angleDeg)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Tuval ${angleDeg.toInt()}° döndürüldü", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Döndürme hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.selectHistoryState(stateIndex: UInt) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.selectHistoryState(stateIndex)
            val layers = engine.getLayers()
            val bounds = engine.getSelectionBounds()
            val hData = engine.getHistoryPanelData()
            _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = bounds, historyData = hData, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Geçmiş adımı hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.selectHistorySnapshot(snapshotId: ULong) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.selectHistorySnapshot(snapshotId)
            val layers = engine.getLayers()
            val bounds = engine.getSelectionBounds()
            val hData = engine.getHistoryPanelData()
            _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = bounds, historyData = hData, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Anlık görüntüye dönüldü", 1600L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Anlık görüntü hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyRotateArbitrary(angleDeg: Float) {
    enqueueProxyJob(ProxyJob.RotateArbitrary(angleDeg))
}

fun EditorViewModel.updateProxyCanvasSize(width: Int, height: Int, anchor: String, extension: String, colorHex: String) {
    enqueueProxyJob(ProxyJob.CanvasSize(width, height, anchor, extension, colorHex))
}

fun EditorViewModel.listRecentCanvasSizesAsync(onResult: (List<RecentCanvasSize>) -> Unit) {
    paintExecutor.execute {
        val list = runCatching {
            val raw = engine.listRecentCanvasSizesJson()
            val arr = org.json.JSONObject(raw).optJSONArray("recent") ?: return@runCatching emptyList()
            buildList {
                for (i in 0 until arr.length()) {
                    val o = arr.optJSONObject(i) ?: continue
                    val w = o.optInt("width", 0)
                    val h = o.optInt("height", 0)
                    if (w >= 16 && h >= 16) {
                        add(
                            RecentCanvasSize(
                                width = w,
                                height = h,
                                dpi = o.optDouble("resolution", 72.0).toInt().coerceAtLeast(36),
                                bgMode = o.optString("background", "white")
                            )
                        )
                    }
                }
            }
        }.onFailure { err ->
            showStatus("Son tuval boyutları yüklenemedi: ${translateEngineErrorTr(err)}", 4200L)
        }.getOrDefault(emptyList())
        viewModelScope.launch(Dispatchers.Main) { onResult(list) }
    }
}

fun EditorViewModel.recordRecentCanvasSizePro(width: Int, height: Int, dpi: Float = 72f, bgMode: String = "white") {
    paintExecutor.execute {
        runCatching {
            engine.recordRecentCanvasSizePro(width.toUInt(), height.toUInt(), dpi, bgMode)
        }.onFailure { err ->
            showStatus("Son tuval boyutu kaydedilemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.floatSelectionPro(copy: Boolean, dx: Int = 24, dy: Int = 24) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.floatSelectionPro(copy, dx, dy)
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                val selBounds = readSelectionBoundsSafe("EditorSelectionCropActions")
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        allLayerBounds = bounds,
                        selectionBounds = selBounds,
                        isBusy = false
                    )
                }
                refreshLayerThumbnails(force = false)
                showActionHud(if (copy) "Seçim kopyalanıp yüzdürüldü" else "Seçim yüzdürüldü")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Seçim yüzdürülemedi: ${translateEngineErrorTr(err)}", 3800L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.dropFloatingSelectionPro() {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.dropFloatingSelectionPro()
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                val selBounds = readSelectionBoundsSafe("EditorSelectionCropActions")
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        allLayerBounds = bounds,
                        selectionBounds = selBounds,
                        isBusy = false
                    )
                }
                refreshLayerThumbnails(force = false)
                showActionHud("Yüzen seçim sabitlendi")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Yüzen seçim sabitlenemedi: ${translateEngineErrorTr(err)}", 3800L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.selectToolPresetPro(presetName: String, onSynced: ((org.json.JSONObject) -> Unit)? = null) {
    paintExecutor.execute {
        runCatching {
            val raw = engine.selectToolPresetPro(presetName)
            val obj = org.json.JSONObject(raw)
            val toolStr = obj.optString("tool", "").lowercase()
            val mappedTool = when (toolStr) {
                "brush" -> ActiveTool.BRUSH
                "eraser" -> ActiveTool.ERASER
                "pencil" -> ActiveTool.PENCIL
                "mixerbrush", "mixer_brush" -> ActiveTool.MIXER_BRUSH
                else -> null
            }
            val brushRaw = runCatching { engine.getBrushSettingsJson() }.getOrNull()
            val brushObj = if (!brushRaw.isNullOrBlank()) {
                runCatching { org.json.JSONObject(brushRaw) }.getOrNull()
            } else {
                obj.optJSONObject("options")?.optJSONObject("brush")
            }
            if (brushObj != null) {
                syncBrushUiFromJson(brushObj)
            }
            if (mappedTool != null) {
                _uiState.update { it.copy(activeTool = mappedTool) }
            }
            showActionHud("Araç şablonu: $presetName")
            if (onSynced != null && brushObj != null) {
                viewModelScope.launch(Dispatchers.Main) { onSynced(brushObj) }
            }
        }.onFailure { err ->
            showStatus("Araç şablonu uygulanamadı: ${translateEngineErrorTr(err)}", 3800L)
        }
    }
}

fun EditorViewModel.saveSelectionAsChannelPro(name: String, onDone: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.saveSelectionAsChannelPro(name)
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, isBusy = false) }
                showActionHud("Seçim kanala kaydedildi")
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Seçim kaydedilemedi: ${translateEngineErrorTr(err)}", 3600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.loadChannelAsSelectionPro(name: String, invert: Boolean) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.loadChannelAsSelectionPro(name, invert)
                val selBounds = readSelectionBoundsSafe("EditorSelectionCropActions")
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, selectionBounds = selBounds, isBusy = false) }
                showActionHud("Kanal seçim olarak yüklendi: $name")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kanal yüklenemedi: ${translateEngineErrorTr(err)}", 3600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.reselectPro() {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val b = engine.reselectPro()
                val info = runCatching { engine.getDocumentInfo() }.getOrNull()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info ?: it.docInfo, selectionBounds = b, isBusy = false) }
                showActionHud("Son seçim geri getirildi")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Geri getirilecek önceki seçim bulunamadı: ${translateEngineErrorTr(err)}", 3000L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.loadLuminositySelectionPro() {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val b = engine.loadLuminositySelectionPro()
                val info = runCatching { engine.getDocumentInfo() }.getOrNull()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info ?: it.docInfo, selectionBounds = b, isBusy = false) }
                showActionHud("Işıklılık (parlak alanlar) seçildi")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Işıklılık seçimi alınamadı: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}
