@file:OptIn(InternalEditorVmApi::class)

package com.kastamonushop.app.viewmodel

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Environment
import java.nio.ByteBuffer
import androidx.compose.ui.graphics.asImageBitmap
import androidx.lifecycle.viewModelScope
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import androidx.compose.ui.graphics.ImageBitmap
import android.content.ContentValues
import android.provider.MediaStore
import com.kastamonushop.app.data.SavedGalleryStore
import com.kastamonushop.app.data.ProjectDraftStore
import com.kastamonushop.app.data.MacroRecipe
import com.kastamonushop.app.data.QualitySettingsStore
import uniffi.kastamonushop_ffi.SampledColorInfo
import uniffi.kastamonushop_ffi.SelectionBounds
import android.content.ContentResolver
import java.io.File
import com.kastamonushop.app.data.SavedPhotoItem
import com.kastamonushop.app.viewmodel.EditorViewModel.Tuple4
import com.kastamonushop.app.viewmodel.EditorViewModel.Quadruple

internal fun readUriBytesBounded(
    contentResolver: android.content.ContentResolver,
    uri: android.net.Uri,
    maxBytes: Int,
    label: String
): ByteArray {
    val stream = contentResolver.openInputStream(uri) ?: error("$label okunamadı")
    return stream.use { input ->
        val out = java.io.ByteArrayOutputStream()
        val buf = ByteArray(8192)
        var total = 0
        while (true) {
            val n = input.read(buf)
            if (n < 0) break
            total += n
            if (total > maxBytes) {
                val maxMb = maxBytes / (1024 * 1024)
                error("$label boyutu çok büyük (maksimum ${maxMb} MB)")
            }
            out.write(buf, 0, n)
        }
        out.toByteArray()
    }
}

internal fun EditorViewModel.cancelPrewarmProxyJob() {
    prewarmProxyJob?.cancel()
    prewarmProxyJob = null
}

internal fun EditorViewModel.schedulePrewarmProxyCache() {
    cancelPrewarmProxyJob()
    prewarmProxyJob = viewModelScope.launch(Dispatchers.Default) {
        delay(200L)
        ensureActive()
        executeAux {
            if (!isActive) return@executeAux
            runCatching { engine.prewarmProxyCache() }
                .onFailure { err ->
                    android.util.Log.w("EditorIoDocumentActions", "prewarmProxyCache failed", err)
                }
        }
    }
}

internal fun EditorViewModel.readSelectionBoundsSafe(tag: String): SelectionBounds? =
    runCatching { engine.getSelectionBounds() }
        .onFailure { err ->
            android.util.Log.w(tag, "getSelectionBounds failed", err)
        }
        .getOrNull()

fun EditorViewModel.requestCanvasRefresh() {
    paintExecutor.execute {
        runCatching { NativeSurfaceBridge.nativeRenderFrame() }
            .onFailure { err ->
                android.util.Log.w("EditorIoDocumentActions", "requestCanvasRefresh failed", err)
            }
    }
}

fun EditorViewModel.getEngineProgressPermille(): Int =
    runCatching { engine.getProgressPermille().toInt().coerceIn(0, 1000) }
        .onFailure { err ->
            android.util.Log.w("EditorIoDocumentActions", "getProgressPermille failed", err)
        }
        .getOrDefault(0)

fun EditorViewModel.loadGalleryThumbs() {
    paintExecutor.execute {
        runCatching {
            val raw = engine.renderFilterGalleryThumbs(80u)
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
            _galleryThumbs.value = out
        }
    }
}

fun EditorViewModel.loadSavedGallery(context: Context) {
    viewModelScope.launch(Dispatchers.IO) {
        val items = SavedGalleryStore.list(context)
        _uiState.update { it.copy(savedPhotos = items) }
    }
}

fun EditorViewModel.deleteSavedPhoto(context: Context, id: String) {
    viewModelScope.launch(Dispatchers.IO) {
        val remaining = SavedGalleryStore.delete(context, id)
        _uiState.update { it.copy(savedPhotos = remaining) }
    }
}

@Volatile private var lastHistogramMs: Long = 0L

fun EditorViewModel.refreshHistogram(force: Boolean = false) {
    val now = android.os.SystemClock.uptimeMillis()
    if (!force && now - lastHistogramMs < 110L) return
    if (!histogramRefreshPending.compareAndSet(false, true)) return
    lastHistogramMs = now
    paintExecutor.execute {
        try {
            val h = runCatching { engine.getActiveHistogram() }.getOrNull()
            if (h != null) {
                _uiState.update { it.copy(histogram = h) }
            }
        } finally {
            histogramRefreshPending.set(false)
        }
    }
}

fun EditorViewModel.clearHistogram() {
    histogramRefreshPending.set(false)
    _uiState.update { it.copy(histogram = null) }
}

fun EditorViewModel.sampleColorAtNorm(nx: Float, ny: Float, onResult: (SampledColorInfo) -> Unit) {
    paintExecutor.execute {
        val info = runCatching { engine.sampleColorAtNorm(nx, ny) }.getOrNull()
        if (info != null) {
            viewModelScope.launch(Dispatchers.Main) { onResult(info) }
        }
    }
}

fun EditorViewModel.setHistoryLimit(context: Context, steps: Int) {
    val clamped = steps.coerceIn(20, 250)
    QualitySettingsStore.saveHistoryLimit(context, clamped)
    _uiState.update { it.copy(historyLimit = clamped) }
    paintExecutor.execute {
        runCatching { engine.setHistoryLimit(clamped.toUInt()) }
    }
    showStatus("Geri alma limiti: $clamped adım", 2000L)
}

fun EditorViewModel.saveProjectDraft(context: Context, title: String? = null, onDone: (Boolean) -> Unit = {}) {
    val docName = title ?: currentSavedDisplayName ?: _uiState.value.docInfo?.name ?: "Proje"
    viewModelScope.launch(Dispatchers.IO) {
        _uiState.update { it.copy(isBusy = true) }
        val ok = try {
            runCatching {
                val (pcraftBytes, thumbPng) = runOnEngineBlocking {
                    val pc = engine.exportDocumentBytes("pcraft")
                    val th = runCatching { engine.exportDocumentBytes("png") }.getOrNull()
                    pc to th
                }
                val saved = ProjectDraftStore.saveProject(context, docName, pcraftBytes, thumbPng)
                if (saved != null) {
                    ProjectDraftStore.clearAutosave(context)
                }
                saved != null
            }.getOrDefault(false)
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
        if (ok) showStatus("Katmanlı proje kaydedildi (.pcraft)", 2200L)
        else showStatus("Proje kaydedilemedi", 2600L)
        withContext(Dispatchers.Main) { onDone(ok) }
    }
}

fun EditorViewModel.autoSaveDraft(context: Context) {
    if (_uiState.value.docInfo == null) return
    viewModelScope.launch(Dispatchers.IO) {
        runCatching {
            val pcraftBytes = runOnEngineBlocking { engine.exportDocumentBytes("pcraft") }
            ProjectDraftStore.writeAutosave(context, pcraftBytes, null)
        }
    }
}

fun EditorViewModel.timelineInfoAsync(onResult: (Boolean, Float, Int, Int) -> Unit) {
    paintExecutor.execute {
        val res = runCatching {
            val raw = engine.timelineInfoJson()
            val tl = org.json.JSONObject(raw).optJSONObject("timeline")
            if (tl == null) {
                val count = engine.getLayers().size.coerceAtLeast(1)
                Quadruple(false, 6f, 0, count)
            } else {
                Quadruple(
                    true,
                    tl.optDouble("fps", 6.0).toFloat(),
                    tl.optInt("current", 0),
                    tl.optInt("duration", 1).coerceAtLeast(1)
                )
            }
        }.getOrNull()
        viewModelScope.launch(Dispatchers.Main) {
            if (res != null) onResult(res.a, res.b, res.c, res.d)
        }
    }
}

fun EditorViewModel.timelineCreateOrUpdatePro(duration: Int, fps: Float, exists: Boolean, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            if (exists) {
                engine.timelineSetPropsPro(duration.coerceAtLeast(1).toUInt(), fps)
            } else {
                engine.timelineCreatePro(duration.coerceAtLeast(1).toUInt(), fps)
            }
            NativeSurfaceBridge.nativeRenderFrame()
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Zaman çizelgesi hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
    }
}

