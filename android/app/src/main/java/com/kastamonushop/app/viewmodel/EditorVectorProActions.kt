@file:OptIn(InternalEditorVmApi::class)

package com.kastamonushop.app.viewmodel

import android.content.Context
import android.net.Uri
import androidx.lifecycle.viewModelScope
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.InputStream

private const val MAX_SVG_IMPORT_BYTES = 16 * 1024 * 1024

private fun readUtf8Bounded(inp: InputStream, maxBytes: Int, overflowMessage: String): String {
    val baos = ByteArrayOutputStream()
    val buf = ByteArray(8192)
    var total = 0
    while (true) {
        val n = inp.read(buf)
        if (n <= 0) break
        total += n
        if (total > maxBytes) error(overflowMessage)
        baos.write(buf, 0, n)
    }
    return baos.toByteArray().toString(Charsets.UTF_8)
}

private fun EditorViewModel.commitVectorMutationLocked(
    info: uniffi.kastamonushop_ffi.DocumentInfo,
    statusMessage: String,
    onSuccess: () -> Unit = {}
) {
    val layers = engine.getLayers()
    _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
    NativeSurfaceBridge.nativeRenderFrame()
    refreshLayerThumbnails()
    showStatus(statusMessage, 2000L)
    viewModelScope.launch(Dispatchers.Main) { onSuccess() }
}

private fun EditorViewModel.runVectorMutation(
    successMessage: String,
    errorPrefix: String,
    onSuccess: () -> Unit = {},
    block: () -> uniffi.kastamonushop_ffi.DocumentInfo
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching(block)
                .onSuccess { info -> commitVectorMutationLocked(info, successMessage, onSuccess) }
                .onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("$errorPrefix: ${translateEngineErrorTr(err)}", 3000L)
                }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

// =========================================================================
// GRUP A: Canlı Şekil Düzenleme & Yardımcılar
// =========================================================================

fun EditorViewModel.getShapeInfoPro(
    layerId: ULong? = null,
    onResult: (String) -> Unit
) {
    paintExecutor.execute {
        runCatching { engine.getShapeInfoPro(layerId) }
            .onSuccess { json -> viewModelScope.launch(Dispatchers.Main) { onResult(json) } }
            .onFailure { err -> showStatus("Şekil bilgisi alınamadı: ${translateEngineErrorTr(err)}", 2400L) }
    }
}

fun EditorViewModel.editShapePro(
    layerId: ULong? = null,
    paramsJson: String,
    onSuccess: () -> Unit = {}
) = runVectorMutation("Canlı şekil güncellendi", "Şekil düzenleme hatası", onSuccess) {
    engine.editShapePro(layerId, paramsJson)
}

fun EditorViewModel.rasterizeShapeLayerPro(
    layerId: ULong? = null,
    onSuccess: () -> Unit = {}
) = runVectorMutation("Şekil katmanı rastelleştirildi", "Rastelleştirme hatası", onSuccess) {
    engine.rasterizeShapeLayerPro(layerId)
}

fun EditorViewModel.newGuidesFromShapePro(
    layerId: ULong? = null,
    onSuccess: () -> Unit = {}
) = runVectorMutation("Şekilden kılavuz çizgileri oluşturuldu", "Kılavuz hatası", onSuccess) {
    engine.newGuidesFromShapePro(layerId)
}

// =========================================================================
// GRUP B: Gelişmiş Yol (Path) & Segment Düzenleme
// =========================================================================

fun EditorViewModel.bendPathSegmentPro(
    pathName: String,
    subpath: UInt,
    knot: UInt,
    t: Double,
    dx: Double,
    dy: Double,
    onSuccess: () -> Unit = {}
) = runVectorMutation("Yol segmenti büküldü", "Segment bükme hatası", onSuccess) {
    engine.bendPathSegmentPro(pathName, subpath, knot, t, dx, dy)
}

fun EditorViewModel.deletePathSegmentPro(
    pathName: String,
    subpath: UInt,
    knot: UInt,
    onSuccess: () -> Unit = {}
) = runVectorMutation("Yol segmenti silindi", "Segment silme hatası", onSuccess) {
    engine.deletePathSegmentPro(pathName, subpath, knot)
}

fun EditorViewModel.setPathOperationPro(
    pathName: String,
    subpaths: List<UInt>,
    op: String,
    onSuccess: () -> Unit = {}
) = runVectorMutation("Alt yol boolean işlemi uygulandı", "Boolean işlem hatası", onSuccess) {
    engine.setPathOperationPro(pathName, subpaths, op)
}

