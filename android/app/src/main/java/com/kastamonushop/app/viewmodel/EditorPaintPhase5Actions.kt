@file:OptIn(InternalEditorVmApi::class)

package com.kastamonushop.app.viewmodel

import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.graphics.BitmapFactory
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.util.Log
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.core.content.FileProvider
import androidx.lifecycle.viewModelScope
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import uniffi.kastamonushop_ffi.ImpastoConfig
import uniffi.kastamonushop_ffi.LiveStrokeSummary
import uniffi.kastamonushop_ffi.PerspectiveGuideConfig
import uniffi.kastamonushop_ffi.SwatchGroupSummary
import uniffi.kastamonushop_ffi.VanishingPoint
import java.io.File

private const val TAG_P5 = "EditorPaintPhase5"

data class PaintLookPreset(
    val id: String,
    val name: String,
    val exposure: Float,
    val contrast: Float,
    val saturation: Float,
    val temperature: Float,
    val vignette: Float
)

data class PaintRecipeItem(
    val fileName: String,
    val name: String,
    val exposure: Float,
    val contrast: Float,
    val saturation: Float,
    val temperature: Float,
    val vignette: Float
)

val BUILTIN_PAINT_LOOKS: List<PaintLookPreset> = listOf(
    PaintLookPreset("cinema", "Sinema", -0.05f, 18f, -10f, 8f, 0.25f),
    PaintLookPreset("pastel", "Pastel", 0.12f, -12f, -18f, 6f, 0.05f),
    PaintLookPreset("golden", "Altın Saat", 0.08f, 10f, 14f, 22f, 0.18f),
    PaintLookPreset("night", "Soğuk Gece", -0.10f, 15f, -6f, -20f, 0.30f),
    PaintLookPreset("ink", "Mürekkep", 0.0f, 38f, -85f, 0f, 0.12f),
    PaintLookPreset("watercolor", "Suluboya", 0.10f, -6f, 12f, 4f, 0.0f),
    PaintLookPreset("vintage", "Vintage", 0.04f, -8f, -22f, 16f, 0.35f),
    PaintLookPreset("pop", "Canlı Pop", 0.06f, 22f, 28f, 2f, 0.08f)
)

fun EditorViewModel.toggleLiveStrokeLayerAsync(enabled: Boolean, onResult: (Boolean) -> Unit = {}) {
    viewModelScope.launch {
        val active = withContext(Dispatchers.Default) {
            try {
                engine.toggleLiveStrokeLayer(enabled)
            } catch (e: Exception) {
                Log.w(TAG_P5, "toggleLiveStrokeLayer failed", e)
                false
            }
        }
        onResult(active)
    }
}

fun EditorViewModel.listLiveStrokesAsync(onResult: (List<LiveStrokeSummary>) -> Unit) {
    viewModelScope.launch {
        val list = withContext(Dispatchers.Default) {
            try {
                engine.listLiveStrokes()
            } catch (e: Exception) {
                Log.w(TAG_P5, "listLiveStrokes failed", e)
                emptyList()
            }
        }
        onResult(list)
    }
}

fun EditorViewModel.bakeLiveStrokeLayerPro() {
    viewModelScope.launch(Dispatchers.Default) {
        try {
            val info = engine.bakeLiveStrokeLayer()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(docInfo = info, statusMessage = "Canlı fırça katmanı fırınlandı") }
            refreshLayerThumbnails()
        } catch (e: Exception) {
            Log.w(TAG_P5, "bakeLiveStrokeLayer failed", e)
            _uiState.update { it.copy(statusMessage = "Fırınlama hatası: ${e.message}") }
        }
    }
}

fun EditorViewModel.setImpastoConfigPro(enabled: Boolean, depth: Float, gloss: Float, lightAngleDeg: Float = 45f) {
    viewModelScope.launch(Dispatchers.Default) {
        try {
            engine.setImpastoConfig(enabled, depth.coerceIn(0f, 1f), gloss.coerceIn(0f, 1f), lightAngleDeg)
            NativeSurfaceBridge.nativeRenderFrame()
        } catch (e: Exception) {
            Log.w(TAG_P5, "setImpastoConfig failed", e)
        }
    }
}

fun EditorViewModel.getImpastoConfigAsync(onResult: (ImpastoConfig) -> Unit) {
    viewModelScope.launch {
        val cfg = withContext(Dispatchers.Default) {
            try {
                engine.getImpastoConfig()
            } catch (e: Exception) {
                Log.w(TAG_P5, "getImpastoConfig failed", e)
                ImpastoConfig(false, 0.35f, 0.25f, 45f)
            }
        }
        onResult(cfg)
    }
}

fun EditorViewModel.dryWetCanvasPro() {
    viewModelScope.launch(Dispatchers.Default) {
        try {
            engine.dryWetCanvas()
            NativeSurfaceBridge.nativeRenderFrame()
            _uiState.update { it.copy(statusMessage = "Islak tuval kurutuldu") }
        } catch (e: Exception) {
            Log.w(TAG_P5, "dryWetCanvas failed", e)
        }
    }
}

