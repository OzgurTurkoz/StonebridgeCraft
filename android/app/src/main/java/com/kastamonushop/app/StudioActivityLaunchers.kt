package com.kastamonushop.app

import android.app.Activity
import android.content.Context
import android.content.Intent
import androidx.activity.compose.ManagedActivityResultLauncher
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.ActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.actionsExportAtnToUri
import com.kastamonushop.app.viewmodel.actionsImportAtnFromUri
import com.kastamonushop.app.viewmodel.exportAnimatedGifToUri
import com.kastamonushop.app.viewmodel.exportArtboardsPdfToUri
import com.kastamonushop.app.viewmodel.exportDocumentProToUri
import com.kastamonushop.app.viewmodel.exportDocumentSvgToUri
import com.kastamonushop.app.viewmodel.exportDocumentToUri
import com.kastamonushop.app.viewmodel.exportLayerToUri
import com.kastamonushop.app.viewmodel.exportPatternPatToUri
import com.kastamonushop.app.viewmodel.exportSwatchesToUri
import com.kastamonushop.app.viewmodel.importBrushAbrFromUri
import com.kastamonushop.app.viewmodel.importBrushImageFromUri
import com.kastamonushop.app.viewmodel.importCubeLutFile
import com.kastamonushop.app.viewmodel.importCustomFont
import com.kastamonushop.app.viewmodel.importGradientGrdFromUri
import com.kastamonushop.app.viewmodel.importPatternPatFromUri
import com.kastamonushop.app.viewmodel.importSwatchesFromUri
import com.kastamonushop.app.viewmodel.importXmpPreset
import com.kastamonushop.app.viewmodel.listPatternsAsync
import com.kastamonushop.app.viewmodel.openDocumentFromUri
import com.kastamonushop.app.viewmodel.replaceSmartObjectContentsBytesPro
import com.kastamonushop.app.viewmodel.placeImageUriIntoFramePro
import com.kastamonushop.app.viewmodel.saveTextToUriAsync
import com.kastamonushop.app.viewmodel.updateProxyCameraRawJson
import com.kastamonushop.app.viewmodel.updateProxyColorLookup

@Stable
internal class StudioActivityLaunchers(
    val importFontLauncher: ManagedActivityResultLauncher<Array<String>, android.net.Uri?>,
    val importXmpLauncher: ManagedActivityResultLauncher<Array<String>, android.net.Uri?>,
    val importLutLauncher: ManagedActivityResultLauncher<Array<String>, android.net.Uri?>,
    val importAbrLauncher: ManagedActivityResultLauncher<Array<String>, android.net.Uri?>,
    val panoMultiPickerLauncher: ManagedActivityResultLauncher<String, List<android.net.Uri>>,
    val hdrMultiPickerLauncher: ManagedActivityResultLauncher<String, List<android.net.Uri>>,
    val artboardPdfExportLauncher: ManagedActivityResultLauncher<String, android.net.Uri?>,
    val svgExportLauncher: ManagedActivityResultLauncher<String, android.net.Uri?>,
    val exportSingleLayerLauncher: ManagedActivityResultLauncher<String, android.net.Uri?>,
    val importSwatchesLauncher: ManagedActivityResultLauncher<Array<String>, android.net.Uri?>,
    val exportSwatchesLauncher: ManagedActivityResultLauncher<String, android.net.Uri?>,
    val importGrdLauncher: ManagedActivityResultLauncher<Array<String>, android.net.Uri?>,
    val importPatLauncher: ManagedActivityResultLauncher<Array<String>, android.net.Uri?>,
    val exportPatLauncher: ManagedActivityResultLauncher<String, android.net.Uri?>,
    val importAtnLauncher: ManagedActivityResultLauncher<Array<String>, android.net.Uri?>,
    val launchExportAtn: (String) -> Unit,
    val lutCubeExportLauncher: ManagedActivityResultLauncher<String, android.net.Uri?>,
    val importAbrProLauncher: ManagedActivityResultLauncher<Array<String>, android.net.Uri?>,
    val importBrushImageLauncher: ManagedActivityResultLauncher<Intent, ActivityResult>,
    val frameImagePickerLauncher: ManagedActivityResultLauncher<Intent, ActivityResult>,
    val gifExportLauncher: ManagedActivityResultLauncher<String, android.net.Uri?>,
    val openDocLauncher: ManagedActivityResultLauncher<Array<String>, android.net.Uri?>,
    val imageChooserLauncher: ManagedActivityResultLauncher<Intent, ActivityResult>,
    val exportDocLauncher: ManagedActivityResultLauncher<String, android.net.Uri?>
)