fun EditorViewModel.mergePathShapeComponentsPro(
    pathName: String,
    tolerance: Double = 0.5,
    onSuccess: () -> Unit = {}
) = runVectorMutation("Şekil bileşenleri birleştirildi", "Bileşen birleştirme hatası", onSuccess) {
    engine.mergePathShapeComponentsPro(pathName, tolerance)
}

fun EditorViewModel.pathToShapePro(
    pathName: String,
    fillHex: String,
    strokeHex: String? = null,
    strokeWidth: Double = 0.0,
    layerName: String? = null,
    onSuccess: () -> Unit = {}
) = runVectorMutation("Yol şekil katmanına dönüştürüldü", "Yoldan şekil hatası", onSuccess) {
    engine.pathToShapePro(pathName, fillHex, strokeHex, strokeWidth, layerName)
}

fun EditorViewModel.fillPathPro(
    pathName: String,
    colorHex: String,
    opacity: Double = 100.0,
    blendMode: String = "Normal",
    feather: Double = 0.0,
    antiAlias: Boolean = true,
    onSuccess: () -> Unit = {}
) = runVectorMutation("Yol dolduruldu", "Yol dolgu hatası", onSuccess) {
    engine.fillPathPro(pathName, colorHex, opacity, blendMode, feather, antiAlias)
}

fun EditorViewModel.strokePathPro(
    pathName: String,
    tool: String = "brush",
    size: Double = 8.0,
    hardness: Double = 0.9,
    opacity: Double = 100.0,
    colorHex: String = "#FFFFFF",
    simulatePressure: Boolean = false,
    onSuccess: () -> Unit = {}
) = runVectorMutation("Yola kontur uygulandı", "Yol kontur hatası", onSuccess) {
    engine.strokePathPro(pathName, tool, size, hardness, opacity, colorHex, simulatePressure)
}

fun EditorViewModel.renamePathPro(
    pathName: String,
    newName: String,
    onSuccess: () -> Unit = {}
) = runVectorMutation("Yol yeniden adlandırıldı", "Yol adlandırma hatası", onSuccess) {
    engine.renamePathPro(pathName, newName)
}

fun EditorViewModel.deletePathPro(
    pathName: String,
    onSuccess: () -> Unit = {}
) = runVectorMutation("Yol silindi", "Yol silme hatası", onSuccess) {
    engine.deletePathPro(pathName)
}

fun EditorViewModel.transformPathPro(
    pathName: String,
    translateX: Double,
    translateY: Double,
    scaleX: Double,
    scaleY: Double,
    angleDeg: Double,
    onSuccess: () -> Unit = {}
) = runVectorMutation("Yol dönüştürüldü", "Yol dönüştürme hatası", onSuccess) {
    engine.transformPathPro(pathName, translateX, translateY, scaleX, scaleY, angleDeg)
}

// =========================================================================
// GRUP C: Kırpma Yolu & Şekil Stili Kopyala / Yapıştır
// =========================================================================

fun EditorViewModel.setClippingPathPro(
    savedPathName: String,
    flatness: Double = 0.0,
    onSuccess: () -> Unit = {}
) = runVectorMutation("Kırpma yolu ayarlandı", "Kırpma yolu hatası", onSuccess) {
    engine.setClippingPathPro(savedPathName, flatness)
}

fun EditorViewModel.clearClippingPathPro(
    onSuccess: () -> Unit = {}
) = runVectorMutation("Kırpma yolu temizlendi", "Kırpma yolu temizleme hatası", onSuccess) {
    engine.clearClippingPathPro()
}

fun EditorViewModel.pathStyleClipboardPro(
    action: String,
    layerId: ULong? = null,
    onSuccess: () -> Unit = {}
) {
    val msg = when (action) {
        "copyFill" -> "Şekil dolgusu kopyalandı"
        "copyStroke" -> "Şekil konturu kopyalandı"
        "pasteFill" -> "Şekil dolgusu yapıştırıldı"
        "pasteStroke" -> "Şekil konturu yapıştırıldı"
        else -> "Şekil stili güncellendi"
    }
    runVectorMutation(msg, "Stil pano hatası", onSuccess) {
        engine.pathStyleClipboardPro(action, layerId)
    }
}

// =========================================================================
// GRUP D: SVG & Illustrator Dışa Aktarma / Güncelleme (SAF)
// =========================================================================