fun EditorViewModel.setPerspectiveGuidePro(mode: String, assistEnabled: Boolean, vps: List<Pair<Float, Float>>) {
    viewModelScope.launch(Dispatchers.Default) {
        try {
            val cfg = PerspectiveGuideConfig(
                mode = mode,
                assistEnabled = assistEnabled,
                vanishingPoints = vps.map { (x, y) -> VanishingPoint(x, y) }
            )
            engine.setPerspectiveGuide(cfg)
        } catch (e: Exception) {
            Log.w(TAG_P5, "setPerspectiveGuide failed", e)
        }
    }
}

fun EditorViewModel.listSwatchGroupsAsync(onResult: (List<SwatchGroupSummary>) -> Unit) {
    viewModelScope.launch {
        val groups = withContext(Dispatchers.Default) {
            try {
                engine.listSwatchGroups()
            } catch (e: Exception) {
                Log.w(TAG_P5, "listSwatchGroups failed", e)
                emptyList()
            }
        }
        onResult(groups)
    }
}

fun EditorViewModel.createSwatchGroupAsync(name: String, onResult: (List<SwatchGroupSummary>) -> Unit) {
    viewModelScope.launch {
        val groups = withContext(Dispatchers.Default) {
            try {
                engine.createSwatchGroup(name)
            } catch (e: Exception) {
                Log.w(TAG_P5, "createSwatchGroup failed", e)
                _uiState.update { it.copy(statusMessage = "Palet oluşturulamadı: ${e.message}") }
                emptyList()
            }
        }
        onResult(groups)
    }
}

fun EditorViewModel.addColorToSwatchGroupAsync(groupName: String, colorHex: String, onResult: (List<SwatchGroupSummary>) -> Unit) {
    viewModelScope.launch {
        val groups = withContext(Dispatchers.Default) {
            try {
                engine.addColorToSwatchGroup(groupName, colorHex, colorHex)
            } catch (e: Exception) {
                Log.w(TAG_P5, "addColorToSwatchGroup failed", e)
                emptyList()
            }
        }
        onResult(groups)
    }
}

fun EditorViewModel.initTimelapseDirAsync(dirPath: String) {
    viewModelScope.launch(Dispatchers.IO) {
        try {
            engine.initTimelapseDir(dirPath)
        } catch (e: Exception) {
            Log.w(TAG_P5, "initTimelapseDir failed", e)
        }
    }
}

fun EditorViewModel.setTimelapseEnabledPro(enabled: Boolean) {
    viewModelScope.launch(Dispatchers.Default) {
        try {
            engine.setTimelapseEnabled(enabled)
        } catch (e: Exception) {
            Log.w(TAG_P5, "setTimelapseEnabled failed", e)
        }
    }
}

fun EditorViewModel.getTimelapseFrameCountAsync(onResult: (Int) -> Unit) {
    viewModelScope.launch {
        val count = withContext(Dispatchers.Default) {
            try {
                engine.getTimelapseFrameCount().toInt()
            } catch (e: Exception) {
                Log.w(TAG_P5, "getTimelapseFrameCount failed", e)
                0
            }
        }
        onResult(count)
    }
}

fun EditorViewModel.exportTimelapseGifToDownloads(context: Context, fps: Int = 8) {
    viewModelScope.launch(Dispatchers.IO) {
        try {
            val bytes = engine.exportTimelapseGifBytes(fps.coerceIn(1, 24).toUByte())
            val fileName = "StonebridgeCraft_Timelapse_${System.currentTimeMillis()}.gif"
            saveBytesToDownloads(context, fileName, "image/gif", bytes)
            _uiState.update { it.copy(statusMessage = "Time-Lapse GIF kaydedildi: $fileName") }
        } catch (e: Exception) {
            Log.w(TAG_P5, "exportTimelapseGifToDownloads failed", e)
            _uiState.update { it.copy(statusMessage = "Time-Lapse dışa aktarılamadı: ${e.message}") }
        }
    }
}

fun EditorViewModel.applyPaintLookPreset(look: PaintLookPreset) {
    viewModelScope.launch(Dispatchers.Default) {
        try {
            val bcJson = """{"brightness":${(look.exposure * 100f).toInt()},"contrast":${look.contrast.toInt()}}"""
            engine.applyAdjustmentOnce("brightness_contrast", bcJson)
            val hsJson = """{"hue":0,"saturation":${look.saturation.toInt()},"lightness":0}"""
            engine.applyAdjustmentOnce("hue_saturation", hsJson)
            NativeSurfaceBridge.nativeRenderFrame()
            val info = engine.getDocumentInfo()
            _uiState.update { it.copy(docInfo = info, statusMessage = "${look.name} görünümü uygulandı") }
            refreshLayerThumbnails()
        } catch (e: Exception) {
            Log.w(TAG_P5, "applyPaintLookPreset failed", e)
            _uiState.update { it.copy(statusMessage = "Görünüm uygulanamadı: ${e.message}") }
        }
    }
}

