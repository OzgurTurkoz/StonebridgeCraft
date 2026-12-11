package com.kastamonushop.app.viewmodel

import android.content.ContentResolver
import android.content.Context
import android.graphics.Typeface
import android.net.Uri
import androidx.compose.ui.text.font.FontFamily
import androidx.lifecycle.viewModelScope
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import com.kastamonushop.app.data.SavedPhotoItem
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.kastamonushop_ffi.StrokeSample
import uniffi.kastamonushop_ffi.TextLayerStyle
import java.io.File
import com.kastamonushop.app.viewmodel.EditorViewModel.ProxyJob
import com.kastamonushop.app.viewmodel.EditorViewModel.StudioFontOption
import com.kastamonushop.app.viewmodel.EditorViewModel.Tuple4

fun EditorViewModel.setLiveTextHiddenInProxy(hidden: Boolean) {
    paintExecutor.execute {
        runCatching {
            engine.setLiveTextHiddenInProxy(hidden)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.applyOptimisticLiveTextBounds(dxDoc: Float, dyDoc: Float, scaleX: Float, scaleY: Float) {
    _uiState.update { cur ->
        val b = cur.liveTextBoundsDoc ?: return@update cur
        val cx = (b.x0 + b.x1) * 0.5f + dxDoc
        val cy = (b.y0 + b.y1) * 0.5f + dyDoc
        val hw = ((b.x1 - b.x0) * 0.5f * scaleX).coerceAtLeast(2f)
        val hh = ((b.y1 - b.y0) * 0.5f * scaleY).coerceAtLeast(2f)
        cur.copy(liveTextBoundsDoc = b.copy(x0 = cx - hw, y0 = cy - hh, x1 = cx + hw, y1 = cy + hh))
    }
}

fun EditorViewModel.ensureStudioFontsLoaded(context: Context) {
    if (fontsInitialized && _studioFonts.value.isNotEmpty()) return
    paintExecutor.execute {
        runCatching {
            val options = ArrayList<StudioFontOption>()
            val seen = HashSet<String>()

            // 1. Load previously imported user custom fonts from filesDir/user_fonts
            val userDir = java.io.File(context.filesDir, "user_fonts")
            if (userDir.exists()) {
                userDir.listFiles()?.sortedByDescending { it.lastModified() }?.forEach { f ->
                    if (f.isFile && (f.name.endsWith(".ttf", true) || f.name.endsWith(".otf", true))) {
                        runCatching {
                            val bytes = f.readBytes()
                            val reg = engine.registerFontBytes(bytes)
                            val fam = reg.firstOrNull() ?: f.nameWithoutExtension
                            val tf = Typeface.createFromFile(f)
                            if (seen.add(fam.lowercase())) {
                                options.add(StudioFontOption(fam, fam, "Özel", FontFamily(tf)))
                            }
                        }
                    }
                }
            }

            // 2. Load 10 curated bundled Google Fonts from APK assets/fonts
            val curatedMeta = listOf(
                Triple("Montserrat.ttf", "Montserrat", "Modern Sans"),
                Triple("PlayfairDisplay.ttf", "Playfair Display", "Dergi Serif"),
                Triple("Oswald.ttf", "Oswald", "Poster"),
                Triple("BebasNeue.ttf", "Bebas Neue", "Başlık"),
                Triple("Caveat.ttf", "Caveat", "El Yazısı"),
                Triple("DancingScript.ttf", "Dancing Script", "Kaligrafi"),
                Triple("Lora.ttf", "Lora", "Klasik Serif"),
                Triple("Poppins-Regular.ttf", "Poppins", "Yumuşak Sans"),
                Triple("Pacifico.ttf", "Pacifico", "Retro Fırça"),
                Triple("SpaceMono-Regular.ttf", "Space Mono", "Daktilo")
            )
            val extraAssets = listOf("Poppins-Bold.ttf", "SpaceMono-Bold.ttf")
            val assets = context.assets

            for ((fileName, fallbackFamily, cat) in curatedMeta) {
                runCatching {
                    val bytes = assets.open("fonts/$fileName").use { it.readBytes() }
                    val registered = engine.registerFontBytes(bytes)
                    val realFamily = registered.firstOrNull() ?: fallbackFamily
                    val tf = Typeface.createFromAsset(assets, "fonts/$fileName")
                    if (seen.add(realFamily.lowercase())) {
                        options.add(StudioFontOption(realFamily, fallbackFamily, cat, FontFamily(tf)))
                    }
                }
            }
            for (extra in extraAssets) {
                runCatching {
                    val bytes = assets.open("fonts/$extra").use { it.readBytes() }
                    engine.registerFontBytes(bytes)
                }
            }

            // 3. Append Android system fonts discovered by PhotoCraft
            val sysFamilies = runCatching { engine.listAvailableFonts() }.getOrDefault(emptyList())
            val preferredSystem = listOf("Roboto", "Noto Serif", "Droid Sans Mono", "Cutive Mono", "Carrois Gothic SC")
            for (sf in preferredSystem) {
                val match = sysFamilies.firstOrNull { it.equals(sf, ignoreCase = true) }
                if (match != null && seen.add(match.lowercase())) {
                    val cf = when {
                        match.contains("Serif", true) -> FontFamily.Serif
                        match.contains("Mono", true) -> FontFamily.Monospace
                        else -> FontFamily.SansSerif
                    }
                    options.add(StudioFontOption(match, match, "Sistem", cf))
                }
            }
            for (sf in sysFamilies) {
                if (options.size >= 28) break
                if (seen.add(sf.lowercase()) && !sf.startsWith(".") && !sf.contains("Emoji", true) && !sf.contains("Symbol", true)) {
                    val cf = when {
                        sf.contains("Serif", true) -> FontFamily.Serif
                        sf.contains("Mono", true) -> FontFamily.Monospace
                        else -> FontFamily.SansSerif
                    }
                    options.add(StudioFontOption(sf, sf, "Sistem", cf))
                }
            }
            if (options.isEmpty()) {
                options.add(StudioFontOption("Roboto", "Roboto", "Sistem", FontFamily.SansSerif))
            }
            _studioFonts.value = options
            fontsInitialized = true
        }
    }
}

fun EditorViewModel.importCustomFont(context: Context, uri: Uri, onImported: (String) -> Unit) {
    paintExecutor.execute {
        runCatching {
            val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                ?: error("Font dosyası okunamadı")
            if (bytes.size < 16) error("Geçersiz font dosyası")
            val b0 = bytes[0].toInt() and 0xFF
            val b1 = bytes[1].toInt() and 0xFF
            val b2 = bytes[2].toInt() and 0xFF
            val b3 = bytes[3].toInt() and 0xFF
            val magicStr = String(bytes, 0, 4, Charsets.ISO_8859_1)
            val isValid = (b0 == 0 && b1 == 1 && b2 == 0 && b3 == 0) ||
                magicStr == "OTTO" || magicStr == "true" || magicStr == "ttcf"
            if (!isValid) error("Yalnızca .ttf veya .otf font dosyaları desteklenir")

            val registered = engine.registerFontBytes(bytes)
            val family = registered.firstOrNull()?.takeIf { it.isNotBlank() }
                ?: "OzelFont_${System.currentTimeMillis() % 10000}"
            val ext = if (magicStr == "OTTO") "otf" else "ttf"
            val safeName = family.replace(Regex("[^A-Za-z0-9_-]"), "_") + ".$ext"
            val userDir = java.io.File(context.filesDir, "user_fonts").apply { mkdirs() }
            val dest = java.io.File(userDir, safeName)
            dest.writeBytes(bytes)

            val tf = Typeface.createFromFile(dest)
            val opt = StudioFontOption(family, family, "Özel", FontFamily(tf))
            val updated = listOf(opt) + _studioFonts.value.filterNot { it.family.equals(family, true) }
            _studioFonts.value = updated
            android.os.Handler(android.os.Looper.getMainLooper()).post { onImported(family) }
            showStatus("Font eklendi: $family", 2000L)
        }.onFailure { err ->
            showStatus("Font eklenemedi: ${translateEngineErrorTr(err)}", 2600L)
        }
    }
}

fun EditorViewModel.inspectActiveTextLayer(onResult: (TextLayerStyle?) -> Unit) {
    paintExecutor.execute {
        val st = runCatching { engine.getActiveTextLayerStyle() }.getOrNull()
        android.os.Handler(android.os.Looper.getMainLooper()).post { onResult(st) }
    }
}

fun EditorViewModel.addOrEditTextLayerPro(
    editLayerId: ULong?,
    text: String,
    x: Float,
    y: Float,
    sizePx: Float,
    colorHex: String,
    align: String,
    fontFamily: String,
    bold: Boolean,
    italic: Boolean,
    underline: Boolean,
    strikethrough: Boolean,
    caps: String,
    hScale: Float,
    vScale: Float,
    tracking: Float,
    lineHeight: Float,
    vertical: Boolean,
    warpStyle: String,
    warpBend: Float,
    warpHDist: Float,
    warpVDist: Float,
    extras: uniffi.kastamonushop_ffi.TextProExtras,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            engine.addOrEditTextLayer(
                editLayerId, text, x, y - extras.baselineShift, sizePx, colorHex, align, fontFamily,
                bold, italic, underline, strikethrough, caps, hScale, vScale,
                tracking, lineHeight, vertical, warpStyle, warpBend, warpHDist, warpVDist
            )
            val info = engine.applyTextProExtras(colorHex, extras)
            _liveTextPreviewBitmap.value = null
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Metin uygulandı")
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Metin hatası: ${translateEngineErrorTr(err)}")
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.addOrEditTextLayer(
    editLayerId: ULong?,
    text: String,
    x: Float,
    y: Float,
    sizePx: Float,
    colorHex: String,
    align: String,
    fontFamily: String,
    bold: Boolean,
    italic: Boolean,
    underline: Boolean,
    strikethrough: Boolean,
    caps: String,
    hScale: Float,
    vScale: Float,
    tracking: Float,
    lineHeight: Float,
    vertical: Boolean,
    warpStyle: String,
    warpBend: Float,
    warpHDist: Float,
    warpVDist: Float
) {
    dismissCompareOriginal()
    paintExecutor.execute {
        runCatching {
            val info = engine.addOrEditTextLayer(
                editLayerId = editLayerId,
                text = text,
                x = x,
                y = y,
                sizePx = sizePx,
                colorHex = colorHex,
                align = align,
                fontFamily = fontFamily,
                bold = bold,
                italic = italic,
                underline = underline,
                strikethrough = strikethrough,
                caps = caps,
                hScale = hScale,
                vScale = vScale,
                tracking = tracking,
                lineHeight = lineHeight,
                vertical = vertical,
                warpStyle = warpStyle,
                warpBend = warpBend,
                warpHDist = warpHDist,
                warpVDist = warpVDist
            )
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus(if (editLayerId != null) "Metin güncellendi" else "Metin katmanı eklendi", 1800L)
        }.onFailure { err ->
            showStatus("Metin hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
    }
}

fun EditorViewModel.convertTextShapePro(toParagraph: Boolean, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.convertTextShapePro(toParagraph)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus(if (toParagraph) "Paragraf metnine dönüştürüldü" else "Nokta metnine dönüştürüldü", 2000L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Dönüştürme hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applyTextKernPairPro(caretChar: Int, deltaEm1000: Float, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyTextKernPairPro(caretChar.coerceAtLeast(1).toUInt(), deltaEm1000)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Harf çifti aralığı güncellendi", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kerning hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.setTextPathPlacementPro(startPx: Float, endPx: Float?, flip: Boolean, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    paintExecutor.execute {
        runCatching {
            val info = engine.setTextPathPlacementPro(startPx, endPx, flip)
            val layers = engine.getLayers()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            refreshLayerThumbnails(force = false)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            showStatus("Yol yerleşim hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.setTextNumeralsPro(style: String, labelTr: String) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.setTextNumeralsPro(style)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Rakam biçimi: $labelTr", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Rakam biçimi hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.listTextStylesPro(paragraph: Boolean, onResult: (List<Pair<Int, String>>) -> Unit) {
    paintExecutor.execute {
        runCatching {
            val raw = engine.listTextStylesJson(paragraph)
            val obj = org.json.JSONObject(raw)
            val arr = obj.optJSONArray("styles")
            val out = mutableListOf<Pair<Int, String>>()
            if (arr != null) {
                for (i in 0 until arr.length()) {
                    val item = arr.optJSONObject(i) ?: continue
                    val id = item.optInt("id", -1)
                    val name = item.optString("name", "").trim()
                    if (id > 0 && name.isNotEmpty()) out.add(id to name)
                }
            }
            viewModelScope.launch(Dispatchers.Main) { onResult(out) }
        }.onFailure {
            viewModelScope.launch(Dispatchers.Main) { onResult(emptyList()) }
        }
    }
}

fun EditorViewModel.createTextStylePro(paragraph: Boolean, name: String, onDone: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                engine.createTextStylePro(paragraph, name)
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Stil kaydedildi: ${name.ifBlank { "Yeni Stil" }}", 2000L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Stil kaydetme hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applyTextStylePro(paragraph: Boolean, styleId: Int, name: String) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.applyTextStylePro(paragraph, styleId.toUInt())
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Stil uygulandı: $name", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Stil uygulama hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.deleteTextStylePro(paragraph: Boolean, styleId: Int, onDone: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                engine.deleteTextStylePro(paragraph, styleId.toUInt())
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Stil silindi", 1600L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Stil silme hatası: ${translateEngineErrorTr(err)}", 2400L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.saveOrLoadDefaultTypeStylesPro(save: Boolean) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.saveOrLoadDefaultTypeStylesPro(save)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus(if (save) "Varsayılan metin stili kaydedildi" else "Varsayılan metin stili yüklendi", 2000L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Varsayılan stil hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.hitTestTextPro(docX: Float, docY: Float, onHit: (Int) -> Unit) {
    paintExecutor.execute {
        runCatching {
            val raw = engine.hitTestTextPro(docX, docY)
            val obj = org.json.JSONObject(raw)
            val idx = obj.optInt("index", -1)
            if (idx >= 0) {
                viewModelScope.launch(Dispatchers.Main) { onHit(idx) }
            }
        }
    }
}

fun EditorViewModel.pasteLoremIpsumPro(onTextSynced: ((String) -> Unit)? = null) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.pasteLoremIpsumPro()
                val layers = engine.getLayers()
                val syncedText = runCatching { engine.getActiveTextLayerStyle()?.text }.getOrNull()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Lorem Ipsum metni eklendi", 1800L)
                if (!syncedText.isNullOrEmpty()) {
                    viewModelScope.launch(Dispatchers.Main) { onTextSynced?.invoke(syncedText) }
                }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Lorem Ipsum hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.replaceAllMissingFontsPro() {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.replaceAllMissingFontsPro()
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Eksik fontlar düzeltildi", 2000L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Font düzeltme hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateAllTextLayersPro() {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.updateAllTextLayersPro()
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Tüm metin katmanları güncellendi", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Güncelleme hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.fillTextInPathPro(onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.fillTextInPathPro()
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Metin şeklin içine dolduruldu", 2000L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Şekil içi metin hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.attachTextToCirclePathPro(radiusNorm: Float, startPx: Float, flip: Boolean, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.attachTextToCirclePathPro(radiusNorm, startPx, flip)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Metin daireye sarıldı", 2000L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Daireye sarma hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyTextProPreview(
    editLayerId: ULong?,
    text: String,
    x: Float,
    y: Float,
    sizePx: Float,
    colorHex: String,
    align: String,
    fontFamily: String,
    bold: Boolean,
    italic: Boolean,
    underline: Boolean,
    strikethrough: Boolean,
    caps: String,
    hScale: Float,
    vScale: Float,
    tracking: Float,
    lineHeight: Float,
    vertical: Boolean,
    warpStyle: String,
    warpBend: Float,
    warpHDist: Float,
    warpVDist: Float,
    extras: uniffi.kastamonushop_ffi.TextProExtras
) {
    enqueueProxyJob(
        ProxyJob.TextProPreview(
            editLayerId, text, x, y, sizePx, colorHex, align, fontFamily,
            bold, italic, underline, strikethrough, caps, hScale, vScale,
            tracking, lineHeight, vertical, warpStyle, warpBend, warpHDist, warpVDist,
            extras
        )
    )
}

fun EditorViewModel.updateProxyTextPreview(
    editLayerId: ULong?,
    text: String,
    x: Float,
    y: Float,
    sizePx: Float,
    colorHex: String,
    align: String,
    fontFamily: String,
    bold: Boolean,
    italic: Boolean,
    underline: Boolean,
    strikethrough: Boolean,
    caps: String,
    hScale: Float,
    vScale: Float,
    tracking: Float,
    lineHeight: Float,
    vertical: Boolean,
    warpStyle: String,
    warpBend: Float,
    warpHDist: Float,
    warpVDist: Float
) {
    enqueueProxyJob(
        ProxyJob.TextPreview(
            editLayerId, text, x, y, sizePx, colorHex, align, fontFamily,
            bold, italic, underline, strikethrough, caps, hScale, vScale,
            tracking, lineHeight, vertical, warpStyle, warpBend, warpHDist, warpVDist
        )
    )
}

fun EditorViewModel.createTextSelectionMask(
    text: String,
    x: Float,
    y: Float,
    sizePx: Float,
    align: String,
    fontFamily: String,
    bold: Boolean,
    italic: Boolean,
    caps: String,
    hScale: Float,
    vScale: Float,
    tracking: Float,
    lineHeight: Float,
    vertical: Boolean,
    warpStyle: String,
    warpBend: Float,
    warpHDist: Float,
    warpVDist: Float,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    paintExecutor.execute {
        runCatching {
            val info = engine.createTextSelectionMask(
                text = text,
                x = x,
                y = y,
                sizePx = sizePx,
                align = align,
                fontFamily = fontFamily,
                bold = bold,
                italic = italic,
                caps = caps,
                hScale = hScale,
                vScale = vScale,
                tracking = tracking,
                lineHeight = lineHeight,
                vertical = vertical,
                warpStyle = warpStyle,
                warpBend = warpBend,
                warpHDist = warpHDist,
                warpVDist = warpVDist
            )
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Metin seçim maskesi oluşturuldu", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            showStatus("Maske hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
    }
}

fun EditorViewModel.rasterizeActiveTextLayer(onSuccess: () -> Unit = {}) {
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.rasterizeActiveTextLayer()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Metin piksel katmanına çevrildi", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Rasterleştirme hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.commitAndRasterizeTextPro(
    editLayerId: ULong?,
    text: String,
    x: Float,
    y: Float,
    sizePx: Float,
    colorHex: String,
    align: String,
    fontFamily: String,
    bold: Boolean,
    italic: Boolean,
    underline: Boolean,
    strikethrough: Boolean,
    caps: String,
    hScale: Float,
    vScale: Float,
    tracking: Float,
    lineHeight: Float,
    vertical: Boolean,
    warpStyle: String,
    warpBend: Float,
    warpHDist: Float,
    warpVDist: Float,
    extras: uniffi.kastamonushop_ffi.TextProExtras,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            engine.addOrEditTextLayer(
                editLayerId, text, x, y - extras.baselineShift, sizePx, colorHex, align, fontFamily,
                bold, italic, underline, strikethrough, caps, hScale, vScale, tracking, lineHeight,
                vertical, warpStyle, warpBend, warpHDist, warpVDist
            )
            engine.applyTextProExtras(colorHex, extras)
            _liveTextPreviewBitmap.value = null
            val info = engine.rasterizeActiveTextLayer()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Metin oluşturuldu ve piksel katmanına çevrildi", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Rasterleştirme hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxySharpen(amount: Float) {
    enqueueProxyJob(ProxyJob.Sharpen(amount))
}

fun EditorViewModel.updateProxyGradient(
    fromX: Float,
    fromY: Float,
    toX: Float,
    toY: Float,
    style: String,
    startHex: String,
    endHex: String,
    opacity: Float
) {
    enqueueProxyJob(ProxyJob.Gradient(fromX, fromY, toX, toY, style, startHex, endHex, opacity))
}

fun EditorViewModel.applyGradientFill(
    fromX: Float,
    fromY: Float,
    toX: Float,
    toY: Float,
    style: String,
    startHex: String,
    endHex: String,
    opacity: Float
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyGradientFill(fromX, fromY, toX, toY, style, startHex, endHex, opacity)
            val layers = engine.getLayers()
            val sel = engine.getSelectionBounds()
            _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = sel, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Degrade katmanı eklendi", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Degrade hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyShape(
    kind: String,
    x0: Float,
    y0: Float,
    x1: Float,
    y1: Float,
    fillHex: String,
    strokeHex: String,
    strokeWidth: Float,
    cornerRadius: Float,
    sides: Int,
    rotationDeg: Float = 0f
) {
    enqueueProxyJob(
        ProxyJob.Shape(kind, x0, y0, x1, y1, fillHex, strokeHex, strokeWidth, cornerRadius, sides.coerceIn(3, 12).toUInt(), rotationDeg)
    )
}

fun EditorViewModel.updateProxyShapePreset(
    presetName: String,
    groupName: String,
    x0: Float,
    y0: Float,
    x1: Float,
    y1: Float,
    fillHex: String,
    strokeHex: String,
    strokeWidth: Float,
    keepAspect: Boolean,
    rotationDeg: Float = 0f
) {
    if (presetName.isBlank()) return
    enqueueProxyJob(
        ProxyJob.ShapePreset(presetName, groupName, x0, y0, x1, y1, fillHex, strokeHex, strokeWidth, keepAspect, rotationDeg)
    )
}

fun EditorViewModel.createShapeLayer(
    kind: String,
    x0: Float,
    y0: Float,
    x1: Float,
    y1: Float,
    fillHex: String,
    strokeHex: String,
    strokeWidth: Float,
    cornerRadius: Float,
    sides: Int,
    rotationDeg: Float = 0f
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.createShapeLayer(
                kind, x0, y0, x1, y1, fillHex, strokeHex, strokeWidth, cornerRadius, sides.coerceIn(3, 12).toUInt(), rotationDeg
            )
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
            showStatus("Şekil katmanı eklendi", 1800L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Şekil hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.openPcraftFile(file: File) {
    currentSavedPhotoId = null
    currentSavedDisplayName = file.nameWithoutExtension
    viewModelScope.launch(Dispatchers.IO) {
        _uiState.update { it.copy(isBusy = true) }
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
            }.onFailure { err ->
                showStatus("Proje açılamadı: ${translateEngineErrorTr(err)}", 3200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.artboardNewPro(name: String, width: Int, height: Int, bgMode: String) {
    paintExecutor.execute {
        runCatching {
            val info = engine.artboardNewPro(name, width.coerceIn(64, 4096).toUInt(), height.coerceIn(64, 4096).toUInt(), bgMode)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Yeni Artboard oluşturuldu", 1800L)
        }.onFailure { err ->
            showStatus("Artboard hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
    }
}

fun EditorViewModel.artboardAddBesidePro(side: String, duplicate: Boolean) {
    paintExecutor.execute {
        runCatching {
            val info = engine.artboardAddBesidePro(side, duplicate)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Yanına yeni Artboard eklendi", 1800L)
        }.onFailure { err ->
            showStatus("Artboard ekleme hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
    }
}

fun EditorViewModel.artboardFromLayersPro(name: String) {
    paintExecutor.execute {
        runCatching {
            val info = engine.artboardFromLayersPro(name)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Katmanlardan Artboard oluşturuldu", 1800L)
        }.onFailure { err ->
            showStatus("Artboard hatası: ${translateEngineErrorTr(err)}", 2800L)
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

fun EditorViewModel.sliceActionPro(action: String, rows: Int = 2, cols: Int = 2, onCount: (Int) -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.sliceActionPro(action, rows.toUInt(), cols.toUInt())
            val raw = engine.sliceListJson().trim()
            val cnt = if (raw.startsWith("[")) org.json.JSONArray(raw).length() else (org.json.JSONObject(raw).optJSONArray("slices")?.length() ?: 0)
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (action == "clear") "Dilimler temizlendi" else "Dilimleme güncellendi ($cnt dilim)", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onCount(cnt) }
        }.onFailure { err ->
            showStatus("Dilimleme hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
    }
}

fun EditorViewModel.refreshSliceCountAsync(onCount: (Int) -> Unit) {
    paintExecutor.execute {
        val cnt = runCatching {
            val raw = engine.sliceListJson().trim()
            if (raw.startsWith("[")) org.json.JSONArray(raw).length() else (org.json.JSONObject(raw).optJSONArray("slices")?.length() ?: 0)
        }.getOrDefault(0)
        viewModelScope.launch(Dispatchers.Main) { onCount(cnt) }
    }
}

fun EditorViewModel.typeOpenTypeTogglePro(feature: String, enabled: Boolean) {
    paintExecutor.execute {
        runCatching {
            val info = engine.typeOpentypeTogglePro(feature, enabled)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus("OpenType hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
    }
}

fun EditorViewModel.typeOrientationPro(vertical: Boolean) {
    paintExecutor.execute {
        runCatching {
            val info = engine.typeOrientationPro(vertical)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus(if (vertical) "Dikey metin moduna geçildi" else "Yatay metin moduna geçildi", 1800L)
        }.onFailure { err ->
            showStatus("Metin yönü hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
    }
}

fun EditorViewModel.typePathOrConvertPro(action: String, labelTr: String) {
    paintExecutor.execute {
        runCatching {
            val info = engine.typePathOrConvertPro(action)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("$labelTr tamamlandı", 2000L)
        }.onFailure { err ->
            showStatus("$labelTr hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
    }
}

fun EditorViewModel.loadActiveVectorPathAsync(onResult: (String, List<com.kastamonushop.app.VectorKnotUi>) -> Unit) {
    paintExecutor.execute {
        val res = runCatching {
            val root = org.json.JSONObject(engine.vectorActivePathJson())
            val src = root.optString("source", "none")
            val spArr = root.optJSONArray("subpaths") ?: org.json.JSONArray()
            val list = mutableListOf<com.kastamonushop.app.VectorKnotUi>()
            for (si in 0 until spArr.length()) {
                val sp = spArr.optJSONObject(si) ?: continue
                val kArr = sp.optJSONArray("knots") ?: continue
                for (ki in 0 until kArr.length()) {
                    val k = kArr.optJSONObject(ki) ?: continue
                    list.add(
                        com.kastamonushop.app.VectorKnotUi(
                            subpath = si,
                            knot = ki,
                            ax = k.optDouble("ax", 0.0).toFloat(),
                            ay = k.optDouble("ay", 0.0).toFloat(),
                            ix = k.optDouble("ix", 0.0).toFloat(),
                            iy = k.optDouble("iy", 0.0).toFloat(),
                            ox = k.optDouble("ox", 0.0).toFloat(),
                            oy = k.optDouble("oy", 0.0).toFloat(),
                            smooth = k.optBoolean("smooth", false)
                        )
                    )
                }
            }
            src to list.toList()
        }.getOrDefault("none" to emptyList<com.kastamonushop.app.VectorKnotUi>())
        viewModelScope.launch(Dispatchers.Main) { onResult(res.first, res.second) }
    }
}

fun EditorViewModel.vectorMoveAnchorPro(subpath: Int, knot: Int, dx: Float, dy: Float, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            val info = engine.vectorMoveAnchorPro(subpath.toUInt(), knot.toUInt(), dx.toDouble(), dy.toDouble())
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }
    }
}

fun EditorViewModel.vectorMoveHandlePro(subpath: Int, knot: Int, handle: String, toX: Float, toY: Float, independent: Boolean = false, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            val info = engine.vectorMoveHandlePro(subpath.toUInt(), knot.toUInt(), handle, toX.toDouble(), toY.toDouble(), independent)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers) }
            NativeSurfaceBridge.nativeRenderFrame()
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }
    }
}

fun EditorViewModel.vectorConvertPointPro(subpath: Int, knot: Int, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            val info = engine.vectorConvertPointPro(subpath.toUInt(), knot.toUInt())
            _uiState.update { it.copy(docInfo = info) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Düğüm köşe/eğri dönüştürüldü", 1500L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Düğüm hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.vectorAddAnchorPro(subpath: Int, knot: Int, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            val info = engine.vectorAddAnchorPro(subpath.toUInt(), knot.toUInt(), 0.5)
            _uiState.update { it.copy(docInfo = info) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Yeni düğüm eklendi", 1500L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Düğüm ekleme hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.vectorDeleteAnchorPro(subpath: Int, knot: Int, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            val info = engine.vectorDeleteAnchorPro(subpath.toUInt(), knot.toUInt())
            _uiState.update { it.copy(docInfo = info) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Düğüm silindi", 1500L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Düğüm silme hatası: ${translateEngineErrorTr(err)}", 2400L)
        }
    }
}

fun EditorViewModel.vectorPathSelectionPro(op: String) {
    paintExecutor.execute {
        runCatching {
            val info = engine.vectorPathSelectionPro(op)
            _uiState.update { it.copy(docInfo = info) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Vektör yolu seçime uygulandı", 1800L)
        }.onFailure { err ->
            showStatus("Yol seçim hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
    }
}

fun EditorViewModel.applyOffsetPathPro(offsetPx: Float, onSuccess: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyOffsetPathPro(offsetPx)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Ofset yol (${offsetPx.toInt()} px) oluşturuldu", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Ofset yol hatası: ${translateEngineErrorTr(err)}", 4200L)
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

fun EditorViewModel.applySymmetryFromPath(pathName: String, onDone: (Boolean) -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            val segs = engine.setSymmetryFromPath(pathName)
            _uiState.update { it.copy(symmetryMode = "path") }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Yol simetrisi aktif ($segs segment)", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onDone(true) }
        }.onFailure { e ->
            showStatus("Yol simetrisi: önce Kalem veya Şekil yolu oluşturun (${translateEngineErrorTr(e)})", 2800L)
            viewModelScope.launch(Dispatchers.Main) { onDone(false) }
        }
    }
}

fun EditorViewModel.applyBezierPathPro(
    points: List<Pair<Float, Float>>,
    closed: Boolean,
    action: String,
    strokeWidth: Float,
    colorHex: String,
    onSuccess: () -> Unit = {}
) {
    val jsonPts = points.joinToString(prefix = "[", postfix = "]") { (x, y) ->
        String.format(java.util.Locale.US, "[%.2f,%.2f]", x, y)
    }
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            val res = runCatching {
                engine.applyBezierPathPro(jsonPts, closed, action, strokeWidth, colorHex)
            }
            res.onSuccess { info ->
                val layers = runCatching { engine.getLayers() }.getOrNull()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers ?: it.layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showActionHud(when (action) {
                    "select" -> "Yol seçime çevrildi"
                    "fill" -> "Yol dolduruldu"
                    else -> "Yol çizildi"
                })
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Yol uygulanamadı: ${translateEngineErrorTr(err)}", 2800L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.toggleRuler() {
    val next = !_uiState.value.rulerEnabled
    _uiState.update { it.copy(rulerEnabled = next) }
    showStatus(
        if (next) "Cetvel açık — düz çizgi çek (0°/45°/90° otomatik hizalanır)"
        else "Cetvel kapatıldı — serbest çizim",
        2200L
    )
}

internal fun EditorViewModel.drainPendingColorSamples() {
    while (true) {
        val pt = pendingSamplePt.getAndSet(null)
        if (pt == null) {
            sampleDrainScheduled.set(false)
            if (pendingSamplePt.get() == null) return
            if (!sampleDrainScheduled.compareAndSet(false, true)) return
            continue
        }
        runCatching {
            val hex = engine.sampleColorHex(pt.first, pt.second)
            _uiState.update { it.copy(colorHex = hex) }
            showStatus("Renk seçildi: $hex", 1400L)
        }
    }
}

internal fun EditorViewModel.drainPendingSamples() {
    while (true) {
        val batch: List<StrokeSample>
        synchronized(pendingLock) {
            if (pendingSamples.isEmpty()) {
                drainScheduled.set(false)
                return
            }
            batch = ArrayList(pendingSamples)
            pendingSamples.clear()
        }
        val st = _uiState.value
        val curTool = st.activeTool
        val isDab = isLiveDabTool(curTool)
        val isClone = curTool == ActiveTool.CLONE_STAMP
        val isMixer = curTool == ActiveTool.MIXER_BRUSH
        val isPaintEraser = curTool == ActiveTool.PAINT_ERASER
        val isHeavy = isMixer || isDab || isClone || isPaintEraser
        val minStep = when {
            isHeavy -> (st.brushSize * 0.22f).coerceIn(4f, 52f)
            st.brushSize >= 16f -> (st.brushSize * 0.14f).coerceIn(2.0f, 26f)
            else -> 1.5f
        }
        val minStepSq = minStep * minStep
        val filtered = ArrayList<StrokeSample>(batch.size)
        var prev = lastDispatchedSample
        for (pt in batch) {
            if (prev == null) {
                filtered.add(pt)
                prev = pt
            } else {
                val dx = pt.x - prev.x
                val dy = pt.y - prev.y
                if (dx * dx + dy * dy >= minStepSq) {
                    filtered.add(pt)
                    prev = pt
                }
            }
        }
        // Always preserve exact finger tip endpoint if batch moved
        val batchLast = batch.lastOrNull()
        if (batchLast != null && (filtered.isEmpty() || filtered.last() !== batchLast)) {
            val p = prev
            if (p == null || ((batchLast.x - p.x) * (batchLast.x - p.x) + (batchLast.y - p.y) * (batchLast.y - p.y) >= 1f)) {
                filtered.add(batchLast)
            }
        }
        if (filtered.isNotEmpty()) {
            lastDispatchedSample = filtered.last()
        }
        if (filtered.isEmpty()) continue
        runCatching {
            when {
                isPaintEraser -> engine.pushLivePaintEraser(filtered)
                isClone -> engine.pushLiveClone(filtered)
                isMixer -> engine.pushLiveMixer(filtered)
                isDab -> engine.pushLiveDab(filtered)
                else -> engine.pushLiveStroke(filtered)
            }
            val now = android.os.SystemClock.uptimeMillis()
            val queueEmpty = synchronized(pendingLock) { pendingSamples.isEmpty() }
            if (queueEmpty || now - lastLiveRenderMs >= 16L) {
                lastLiveRenderMs = now
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }
}

fun EditorViewModel.commitRulerStroke(samples: List<StrokeSample>) {
    val s = _uiState.value
    if ((s.activeTool != ActiveTool.BRUSH && s.activeTool != ActiveTool.ERASER && s.activeTool != ActiveTool.PENCIL) || samples.isEmpty()) return
    val activeLayer = s.layers.firstOrNull { it.isActive }
    if (activeLayer?.locked == true) {
        showStatus("Orijinal fotoğraf kilitli — düzenlemek için Katman panelinden kilidi açabilirsin", 3200L)
        return
    }
    val isEraser = s.activeTool == ActiveTool.ERASER
    paintExecutor.execute {
        runCatching {
            if (s.activeTool == ActiveTool.PENCIL) {
                engine.beginLivePencil(samples.first(), s.colorHex)
            } else {
                engine.beginLiveStroke(samples.first(), s.colorHex, isEraser)
            }
            if (samples.size > 1) {
                engine.pushLiveStroke(samples.drop(1))
            }
            val info = engine.finishLiveStroke()
            _uiState.update { it.copy(docInfo = info) }
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus("Cetvel çizim hatası: ${translateEngineErrorTr(err)}")
        }
    }
}

fun EditorViewModel.addTextLayer(text: String, x: Float, y: Float, sizePx: Float, colorHex: String, align: String) {
    if (text.trim().isEmpty()) {
        showStatus("Lütfen eklenecek metni yaz", 2000L)
        return
    }
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.addTextLayer(text, x, y, sizePx, colorHex, align)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Metin katmanı eklendi", 2000L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Metin hatası: ${translateEngineErrorTr(err)}", 4000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

// One-shot low-memory Sharpen bake
fun EditorViewModel.applySharpenFast(amount: Float) {
    if (amount < 1f) {
        NativeSurfaceBridge.nativeRenderFrame()
        return
    }
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applySharpenFast(amount)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            showStatus("Keskinleştirme uygulandı", 2000L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Keskinleştirme hatası: ${translateEngineErrorTr(err)}", 3500L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

internal fun EditorViewModel.drainPendingAdjustments() {
    while (true) {
        val params = pendingAdjParams.getAndSet(null)
        if (params == null) {
            adjDrainScheduled.set(false)
            if (pendingAdjParams.get() == null) return
            if (!adjDrainScheduled.compareAndSet(false, true)) return
            continue
        }
        val id = liveAdjustmentLayerId ?: continue
        runCatching {
            engine.updateLiveAdjustment(id, params)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

internal fun EditorViewModel.drainPendingFilterUpdates() {
    while (true) {
        val next = pendingFilterUpdate.getAndSet(null)
        if (next == null) {
            filterDrainScheduled.set(false)
            if (pendingFilterUpdate.get() == null) return
            if (!filterDrainScheduled.compareAndSet(false, true)) return
            continue
        }
        runCatching {
            engine.updateLiveFilter(next.first, next.second)
            NativeSurfaceBridge.nativeRenderFrame()
        }.onFailure { err ->
            showStatus("Filtre önizleme hatası: ${translateEngineErrorTr(err)}", 3000L)
        }
    }
}

internal fun EditorViewModel.drainPendingOpacityUpdates() {
    while (true) {
        val next = pendingOpacityUpdate.getAndSet(null)
        if (next == null) {
            opacityDrainScheduled.set(false)
            if (pendingOpacityUpdate.get() == null) return
            if (!opacityDrainScheduled.compareAndSet(false, true)) return
            continue
        }
        runCatching {
            engine.setLayerOpacity(next.first, next.second)
            NativeSurfaceBridge.nativeRenderFrame()
        }
    }
}

fun EditorViewModel.openSavedPhoto(item: SavedPhotoItem) {
    currentSavedPhotoId = item.id
    currentSavedDisplayName = item.displayName
    viewModelScope.launch(Dispatchers.IO) {
        _uiState.update { it.copy(isBusy = true) }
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
                showStatus("Açıldı: ${item.displayName}", 2000L)
            }.onFailure { err ->
                showStatus("Açma hatası: ${translateEngineErrorTr(err)}", 4500L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.openDocumentFromUri(resolver: ContentResolver, uri: Uri, asLayer: Boolean = false) {
    if (!asLayer) {
        currentSavedPhotoId = null
        currentSavedDisplayName = null
    }
    viewModelScope.launch(Dispatchers.IO) {
        try {
        _uiState.update { it.copy(isBusy = true) }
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
            val suffix = if (downscaledNote) " · bellek koruması" else ""
            showStatus("Açıldı: ${info.name} (${info.width}×${info.height}$suffix)", 2400L)
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Açma hatası: ${translateEngineErrorTr(err)}", 5000L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.applyPencilStroke(samples: List<StrokeSample>) {
    if (samples.isEmpty()) return
    val s = _uiState.value
    paintExecutor.execute {
        runCatching {
            val info = engine.applyPencilStroke(samples, s.brushSize, s.brushOpacity, s.colorHex)
            _uiState.update { it.copy(docInfo = info) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails()
        }.onFailure { err ->
            showStatus("Kalem hatası: ${translateEngineErrorTr(err)}", 2200L)
        }
    }
}

fun EditorViewModel.updateProxyGradientPro(
    fromX: Float, fromY: Float, toX: Float, toY: Float,
    style: String, stopsHex: List<String>, reverse: Boolean,
    dither: Boolean, opacity: Float
) {
    enqueueProxyJob(ProxyJob.GradientPro(fromX, fromY, toX, toY, style, stopsHex, reverse, dither, opacity))
}

fun EditorViewModel.applyGradientPro(
    fromX: Float, fromY: Float, toX: Float, toY: Float,
    style: String, stopsHex: List<String>, reverse: Boolean,
    dither: Boolean, opacity: Float,
    onSuccess: () -> Unit = {}
) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyGradientPro(fromX, fromY, toX, toY, style, stopsHex, reverse, dither, opacity)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Çok duraklı degrade uygulandı", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Degrade hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.combineShapeLayersPro(op: String, layerIds: List<ULong>, onSuccess: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.combineShapeLayersPro(op, layerIds)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Şekiller birleştirildi", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Şekil birleştirme hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.updateProxyVectorMaskShapePro(shape: String, cxNorm: Float, cyNorm: Float, wNorm: Float, hNorm: Float, invert: Boolean) {
    enqueueProxyJob(ProxyJob.VectorMaskPro(shape, cxNorm, cyNorm, wNorm, hNorm, invert))
}

fun EditorViewModel.applyVectorMaskShapePro(shape: String, cxNorm: Float, cyNorm: Float, wNorm: Float, hNorm: Float, invert: Boolean, onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.applyVectorMaskShapePro(shape, cxNorm, cyNorm, wNorm, hNorm, invert)
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Vektör maske uygulandı", 1800L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Vektör maske hatası: ${translateEngineErrorTr(err)}", 2800L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.deleteVectorMaskPro(onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.deleteVectorMaskPro()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Vektör maske silindi", 1600L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Vektör maske silinemedi: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.rasterizeVectorMaskPro(onSuccess: () -> Unit = {}) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
        runCatching {
            val info = engine.rasterizeVectorMaskPro()
            val layers = engine.getLayers()
            _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
            NativeSurfaceBridge.nativeRenderFrame()
            refreshLayerThumbnails(force = false)
            showStatus("Vektör maske piksele çevrildi", 1600L)
            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus("Rasterize hatası: ${translateEngineErrorTr(err)}", 2600L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.listGradientPresetsAsync(onResult: (List<Pair<String, List<String>>>) -> Unit) {
    paintExecutor.execute {
        val out = mutableListOf<Pair<String, List<String>>>()
        runCatching {
            val raw = engine.listGradientPresetsJson()
            val root = org.json.JSONObject(raw)
            val groups = root.optJSONArray("groups")
            if (groups != null) {
                for (gi in groups.length() - 1 downTo 0) {
                    val gObj = groups.optJSONObject(gi) ?: continue
                    val pArr = gObj.optJSONArray("presets") ?: continue
                    for (pi in 0 until pArr.length()) {
                        val pObj = pArr.optJSONObject(pi) ?: continue
                        val name = pObj.optString("name", "").trim()
                        val stopsArr = pObj.optJSONArray("stops") ?: continue
                        val hexes = mutableListOf<String>()
                        for (si in 0 until stopsArr.length()) {
                            val pair = stopsArr.optJSONArray(si) ?: continue
                            val cStr = pair.optString(1, "").trim()
                            val resolved = when {
                                cStr.startsWith("#") && (cStr.length == 7 || cStr.length == 9) -> cStr.take(7).uppercase()
                                cStr.equals("foreground", true) -> "#000000"
                                cStr.equals("background", true) -> "#FFFFFF"
                                else -> null
                            }
                            if (resolved != null && hexes.size < 5) hexes.add(resolved)
                        }
                        if (name.isNotBlank() && hexes.size >= 2) {
                            out.add(name to hexes)
                        }
                    }
                }
            }
        }.onFailure { err ->
            showStatus("Degrade şablonları yüklenemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
        viewModelScope.launch(Dispatchers.Main) { onResult(out) }
    }
}

fun EditorViewModel.importGradientGrdFromUri(context: Context, uri: Uri, onDone: () -> Unit = {}) {
    viewModelScope.launch(Dispatchers.IO) {
        try {
        _uiState.update { it.copy(isBusy = true) }
        runCatching {
            val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                ?: error(".grd dosyası okunamadı")
            val raw = runOnEngineBlocking { engine.importGradientGrdBytes(bytes, "Özel Degrade") }
            val count = runCatching { org.json.JSONObject(raw).optInt("count", 1) }.getOrDefault(1)
            _uiState.update { it.copy(isBusy = false) }
            showStatus(".grd degrade paketi yüklendi ($count degrade)", 2600L)
            withContext(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            _uiState.update { it.copy(isBusy = false) }
            showStatus(".grd yükleme hatası: ${translateEngineErrorTr(err)}", 4200L)
        }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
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

fun EditorViewModel.listShapePresetsAsync(onResult: (List<Pair<String, List<String>>>) -> Unit) {
    paintExecutor.execute {
        val out = mutableListOf<Pair<String, List<String>>>()
        runCatching {
            val root = org.json.JSONObject(engine.listShapePresetsJson())
            val gArr = root.optJSONArray("groups")
            if (gArr != null) {
                for (i in 0 until gArr.length()) {
                    val gObj = gArr.optJSONObject(i) ?: continue
                    val gName = gObj.optString("name", "Şekiller")
                    val shArr = gObj.optJSONArray("shapes")
                    val names = mutableListOf<String>()
                    if (shArr != null) {
                        for (j in 0 until shArr.length()) {
                            val nm = shArr.optJSONObject(j)?.optString("name", "")?.trim().orEmpty()
                            if (nm.isNotBlank()) names.add(nm)
                        }
                    }
                    if (names.isNotEmpty()) out.add(gName to names)
                }
            }
        }.onFailure { err ->
            showStatus("Şekil kütüphanesi yüklenemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
        viewModelScope.launch(Dispatchers.Main) { onResult(out) }
    }
}

fun EditorViewModel.placeShapePresetPro(
    presetName: String,
    groupName: String = "",
    x0: Float = 0f,
    y0: Float = 0f,
    x1: Float = 0f,
    y1: Float = 0f,
    fillHex: String = _uiState.value.colorHex,
    strokeHex: String = "#FFFFFF",
    strokeWidth: Float = 0f,
    keepAspect: Boolean = true,
    rotationDeg: Float = 0f,
    onDone: () -> Unit = {}
) {
    invalidateProxyQueue()
    dismissCompareOriginal()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.placeShapePresetPro(presetName, groupName, x0, y0, x1, y1, fillHex, strokeHex, strokeWidth, keepAspect, rotationDeg)
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showActionHud("Özel şekil eklendi")
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Şekil yerleştirilemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.saveShapePresetPro(name: String, groupName: String = "", onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.saveShapePresetPro(name, groupName)
            showStatus("Özel şekil kaydedildi: '$name'", 2200L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Şekil kaydedilemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.resetShapePresetsPro(onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.resetShapePresetsPro()
            showStatus("Şekil kütüphanesi varsayılanlara sıfırlandı", 2200L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Şekiller sıfırlanamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.setWarpGridSizePro(size: Int) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            invalidateProxyQueue()
            runCatching {
                val info = engine.setWarpGridSizePro(size.toUInt())
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Bükme ızgarası ${size}×${size} olarak güncellendi", 2200L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Bükme ızgarası hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.splitWarpGridPro(mode: String) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            invalidateProxyQueue()
            runCatching {
                val info = engine.splitWarpGridPro(mode)
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Bükme ızgarası bölme güncellendi ($mode)", 2200L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Izgara bölme hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.saveGradientPresetPro(name: String, stopsHex: List<String>, onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.saveGradientPresetPro(name, stopsHex)
            showStatus("Degrade şablonu kaydedildi: '$name'", 2200L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Degrade kaydedilemedi: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

fun EditorViewModel.applyGradientFillLayerPro(stopsHex: List<String>, style: String, angleDeg: Float, scalePct: Float = 100f, reverse: Boolean = false, onDone: () -> Unit = {}) {
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            invalidateProxyQueue()
            runCatching {
                val info = engine.applyGradientFillLayerPro(stopsHex, style, angleDeg, scalePct, reverse)
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Tahribatsız Degrade Dolgu katmanı eklendi", 2200L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Degrade katmanı eklenemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.resetGradientPresetsPro(onDone: () -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            engine.resetGradientPresetsPro()
            showStatus("Degrade kütüphanesi varsayılanlara sıfırlandı", 2000L)
            viewModelScope.launch(Dispatchers.Main) { onDone() }
        }.onFailure { err ->
            showStatus("Degradeler sıfırlanamadı: ${translateEngineErrorTr(err)}", 4200L)
        }
    }
}

internal fun EditorViewModel.parseOpenDocumentsLocked(): List<OpenDocumentTab> {
    val raw = runCatching { engine.listOpenDocumentsJson() }.getOrNull() ?: return emptyList()
    return runCatching {
        val root = org.json.JSONObject(raw)
        val arr = root.optJSONArray("documents") ?: return@runCatching emptyList()
        buildList {
            for (i in 0 until arr.length()) {
                val o = arr.optJSONObject(i) ?: continue
                add(
                    OpenDocumentTab(
                        index = o.optInt("index", i),
                        name = o.optString("name", "Belge ${i + 1}"),
                        width = o.optInt("width", 0),
                        height = o.optInt("height", 0),
                        layerCount = o.optInt("layerCount", 1),
                        dirty = o.optBoolean("dirty", false),
                        isActive = o.optBoolean("isActive", false)
                    )
                )
            }
        }
    }.getOrDefault(emptyList())
}

fun EditorViewModel.refreshOpenDocuments() {
    paintExecutor.execute {
        val docs = parseOpenDocumentsLocked()
        _uiState.update { it.copy(openDocuments = docs) }
    }
}

fun EditorViewModel.listFavoriteFontsAsync(onResult: (Set<String>) -> Unit) {
    paintExecutor.execute {
        val favs = runCatching {
            val raw = engine.listFavoriteFontsJson()
            val arr = org.json.JSONObject(raw).optJSONArray("favorites") ?: return@runCatching emptySet()
            buildSet {
                for (i in 0 until arr.length()) {
                    val s = arr.optString(i, "").trim()
                    if (s.isNotEmpty()) add(s)
                }
            }
        }.onFailure { err ->
            showStatus("Favori yazı tipleri yüklenemedi: ${translateEngineErrorTr(err)}", 3800L)
        }.getOrDefault(emptySet())
        viewModelScope.launch(Dispatchers.Main) { onResult(favs) }
    }
}

fun EditorViewModel.toggleFavoriteFontPro(family: String, onUpdated: (Set<String>) -> Unit = {}) {
    paintExecutor.execute {
        runCatching {
            val raw = engine.toggleFavoriteFontPro(family)
            val obj = org.json.JSONObject(raw)
            val isFav = obj.optBoolean("favorite", false)
            val arr = obj.optJSONArray("favorites")
            val favs = buildSet {
                if (arr != null) {
                    for (i in 0 until arr.length()) {
                        val s = arr.optString(i, "").trim()
                        if (s.isNotEmpty()) add(s)
                    }
                }
            }
            showActionHud(if (isFav) "★ Favorilere eklendi: $family" else "Favorilerden çıkarıldı: $family")
            viewModelScope.launch(Dispatchers.Main) { onUpdated(favs) }
        }.onFailure { err ->
            showStatus("Favori güncellenemedi: ${translateEngineErrorTr(err)}", 3800L)
        }
    }
}

fun EditorViewModel.vectorMaskActionPro(action: String, onDone: (() -> Unit)? = null) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.vectorMaskActionPro(action)
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrDefault(_uiState.value.allLayerBounds)
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update {
                    it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false)
                }
                refreshLayerThumbnails(force = true)
                val msg = when (action) {
                    "revealAll" -> "Vektör maske: Tümünü Göster"
                    "hideAll" -> "Vektör maske: Tümünü Gizle"
                    "currentPath", "fromPath" -> "Çalışma yolundan vektör maske oluşturuldu"
                    "toggleEnabled" -> "Vektör maske durumu değiştirildi"
                    "toggleLinked" -> "Vektör maske zinciri değiştirildi"
                    "invert" -> "Vektör maske ters çevrildi"
                    else -> "Vektör maske güncellendi"
                }
                showActionHud(msg)
                if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Vektör maske hatası: ${translateEngineErrorTr(err)}", 3400L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.editVectorMaskPropsPro(densityPct: Float, featherPx: Float) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.editVectorMaskPropsPro(densityPct, featherPx)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                showActionHud("Vektör maske ayarları uygulandı")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Vektör maske ayar hatası: ${translateEngineErrorTr(err)}", 3400L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.getVectorMaskInfoAsync(
    onResult: (enabled: Boolean, linked: Boolean, density: Float, feather: Float, exists: Boolean) -> Unit
) {
    paintExecutor.execute {
        val parsed = runCatching {
            val raw = engine.getVectorMaskInfoJson()
            val obj = org.json.JSONObject(raw)
            val enabled = obj.optBoolean("enabled", true)
            val linked = obj.optBoolean("linked", true)
            val density = obj.optDouble("density", 100.0).toFloat()
            val feather = obj.optDouble("feather", 0.0).toFloat()
            Triple(Pair(enabled, linked), Pair(density, feather), true)
        }.getOrElse {
            Triple(Pair(true, true), Pair(100f, 0f), false)
        }
        viewModelScope.launch(Dispatchers.Main) {
            onResult(
                parsed.first.first,
                parsed.first.second,
                parsed.second.first,
                parsed.second.second,
                parsed.third
            )
        }
    }
}

fun EditorViewModel.selectionToWorkPathPro(tolerancePx: Float = 2f) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.selectionToWorkPathPro(tolerancePx)
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, isBusy = false) }
                showActionHud("Seçim çalışma yoluna çevrildi")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Yola çevirme hatası: ${translateEngineErrorTr(err)}", 3400L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.selectionToShapeLayerPro(tolerancePx: Float = 2f) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.selectionToShapeLayerPro(tolerancePx)
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrDefault(_uiState.value.allLayerBounds)
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update {
                    it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false)
                }
                refreshLayerThumbnails(force = true)
                showActionHud("Seçimden vektör şekil katmanı oluşturuldu")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Şekle çevirme hatası: ${translateEngineErrorTr(err)}", 3400L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.paintGradientPro(
    x0: Float,
    y0: Float,
    x1: Float,
    y1: Float,
    style: String,
    stopsJson: String,
    reverse: Boolean,
    dither: Boolean,
    opacityPct: Float,
    blendMode: String = "normal",
    target: String = "pixels",
    onDone: (() -> Unit)? = null
) {
    invalidateProxyQueue()
    _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.paintGradientPro(
                    x0, y0, x1, y1, style, stopsJson, reverse, dither, opacityPct, blendMode, target
                )
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                refreshLayerThumbnails(force = true)
                showActionHud("Degrade uygulandı")
                if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Degrade boyama hatası: ${translateEngineErrorTr(err)}", 3400L)
            }
        } finally {
            _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.setGradientFillPro(
    paramsJson: String,
    showBusyDialog: Boolean = false,
    onDone: (() -> Unit)? = null
) {
    invalidateProxyQueue()
    if (showBusyDialog) _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.setGradientFillPro(paramsJson)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update {
                    if (showBusyDialog) it.copy(docInfo = info, layers = layers, isBusy = false)
                    else it.copy(docInfo = info, layers = layers)
                }
                refreshLayerThumbnails(force = false)
                if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                if (showBusyDialog) _uiState.update { it.copy(isBusy = false) }
                showStatus("Canlı degrade hatası: ${translateEngineErrorTr(err)}", 3400L)
            }
        } finally {
            if (showBusyDialog) _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.editGradientFillStopPro(
    action: String,
    kind: String = "color",
    index: Int? = null,
    location: Float? = null,
    colorHex: String? = null,
    opacityPct: Float? = null,
    showBusyDialog: Boolean = false,
    onDone: (() -> Unit)? = null
) {
    invalidateProxyQueue()
    if (showBusyDialog) _uiState.update { it.copy(isBusy = true) }
    paintExecutor.execute {
        try {
            runCatching {
                val info = engine.editGradientFillStopPro(
                    action = action,
                    kind = kind,
                    index = index?.takeIf { it >= 0 }?.toUInt(),
                    location = location,
                    colorHex = colorHex,
                    opacityPct = opacityPct
                )
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update {
                    if (showBusyDialog) it.copy(docInfo = info, layers = layers, isBusy = false)
                    else it.copy(docInfo = info, layers = layers)
                }
                refreshLayerThumbnails(force = false)
                if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                if (showBusyDialog) _uiState.update { it.copy(isBusy = false) }
                showStatus("Degrade durak hatası: ${translateEngineErrorTr(err)}", 3400L)
            }
        } finally {
            if (showBusyDialog) _uiState.update { it.copy(isBusy = false) }
        }
    }
}

fun EditorViewModel.listSavedPathsAsync(onResult: (List<String>) -> Unit) {
    paintExecutor.execute {
        val paths = runCatching { engine.listSavedPathsPro() }.getOrDefault(emptyList())
        viewModelScope.launch(Dispatchers.Main) { onResult(paths) }
    }
}
