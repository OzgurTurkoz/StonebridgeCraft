@file:OptIn(InternalEditorVmApi::class)

package com.kastamonushop.app.viewmodel

import android.content.Context
import androidx.lifecycle.viewModelScope
import com.kastamonushop.app.ai.AiBackgroundRemover
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.kastamonushop_ffi.DocumentInfo

data class AiBgRemoveUiState(
    val isInferring: Boolean = false,
    val isPreviewReady: Boolean = false,
    val errorMessage: String? = null,
    val mode: String = "mask",
    val refineEdges: Boolean = true,
    val edgeShiftPx: Float = 0f,
    val contrast: Float = 1.0f,
    val featherPx: Float = 0f,
    val invert: Boolean = false
)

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
    NativeSurfaceBridge.nativeRenderFrame()
    _uiState.update {
        it.copy(
            docInfo = info,
            layers = layers ?: it.layers,
            allLayerBounds = bounds,
            selectionBounds = sel
        )
    }
}

fun EditorViewModel.startAiBgRemoveSession(context: Context) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    aiBgJob?.cancel()
    aiBgRawMask = null
    val initial = AiBgRemoveUiState(isInferring = true, isPreviewReady = false, errorMessage = null)
    _aiBgState.value = initial

    val appCtx = context.applicationContext
    aiBgJob = viewModelScope.launch {
        _uiState.update { it.copy(isBusy = true) }
        try {
            val layerInput = runOnPaintExecutor {
                engine.renderActiveLayerRgbaForAi(1024u)
            }
            val rawMask = AiBackgroundRemover.inferMask(appCtx, layerInput)
            aiBgRawMask = rawMask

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
            _uiState.update { it.copy(isBusy = false) }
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
            _uiState.update { it.copy(isBusy = false) }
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
            aiBgJob = null
            _uiState.update { it.copy(isBusy = false) }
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
                NativeSurfaceBridge.nativeRenderFrame()
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
            viewModelScope.launch(Dispatchers.Main) { onCancelled() }
        }
    }
}
