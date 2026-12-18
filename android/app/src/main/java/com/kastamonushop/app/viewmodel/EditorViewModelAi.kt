@file:OptIn(InternalEditorVmApi::class)

package com.kastamonushop.app.viewmodel

import android.content.Context
import androidx.lifecycle.viewModelScope
import com.kastamonushop.app.ai.AiBackgroundRemover
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.kastamonushop_ffi.DocumentInfo
import uniffi.kastamonushop_ffi.StrokeSample

data class AiBgRemoveUiState(
    val isInferring: Boolean = false,
    val isPreviewReady: Boolean = false,
    val errorMessage: String? = null,
    val mode: String = "mask",
    val refineEdges: Boolean = true,
    val edgeShiftPx: Float = 0f,
    val contrast: Float = 1.0f,
    val featherPx: Float = 0f,
    val invert: Boolean = false,
    val sampleAllLayers: Boolean = false
)

internal fun EditorViewModel.clearAiSessionCaches() {
    aiBgJob?.cancel()
    aiBgJob = null
    aiSelectJob?.cancel()
    aiSelectJob = null
    aiBgRawMask = null
    aiSubjectMaskCache = null
}

private suspend fun <T> EditorViewModel.runOnPaintExecutor(block: () -> T): T {
    val deferred = CompletableDeferred<T>()
    paintExecutor.execute {
        if (deferred.isCancelled) return@execute
        try {
            deferred.complete(block())
        } catch (t: Throwable) {
            deferred.completeExceptionally(t)
        }
    }
    return deferred.await()
}

private fun EditorViewModel.aiSubjectCacheKey(renderGen: ULong): String {
    val s = _uiState.value
    val d = s.docInfo
    val visibleSig = s.layers.joinToString(",") { "${it.id}:${if (it.visible) 1 else 0}" }
    return "${d?.name}|${d?.width}x${d?.height}|${d?.layerCount}|${d?.activeLayerId}|$visibleSig|g=$renderGen"
}