@Composable
internal fun rememberStudioActivityLaunchers(
    context: Context,
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    dismissLivePanelIfActive: () -> Unit
): StudioActivityLaunchers {
    val importFontLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            vm.importCustomFont(context, uri) { newFam ->
                s.textFontFamily = newFam
            }
        }
    }
    val importXmpLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            vm.importXmpPreset(context, uri) { p ->
                s.camExposureVal = p.exposure; s.camContrastVal = p.contrast
                s.camHighlightsVal = p.highlights; s.camShadowsVal = p.shadows
                s.camWhitesVal = p.whites; s.camBlacksVal = p.blacks
                s.camTempVal = p.temperature; s.camTintVal = p.tint
                s.camVibranceVal = p.vibrance; s.camSatVal = p.saturation
                s.camTextureVal = p.texture; s.camClarityVal = p.clarity
                s.camDehazeVal = p.dehaze; s.camSharpenVal = p.sharpenAmount
                s.camNoiseLumVal = p.noiseLuminance; s.camNoiseColVal = p.noiseColor
                s.camGradeShadowHue = p.gradeShadowHue; s.camGradeShadowSat = p.gradeShadowSat
                s.camGradeMidHue = p.gradeMidHue; s.camGradeMidSat = p.gradeMidSat
                s.camGradeHighHue = p.gradeHighHue; s.camGradeHighSat = p.gradeHighSat
                s.camCalRedHue = p.calRedHue; s.camCalRedSat = p.calRedSat
                s.camCalGreenHue = p.calGreenHue; s.camCalGreenSat = p.calGreenSat
                s.camCalBlueHue = p.calBlueHue; s.camCalBlueSat = p.calBlueSat
                s.camVignetteVal = p.vignetteAmount; s.camGrainVal = p.grainAmount
                vm.updateProxyCameraRawJson(buildCameraRawProJson(s))
            }
        }
    }
    val importLutLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            vm.importCubeLutFile(context, uri) { name, text ->
                s.lutFileName = name
                s.lutText = text
                vm.updateProxyColorLookup(name, text, s.lutOpacity)
            }
        }
    }
    val importAbrLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            vm.importBrushAbrFromUri(context, uri) { s.brushPresetsRefreshTick++ }
        }
    }
    val panoMultiPickerLauncher = rememberLauncherForActivityResult(ActivityResultContracts.GetMultipleContents()) { uris ->
        if (uris.isNotEmpty()) {
            s.panoUris = uris
        }
    }
    val hdrMultiPickerLauncher = rememberLauncherForActivityResult(ActivityResultContracts.GetMultipleContents()) { uris ->
        if (uris.isNotEmpty()) {
            s.hdrUris = uris
        }
    }
    val artboardPdfExportLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/pdf")
    ) { uri ->
        if (uri != null) {
            vm.exportArtboardsPdfToUri(context, uri, s.abPdfIncludeBg, s.abPdfIncludeName)
        }
    }
    val svgExportLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("image/svg+xml")
    ) { uri ->
        if (uri != null) {
            vm.exportDocumentSvgToUri(context, uri)
        }
    }
    val exportSingleLayerLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("image/png")
    ) { uri ->
        val lid = s.exportLayerTargetId
        s.exportLayerTargetId = null
        if (uri != null && lid != null) {
            vm.exportLayerToUri(context, uri, lid, "png")
        }
    }
    val importSwatchesLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) {
            vm.importSwatchesFromUri(context, uri) { s.swatchRefreshTick++ }
        }
    }
    val exportSwatchesLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/octet-stream")
    ) { uri ->
        if (uri != null) {
            vm.exportSwatchesToUri(context, uri, "aco", "")
        }
    }
    val importGrdLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) {
            vm.importGradientGrdFromUri(context, uri) {
                s.gradRefreshTick++
            }
        }
    }
    val importPatLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) {
            vm.importPatternPatFromUri(context, uri) {
                vm.listPatternsAsync { items ->
                    s.patList = items
                    if (items.isNotEmpty() && s.patSelectedId.isBlank()) s.patSelectedId = items.first().first
                }
            }
        }
    }
    val exportPatLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/octet-stream")
    ) { uri ->
        if (uri != null) {
            vm.exportPatternPatToUri(context, uri)
        }
    }
    var pendingAtnExportSet by remember { mutableStateOf("") }
    val importAtnLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) {
            vm.actionsImportAtnFromUri(context, uri) {
                s.actionsRefreshTick++
            }
        }
    }
    val exportAtnLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/octet-stream")
    ) { uri ->
        if (uri != null) {
            vm.actionsExportAtnToUri(context, uri, pendingAtnExportSet)
        }
    }
    val lutCubeExportLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/octet-stream")
    ) { uri ->
        val payload = s.pendingLutCubeText
        s.pendingLutCubeText = ""
        if (uri != null && payload.isNotEmpty()) {
            vm.saveTextToUriAsync(
                context = context,
                uri = uri,
                text = payload,
                successMessage = "3D LUT (.cube) kaydedildi",
                errorPrefix = "3D LUT kaydetme hatası"
            )
        }
    }
    val importAbrProLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) {
            vm.importBrushAbrFromUri(context, uri) { s.brushPresetsRefreshTick++ }
        }
    }
    val importBrushImageLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) { res ->
        val uri = if (res.resultCode == Activity.RESULT_OK) res.data?.data else null
        if (uri != null) {
            vm.importBrushImageFromUri(context, uri) { s.brushPresetsRefreshTick++ }
        }
    }
    val frameImagePickerLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) { res ->
        val uri = if (res.resultCode == Activity.RESULT_OK) res.data?.data else null
        if (uri != null) {
            val dw = (state.docInfo?.width?.toInt() ?: 2048).coerceAtLeast(16)
            val dh = (state.docInfo?.height?.toInt() ?: 2048).coerceAtLeast(16)
            val fw = (dw * s.frameNormW).toInt().coerceIn(16, dw)
            val fh = (dh * s.frameNormH).toInt().coerceIn(16, dh)
            val fx = ((dw * s.frameNormCx) - fw * 0.5f).toInt().coerceIn(0, (dw - fw).coerceAtLeast(0))
            val fy = ((dh * s.frameNormCy) - fh * 0.5f).toInt().coerceIn(0, (dh - fh).coerceAtLeast(0))
            vm.placeImageUriIntoFramePro(context, uri, fx, fy, fw, fh, s.frameShape) {
                s.activePanel = BottomPanel.DOCK
                s.activeWorkspaceV2 = null
            }
        }
    }
    val gifExportLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("image/gif")
    ) { uri ->
        if (uri != null) {
            vm.exportAnimatedGifToUri(
                context = context,
                uri = uri,
                fps = s.tlFps,
                maxDim = s.tlExportMaxDim,
                loopForever = s.tlLoop,
                useLayersAsFrames = s.tlUseLayersAsFrames
            )
        }
    }
    val openDocLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) {
            dismissLivePanelIfActive()
            vm.openDocumentFromUri(context.contentResolver, uri, asLayer = s.openAsLayer)
        }
    }
    val imageChooserLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.StartActivityForResult()
    ) { res ->
        val uri = if (res.resultCode == Activity.RESULT_OK) res.data?.data else null
        if (uri != null) {
            if (s.replaceSmartObjectPending) {
                s.replaceSmartObjectPending = false
                runCatching {
                    val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                        ?: error("Görsel okunamadı")
                    val mime = context.contentResolver.getType(uri)?.lowercase().orEmpty()
                    val ext = when {
                        mime.contains("jpeg") || mime.contains("jpg") -> "jpg"
                        mime.contains("webp") -> "webp"
                        mime.contains("psd") -> "psd"
                        else -> "png"
                    }
                    vm.replaceSmartObjectContentsBytesPro(bytes, ext)
                }.onFailure { err ->
                    android.util.Log.w("StudioActivityLaunchers", "replaceSmartObject read failed", err)
                    vm.showStatus("Akıllı Nesne görseli okunamadı", 2600L)
                }
            } else if (s.activePanel == BottomPanel.VANISHING_POINT_EDIT) {
                vm.endProxyPreview()
                vm.openDocumentFromUri(context.contentResolver, uri, asLayer = true)
                s.openAsLayer = false
            } else {
                dismissLivePanelIfActive()
                vm.openDocumentFromUri(context.contentResolver, uri, asLayer = s.openAsLayer)
                s.openAsLayer = false
            }
        }
    }
    val exportDocLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.CreateDocument("*/*")
    ) { uri ->
        if (uri != null) {
            if (s.pendingExportFromPro) {
                s.pendingExportFromPro = false
                vm.exportDocumentProToUri(context, uri, s.exportProFormat, s.exportProQuality, s.exportProScalePct)
            } else {
                vm.exportDocumentToUri(context, uri, s.pendingExportFormat)
            }
        }
    }

    return remember(
        importFontLauncher, importXmpLauncher, importLutLauncher, importAbrLauncher,
        panoMultiPickerLauncher, hdrMultiPickerLauncher, artboardPdfExportLauncher, svgExportLauncher,
        exportSingleLayerLauncher, importSwatchesLauncher, exportSwatchesLauncher, importGrdLauncher,
        importPatLauncher, exportPatLauncher, importAtnLauncher, exportAtnLauncher,
        lutCubeExportLauncher, importAbrProLauncher, importBrushImageLauncher, frameImagePickerLauncher,
        gifExportLauncher, openDocLauncher, imageChooserLauncher, exportDocLauncher
    ) {
        StudioActivityLaunchers(
            importFontLauncher = importFontLauncher,
            importXmpLauncher = importXmpLauncher,
            importLutLauncher = importLutLauncher,
            importAbrLauncher = importAbrLauncher,
            panoMultiPickerLauncher = panoMultiPickerLauncher,
            hdrMultiPickerLauncher = hdrMultiPickerLauncher,
            artboardPdfExportLauncher = artboardPdfExportLauncher,
            svgExportLauncher = svgExportLauncher,
            exportSingleLayerLauncher = exportSingleLayerLauncher,
            importSwatchesLauncher = importSwatchesLauncher,
            exportSwatchesLauncher = exportSwatchesLauncher,
            importGrdLauncher = importGrdLauncher,
            importPatLauncher = importPatLauncher,
            exportPatLauncher = exportPatLauncher,
            importAtnLauncher = importAtnLauncher,
            launchExportAtn = { setName ->
                pendingAtnExportSet = setName
                exportAtnLauncher.launch("StonebridgeCraft_eylemler.atn")
            },
            lutCubeExportLauncher = lutCubeExportLauncher,
            importAbrProLauncher = importAbrProLauncher,
            importBrushImageLauncher = importBrushImageLauncher,
            frameImagePickerLauncher = frameImagePickerLauncher,
            gifExportLauncher = gifExportLauncher,
            openDocLauncher = openDocLauncher,
            imageChooserLauncher = imageChooserLauncher,
            exportDocLauncher = exportDocLauncher
        )
    }
}