fun EditorViewModel.renderCurrentDocumentPreviewAsync(onResult: (ImageBitmap?) -> Unit) {
    viewModelScope.launch {
        val bmp = withContext(Dispatchers.Default) {
            try {
                val bytes = engine.exportDocumentBytes("png")
                if (bytes.isEmpty()) null else BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.asImageBitmap()
            } catch (e: Exception) {
                Log.w(TAG_P5, "renderCurrentDocumentPreviewAsync failed", e)
                null
            }
        }
        onResult(bmp)
    }
}

fun EditorViewModel.exportArtworkQuick(context: Context, format: String, shareAfter: Boolean) {
    viewModelScope.launch(Dispatchers.IO) {
        try {
            val ext = if (format.equals("jpg", ignoreCase = true)) "jpg" else "png"
            val mime = if (ext == "jpg") "image/jpeg" else "image/png"
            val bytes = engine.exportDocumentBytes(ext)
            val fileName = "StonebridgeCraft_${System.currentTimeMillis()}.$ext"
            if (shareAfter) {
                val cacheFile = File(context.cacheDir, fileName)
                cacheFile.writeBytes(bytes)
                val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", cacheFile)
                val intent = Intent(Intent.ACTION_SEND).apply {
                    type = mime
                    putExtra(Intent.EXTRA_STREAM, uri)
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                withContext(Dispatchers.Main) {
                    context.startActivity(Intent.createChooser(intent, "Eseri Paylaş").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                }
            } else {
                saveBytesToDownloads(context, fileName, mime, bytes)
                _uiState.update { it.copy(statusMessage = "Eser kaydedildi: $fileName") }
            }
        } catch (e: Exception) {
            Log.w(TAG_P5, "exportArtworkQuick failed", e)
            _uiState.update { it.copy(statusMessage = "Dışa aktarma hatası: ${e.message}") }
        }
    }
}

fun savePaintRecipeJson(context: Context, recipe: PaintRecipeItem): Boolean {
    return try {
        val dir = File(context.filesDir, "paint_recipes").apply { mkdirs() }
        val safeName = recipe.name.replace(Regex("[^a-zA-Z0-9_-]"), "_").ifBlank { "recete" }
        val file = File(dir, "${safeName}_${System.currentTimeMillis()}.json")
        val obj = JSONObject().apply {
            put("name", recipe.name)
            put("exposure", recipe.exposure.toDouble())
            put("contrast", recipe.contrast.toDouble())
            put("saturation", recipe.saturation.toDouble())
            put("temperature", recipe.temperature.toDouble())
            put("vignette", recipe.vignette.toDouble())
        }
        file.writeText(obj.toString(2))
        true
    } catch (e: Exception) {
        Log.w(TAG_P5, "savePaintRecipeJson failed", e)
        false
    }
}

fun listPaintRecipes(context: Context): List<PaintRecipeItem> {
    val dir = File(context.filesDir, "paint_recipes")
    if (!dir.isDirectory) return emptyList()
    val files = dir.listFiles { f -> f.extension.equals("json", ignoreCase = true) } ?: return emptyList()
    return files.sortedByDescending { it.lastModified() }.mapNotNull { file ->
        try {
            val obj = JSONObject(file.readText())
            PaintRecipeItem(
                fileName = file.name,
                name = obj.optString("name", file.nameWithoutExtension),
                exposure = obj.optDouble("exposure", 0.0).toFloat(),
                contrast = obj.optDouble("contrast", 0.0).toFloat(),
                saturation = obj.optDouble("saturation", 0.0).toFloat(),
                temperature = obj.optDouble("temperature", 0.0).toFloat(),
                vignette = obj.optDouble("vignette", 0.0).toFloat()
            )
        } catch (e: Exception) {
            Log.w(TAG_P5, "Invalid recipe JSON: ${file.name}", e)
            null
        }
    }
}

private fun saveBytesToDownloads(context: Context, fileName: String, mimeType: String, bytes: ByteArray) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        val values = ContentValues().apply {
            put(MediaStore.Downloads.DISPLAY_NAME, fileName)
            put(MediaStore.Downloads.MIME_TYPE, mimeType)
            put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/StonebridgeCraft")
        }
        val uri = context.contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
            ?: throw IllegalStateException("MediaStore URI oluşturulamadı")
        context.contentResolver.openOutputStream(uri)?.use { it.write(bytes) }
    } else {
        val dir = File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "StonebridgeCraft")
        dir.mkdirs()
        File(dir, fileName).writeBytes(bytes)
    }
}