private fun EditorViewModel.syncUiAfterAiMatte(info: DocumentInfo) {
    val layers = runCatching { engine.getLayers() }
        .onFailure { err ->
            android.util.Log.w("EditorViewModelAi", "syncUiAfterAiMatte", err)
            showStatus("AI durum senkronizasyon hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
        .getOrNull()
    val bounds = runCatching { engine.getAllLayerBounds() }
        .onFailure { err ->
            android.util.Log.w("EditorViewModelAi", "syncUiAfterAiMatte", err)
            showStatus("AI durum senkronizasyon hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
        .getOrDefault(emptyList())
    val sel = runCatching { engine.getSelectionBounds() }
        .onFailure { err ->
            android.util.Log.w("EditorViewModelAi", "syncUiAfterAiMatte", err)
            showStatus("AI durum senkronizasyon hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
        .getOrNull()
    runCatching { NativeSurfaceBridge.nativeRenderFrame() }
        .onFailure { err -> android.util.Log.w("EditorViewModelAi", "nativeRenderFrame", err) }
    _uiState.update {
        it.copy(
            docInfo = info,
            layers = layers ?: it.layers,
            allLayerBounds = bounds,
            selectionBounds = sel
        )
    }
}

fun EditorViewModel.startAiBgRemoveSession(
    context: Context,
    sampleAllLayers: Boolean = _aiBgState.value.sampleAllLayers
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    aiSelectJob?.cancel()
    aiSelectJob = null
    aiBgJob?.cancel()
    aiBgRawMask = null
    val initial = _aiBgState.value.copy(
        isInferring = true,
        isPreviewReady = false,
        errorMessage = null,
        sampleAllLayers = sampleAllLayers
    )
    _aiBgState.value = initial

    val appCtx = context.applicationContext
    aiBgJob = viewModelScope.launch {
        _uiState.update { it.copy(isBusy = true) }
        try {
            val (renderGen, layerInput) = runOnPaintExecutor {
                engine.getRenderGeneration() to engine.renderActiveLayerRgbaForAi(512u, sampleAllLayers)
            }
            val rawMask = AiBackgroundRemover.inferMask(appCtx, layerInput)
            aiBgRawMask = rawMask
            if (sampleAllLayers) {
                aiSubjectMaskCache = aiSubjectCacheKey(renderGen) to rawMask
            }

            val cur = _aiBgState.value
            val info = runOnPaintExecutor {
                engine.previewAiMattePro(
                    maskL8 = rawMask.l8,
                    maskW = rawMask.width.toUInt(),
                    maskH = rawMask.height.toUInt(),
                    mode = cur.mode,
                    refineEdges = cur.refineEdges,
                    edgeShiftPx = cur.edgeShiftPx,
                    contrast = cur.contrast,
                    featherPx = cur.featherPx,
                    invert = cur.invert
                )
            }
            runOnPaintExecutor { syncUiAfterAiMatte(info) }
            _aiBgState.update {
                it.copy(isInferring = false, isPreviewReady = true, errorMessage = null)
            }
        } catch (ce: CancellationException) {
            throw ce
        } catch (t: Throwable) {
            val msg = translateEngineErrorTr(t)
            _aiBgState.update {
                it.copy(isInferring = false, isPreviewReady = false, errorMessage = msg)
            }
            showStatus(msg, 3600L)
        } finally {
            if (aiBgJob == coroutineContext[Job]) {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }
}

fun EditorViewModel.updateAiBgRemoveParams(
    mode: String? = null,
    refineEdges: Boolean? = null,
    edgeShiftPx: Float? = null,
    contrast: Float? = null,
    featherPx: Float? = null,
    invert: Boolean? = null
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _aiBgState.update { cur ->
        cur.copy(
            mode = mode ?: cur.mode,
            refineEdges = refineEdges ?: cur.refineEdges,
            edgeShiftPx = edgeShiftPx ?: cur.edgeShiftPx,
            contrast = contrast ?: cur.contrast,
            featherPx = featherPx ?: cur.featherPx,
            invert = invert ?: cur.invert
        )
    }
    val rawMask = aiBgRawMask ?: return
    val next = _aiBgState.value

    aiBgJob?.cancel()
    aiBgJob = viewModelScope.launch {
        delay(45L)
        _uiState.update { it.copy(isBusy = true) }
        try {
            val info = runOnPaintExecutor {
                engine.previewAiMattePro(
                    maskL8 = rawMask.l8,
                    maskW = rawMask.width.toUInt(),
                    maskH = rawMask.height.toUInt(),
                    mode = next.mode,
                    refineEdges = next.refineEdges,
                    edgeShiftPx = next.edgeShiftPx,
                    contrast = next.contrast,
                    featherPx = next.featherPx,
                    invert = next.invert
                )
            }
            runOnPaintExecutor { syncUiAfterAiMatte(info) }
        } catch (ce: CancellationException) {
            throw ce
        } catch (t: Throwable) {
            val msg = translateEngineErrorTr(t)
            showStatus(msg, 3200L)
        } finally {
            if (aiBgJob == coroutineContext[Job]) {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }
}

fun EditorViewModel.commitAiBgRemoveSession(onCommitted: () -> Unit) {
    if ((aiBgRawMask == null && !_aiBgState.value.isPreviewReady) || _uiState.value.isBusy) return
    val activeJob = aiBgJob
    val modeAtCommit = _aiBgState.value.mode
    _uiState.update { it.copy(isBusy = true) }
    aiBgJob = viewModelScope.launch {
        try {
            activeJob?.join()
            val info = runOnPaintExecutor {
                engine.commitAiMattePro()
            }
            runOnPaintExecutor { syncUiAfterAiMatte(info) }
            aiBgRawMask = null
            _aiBgState.value = AiBgRemoveUiState()
            refreshLayerThumbnails(force = false)
            val toast = when (modeAtCommit) {
                "selection" -> "AI Özne Seçimi uygulandı"
                "cutout_layer" -> "AI Özne Katmanı oluşturuldu"
                else -> "AI Arka Plan Sil uygulandı"
            }
            showStatus(toast, 2400L)
            withContext(Dispatchers.Main) { onCommitted() }
        } catch (ce: CancellationException) {
            throw ce
        } catch (t: Throwable) {
            showStatus(translateEngineErrorTr(t), 3200L)
        } finally {
            if (aiBgJob == coroutineContext[Job]) {
                aiBgJob = null
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }
}

fun EditorViewModel.cancelAiBgRemoveSession(onCancelled: () -> Unit = {}) {
    aiBgJob?.cancel()
    aiBgJob = null
    aiBgRawMask = null
    _aiBgState.value = AiBgRemoveUiState()
    paintExecutor.execute {
        try {
            val info = runCatching { engine.cancelAiMattePro() }
                .onFailure { err ->
                    android.util.Log.w("EditorViewModelAi", "cancelAiMattePro", err)
                    showStatus("AI iptal hatası: ${translateEngineErrorTr(err)}", 2400L)
                }
                .getOrNull()
            if (info != null) {
                syncUiAfterAiMatte(info)
            } else {
                runCatching { NativeSurfaceBridge.nativeRenderFrame() }
                    .onFailure { err -> android.util.Log.w("EditorViewModelAi", "nativeRenderFrame", err) }
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
            viewModelScope.launch(Dispatchers.Main) { onCancelled() }
        }
    }
}

fun EditorViewModel.selectSubjectAi(context: Context) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    aiBgJob?.cancel()
    aiBgJob = null
    aiSelectJob?.cancel()
    val appCtx = context.applicationContext
    aiSelectJob = viewModelScope.launch {
        _uiState.update { it.copy(isBusy = true) }
        try {
            val renderGen = runOnPaintExecutor { engine.getRenderGeneration() }
            val cacheKey = aiSubjectCacheKey(renderGen)
            val cached = aiSubjectMaskCache?.takeIf { it.first == cacheKey }?.second
            val rawMask = cached ?: run {
                val (genAtRender, layerInput) = runOnPaintExecutor {
                    engine.getRenderGeneration() to engine.renderActiveLayerRgbaForAi(512u, true)
                }
                AiBackgroundRemover.inferMask(appCtx, layerInput).also {
                    aiSubjectMaskCache = aiSubjectCacheKey(genAtRender) to it
                }
            }
            val info = runOnPaintExecutor {
                engine.previewAiMattePro(
                    maskL8 = rawMask.l8,
                    maskW = rawMask.width.toUInt(),
                    maskH = rawMask.height.toUInt(),
                    mode = "selection",
                    refineEdges = true,
                    edgeShiftPx = 0f,
                    contrast = 1.15f,
                    featherPx = 0f,
                    invert = false
                )
                engine.commitAiMattePro()
            }
            runOnPaintExecutor { syncUiAfterAiMatte(info) }
            showStatus("AI Özne seçildi", 2200L)
        } catch (ce: CancellationException) {
            throw ce
        } catch (t: Throwable) {
            android.util.Log.w("EditorViewModelAi", "selectSubjectAi fallback", t)
            runOnPaintExecutor {
                runCatching { engine.cancelAiMattePro() }
                    .onFailure { err -> android.util.Log.w("EditorViewModelAi", "cancelAiMattePro fallback", err) }
                runCatching {
                    val b = engine.selectSubject()
                    val docInfo = runCatching { engine.getDocumentInfo() }
                        .onFailure { err -> android.util.Log.w("EditorViewModelAi", "getDocumentInfo fallback", err) }
                        .getOrNull()
                    _uiState.update { it.copy(docInfo = docInfo ?: it.docInfo, selectionBounds = b) }
                    runCatching { NativeSurfaceBridge.nativeRenderFrame() }
                        .onFailure { err -> android.util.Log.w("EditorViewModelAi", "nativeRenderFrame fallback", err) }
                    showStatus(if (b != null) "Ana konu seçildi" else "Konu algılanamadı", 2400L)
                }.onFailure { err ->
                    android.util.Log.w("EditorViewModelAi", "selectSubject fallback failed", err)
                    showStatus("Konu seçimi hatası: ${translateEngineErrorTr(err)}", 3000L)
                }
            }
        } finally {
            if (aiSelectJob == coroutineContext[Job]) {
                aiSelectJob = null
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }
}

fun EditorViewModel.applyAiSmartEraseSelectionStroke(context: Context, samples: List<StrokeSample>) {
    if (samples.isEmpty()) return
    aiSelectJob?.cancel()
    val appCtx = context.applicationContext
    val brushSize = _uiState.value.brushSize

    aiSelectJob = viewModelScope.launch {
        try {
            val renderGen = runOnPaintExecutor { engine.getRenderGeneration() }
            val cacheKey = aiSubjectCacheKey(renderGen)
            val cachedMask = aiSubjectMaskCache?.takeIf { it.first == cacheKey }?.second

            val mask = if (cachedMask != null) {
                cachedMask
            } else {
                _uiState.update { it.copy(isBusy = true) }
                runCatching {
                    val (genAtRender, layerInput) = runOnPaintExecutor {
                        engine.getRenderGeneration() to engine.renderActiveLayerRgbaForAi(512u, true)
                    }
                    AiBackgroundRemover.inferMask(appCtx, layerInput).also {
                        aiSubjectMaskCache = aiSubjectCacheKey(genAtRender) to it
                    }
                }.onFailure { err ->
                    android.util.Log.w("EditorViewModelAi", "smartErase AI infer fallback", err)
                }.getOrNull()
            }

            runOnPaintExecutor {
                val bounds = engine.aiSmartEraseSelectionStrokePro(
                    samples = samples,
                    brushSizePx = brushSize,
                    aiMaskL8 = mask?.l8 ?: ByteArray(0),
                    maskW = (mask?.width ?: 0).toUInt(),
                    maskH = (mask?.height ?: 0).toUInt()
                )
                val info = runCatching { engine.getDocumentInfo() }
                    .onFailure { err -> android.util.Log.w("EditorViewModelAi", "getDocumentInfo smartErase", err) }
                    .getOrNull()
                _uiState.update { it.copy(docInfo = info ?: it.docInfo, selectionBounds = bounds) }
                runCatching { NativeSurfaceBridge.nativeRenderFrame() }
                    .onFailure { err -> android.util.Log.w("EditorViewModelAi", "nativeRenderFrame smartErase", err) }
            }
        } catch (ce: CancellationException) {
            throw ce
        } catch (t: Throwable) {
            android.util.Log.w("EditorViewModelAi", "applyAiSmartEraseSelectionStroke", t)
            showStatus("AI Akıllı Silgi hatası: ${translateEngineErrorTr(t)}", 3000L)
        } finally {
            if (aiSelectJob == coroutineContext[Job]) {
                aiSelectJob = null
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }
}