fun EditorViewModel.timelineSetFramePro(frame: Int, syncLayerVisibility: Boolean) {
    paintExecutor.execute {
        runCatching {
            val info = engine.timelineSetFramePro(frame.coerceAtLeast(0).toUInt(), syncLayerVisibility)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.timelineAddFrameLayerPro(duplicateCurrent: Boolean, onDone: (Int) -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            val info = engine.timelineAddFrameLayerPro(duplicateCurrent)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (duplicateCurrent) "Kare çoğaltıldı" else "Yeni boş kare eklendi", 1600L)
            viewModelScope.launch(Dispatchers.Main) { onDone(layers.size) }
        }.onFailure { err ->
            showStatus("Kare eklenemedi: ${translateEngineErrorTr(err)}", 2600L)
        }
    }
}

fun EditorViewModel.timelineRestoreLayerVisibilitiesPro(visibleIds: List<ULong>, showAll: Boolean = false) {
    paintExecutor.execute {
        runCatching {
            val info = engine.timelineRestoreLayerVisibilitiesPro(visibleIds, showAll)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            if (showAll) showStatus("Tüm katmanlar görünür yapıldı", 1600L)
        }
    }
}

fun EditorViewModel.timelineDeletePro(onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.timelineDeletePro()
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Zaman çizelgesi kapatıldı", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Zaman çizelgesi silinemedi: ${translateEngineErrorTr(err)}", 2600L)
        }
    }
}