fun EditorViewModel.exportSmartObjectSvgToUri(
    context: Context,
    uri: Uri,
    layerId: ULong? = null
) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val raw = engine.exportSmartObjectSvgPro(layerId)
                val obj = JSONObject(raw)
                val svg = obj.optString("svg", "")
                if (svg.isBlank()) error("Seçili Akıllı Nesne doğrudan SVG içermiyor")
                context.contentResolver.openOutputStream(uri)?.use { out ->
                    out.write(svg.toByteArray(Charsets.UTF_8))
                } ?: error("SVG dosyası yazılamadı")
            }.onSuccess {
                showStatus("Akıllı Nesne SVG olarak dışa aktarıldı", 2200L)
            }.onFailure { err ->
                showStatus("SVG dışa aktarma hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateSmartObjectSvgFromUri(
    context: Context,
    uri: Uri,
    layerId: ULong? = null,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val svgText = context.contentResolver.openInputStream(uri)?.use { inp ->
                    readUtf8Bounded(inp, MAX_SVG_IMPORT_BYTES, "SVG dosyası 16 MB sınırını aşıyor")
                } ?: error("SVG dosyası okunamadı")
                val metaRaw = engine.exportSmartObjectSvgPro(layerId)
                val meta = JSONObject(metaRaw)
                val docId = meta.getLong("document").toULong()
                val activeLayerId = layerId ?: _uiState.value.docInfo?.activeLayerId
                    ?: error("Aktif Akıllı Nesne katmanı bulunamadı")
                val fingerprint = meta.getString("fingerprint")
                val contentsId = meta.getLong("contentsId").toULong()
                val info = engine.updateSmartObjectSvgPro(docId, activeLayerId, svgText, fingerprint, contentsId)
                commitVectorMutationLocked(info, "Gömülü SVG güncellendi", onSuccess)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("SVG güncelleme hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.exportPathsToIllustratorToUri(
    context: Context,
    uri: Uri,
    pathsScope: String = "all"
) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val raw = engine.exportPathsToIllustratorPro(pathsScope)
                val obj = JSONObject(raw)
                val aiText = obj.optString("ai", "")
                val count = obj.optInt("paths", 0)
                if (aiText.isBlank()) error("Dışa aktarılacak yol bulunamadı")
                context.contentResolver.openOutputStream(uri)?.use { out ->
                    out.write(aiText.toByteArray(Charsets.UTF_8))
                } ?: error("Illustrator (.ai) dosyası yazılamadı")
                count
            }.onSuccess { count ->
                showStatus("$count yol Illustrator (.ai) olarak kaydedildi", 2200L)
            }.onFailure { err ->
                showStatus("Illustrator dışa aktarma hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

// =========================================================================
// GRUP E: Metin Bul/Değiştir, Stil Yönetimi & OpenType Setleri
// =========================================================================

fun EditorViewModel.findAndReplaceTextPro(
    find: String,
    replace: String,
    action: String,
    caseSensitive: Boolean,
    wholeWord: Boolean,
    forward: Boolean,
    allLayers: Boolean,
    onResult: (Int) -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val raw = engine.findAndReplaceTextPro(
                    find, replace, action, caseSensitive, wholeWord, forward, allLayers
                )
                val obj = JSONObject(raw)
                val count = obj.optInt("count", if (obj.optBoolean("found", false)) 1 else 0)
                val info = engine.getDocumentInfo()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                count
            }.onSuccess { count ->
                val msg = when (action) {
                    "findNext" -> if (count > 0) "Eşleşme bulundu" else "Eşleşme bulunamadı"
                    "changeAll" -> "$count eşleşme değiştirildi"
                    else -> if (count > 0) "Metin değiştirildi" else "Değiştirilecek eşleşme yok"
                }
                showStatus(msg, 2000L)
                viewModelScope.launch(Dispatchers.Main) { onResult(count) }
            }.onFailure { err ->
                showStatus("Bul/Değiştir hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.manageTextStylePro(
    isParagraph: Boolean,
    action: String,
    styleId: UInt? = null,
    name: String? = null,
    attrsJson: String? = null,
    replaceAttrs: Boolean = false,
    onSuccess: (String) -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val raw = engine.manageTextStylePro(
                    isParagraph, action, styleId, name, attrsJson, replaceAttrs
                )
                val info = engine.getDocumentInfo()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                raw
            }.onSuccess { raw ->
                val label = when (action) {
                    "duplicate" -> "Stil çoğaltıldı"
                    "rename" -> "Stil yeniden adlandırıldı"
                    "redefine" -> "Stil seçili metinden yeniden tanımlandı"
                    else -> "Stil özellikleri güncellendi"
                }
                showStatus(label, 2000L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess(raw) }
            }.onFailure { err ->
                showStatus("Stil yönetimi hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.toggleOpenTypeStylisticSetPro(
    setIndex: UInt,
    onSuccess: () -> Unit = {}
) = runVectorMutation(
    "OpenType ss${setIndex.toString().padStart(2, '0')} değiştirildi",
    "OpenType set hatası",
    onSuccess
) {
    engine.toggleOpentypeStylisticSetPro(setIndex)
}