fun EditorViewModel.exportAnimatedGifToUri(
    context: Context,
    uri: Uri,
    fps: Float,
    maxDim: Int,
    loopForever: Boolean,
    useLayersAsFrames: Boolean
) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val bytes = engine.exportAnimatedGifBytes(
                fps = fps,
                maxDim = maxDim.coerceIn(64, 1080).toUInt(),
                loopForever = loopForever,
                useLayersAsFrames = useLayersAsFrames
            )
            context.contentResolver.openOutputStream(uri)?.use { os ->
                os.write(bytes)
                os.flush()
            } ?: throw IllegalStateException("Dosya yazma akışı açılamadı")
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Animasyonlu GIF kaydedildi (${bytes.size / 1024} KB)", 2800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("GIF dışa aktarma hatası: ${translateEngineErrorTr(err)}", 3200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.runPhotomergePro(
    context: android.content.Context,
    uris: List<android.net.Uri>,
    layout: String,
    blend: Boolean,
    vignetteRemoval: Boolean,
    geometricCorrection: Boolean,
    contentAwareFill: Boolean,
    focalLengthMm: Float,
    onSuccess: () -> Unit = {}
) {
    if (uris.size < 2) {
        showStatus("En az 2 fotoğraf seçin", 2200L)
        return
    }
    _uiState.update { it.copy(isBusy = true, statusMessage = "Panorama birleştiriliyor...") }
    paintExecutor.execute {
        val files = runCatching { copyUrisToTempFiles(context, uris, "pano", normalizeToFirstSize = false, maxDim = 2048) }.getOrDefault(emptyList())
        try {
            if (files.size < 2) {
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Fotoğraflar okunamadı", 2400L)
                return@execute
            }
            val pathsArr = org.json.JSONArray()
            files.forEach { pathsArr.put(it.absolutePath) }
            val body = org.json.JSONObject()
                .put("paths", pathsArr)
                .put("layout", layout)
                .put("blend", blend)
                .put("vignetteRemoval", vignetteRemoval)
                .put("geometricCorrection", geometricCorrection)
                .put("contentAwareFill", contentAwareFill)
                .put("focalLength", focalLengthMm.toDouble())
            val info = engine.photomergePro(body.toString())
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
            showStatus("Panorama hazır: ${info.width}×${info.height}", 2600L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        } catch (e: Exception) {
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Eşleşen ortak alan bulunamadı. Birbiriyle yan yana örtüşen en az 2 fotoğraf seçip tekrar deneyin.", 4000L)
        } finally {
            files.forEach { runCatching { it.delete() } }
        }
    }
}

fun EditorViewModel.runMergeToHdrPro(
    context: android.content.Context,
    uris: List<android.net.Uri>,
    align: Boolean,
    removeGhosts: Boolean,
    mode: String,
    method: String,
    radius: Float,
    strength: Float,
    gamma: Float,
    exposure: Float,
    detail: Float,
    shadow: Float,
    highlight: Float,
    vibrance: Float,
    saturation: Float,
    onSuccess: () -> Unit = {}
) {
    if (uris.size < 2) {
        showStatus("En az 2 pozlama fotoğrafı seçin", 2200L)
        return
    }
    _uiState.update { it.copy(isBusy = true, statusMessage = "HDR Pro birleştiriliyor...") }
    paintExecutor.execute {
        val files = runCatching { copyUrisToTempFiles(context, uris, "hdr", normalizeToFirstSize = true, maxDim = 2048) }.getOrDefault(emptyList())
        try {
            if (files.size < 2) {
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Fotoğraflar okunamadı", 2400L)
                return@execute
            }
            val pathsArr = org.json.JSONArray()
            files.forEach { pathsArr.put(it.absolutePath) }
            val body = org.json.JSONObject()
                .put("paths", pathsArr)
                .put("align", align)
                .put("removeGhosts", removeGhosts)
                .put("mode", mode)
                .put("method", method)
                .put("radius", radius.toDouble())
                .put("strength", strength.toDouble())
                .put("gamma", gamma.toDouble())
                .put("exposure", exposure.toDouble())
                .put("detail", detail.toDouble())
                .put("shadow", shadow.toDouble())
                .put("highlight", highlight.toDouble())
                .put("vibrance", vibrance.toDouble())
                .put("saturation", saturation.toDouble())
            val info = engine.mergeToHdrPro(body.toString())
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
            showStatus("HDR Pro hazır: ${info.width}×${info.height}", 2600L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        } catch (e: Exception) {
            _uiState.update { it.copy(isBusy = false) }
            showStatus("HDR birleştirme tamamlanamadı. Aynı sahnenin farklı parlaklıktaki (koyu/normal/açık) 2+ fotoğrafını seçin.", 4000L)
        } finally {
            files.forEach { runCatching { it.delete() } }
        }
    }
}

fun EditorViewModel.runMacroRecipe(recipe: MacroRecipe) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            var lastInfo = _uiState.value.docInfo
            var okCount = 0
            var failCount = 0
            var lastErr: String? = null
            for (step in recipe.steps) {
                runCatching { engine.runMacroStep(step.cmdId, step.paramsJson) }
                    .onSuccess { info ->
                        lastInfo = info
                        okCount++
                    }
                    .onFailure { err ->
                        failCount++
                        lastErr = translateEngineErrorTr(err)
                    }
            }
            val layers = runCatching { engine.getLayers() }.getOrNull()
            val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(docInfo = lastInfo, layers = layers ?: it.layers, allLayerBounds = bounds, isBusy = false) }
            refreshLayerThumbnails(force = false)
            if (failCount > 0) {
                showStatus("${recipe.name}: $okCount adım başarılı, $failCount adım başarısız (${lastErr ?: "Hata"})", 3800L)
            } else {
                showActionHud("${recipe.name} uygulandı ($okCount adım)")
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.sampleColorAt(docX: Float, docY: Float) {
    pendingSamplePt.set(docX to docY)
    if (sampleDrainScheduled.compareAndSet(false, true)) {
        paintExecutor.execute { drainPendingColorSamples() }
    }
}

/** Quick-saves the current document as a full multi-layer `.pcraft` project + JPG preview in Home gallery. */
fun EditorViewModel.quickSaveToGallery(context: Context, onSaved: () -> Unit) {
    viewModelScope.launch(Dispatchers.IO) {
        _uiState.update { it.copy(isBusy = true) }
        try {
            runCatching {
                val (bytes, previewBytes, ext) = runOnEngineBlocking {
                    val pcraftBytes = runCatching { engine.exportDocumentBytes("pcraft") }.getOrNull()
                    val prevBytes = runCatching { engine.exportDocumentBytes("jpg") }.getOrNull()
                    val usePcraft = pcraftBytes != null && pcraftBytes.isNotEmpty()
                    val outBytes = if (usePcraft) pcraftBytes!! else engine.exportDocumentBytes("png")
                    Triple(outBytes, if (usePcraft) prevBytes else null, if (usePcraft) "pcraft" else "png")
                }
                val doc = _uiState.value.docInfo
                val (savedId, updated) = SavedGalleryStore.recordSavedPhoto(
                    context = context,
                    displayName = currentSavedDisplayName ?: doc?.name ?: "StonebridgeCraft",
                    formatExt = ext,
                    exportedBytes = bytes,
                    previewPngBytes = previewBytes,
                    width = doc?.width?.toInt() ?: 0,
                    height = doc?.height?.toInt() ?: 0,
                    existingId = currentSavedPhotoId
                )
                currentSavedPhotoId = savedId
                _uiState.update { it.copy(isBusy = false, savedPhotos = updated) }
            }.onFailure { err ->
                showStatus("Kaydetme hatası: ${translateEngineErrorTr(err)}", 3500L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
        kotlinx.coroutines.withContext(Dispatchers.Main) {
            onSaved()
        }
    }
}

fun EditorViewModel.undo() {
    dismissCompareOriginal()
    invalidateProxyQueue()
    paintExecutor.execute {
        runCatching {
            val info = engine.undo()
            val layers = engine.getLayers()
            val bounds = runCatching { engine.getSelectionBounds() }.getOrNull()
            val qm = runCatching { engine.isQuickMaskActive() }.getOrDefault(false)
            val ids = layers.map { it.id }.toSet()
            _uiState.update {
                it.copy(
                    docInfo = info,
                    layers = layers,
                    selectionBounds = bounds,
                    quickMaskMode = qm,
                    bwLayerId = it.bwLayerId?.takeIf { id -> id in ids },
                    invertLayerId = it.invertLayerId?.takeIf { id -> id in ids }
                )
            }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
        }
    }
}

fun EditorViewModel.redo() {
    dismissCompareOriginal()
    invalidateProxyQueue()
    paintExecutor.execute {
        runCatching {
            val info = engine.redo()
            val layers = engine.getLayers()
            val bounds = runCatching { engine.getSelectionBounds() }.getOrNull()
            val qm = runCatching { engine.isQuickMaskActive() }.getOrDefault(false)
            val ids = layers.map { it.id }.toSet()
            _uiState.update {
                it.copy(
                    docInfo = info,
                    layers = layers,
                    selectionBounds = bounds,
                    quickMaskMode = qm,
                    bwLayerId = it.bwLayerId?.takeIf { id -> id in ids },
                    invertLayerId = it.invertLayerId?.takeIf { id -> id in ids }
                )
            }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
        }
    }
}

/** Saves a crisp PNG straight into Android's Photos/Gallery (`Pictures/StonebridgeCraft`) with zero permission prompts (API 29+). */
fun EditorViewModel.saveToDeviceGallery(context: Context) {
    viewModelScope.launch(Dispatchers.IO) {
        _uiState.update { it.copy(isBusy = true) }
        showStatus("Galeriye kaydediliyor...", 0L)
        try {
            runCatching {
                val bytes = runOnEngineBlocking { engine.exportDocumentBytes("png") }
                val fileName = "StonebridgeCraft_${System.currentTimeMillis()}.png"
                val values = ContentValues().apply {
                    put(MediaStore.Images.Media.DISPLAY_NAME, fileName)
                    put(MediaStore.Images.Media.MIME_TYPE, "image/png")
                    put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/StonebridgeCraft")
                    put(MediaStore.Images.Media.IS_PENDING, 1)
                }
                val resolver = context.contentResolver
                val uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
                    ?: error("Galeri kaydı oluşturulamadı")
                resolver.openOutputStream(uri)?.use { it.write(bytes) }
                    ?: error("Galeri dosyasına yazılamadı")
                values.clear()
                values.put(MediaStore.Images.Media.IS_PENDING, 0)
                resolver.update(uri, values, null, null)
                showStatus("Cihaz galerisine kaydedildi (Pictures/StonebridgeCraft)", 3000L)
            }.onFailure { err ->
                showStatus("Galeri kayıt hatası: ${translateEngineErrorTr(err)}", 4500L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.exportDocumentToUri(context: Context, uri: Uri, formatExt: String) {
    viewModelScope.launch(Dispatchers.IO) {
        try {
        _uiState.update { it.copy(isBusy = true) }
        showStatus("Kaydediliyor ($formatExt)...", 0L)
        runCatching {
            val (bytes, previewBytes) = runOnEngineBlocking {
                val b = engine.exportDocumentBytes(formatExt)
                val pb = if (formatExt.equals("png", true) || formatExt.equals("jpg", true) || formatExt.equals("webp", true)) {
                    null
                } else {
                    runCatching { engine.exportDocumentBytes("jpg") }.getOrNull()
                }
                b to pb
            }
            context.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
                ?: error("Hedef dosyaya yazılamadı")
            val doc = _uiState.value.docInfo
            val (savedId, updatedGallery) = SavedGalleryStore.recordSavedPhoto(
                context = context,
                displayName = currentSavedDisplayName ?: doc?.name ?: "StonebridgeCraft",
                formatExt = formatExt,
                exportedBytes = bytes,
                previewPngBytes = previewBytes,
                width = doc?.width?.toInt() ?: 0,
                height = doc?.height?.toInt() ?: 0,
                existingId = currentSavedPhotoId
            )
            currentSavedPhotoId = savedId
            _uiState.update { it.copy(isBusy = false, savedPhotos = updatedGallery) }
            showStatus("Kaydedildi (${bytes.size / 1024} KB)")
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Kayıt hatası: ${translateEngineErrorTr(err)}", 5000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.importXmpPreset(context: Context, uri: Uri, onLoaded: (uniffi.kastamonushop_ffi.CameraRawPresetValues) -> Unit) {
    viewModelScope.launch(Dispatchers.IO) {
        runCatching {
            val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                ?: error("XMP dosyası okunamadı")
            val parsed = runOnEngineBlocking { engine.parseXmpPresetBytes(bytes) }
            withContext(Dispatchers.Main) {
                onLoaded(parsed)
            }
            showStatus("Lightroom .xmp önayarı yüklendi", 2000L)
        }.onFailure { err ->
            showStatus("XMP yüklenemedi: ${translateEngineErrorTr(err)}", 3000L)
        }
    }
}

fun EditorViewModel.importCubeLutFile(context: Context, uri: Uri, onLoaded: (String, String) -> Unit) {
    viewModelScope.launch(Dispatchers.IO) {
        runCatching {
            val name = resolveDisplayName(context.contentResolver, uri) ?: "custom.cube"
            val text = context.contentResolver.openInputStream(uri)?.bufferedReader()?.use { it.readText() }
                ?: error("LUT dosyası okunamadı")
            withContext(Dispatchers.Main) {
                onLoaded(name, text)
            }
            showStatus("3D LUT yüklendi: $name", 2000L)
        }.onFailure { err ->
            showStatus("LUT okunamadı: ${translateEngineErrorTr(err)}", 3000L)
        }
    }
}

fun EditorViewModel.smartObjectAction(action: String) {
    paintExecutor.execute {
        runCatching {
            val info = engine.smartObjectAction(action)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            val msg = when (action) {
                "convert" -> "Akıllı Nesneye dönüştürüldü"
                "resetTransform" -> "Akıllı Nesne dönüşümü sıfırlandı"
                "toLayers" -> "Katmanlara açıldı"
                "rasterize" -> "Rasterleştirildi"
                "rasterizeLayer" -> "Katman piksele çevrildi — artık doğrudan düzenleyebilirsin"
                "toggleFilters" -> "Akıllı filtreler değiştirildi"
                else -> "Tamamlandı"
            }
            dismissPaintRecoveryHint()
            showStatus(msg, 1800L)
        }.onFailure { err -> showStatus("Akıllı Nesne: ${translateEngineErrorTr(err)}", 2600L) }
    }
}

fun EditorViewModel.layerMattingAction(action: String, amount: Float = 80f, radius: Float = 2f, onSuccess: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.layerMattingAction(action, amount, radius)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            val msg = when (action) {
                "defringe" -> "Kenar saçağı temizlendi"
                "removeBlackMatte" -> "Siyah mat kaldırıldı"
                "removeWhiteMatte" -> "Beyaz mat kaldırıldı"
                "colorDecontaminate" -> "Renk sızıntısı temizlendi"
                else -> "Uygulandı"
            }
            showStatus(msg, 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Matting hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.layerStyleProAction(action: String, value: Float = 100f, altitude: Float = 30f) {
    paintExecutor.execute {
        runCatching {
            val info = engine.layerStyleProAction(action, value, altitude)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Katman stili güncellendi", 1600L)
        }.onFailure { err -> showStatus("Stil aksiyonu: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.refreshHistoryPanel() {
    paintExecutor.execute {
        runCatching {
            val data = engine.getHistoryPanelData()
            _uiState.update { it.copy(historyData = data) }
        }
    }
}

fun EditorViewModel.createHistorySnapshot(name: String = "") {
    paintExecutor.execute {
        runCatching {
            val hData = engine.createHistorySnapshot(name)
            _uiState.update { it.copy(historyData = hData) }
            showStatus("Anlık görüntü kaydedildi", 1600L)
        }.onFailure { err ->
            showStatus("Anlık görüntü hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.deleteHistorySnapshot(snapshotId: ULong) {
    paintExecutor.execute {
        runCatching {
            val hData = engine.deleteHistorySnapshot(snapshotId)
            _uiState.update { it.copy(historyData = hData) }
            showStatus("Anlık görüntü silindi", 1400L)
        }.onFailure { err ->
            showStatus("Silme hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.estimateExportSizeBytes(formatExt: String, quality: Int, scalePct: Int, onResult: (Long) -> Unit) {
    paintExecutor.execute {
        val bytes = runCatching {
            engine.estimateExportSizeBytes(formatExt, quality.coerceIn(10, 100).toUByte(), scalePct.coerceIn(10, 100).toUInt()).toLong()
        }.getOrDefault(-1L)
        viewModelScope.launch(Dispatchers.Main) { onResult(bytes) }
    }
}

fun EditorViewModel.exportDocumentProToUri(
    context: Context,
    uri: Uri,
    formatExt: String,
    quality: Int = 92,
    scalePct: Int = 100,
    onSuccess: () -> Unit = {}
) {
    viewModelScope.launch(Dispatchers.IO) {
        _uiState.update { it.copy(isBusy = true) }
        showStatus("Dışa aktarılıyor ($formatExt, %$scalePct)...", 0L)
        try {
        runCatching {
            val (bytes, previewBytes) = runOnEngineBlocking {
                val b = engine.exportDocumentPro(
                    formatExt,
                    quality.coerceIn(10, 100).toUByte(),
                    scalePct.coerceIn(10, 100).toUInt()
                )
                val pb = if (formatExt.equals("png", true) || formatExt.equals("jpg", true) || formatExt.equals("webp", true)) {
                    null
                } else {
                    runCatching { engine.exportDocumentBytes("jpg") }.getOrNull()
                }
                b to pb
            }
            context.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
                ?: error("Hedef dosyaya yazılamadı")
            val doc = _uiState.value.docInfo
            val outW = (((doc?.width?.toInt() ?: 0) * scalePct) / 100).coerceAtLeast(1)
            val outH = (((doc?.height?.toInt() ?: 0) * scalePct) / 100).coerceAtLeast(1)
            val (savedId, updatedGallery) = SavedGalleryStore.recordSavedPhoto(
                context = context,
                displayName = currentSavedDisplayName ?: doc?.name ?: "StonebridgeCraft",
                formatExt = formatExt,
                exportedBytes = bytes,
                previewPngBytes = previewBytes,
                width = outW,
                height = outH,
                existingId = currentSavedPhotoId
            )
            currentSavedPhotoId = savedId
            _uiState.update { it.copy(isBusy = false, savedPhotos = updatedGallery) }
            val kb = bytes.size / 1024.0
            val sizeStr = if (kb >= 1024.0) String.format("%.2f MB", kb / 1024.0) else "${kb.toInt()} KB"
            showStatus("Dışa aktarıldı ($sizeStr)")
            withContext(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            showStatus("Dışa aktarma hatası: ${translateEngineErrorTr(err)}", 5000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.placeImageUriIntoFramePro(
    context: Context,
    uri: Uri,
    rectX: Int,
    rectY: Int,
    rectW: Int,
    rectH: Int,
    shape: String,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val rawBmp = context.contentResolver.openInputStream(uri)?.use {
                android.graphics.BitmapFactory.decodeStream(it)
            } ?: throw IllegalStateException("Seçilen görsel okunamadı")
            val maxEdge = 2048
            val bmp = if (rawBmp.width > maxEdge || rawBmp.height > maxEdge) {
                val scale = maxEdge.toFloat() / maxOf(rawBmp.width, rawBmp.height).toFloat()
                val nw = (rawBmp.width * scale).toInt().coerceAtLeast(1)
                val nh = (rawBmp.height * scale).toInt().coerceAtLeast(1)
                val scaled = Bitmap.createScaledBitmap(rawBmp, nw, nh, true)
                if (scaled !== rawBmp) rawBmp.recycle()
                scaled
            } else {
                rawBmp
            }
            val argb = if (bmp.config != Bitmap.Config.ARGB_8888) {
                bmp.copy(Bitmap.Config.ARGB_8888, false).also { bmp.recycle() }
            } else {
                bmp
            }
            val buf = ByteBuffer.allocate(argb.width * argb.height * 4)
            argb.copyPixelsToBuffer(buf)
            val iw = argb.width
            val ih = argb.height
            argb.recycle()

            val info = engine.placeImageIntoFramePro(
                rgbaBytes = buf.array(),
                imgW = iw.toUInt(),
                imgH = ih.toUInt(),
                rectX = rectX,
                rectY = rectY,
                rectW = rectW,
                rectH = rectH,
                shape = shape
            )
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Fotoğraf çerçevenin içine maskelenerek yerleştirildi", 2400L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Çerçeve yerleştirme hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.pasteLayerStyleToActive(layerId: ULong? = null, onSuccess: () -> Unit = {}) {
    if (!_uiState.value.hasCopiedStyle) {
        showStatus("Önce bir katmandan stil kopyalayın. Çözüm: Kaynak katmanda 'Stili Kopyala'ya dokunun.", 4200L)
        return
    }
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val targetId = layerId ?: _uiState.value.layers.firstOrNull { it.isActive }?.id ?: 0uL
            val info = engine.applyLayerEffectsJsonPro(targetId, "")
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            refreshLayerThumbnails(force = false)
            showStatus("Katman stili yapıştırıldı", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Stil yapıştırılamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.exportLayerToUri(context: Context, uri: Uri, layerId: ULong, formatExt: String = "png") {
    viewModelScope.launch(Dispatchers.IO) {
        try {
        _uiState.update { it.copy(isBusy = true) }
        showStatus("Katman dışa aktarılıyor ($formatExt)...", 0L)
        runCatching {
            val bytes = runOnEngineBlocking { engine.exportLayerBytes(layerId, formatExt) }
            context.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
                ?: error("Hedef dosyaya yazılamadı")
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Seçili katman kaydedildi (${bytes.size / 1024} KB)", 2600L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Katman dışa aktarma hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.listSwatchesAsync(onResult: (List<Pair<String, List<Pair<String, String>>>>) -> Unit) {
    paintExecutor.execute {
        val groupsOut = mutableListOf<Pair<String, List<Pair<String, String>>>>()
        runCatching {
            val raw = engine.listSwatchesJson()
            val root = org.json.JSONObject(raw)
            val gArr = root.optJSONArray("groups")
            if (gArr != null) {
                for (i in 0 until gArr.length()) {
                    val gObj = gArr.optJSONObject(i) ?: continue
                    val gName = gObj.optString("name", "Kartela")
                    val sArr = gObj.optJSONArray("swatches")
                    val swatches = mutableListOf<Pair<String, String>>()
                    if (sArr != null) {
                        for (j in 0 until sArr.length()) {
                            val sObj = sArr.optJSONObject(j) ?: continue
                            val hex = sObj.optString("hex", "")
                            val nm = sObj.optString("name", hex)
                            if (hex.startsWith("#")) swatches.add(nm to hex)
                        }
                    }
                    groupsOut.add(gName to swatches)
                }
            }
        }.onFailure { err ->
            showStatus("Kartelalar yüklenemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
        viewModelScope.launch(Dispatchers.Main) { onResult(groupsOut) }
    }
}

fun EditorViewModel.addColorsToSwatchGroupPro(group: String, colors: List<String>, onDone: () -> Unit = {}) {
    if (colors.isEmpty()) return
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                runCatching { engine.newSwatchGroupPro(group) }
                colors.forEachIndexed { idx, hex ->
                    engine.addSwatchPro("Renk ${idx + 1}", hex, group)
                }
                showStatus("${colors.size} renk '$group' kartelasına kaydedildi", 2200L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Kartela grubu kaydedilemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.importSwatchesFromUri(context: Context, uri: Uri, formatHint: String = "", onDone: () -> Unit = {}) {
    viewModelScope.launch(Dispatchers.IO) {
        try {
        _uiState.update { it.copy(isBusy = true) }
        runCatching {
            val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                ?: error("Kartela dosyası okunamadı")
            runOnEngineBlocking { engine.importSwatchesBytes(bytes, formatHint) }
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Renk kartelası içe aktarıldı (.aco/.ase)", 2400L)
            withContext(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Kartela içe aktarma hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.exportSwatchesToUri(context: Context, uri: Uri, formatExt: String = "aco", group: String = "") {
    viewModelScope.launch(Dispatchers.IO) {
        try {
        _uiState.update { it.copy(isBusy = true) }
        runCatching {
            val bytes = runOnEngineBlocking { engine.exportSwatchesBytes(formatExt, group) }
            context.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
                ?: error("Hedef dosyaya yazılamadı")
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Renk kartelası kaydedildi (${bytes.size} B)", 2400L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Kartela dışa aktarma hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.listDocumentPresetsAsync(onResult: (List<Triple<String, Int, Int>>) -> Unit) {
    paintExecutor.execute {
        val out = mutableListOf<Triple<String, Int, Int>>()
        runCatching {
            val raw = engine.listDocumentPresetsJson()
            val root = org.json.JSONObject(raw)
            val arr = root.optJSONArray("presets")
            if (arr != null) {
                for (i in 0 until arr.length()) {
                    val obj = arr.optJSONObject(i) ?: continue
                    val name = obj.optString("name", "")
                    val settings = obj.optJSONObject("settings") ?: obj
                    val w = settings.optInt("width", 0)
                    val h = settings.optInt("height", 0)
                    if (name.isNotBlank() && w >= 64 && h >= 64) {
                        out.add(Triple(name, w, h))
                    }
                }
            }
        }.onFailure { err ->
            showStatus("Tuval şablonları yüklenemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
        viewModelScope.launch(Dispatchers.Main) { onResult(out) }
    }
}

fun EditorViewModel.saveDocumentPresetPro(name: String, width: Int, height: Int, ppi: Float = 72f, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.saveDocumentPresetPro(name, width.toUInt(), height.toUInt(), ppi)
            showStatus("'$name' tuval şablonu kaydedildi", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Şablon kaydedilemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.deleteDocumentPresetPro(name: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.deleteDocumentPresetPro(name)
            showStatus("'$name' şablonu silindi", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Şablon silinemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.importPatternPatFromUri(context: Context, uri: Uri, onDone: () -> Unit = {}) {
    viewModelScope.launch(Dispatchers.IO) {
        try {
        _uiState.update { it.copy(isBusy = true) }
        runCatching {
            val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                ?: error(".pat dosyası okunamadı")
            val raw = runOnEngineBlocking { engine.importPatternPatBytes(bytes) }
            val count = runCatching { org.json.JSONObject(raw).optInt("count", 1) }.getOrDefault(1)
            _uiState.update { it.copy(isBusy = false) }
            showStatus(".pat desen paketi yüklendi ($count desen)", 2600L)
            withContext(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus(".pat yükleme hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.exportPatternPatToUri(context: Context, uri: Uri) {
    viewModelScope.launch(Dispatchers.IO) {
        try {
        _uiState.update { it.copy(isBusy = true) }
        runCatching {
            val bytes = runOnEngineBlocking { engine.exportPatternPatBytes() }
            context.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
                ?: error("Hedef dosyaya yazılamadı")
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Desen kütüphanesi .pat olarak kaydedildi (${bytes.size / 1024} KB)", 2600L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus(".pat dışa aktarma hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.actionsListAsync(
    onResult: (actions: List<Triple<String, Int, String?>>, sets: List<String>, recording: String?, toolRecording: Boolean) -> Unit
) {
    paintExecutor.execute {
        val acts = mutableListOf<Triple<String, Int, String?>>()
        val sets = mutableListOf<String>()
        var rec: String? = null
        var toolRec = false
        runCatching {
            val root = org.json.JSONObject(engine.actionsListJson())
            rec = if (root.isNull("recording")) null else root.optString("recording", "").ifBlank { null }
            toolRec = root.optBoolean("toolRecording", false)
            val sArr = root.optJSONArray("sets")
            if (sArr != null) {
                for (i in 0 until sArr.length()) {
                    val sn = sArr.optString(i, "")
                    if (sn.isNotBlank()) sets.add(sn)
                }
            }
            val aArr = root.optJSONArray("actions")
            if (aArr != null) {
                for (i in 0 until aArr.length()) {
                    val obj = aArr.optJSONObject(i) ?: continue
                    val nm = obj.optString("name", "")
                    val cnt = obj.optInt("steps", 0)
                    val st = if (obj.isNull("set")) null else obj.optString("set", "").ifBlank { null }
                    if (nm.isNotBlank()) acts.add(Triple(nm, cnt, st))
                }
            }
        }.onFailure { err ->
            showStatus("Eylemler yüklenemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
        viewModelScope.launch(Dispatchers.Main) { onResult(acts, sets, rec, toolRec) }
    }
}

fun EditorViewModel.actionsGetStepsAsync(actionName: String, onResult: (List<Triple<Int, String, Boolean>>) -> Unit) {
    paintExecutor.execute {
        val out = mutableListOf<Triple<Int, String, Boolean>>()
        runCatching {
            val root = org.json.JSONObject(engine.actionsGetJson(actionName))
            val disabled = mutableSetOf<Int>()
            val dArr = root.optJSONArray("disabled")
            if (dArr != null) {
                for (i in 0 until dArr.length()) disabled.add(dArr.optInt(i, -1))
            }
            val stepsArr = root.optJSONArray("steps")
            if (stepsArr != null) {
                for (i in 0 until stepsArr.length()) {
                    val st = stepsArr.optJSONArray(i) ?: continue
                    val cmdId = st.optString(0, "adım")
                    out.add(Triple(i, cmdId, i !in disabled))
                }
            }
        }.onFailure { err ->
            showStatus("Eylem adımları okunamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
        viewModelScope.launch(Dispatchers.Main) { onResult(out) }
    }
}

fun EditorViewModel.actionsRecordStartPro(name: String, setName: String, allowTools: Boolean, onDone: (String) -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            val raw = engine.actionsRecordStart(name, setName, allowTools)
            val recName = runCatching { org.json.JSONObject(raw).optString("action", name) }.getOrDefault(name)
            showStatus("Kayıt başladı: '$recName' — yaptığın düzenlemeler kaydedilecek", 2800L)
            viewModelScope.launch(Dispatchers.Main) { onDone(recName) }
        }.onFailure { err ->
            showStatus("Eylem kaydı başlatılamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.actionsRecordStopPro(onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            val raw = engine.actionsRecordStop()
            val obj = runCatching { org.json.JSONObject(raw) }.getOrNull()
            val nm = obj?.optString("action", "Eylem") ?: "Eylem"
            val cnt = obj?.optInt("steps", 0) ?: 0
            showStatus("Kayıt durduruldu: '$nm' ($cnt adım)", 2600L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Kayıt durdurulamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.actionsPlayPro(actionName: String, fromStep: Int = 0, singleHistoryState: Boolean = true, onDone: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            invalidateProxyQueue()
            runCatching {
                val raw = engine.actionsPlay(actionName, fromStep, singleHistoryState)
                val obj = runCatching { org.json.JSONObject(raw) }.getOrNull()
                val ran = obj?.optInt("ran", 0) ?: 0
                val failed = obj?.optJSONObject("failed")
                val info = engine.getDocumentInfo()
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
                if (failed != null) {
                    val fErr = failed.optString("error", "Bilinmeyen hata")
                    showStatus("'$actionName' kısmen çalıştı ($ran adım). Durduğu hata: $fErr", 4200L)
                } else {
                    showStatus("'$actionName' oynatıldı ($ran adım)", 2400L)
                }
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Eylem oynatılamadı: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.actionsToggleStepPro(actionName: String, stepIndex: Int, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.actionsToggleStep(actionName, stepIndex.toUInt())
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Adım durumu değiştirilemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.actionsDeletePro(actionName: String, stepIndex: Int = -1, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.actionsDelete(actionName, stepIndex)
            showStatus(if (stepIndex >= 0) "Adım silindi" else "'$actionName' silindi", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Silme hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.actionsRenamePro(actionName: String, newName: String, onDone: () -> Unit = {}) {
    if (newName.isBlank()) return
    paintExecutor.execute {
        runCatching {
            engine.actionsRename(actionName, newName.trim())
            showStatus("Yeniden adlandırıldı: '${newName.trim()}'", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Yeniden adlandırılamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.actionsDuplicatePro(actionName: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.actionsDuplicate(actionName)
            showStatus("'$actionName' kopyalandı", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Kopyalanamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.actionsNewSetPro(setName: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.actionsNewSet(setName.trim())
            showStatus("Klasör oluşturuldu: '${setName.trim().ifBlank { "Yeni Set" }}'", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Klasör oluşturulamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.actionsImportAtnFromUri(context: Context, uri: Uri, onDone: () -> Unit = {}) {
    viewModelScope.launch(Dispatchers.IO) {
        try {
        _uiState.update { it.copy(isBusy = true) }
        runCatching {
            val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                ?: error(".atn dosyası okunamadı")
            val raw = runOnEngineBlocking { engine.actionsImportAtnBytes(bytes, "", false) }
            val count = runCatching { org.json.JSONObject(raw).optJSONArray("actions")?.length() ?: 1 }.getOrDefault(1)
            _uiState.update { it.copy(isBusy = false) }
            showStatus(".atn eylem paketi yüklendi ($count eylem)", 2600L)
            withContext(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus(".atn yükleme hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.actionsExportAtnToUri(context: Context, uri: Uri, setName: String = "") {
    viewModelScope.launch(Dispatchers.IO) {
        try {
        _uiState.update { it.copy(isBusy = true) }
        runCatching {
            val bytes = runOnEngineBlocking { engine.actionsExportAtnBytes(setName) }
            context.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
                ?: error("Hedef dosyaya yazılamadı")
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Eylemler .atn olarak kaydedildi (${bytes.size} B)", 2600L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus(".atn dışa aktarma hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.deleteSwatchPro(swatchName: String, groupName: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.deleteSwatchPro(swatchName, groupName)
            showStatus("'$swatchName' karteladan silindi", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Renk silinemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.renameSwatchGroupPro(groupName: String, newName: String, onDone: () -> Unit = {}) {
    if (groupName.isBlank() || newName.isBlank()) return
    paintExecutor.execute {
        runCatching {
            engine.renameSwatchGroupPro(groupName, newName.trim())
            showStatus("Kartela grubu yeniden adlandırıldı: '${newName.trim()}'", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Kartela grubu adlandırılamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.resetSwatchesPro(onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.resetSwatchesPro()
            showStatus("Renk kartelası varsayılanlara sıfırlandı", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Kartela sıfırlanamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.switchDocumentTabPro(index: Int) {
    clearAiSessionCaches()
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.switchDocumentTabPro(index.toUInt())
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
                showActionHud("Sekme: ${info.name}")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Sekmeye geçilemedi: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.closeDocumentTabPro(index: Int) {
    clearAiSessionCaches()
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.closeDocumentTabPro(index.toUInt())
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
                showActionHud("Sekme kapatıldı")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Sekme kapatılamadı: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.newDocumentTabPro(name: String, width: Int, height: Int, bgMode: String = "white") {
    clearAiSessionCaches()
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.newDocumentTabPro(name, width.toUInt(), height.toUInt(), bgMode)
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
                showActionHud("Yeni sekme: ${info.name} (${info.width}×${info.height})")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Yeni sekme açılamadı: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.listExportPresetsAsync(onResult: (List<ExportPresetItem>) -> Unit) {
    paintExecutor.execute {
        val list = runCatching {
            val raw = engine.listExportPresetsJson()
            val arr = org.json.JSONObject(raw).optJSONArray("presets") ?: return@runCatching emptyList()
            buildList {
                for (i in 0 until arr.length()) {
                    val o = arr.optJSONObject(i) ?: continue
                    val s = o.optJSONObject("settings") ?: continue
                    val rawFmt = s.optString("format", "png")
                    val uiFmt = if (rawFmt == "tif") "tiff" else rawFmt
                    add(
                        ExportPresetItem(
                            name = o.optString("name", "Şablon"),
                            format = uiFmt,
                            quality = s.optInt("quality", 90).coerceIn(10, 100),
                            scalePct = s.optDouble("scale", 100.0).toInt().coerceIn(25, 100)
                        )
                    )
                }
            }
        }.onFailure { err ->
            showStatus("Dışa aktarma şablonları yüklenemedi: ${translateEngineErrorTr(err)}", 4200L)
        }.getOrDefault(emptyList())
        viewModelScope.launch(Dispatchers.Main) { onResult(list) }
    }
}

fun EditorViewModel.saveExportPresetPro(name: String, format: String, quality: Int, scalePct: Int, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.saveExportPresetPro(name, format, quality.toUInt(), scalePct.toFloat())
            showActionHud("Dışa aktarma şablonu kaydedildi: $name")
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Şablon kaydedilemedi: ${translateEngineErrorTr(err)}", 3200L)
        }
    }
}

fun EditorViewModel.renameExportPresetPro(name: String, newName: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.renameExportPresetPro(name, newName)
            showActionHud("Şablon yeniden adlandırıldı: $newName")
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Yeniden adlandırılamadı: ${translateEngineErrorTr(err)}", 3200L)
        }
    }
}

fun EditorViewModel.deleteExportPresetPro(name: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.deleteExportPresetPro(name)
            showActionHud("Şablon silindi: $name")
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Şablon silinemedi: ${translateEngineErrorTr(err)}", 3200L)
        }
    }
}

fun EditorViewModel.renameDocumentPresetPro(name: String, newName: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.renameDocumentPresetPro(name, newName)
            showActionHud("Şablon adı güncellendi: $newName")
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Şablon yeniden adlandırılamadı: ${translateEngineErrorTr(err)}", 3200L)
        }
    }
}

fun EditorViewModel.renameHistorySnapshotPro(snapshotId: ULong, newName: String) {
    paintExecutor.execute {
        runCatching {
            val hData = engine.renameHistorySnapshotPro(snapshotId, newName)
            _uiState.update { it.copy(historyData = hData) }
            showActionHud("Anlık görüntü adı güncellendi")
        }.onFailure { err ->
            showStatus("Anlık görüntü adlandırılamadı: ${translateEngineErrorTr(err)}", 3200L)
        }
    }
}

fun EditorViewModel.deleteHistoryStatePro(stateIndex: Int? = null) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.deleteHistoryStatePro(stateIndex?.toUInt())
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                val hData = runCatching { engine.getHistoryPanelData() }.getOrNull()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        allLayerBounds = bounds,
                        historyData = hData ?: it.historyData,
                        isBusy = false
                    )
                }
                refreshLayerThumbnails(force = false)
                showActionHud("Geçmiş adımı silindi")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Adım silinemedi: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.newDocumentFromHistoryPro(stateIndex: Int? = null, name: String = "", onDone: () -> Unit = {}) {
    clearAiSessionCaches()
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.newDocumentFromHistoryPro(stateIndex?.toUInt(), name)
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
                showActionHud("Yeni sekmede açıldı: ${info.name}")
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Yeni belge oluşturulamadı: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.clearHistoryStatesPro() {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.clearHistoryStatesPro()
                val hData = runCatching { engine.getHistoryPanelData() }.getOrNull()
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        historyData = hData ?: it.historyData,
                        isBusy = false
                    )
                }
                showActionHud("Geçmiş adımları temizlendi (RAM serbest)")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Geçmiş temizlenemedi: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.listToolPresetsAsync(toolFilter: String = "", onResult: (List<ToolPresetItem>) -> Unit) {
    paintExecutor.execute {
        val list = runCatching {
            val raw = engine.listToolPresetsJson(toolFilter)
            val arr = org.json.JSONObject(raw).optJSONArray("presets") ?: return@runCatching emptyList()
            buildList {
                for (i in 0 until arr.length()) {
                    val o = arr.optJSONObject(i) ?: continue
                    add(ToolPresetItem(o.optString("name", "Şablon"), o.optString("tool", "brush")))
                }
            }
        }.onFailure { err ->
            showStatus("Araç şablonları yüklenemedi: ${translateEngineErrorTr(err)}", 3800L)
        }.getOrDefault(emptyList())
        viewModelScope.launch(Dispatchers.Main) { onResult(list) }
    }
}

fun EditorViewModel.saveToolPresetPro(name: String, tool: String = "brush", onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.saveToolPresetPro(name, tool)
            showActionHud("Araç şablonu kaydedildi: $name")
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Araç şablonu kaydedilemedi: ${translateEngineErrorTr(err)}", 3800L)
        }
    }
}

fun EditorViewModel.renameToolPresetPro(name: String, newName: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.renameToolPresetPro(name, newName)
            showActionHud("Araç şablonu güncellendi: $newName")
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Araç şablonu adlandırılamadı: ${translateEngineErrorTr(err)}", 3800L)
        }
    }
}

fun EditorViewModel.deleteToolPresetPro(name: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.deleteToolPresetPro(name)
            showActionHud("Araç şablonu silindi: $name")
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Araç şablonu silinemedi: ${translateEngineErrorTr(err)}", 3800L)
        }
    }
}

fun EditorViewModel.resetToolPresetsPro(onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.resetToolPresetsPro()
            showActionHud("Araç şablonları sıfırlandı")
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Araç şablonları sıfırlanamadı: ${translateEngineErrorTr(err)}", 3800L)
        }
    }
}

fun EditorViewModel.saveVariableDatasetPro(datasetName: String, varName: String, kind: String, value: String, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.saveVariableDatasetPro(datasetName, varName, kind, value)
            showActionHud("Veri kümesi kaydedildi: $datasetName")
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Veri kümesi kaydedilemedi: ${translateEngineErrorTr(err)}", 3600L)
        }
    }
}

fun EditorViewModel.layerViaCutPro() {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.layerViaCutPro()
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrDefault(emptyList())
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        allLayerBounds = bounds,
                        selectionBounds = readSelectionBoundsSafe("EditorIoDocumentActions"),
                        isBusy = false
                    )
                }
                refreshLayerThumbnails(force = false)
                showActionHud("Seçim yeni katmana kesildi")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Katmana kesilemedi: ${translateEngineErrorTr(err)}", 3400L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.exportPatternsPatPro(
    outPath: String,
    patternNames: List<String> = emptyList(),
    onResult: ((String) -> Unit)? = null
) {
    paintExecutor.execute {
        runCatching {
            val json = engine.exportPatternsPatPro(outPath, patternNames)
            showActionHud("Desenler (.pat) dışa aktarıldı")
            if (onResult != null) viewModelScope.launch(Dispatchers.Main) { onResult(json) }
        }.onFailure { err ->
            showStatus("Desen dışa aktarma hatası: ${translateEngineErrorTr(err)}", 3400L)
        }
    }
}

fun EditorViewModel.copyMergedToNewLayerPro() {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.copyMergedToNewLayerPro()
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrDefault(emptyList())
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        allLayerBounds = bounds,
                        selectionBounds = readSelectionBoundsSafe("EditorIoDocumentActions"),
                        isBusy = false
                    )
                }
                refreshLayerThumbnails(force = false)
                showActionHud("Görünür katmanlar birleştirilip yeni katmana kopyalandı")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Birleştirip kopyalanamadı: ${translateEngineErrorTr(err)}", 3400L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.duplicateDocumentPro(name: String = "", mergedOnly: Boolean = false) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.duplicateDocumentPro(name, mergedOnly)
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
                showActionHud("Belge kopyalandı: ${info.name}")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Belge çoğaltılamadı: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.purgeHistoryRamPro() {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val msg = engine.purgeHistoryRamPro()
                val info = runCatching { engine.getDocumentInfo() }.getOrNull()
                _uiState.update { it.copy(docInfo = info ?: it.docInfo, isBusy = false) }
                refreshHistoryPanel()
                showActionHud(msg)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("RAM önbelleği temizlenemedi: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.openPcraftFile(file: File) {
    clearAiSessionCaches()
    currentSavedPhotoId = null
    currentSavedDisplayName = file.nameWithoutExtension
    viewModelScope.launch(Dispatchers.IO) {
        _uiState.update { it.copy(isBusy = true, busyProgress = null, busyLabel = "Proje açılıyor...") }
        try {
            runCatching {
                val bytes = file.readBytes()
                val (info, layers, bounds, proof) = runOnEngineBlocking {
                    val i = engine.openDocumentBytes(file.name, bytes)
                    val l = engine.getLayers()
                    val b = runCatching { engine.getAllLayerBounds() }.getOrDefault(emptyList())
                    val p = engine.getColorBlindnessProofPro()
                    NativeSurfaceBridge.nativeRenderFrame()
                    Tuple4(i, l, b, p)
                }
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        allLayerBounds = bounds,
                        isBusy = false,
                        bwLayerId = null,
                        invertLayerId = null,
                        symmetryMode = "off",
                        colorBlindnessMode = proof,
                        isolatedLayerIds = emptySet(),
                        rulerEnabled = false,
                        activeTool = ActiveTool.NONE,
                        fitCameraSignal = it.fitCameraSignal + 1
                    )
                }
                invalidateFilterThumbCache()
                schedulePrewarmProxyCache()
            }.onFailure { err ->
                showStatus("Proje açılamadı: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false, busyProgress = null, busyLabel = "İşleniyor...") }
        }
    }
}

fun EditorViewModel.exportArtboardsPdfToUri(context: Context, uri: Uri, includeBg: Boolean, includeName: Boolean) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val bytes = engine.exportArtboardsPdfBytes(includeBg, includeName)
            context.contentResolver.openOutputStream(uri)?.use { os ->
                os.write(bytes); os.flush()
            } ?: throw IllegalStateException("PDF yazma akışı açılamadı")
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Çoklu sayfa PDF kaydedildi (${bytes.size / 1024} KB)", 2600L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("PDF dışa aktarma hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.exportDocumentSvgToUri(context: Context, uri: Uri) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val bytes = engine.exportDocumentSvgBytes()
            context.contentResolver.openOutputStream(uri)?.use { os ->
                os.write(bytes); os.flush()
            } ?: throw IllegalStateException("SVG yazma akışı açılamadı")
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Vektör SVG kaydedildi (${bytes.size / 1024} KB)", 2600L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("SVG dışa aktarma hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.openSavedPhoto(item: SavedPhotoItem) {
    clearAiSessionCaches()
    currentSavedPhotoId = item.id
    currentSavedDisplayName = item.displayName
    viewModelScope.launch(Dispatchers.IO) {
        _uiState.update { it.copy(isBusy = true, busyProgress = null, busyLabel = "Fotoğraf açılıyor...") }
        try {
            runCatching {
                val f = File(item.filePath)
                val bytes = f.readBytes()
                val (info, layers, proof) = runOnEngineBlocking {
                    val i = engine.openDocumentBytes(f.name, bytes)
                    val l = engine.getLayers()
                    val p = engine.getColorBlindnessProofPro()
                    NativeSurfaceBridge.nativeRenderFrame()
                    Triple(i, l, p)
                }
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        isBusy = false,
                        bwLayerId = null,
                        invertLayerId = null,
                        symmetryMode = "off",
                        colorBlindnessMode = proof,
                        isolatedLayerIds = emptySet(),
                        rulerEnabled = false,
                        activeTool = ActiveTool.NONE,
                        fitCameraSignal = it.fitCameraSignal + 1
                    )
                }
                invalidateFilterThumbCache()
                schedulePrewarmProxyCache()
                showStatus("Açıldı: ${item.displayName}", 2000L)
            }.onFailure { err ->
                showStatus("Açma hatası: ${translateEngineErrorTr(err)}", 4500L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false, busyProgress = null, busyLabel = "İşleniyor...") }
        }
    }
}

fun EditorViewModel.openDocumentFromUri(resolver: ContentResolver, uri: Uri, asLayer: Boolean = false) {
    if (!asLayer) {
        clearAiSessionCaches()
        currentSavedPhotoId = null
        currentSavedDisplayName = null
    }
    viewModelScope.launch(Dispatchers.IO) {
        try {
        _uiState.update { it.copy(isBusy = true, busyProgress = null, busyLabel = "Fotoğraf açılıyor...") }
        runCatching {
            val fileName = resolveDisplayName(resolver, uri) ?: "image.png"
            val lower = fileName.lowercase()
            val isComplexFormat = lower.endsWith(".psd") || lower.endsWith(".psb") ||
                lower.endsWith(".pcraft") || lower.endsWith(".svg") ||
                lower.endsWith(".pdf") || lower.endsWith(".exr") ||
                lower.endsWith(".tif") || lower.endsWith(".tiff") ||
                lower.endsWith(".dng") || lower.endsWith(".cr2") ||
                lower.endsWith(".nef") || lower.endsWith(".arw") ||
                lower.endsWith(".raf") || lower.endsWith(".orf") ||
                lower.endsWith(".rw2") || lower.endsWith(".pef") ||
                lower.endsWith(".srw") || lower.endsWith(".kra") ||
                lower.endsWith(".xcf") || lower.endsWith(".ora") ||
                lower.endsWith(".afphoto") || lower.endsWith(".afdesign")

            var downscaledNote = false
            val (info, layers, proofMode) = if (!asLayer && !isComplexFormat) {
                val userMaxEdge = _uiState.value.qualityProfile.maxCanvasEdge
                val effectiveMaxEdge = userMaxEdge.coerceIn(1024, 4096)
                val fastDecoded = decodeHardwareSafeRgba(resolver, uri, maxLongEdge = effectiveMaxEdge)
                if (fastDecoded != null) {
                    val (w, h, payload) = fastDecoded
                    downscaledNote = payload.second
                    runOnEngineBlocking {
                        val i = engine.openRgbaBytes(fileName, w.toUInt(), h.toUInt(), payload.first)
                        val l = engine.getLayers()
                        val p = engine.getColorBlindnessProofPro()
                        NativeSurfaceBridge.nativeRenderFrame()
                        Triple(i, l, p)
                    }
                } else {
                    val bytes = resolver.openInputStream(uri)?.use { it.readBytes() }
                        ?: error("Dosya okunamadı")
                    runOnEngineBlocking {
                        val i = engine.openDocumentBytes(fileName, bytes)
                        val l = engine.getLayers()
                        val p = engine.getColorBlindnessProofPro()
                        NativeSurfaceBridge.nativeRenderFrame()
                        Triple(i, l, p)
                    }
                }
            } else {
                val bytes = resolver.openInputStream(uri)?.use { it.readBytes() }
                    ?: error("Dosya okunamadı")
                runOnEngineBlocking {
                    val i = if (asLayer) engine.placeImageBytes(fileName, bytes) else engine.openDocumentBytes(fileName, bytes)
                    val l = engine.getLayers()
                    val p = engine.getColorBlindnessProofPro()
                    NativeSurfaceBridge.nativeRenderFrame()
                    Triple(i, l, p)
                }
            }

            _uiState.update {
                it.copy(
                    docInfo = info,
                    layers = layers,
                    isBusy = false,
                    bwLayerId = if (asLayer) it.bwLayerId else null,
                    invertLayerId = if (asLayer) it.invertLayerId else null,
                    symmetryMode = if (asLayer) it.symmetryMode else "off",
                    colorBlindnessMode = if (asLayer) it.colorBlindnessMode else proofMode,
                    isolatedLayerIds = if (asLayer) it.isolatedLayerIds else emptySet(),
                    rulerEnabled = if (asLayer) it.rulerEnabled else false,
                    activeTool = if (asLayer) it.activeTool else ActiveTool.NONE,
                    fitCameraSignal = if (asLayer) it.fitCameraSignal else it.fitCameraSignal + 1
                )
            }
            invalidateFilterThumbCache()
            schedulePrewarmProxyCache()
            val suffix = if (downscaledNote) " · bellek koruması" else ""
            showStatus("Açıldı: ${info.name} (${info.width}×${info.height}$suffix)", 2400L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false, busyProgress = null, busyLabel = "İşleniyor...") }
            showStatus("Açma hatası: ${translateEngineErrorTr(err)}", 5000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false, busyProgress = null, busyLabel = "İşleniyor...") }
        }
    }
}

fun EditorViewModel.refreshOpenDocuments() {
    paintExecutor.execute {
        val docs = parseOpenDocumentsLocked()
        _uiState.update { it.copy(openDocuments = docs) }
    }
}

fun EditorViewModel.exportColorLookupCube(
    size: Int,
    title: String,
    scope: String,
    layerIds: List<ULong> = emptyList(),
    onReady: (String) -> Unit,
    onError: (String) -> Unit
) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val cube = engine.exportColorLookupTableCube(
                    size.coerceIn(2, 129).toUInt(),
                    title,
                    scope,
                    layerIds
                )
                _uiState.update { it.copy(isBusy = false) }
                viewModelScope.launch(Dispatchers.Main) { onReady(cube) }
            }.onFailure { err ->
                val msg = translateEngineErrorTr(err)
                _uiState.update { it.copy(isBusy = false) }
                showStatus("3D LUT dışa aktarım hatası: $msg", 3000L)
                viewModelScope.launch(Dispatchers.Main) { onError(msg) }
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.saveTextToUriAsync(
    context: Context,
    uri: Uri,
    text: String,
    successMessage: String,
    errorPrefix: String
) {
    viewModelScope.launch(Dispatchers.IO) {
        runCatching {
            val os = context.contentResolver.openOutputStream(uri)
                ?: throw IllegalStateException("Dosya yazma akışı açılamadı")
            java.io.OutputStreamWriter(os, Charsets.UTF_8).use { writer ->
                writer.write(text)
                writer.flush()
            }
        }.onSuccess {
            showStatus(successMessage, 2200L)
        }.onFailure { err ->
            showStatus("$errorPrefix: ${err.message ?: "bilinmeyen hata"}", 2800L)
        }
    }
}
