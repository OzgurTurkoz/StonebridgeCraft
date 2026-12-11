package com.kastamonushop.app

import android.app.Activity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.viewmodel.compose.viewModel
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import com.kastamonushop.app.ui.canvas.VulkanCanvasView
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.actionsExportAtnToUri
import com.kastamonushop.app.viewmodel.actionsImportAtnFromUri
import com.kastamonushop.app.viewmodel.applyAdjustmentBrush
import com.kastamonushop.app.viewmodel.applyArtHistoryBrush
import com.kastamonushop.app.viewmodel.applyBackgroundEraser
import com.kastamonushop.app.viewmodel.applyHealingBrush
import com.kastamonushop.app.viewmodel.applyHistoryBrush
import com.kastamonushop.app.viewmodel.applyLassoSelection
import com.kastamonushop.app.viewmodel.applyMagicEraser
import com.kastamonushop.app.viewmodel.applyPaintBucket
import com.kastamonushop.app.viewmodel.applyPaintEraserStroke
import com.kastamonushop.app.viewmodel.applyPatchTool
import com.kastamonushop.app.viewmodel.applyPatternStampStroke
import com.kastamonushop.app.viewmodel.applyPencilStroke
import com.kastamonushop.app.viewmodel.applyRedEye
import com.kastamonushop.app.viewmodel.applyRemoveTool
import com.kastamonushop.app.viewmodel.applyRetouchStroke
import com.kastamonushop.app.viewmodel.applySelectionStroke
import com.kastamonushop.app.viewmodel.applyTransformPro
import com.kastamonushop.app.viewmodel.autoSaveDraft
import com.kastamonushop.app.viewmodel.beginLiveStroke
import com.kastamonushop.app.viewmodel.cancelLiquify
import com.kastamonushop.app.viewmodel.cancelLiveStroke
import com.kastamonushop.app.viewmodel.clearActiveLayerPreview
import com.kastamonushop.app.viewmodel.clearHistogram
import com.kastamonushop.app.viewmodel.colorSamplersAddPro
import com.kastamonushop.app.viewmodel.colorSamplersListAsync
import com.kastamonushop.app.viewmodel.colorSamplersMovePro
import com.kastamonushop.app.viewmodel.commitRulerStroke
import com.kastamonushop.app.viewmodel.deleteActiveLayer
import com.kastamonushop.app.viewmodel.dismissCompareOriginal
import com.kastamonushop.app.viewmodel.duplicateActiveLayer
import com.kastamonushop.app.viewmodel.ensureStudioFontsLoaded
import com.kastamonushop.app.viewmodel.exportAnimatedGifToUri
import com.kastamonushop.app.viewmodel.exportArtboardsPdfToUri
import com.kastamonushop.app.viewmodel.exportDocumentProToUri
import com.kastamonushop.app.viewmodel.exportDocumentSvgToUri
import com.kastamonushop.app.viewmodel.exportDocumentToUri
import com.kastamonushop.app.viewmodel.exportLayerToUri
import com.kastamonushop.app.viewmodel.exportPatternPatToUri
import com.kastamonushop.app.viewmodel.exportSwatchesToUri
import com.kastamonushop.app.viewmodel.fetchPuppetMeshSegments
import com.kastamonushop.app.viewmodel.finishLiveStroke
import com.kastamonushop.app.viewmodel.hideLoupe
import com.kastamonushop.app.viewmodel.hitTestAndSelectLayer
import com.kastamonushop.app.viewmodel.importBrushAbrFromUri
import com.kastamonushop.app.viewmodel.importBrushImageFromUri
import com.kastamonushop.app.viewmodel.importCubeLutFile
import com.kastamonushop.app.viewmodel.importCustomFont
import com.kastamonushop.app.viewmodel.importGradientGrdFromUri
import com.kastamonushop.app.viewmodel.importPatternPatFromUri
import com.kastamonushop.app.viewmodel.importSwatchesFromUri
import com.kastamonushop.app.viewmodel.importXmpPreset
import com.kastamonushop.app.viewmodel.loadActiveLayerPreview
import com.kastamonushop.app.viewmodel.moveLayerUp
import com.kastamonushop.app.viewmodel.openDocumentFromUri
import com.kastamonushop.app.viewmodel.placeImageUriIntoFramePro
import com.kastamonushop.app.viewmodel.pushLiveStroke
import com.kastamonushop.app.viewmodel.redo
import com.kastamonushop.app.viewmodel.refreshAllLayerBounds
import com.kastamonushop.app.viewmodel.refreshHistoryPanel
import com.kastamonushop.app.viewmodel.replayLastProxyPreview
import com.kastamonushop.app.viewmodel.resetProxyPreview
import com.kastamonushop.app.viewmodel.sampleColorAt
import com.kastamonushop.app.viewmodel.selectMagicWand
import com.kastamonushop.app.viewmodel.selectObjectAt
import com.kastamonushop.app.viewmodel.selectObjectRect
import com.kastamonushop.app.viewmodel.selectRect
import com.kastamonushop.app.viewmodel.setCloneSource
import com.kastamonushop.app.viewmodel.setMaskViewMode
import com.kastamonushop.app.viewmodel.toggleLayerLocked
import com.kastamonushop.app.viewmodel.transformActiveLayer
import com.kastamonushop.app.viewmodel.transformActiveLayerXY
import com.kastamonushop.app.viewmodel.undo
import com.kastamonushop.app.viewmodel.updateLoupe
import com.kastamonushop.app.viewmodel.updateProxyAdjustment
import com.kastamonushop.app.viewmodel.updateProxyBlur
import com.kastamonushop.app.viewmodel.updateProxyCameraRawJson
import com.kastamonushop.app.viewmodel.updateProxyColorLookup
import com.kastamonushop.app.viewmodel.updateProxyHslMixer
import com.kastamonushop.app.viewmodel.updateProxyPhotoMirror
import com.kastamonushop.app.viewmodel.updateProxyPuppetWarp
import com.kastamonushop.app.viewmodel.updateProxySharpen
import com.kastamonushop.app.viewmodel.updateProxyTextProPreview
import com.kastamonushop.app.viewmodel.inspectActiveTextLayer
import com.kastamonushop.app.viewmodel.listPatternsAsync
import kotlin.math.abs
import kotlin.math.min
import kotlin.math.roundToInt
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue

@Composable
fun StonebridgeStudioScreen(
    vm: EditorViewModel = viewModel(),
    onGoHome: () -> Unit = {}
) {
    val state by vm.uiState.collectAsState()
    val hasMultiTabs = state.openDocuments.size > 1
    val topHudOffset = if (hasMultiTabs) 122.dp else 70.dp
    val topDrawerOffset = if (hasMultiTabs) 124.dp else 74.dp
    val layerThumbs by vm.layerThumbnails.collectAsState()
    val loupeBitmap by vm.loupeBitmap.collectAsState()
    val cinemaThumbs by vm.cinemaThumbs.collectAsState()
    val galleryThumbs by vm.galleryThumbs.collectAsState()
    val lightDistortThumbs by vm.lightDistortThumbs.collectAsState()
    val s = remember { StudioSessionState() }
    val activeLayerPrev by vm.activeLayerPreview.collectAsState()
    val context = LocalContext.current
    val density = LocalDensity.current

    val currentHandPanState by rememberUpdatedState(s.singleFingerPanMode)



    fun pushCurveGpu(y0: Float, y1: Float, y2: Float, y3: Float, y4: Float) {
        val by = (y0 * 255f).roundToInt().coerceIn(0, 255)
        val sy = (y1 * 255f).roundToInt().coerceIn(0, 255)
        val my = (y2 * 255f).roundToInt().coerceIn(0, 255)
        val hy = (y3 * 255f).roundToInt().coerceIn(0, 255)
        val wy = (y4 * 255f).roundToInt().coerceIn(0, 255)
        vm.updateProxyAdjustment("curves", """{"points":[[0,$by],[64,$sy],[128,$my],[192,$hy],[255,$wy]]}""")
    }

    // 4 normalized corners (TL, TR, BR, BL) in document space (0..1) for 60 FPS Perspective Crop

    // Independent active layer Move / Scale / Rotate state

    // Temel + İnce Ayar & Live Brush Size Preview state

    // Layer Effects (fx) state (Temel + İnce Ayar)

    LaunchedEffect(s.brushSizePreviewTick) {
        if (s.brushSizePreviewTick > 0) {
            s.showBrushSizeCircle = true
            kotlinx.coroutines.delay(550L)
            s.showBrushSizeCircle = false
        }
    }

    // Live draggable Text layer editor state
    val dockScrollState = rememberScrollState()
    val drawScrollState = rememberScrollState()
    val selectScrollState = rememberScrollState()
    val adjustScrollState = rememberScrollState()
    val cropScrollState = rememberScrollState()
    val effectScrollState = rememberScrollState()
    // v0.9.5 Camera Light (PhotoCraft native filter.cameraRaw) state

    // v0.9.5 Live Gradient Fill (gradient.fill.create) state

    // v0.9.5 Native Vector Shape (shape.create) state
    // v0.9.8 60 FPS Liquify (photocraft_algo::liquify) state
    // v0.9.9 Cinematic Looks + Vignette/Grain & Motion/Radial Blur state
    // v1.1.0 HSL 8-Channel Mixer, Paint Bucket & Posterize/Threshold state
    // v1.2.0 Filter Gallery (Artistic & Pixelate) state — starts cleanly on 'none' (Orijinal)
    val studioFonts by vm.studioFonts.collectAsState()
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


    // 60 FPS GPU Mirror Effect state (zero CPU lag!)

    // 60 FPS GPU Rotate/Flip preview state inside Kırp & Çevir

    // Crop overlay state

    // HSV color picker state synced with state.colorHex
    val initHsv = remember(state.colorHex) { hexToHsv(state.colorHex) }
    var pickerH by remember(state.colorHex) { mutableFloatStateOf(initHsv[0]) }
    var pickerS by remember(state.colorHex) { mutableFloatStateOf(initHsv[1]) }
    var pickerV by remember(state.colorHex) { mutableFloatStateOf(initHsv[2]) }

    fun pushMirrorProxyPreview(mode: MirrorModeOption, ratio: Float) {
        vm.updateProxyPhotoMirror(mode.id, ratio)
    }

    fun bottomInsetPxForPanel(panel: BottomPanel): Float {
        val fallbackDp = when (panel) {
            BottomPanel.DOCK -> 112f
            BottomPanel.CURVES_LIVE -> 150f
            BottomPanel.DRAW_MENU -> 280f
            BottomPanel.CAMERA_LIGHT_LIVE, BottomPanel.LENS_CORRECTION_EDIT -> 300f
            BottomPanel.LIGHT_LIVE, BottomPanel.COLOR_LIVE, BottomPanel.LEVELS_LIVE, BottomPanel.COLOR_BAL_LIVE -> 250f
            BottomPanel.BLUR_EDIT, BottomPanel.SHARPEN_EDIT, BottomPanel.MIRROR_EDIT, BottomPanel.LAYER_TRANSFORM, BottomPanel.LAYER_FX_EDIT -> 250f
            BottomPanel.PERSPECTIVE_CROP_EDIT, BottomPanel.CROP_RATIO_EDIT, BottomPanel.TEXT_EDIT -> 220f
            else -> 190f
        }
        val fallbackPx = with(density) { fallbackDp.dp.toPx() }
        val extraPadPx = with(density) { 42.dp.toPx() }
        return if (s.measuredBottomBarPx > 10f) {
            s.measuredBottomBarPx + extraPadPx
        } else {
            fallbackPx
        }
    }

    fun fitToSafeArea(turns: Int = s.pendingQuarterTurns, panel: BottomPanel = s.activePanel) {
        val topPx = with(density) { 96.dp.toPx() }
        val botPx = bottomInsetPxForPanel(panel)
        s.canvasViewRef?.fitToDocument(turns, topPx, botPx)
        s.cameraTick++
    }

    fun clearGpuPreview() {
        s.pendingQuarterTurns = 0
        s.pendingFlipH = false
        s.pendingFlipV = false
        NativeSurfaceBridge.nativeSetFlipPreview(false, false)
        s.curveOverlayExpanded = false
        vm.endProxyPreview()
        fitToSafeArea(0, BottomPanel.DOCK)
    }

    fun clearAdjustGpuPreviewOnly() {
        s.curveOverlayExpanded = false
        s.curveEyedropperMode = 0
        s.hslTatActive = false
        vm.clearHistogram()
        vm.endProxyPreview()
    }

    fun pushGpuTransformPreview(turns: Int, flipH: Boolean, flipV: Boolean) {
        NativeSurfaceBridge.nativeSetFlipPreview(flipH, flipV)
        s.canvasViewRef?.fitToDocument(turns)
    }

    fun dismissLivePanelIfActive() {
        when (s.activePanel) {
            BottomPanel.LIGHT_LIVE, BottomPanel.COLOR_LIVE, BottomPanel.LEVELS_LIVE, BottomPanel.COLOR_BAL_LIVE, BottomPanel.CURVES_LIVE,
            BottomPanel.BW_PRO_EDIT, BottomPanel.PHOTO_FILTER_EDIT, BottomPanel.SELECTIVE_COLOR_EDIT, BottomPanel.CHANNEL_MIXER_EDIT, BottomPanel.GRADIENT_MAP_EDIT,
            BottomPanel.CAMERA_LIGHT_LIVE, BottomPanel.HSL_MIXER_LIVE, BottomPanel.POSTER_THRESH_LIVE,
            BottomPanel.CINEMA_LOOK_EDIT, BottomPanel.MOTION_BLUR_EDIT, BottomPanel.RADIAL_BLUR_EDIT,
            BottomPanel.FILTER_GALLERY_EDIT, BottomPanel.LIGHT_DISTORT_EDIT, BottomPanel.PUPPET_WARP_EDIT, BottomPanel.GRADIENT_EDIT, BottomPanel.SHAPE_EDIT -> {
                if (s.activePanel == BottomPanel.SHAPE_EDIT) s.shapeRotDeg = 0f
                clearAdjustGpuPreviewOnly()
                s.activePanel = BottomPanel.DOCK
            }
            BottomPanel.BLUR_EDIT, BottomPanel.SHARPEN_EDIT -> {
                clearAdjustGpuPreviewOnly()
                s.activePanel = BottomPanel.DOCK
            }
            BottomPanel.MIRROR_EDIT -> {
                clearGpuPreview()
                s.activePanel = BottomPanel.DOCK
            }
            BottomPanel.LAYER_TRANSFORM -> {
                vm.clearActiveLayerPreview()
                vm.endProxyPreview()
                s.activePanel = BottomPanel.DOCK
            }
            BottomPanel.CROP_MENU -> {
                if (s.pendingQuarterTurns != 0 || s.pendingFlipH || s.pendingFlipV) {
                    clearGpuPreview()
                }
                s.activePanel = BottomPanel.DOCK
            }
            BottomPanel.DOCK -> Unit
            else -> {
                vm.endProxyPreview()
                s.activePanel = BottomPanel.DOCK
            }
        }
    }

    LaunchedEffect(s.activeWorkspaceV2) {
        if (s.activeWorkspaceV2 != null) s.showToolPopover = false
    }
    LaunchedEffect(s.showToolPopover) {
        if (s.showToolPopover) s.activeWorkspaceV2 = null
    }
    var panelOpenProxyTick by remember { mutableLongStateOf(0L) }
    var panelListeningForProxy by remember { mutableStateOf(false) }
    LaunchedEffect(s.activePanel) {
        if (s.activePanel == BottomPanel.DOCK) {
            s.returnPanelAfterSubPanel = null
            s.returnToolAfterSubPanel = null
        }
        s.singleFingerPanMode = false
        s.panelHasUnsavedEdits = false
        panelListeningForProxy = false
        androidx.compose.runtime.withFrameNanos { }
        androidx.compose.runtime.withFrameNanos { }
        panelOpenProxyTick = state.proxyEditTick
        panelListeningForProxy = s.activePanel != BottomPanel.DOCK
    }
    LaunchedEffect(state.effectTargetChangeTick) {
        if (state.effectTargetChangeTick <= 0) return@LaunchedEffect
        when (s.activePanel) {
            BottomPanel.CURVES_LIVE -> if (!s.isCurvesIdentity()) vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
            BottomPanel.LEVELS_LIVE -> vm.updateProxyAdjustment("levels", s.buildLevelsProJson())
            BottomPanel.LIGHT_LIVE -> if (abs(s.brightnessVal) > 0.5f || abs(s.contrastVal) > 0.5f) {
                vm.updateProxyAdjustment(
                    "brightnessContrast",
                    """{"brightness":${s.brightnessVal.roundToInt()},"contrast":${s.contrastVal.roundToInt()}}"""
                )
            }
            BottomPanel.COLOR_LIVE -> if (abs(s.hueVal) > 0.5f || abs(s.saturationVal) > 0.5f) {
                vm.updateProxyAdjustment(
                    "hueSaturation",
                    """{"hue":${s.hueVal.roundToInt()},"saturation":${s.saturationVal.roundToInt()},"lightness":0}"""
                )
            }
            BottomPanel.CAMERA_LIGHT_LIVE -> vm.updateProxyCameraRawJson(buildCameraRawProJson(s))
            BottomPanel.HSL_MIXER_LIVE -> vm.updateProxyHslMixer(s.hslHue, s.hslSat, s.hslLum)
            BottomPanel.BLUR_EDIT -> if (s.blurRadiusVal > 0.5f) vm.updateProxyBlur(s.blurRadiusVal)
            BottomPanel.SHARPEN_EDIT -> if (s.sharpenAmountVal > 0.5f) vm.updateProxySharpen(s.sharpenAmountVal)
            BottomPanel.MIRROR_EDIT -> vm.updateProxyPhotoMirror(s.selectedMirrorMode.id, s.mirrorAxisRatio)
            BottomPanel.PUPPET_WARP_EDIT -> {
                if (s.puppetPins.isNotEmpty()) {
                    vm.updateProxyPuppetWarp(s.puppetPins, s.puppetMode, s.puppetDensity, s.puppetExpansion)
                }
                if (s.puppetShowMesh) {
                    vm.fetchPuppetMeshSegments(s.puppetPins, s.puppetMode, s.puppetDensity, s.puppetExpansion) {
                        s.puppetMeshSegments = it
                    }
                }
            }
            BottomPanel.COLOR_BAL_LIVE,
            BottomPanel.LUT_IMPORT_EDIT,
            BottomPanel.BW_PRO_EDIT,
            BottomPanel.SELECTIVE_COLOR_EDIT,
            BottomPanel.CHANNEL_MIXER_EDIT,
            BottomPanel.GRADIENT_MAP_EDIT,
            BottomPanel.PHOTO_FILTER_EDIT,
            BottomPanel.TILT_IRIS_PRO_EDIT -> vm.replayLastProxyPreview()
            else -> Unit
        }
    }
    LaunchedEffect(state.proxyEditTick) {
        if (panelListeningForProxy &&
            s.activePanel != BottomPanel.DOCK &&
            state.proxyEditTick > panelOpenProxyTick
        ) {
            s.panelHasUnsavedEdits = true
        }
    }

    fun performCloseActivePanel() {
        val closingPanel = s.activePanel
        val backPanel = s.returnPanelAfterSubPanel
        val backTool = s.returnToolAfterSubPanel
        s.singleFingerPanMode = false
        s.panelHasUnsavedEdits = false
        when (closingPanel) {
            BottomPanel.LEVELS_LIVE, BottomPanel.CURVES_LIVE -> {
                s.curveOverlayExpanded = false; s.curveEyedropperMode = 0; vm.clearHistogram()
                clearAdjustGpuPreviewOnly(); vm.endProxyPreview()
                s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.LIGHT_LIVE, BottomPanel.COLOR_LIVE, BottomPanel.COLOR_BAL_LIVE,
            BottomPanel.BW_PRO_EDIT, BottomPanel.PHOTO_FILTER_EDIT, BottomPanel.SELECTIVE_COLOR_EDIT, BottomPanel.CHANNEL_MIXER_EDIT, BottomPanel.GRADIENT_MAP_EDIT -> {
                s.curveOverlayExpanded = false; clearAdjustGpuPreviewOnly(); vm.endProxyPreview()
                s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.BLUR_EDIT, BottomPanel.SHARPEN_EDIT -> {
                s.curveOverlayExpanded = false; clearAdjustGpuPreviewOnly(); vm.endProxyPreview()
                s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.MIRROR_EDIT -> {
                clearGpuPreview()
                s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.CROP_MENU -> {
                if (s.pendingQuarterTurns != 0 || s.pendingFlipH || s.pendingFlipV) clearGpuPreview()
                s.activePanel = BottomPanel.DOCK
            }
            BottomPanel.CROP_RATIO_EDIT -> {
                s.cropAngleDeg = 0f; vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.PERSPECTIVE_CROP_EDIT -> { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 }
            BottomPanel.PUPPET_WARP_EDIT -> {
                s.puppetPins = emptyList(); s.puppetSelectedIdx = -1; s.puppetShowMesh = false; s.puppetMeshSegments = emptyList()
                vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.IMAGE_RESIZE_EDIT -> { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 }
            BottomPanel.LAYER_TRANSFORM -> { vm.clearActiveLayerPreview(); vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 }
            BottomPanel.TEXT_EDIT -> {
                s.resetTextProDefaults(state.docInfo?.width?.toFloat() ?: 1080f)
                vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.LAYER_FX_EDIT, BottomPanel.BLEND_IF_EDIT, BottomPanel.GRADIENT_EDIT, BottomPanel.SHAPE_EDIT -> {
                if (s.activePanel == BottomPanel.SHAPE_EDIT) s.shapeRotDeg = 0f
                vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.CAMERA_LIGHT_LIVE, BottomPanel.LENS_CORRECTION_EDIT, BottomPanel.LUT_IMPORT_EDIT, BottomPanel.SHADOWS_HIGHLIGHTS_EDIT, BottomPanel.REPLACE_COLOR_EDIT, BottomPanel.MATCH_COLOR_EDIT -> {
                s.curveOverlayExpanded = false; clearAdjustGpuPreviewOnly(); vm.endProxyPreview()
                s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.LIQUIFY_EDIT -> {
                vm.cancelLiquify(); s.liquifyCursorScreen = null; s.liquifyLassoPoints = emptyList(); s.liquifyReconstructPct = 0f
                s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.AUTO_ENHANCE_MENU -> { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 }
            BottomPanel.CONTENT_AWARE_FILL_EDIT -> {
                s.cafBrushActive = false; s.cafStrokes = emptyList(); s.cafActiveScreenStroke = emptyList()
                vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.CONTENT_AWARE_SCALE_EDIT -> {
                s.casBrushActive = false; s.casProtectStrokes = emptyList(); s.casActiveScreenStroke = emptyList()
                vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.FILTER_GALLERY_EDIT -> {
                s.galleryKind = "none"; vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.LIGHT_DISTORT_EDIT -> {
                s.ldKind = "none"; vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.CINEMA_LOOK_EDIT, BottomPanel.MOTION_BLUR_EDIT, BottomPanel.RADIAL_BLUR_EDIT,
            BottomPanel.HSL_MIXER_LIVE, BottomPanel.POSTER_THRESH_LIVE, BottomPanel.CONTENT_AWARE_MOVE_EDIT -> {
                s.hslTatActive = false; vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.SELECT_COLOR_RANGE_EDIT, BottomPanel.SELECT_SKY_EDIT, BottomPanel.SELECT_FOCUS_AREA_EDIT,
            BottomPanel.SELECT_MODIFY_EDIT, BottomPanel.REFINE_EDGE_EDIT, BottomPanel.TRANSFORM_SELECTION_EDIT,
            BottomPanel.REMOVE_BG_PRO_EDIT, BottomPanel.VECTOR_MASK_PRO_EDIT, BottomPanel.COLOR_TO_ALPHA_PRO_EDIT -> {
                vm.endProxyPreview(); vm.setTool(ActiveTool.NONE); s.activePanel = BottomPanel.SELECT_MENU; s.activeWorkspaceV2 = null
            }
            BottomPanel.ART_GALLERY_PRO_EDIT -> {
                s.artGalleryStack = emptyList(); s.artGallerySelectedStackIndex = -1; s.artGalleryParamValues = emptyMap(); s.artGalleryCmd = "none"; vm.endProxyPreview()
                s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            BottomPanel.SELECT_MENU -> {
                if (state.maskViewMode != "off") vm.setMaskViewMode("off")
                vm.endProxyPreview(); vm.setTool(ActiveTool.NONE); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = null
            }
            BottomPanel.DRAW_MENU, BottomPanel.RETOUCH_MENU, BottomPanel.LAYER_MASK_EDIT -> {
                s.returnPanelAfterSubPanel = null
                s.returnToolAfterSubPanel = null
                if (state.maskViewMode != "off") vm.setMaskViewMode("off")
                vm.endProxyPreview(); vm.setTool(ActiveTool.NONE); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
            else -> {
                s.tlPlaying = false; vm.endProxyPreview(); vm.setTool(ActiveTool.NONE); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
            }
        }
        if (backPanel != null && backPanel != closingPanel && closingPanel != BottomPanel.DRAW_MENU && closingPanel != BottomPanel.RETOUCH_MENU) {
            s.returnPanelAfterSubPanel = null
            s.returnToolAfterSubPanel = null
            vm.endProxyPreview()
            s.activePanel = backPanel
            s.activeWorkspaceV2 = null
            if (backTool != null && backTool != ActiveTool.NONE) {
                vm.setTool(backTool)
            }
        }
    }

    fun requestCloseActivePanel() {
        val p = s.activePanel
        val hasEdits = when (p) {
            BottomPanel.LIQUIFY_EDIT -> state.liquifyCanUndo || s.liquifyLassoPoints.isNotEmpty()
            BottomPanel.PUPPET_WARP_EDIT -> s.puppetUndoStack.isNotEmpty() || s.puppetPins.isNotEmpty()
            BottomPanel.CURVES_LIVE -> !s.isCurvesIdentity() || s.panelHasUnsavedEdits
            BottomPanel.CROP_MENU -> s.pendingQuarterTurns != 0 || s.pendingFlipH || s.pendingFlipV || s.panelHasUnsavedEdits
            BottomPanel.CROP_RATIO_EDIT -> s.cropNormL > 0.005f || s.cropNormT > 0.005f || s.cropNormR < 0.995f || s.cropNormB < 0.995f || kotlin.math.abs(s.cropAngleDeg) > 0.1f || s.panelHasUnsavedEdits
            BottomPanel.PERSPECTIVE_CROP_EDIT -> s.pTl != Offset(0.12f, 0.12f) || s.pTr != Offset(0.88f, 0.12f) || s.pBr != Offset(0.88f, 0.88f) || s.pBl != Offset(0.12f, 0.88f) || s.panelHasUnsavedEdits
            BottomPanel.MIRROR_EDIT -> s.panelHasUnsavedEdits
            BottomPanel.TEXT_EDIT -> s.computeTextStateFingerprint() != s.textSavedFingerprint
            BottomPanel.LAYER_TRANSFORM -> kotlin.math.abs(s.layerDx) > 0.5f || kotlin.math.abs(s.layerDy) > 0.5f || kotlin.math.abs(s.layerScaleXPct - 100f) > 0.5f || kotlin.math.abs(s.layerScaleYPct - 100f) > 0.5f || kotlin.math.abs(s.layerRotDeg) > 0.2f || kotlin.math.abs(s.layerSkewX) > 0.2f || kotlin.math.abs(s.layerSkewY) > 0.2f || kotlin.math.abs(s.layerPerspX) > 0.2f || kotlin.math.abs(s.layerPerspY) > 0.2f || s.layerFlipH || s.layerFlipV || s.panelHasUnsavedEdits
            BottomPanel.SHAPE_EDIT -> s.shapeX0Norm != 0.25f || s.shapeY0Norm != 0.25f || s.shapeX1Norm != 0.75f || s.shapeY1Norm != 0.75f || kotlin.math.abs(s.shapeRotDeg) > 0.2f || s.shapeStrokeWidth != 6f || s.shapeCornerRadius != 0f || s.panelHasUnsavedEdits
            BottomPanel.GRADIENT_EDIT -> s.gradStartHex != "#4F9CFF" || s.gradEndHex != "#FF4D4F" || s.panelHasUnsavedEdits
            BottomPanel.MESH_WARP_PRO_EDIT -> s.panelHasUnsavedEdits || (s.meshWarpRect.size == 4 && s.meshWarpPoints.isNotEmpty() && run {
                val x0 = s.meshWarpRect[0]; val y0 = s.meshWarpRect[1]; val x1 = s.meshWarpRect[2]; val y1 = s.meshWarpRect[3]
                val c = s.meshWarpCols.coerceAtLeast(1); val r = s.meshWarpRows.coerceAtLeast(1)
                s.meshWarpPoints.indices.any { idx ->
                    val rr = idx / (c + 1); val cc = idx % (c + 1)
                    val ex = x0 + (x1 - x0) * cc / c; val ey = y0 + (y1 - y0) * rr / r
                    kotlin.math.abs(s.meshWarpPoints[idx].first - ex) > 1f || kotlin.math.abs(s.meshWarpPoints[idx].second - ey) > 1f
                }
            })
            BottomPanel.FREE_DISTORT_PRO_EDIT -> s.panelHasUnsavedEdits || (s.freeDistortRect.size == 4 && s.freeDistortQuad.size == 4 && run {
                val x0 = s.freeDistortRect[0]; val y0 = s.freeDistortRect[1]; val x1 = s.freeDistortRect[2]; val y1 = s.freeDistortRect[3]
                val exp = listOf(x0 to y0, x1 to y0, x1 to y1, x0 to y1)
                (0..3).any { i -> kotlin.math.abs(s.freeDistortQuad[i].first - exp[i].first) > 1f || kotlin.math.abs(s.freeDistortQuad[i].second - exp[i].second) > 1f }
            })
            BottomPanel.CONTENT_AWARE_FILL_EDIT -> s.cafStrokes.isNotEmpty() || s.panelHasUnsavedEdits
            BottomPanel.CONTENT_AWARE_SCALE_EDIT -> s.casProtectStrokes.isNotEmpty() || s.panelHasUnsavedEdits
            BottomPanel.ART_GALLERY_PRO_EDIT -> s.artGalleryStack.isNotEmpty() || s.panelHasUnsavedEdits
            BottomPanel.FILTER_GALLERY_EDIT -> s.galleryKind != "none" || s.panelHasUnsavedEdits
            BottomPanel.LIGHT_DISTORT_EDIT -> s.ldKind != "none" || s.panelHasUnsavedEdits
            BottomPanel.SELECT_MENU, BottomPanel.DRAW_MENU, BottomPanel.RETOUCH_MENU, BottomPanel.LAYER_MASK_EDIT, BottomPanel.AUTO_ENHANCE_MENU -> false
            else -> s.panelHasUnsavedEdits
        }
        if (hasEdits) {
            s.pendingExitPanelConfirm = p
        } else {
            performCloseActivePanel()
        }
    }
    SideEffect { s.requestCloseActivePanelAction = { requestCloseActivePanel() } }

    BackHandler(enabled = true) {
        if (s.showExportLutDialog) { s.showExportLutDialog = false } else if (s.showExportProDialog) {
            s.showExportProDialog = false
        } else if (s.showHistoryDrawer) {
            s.showHistoryDrawer = false
        } else if (s.showSearchPaletteV2) {
            s.showSearchPaletteV2 = false
        } else if (s.activeWorkspaceV2 != null) {
            s.activeWorkspaceV2 = null
        } else if (s.showLayers) {
            s.showLayers = false
        } else if (s.activePanel != BottomPanel.DOCK) {
            requestCloseActivePanel()
        } else {
            s.showExitSaveDialog = true
        }
    }


    LaunchedEffect(
        s.activePanel, s.textEditLayerId, s.textDraft, s.textNormX, s.textNormY, s.textSizePx,
        s.textColorHex, s.textAlign, s.textFontFamily, s.textBold, s.textItalic,
        s.textUnderline, s.textStrike, s.textCaps, s.textHScale, s.textVScale,
        s.textTracking, s.textLineHeight, s.textVertical,
        s.textWarpStyle, s.textWarpBend, s.textWarpHDist, s.textWarpVDist,
        s.textRotationDeg, s.textOpacity, s.textBlendMode,
        s.textStrokeWidth, s.textStrokeColor,
        s.textShadowEnabled, s.textShadowDist, s.textShadowBlur, s.textShadowAngle, s.textShadowColor,
        s.textGlowSize, s.textGlowColor,
        s.textGradientEnabled, s.textGradientEndColor, s.textGradientAngle,
        s.textBgEnabled, s.textBgColor, s.textBgOpacity, s.textBgRadius, s.textBgPadding,
        s.textBaselineShift, s.textBoxWidthNorm,
        s.textStyleRuns, s.textFirstLineIndent, s.textStartIndent, s.textEndIndent,
        s.textSpaceBefore, s.textSpaceAfter, s.textDirection, s.textHyphenate,
        s.textWeight, s.textFauxBold, s.textFauxItalic, s.textBaselineMode,
        s.textKerningMode, s.textAntiAlias, s.textVarWght, s.textVarWdth, s.textVarSlnt,
        s.textGestureInProgress, s.textProxyRefreshTick
    ) {
        if (s.textGestureInProgress) return@LaunchedEffect
        if (s.activePanel == BottomPanel.TEXT_EDIT) {
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            val finalTxt = s.textDraft
            val extras = s.toTextProExtras()
            vm.updateProxyTextProPreview(
                editLayerId = s.textEditLayerId,
                text = finalTxt,
                x = docW * s.textNormX,
                y = docH * s.textNormY,
                sizePx = s.textSizePx,
                colorHex = s.textColorHex,
                align = s.textAlign,
                fontFamily = s.textFontFamily,
                bold = s.textBold,
                italic = s.textItalic,
                underline = s.textUnderline,
                strikethrough = s.textStrike,
                caps = s.textCaps,
                hScale = s.textHScale,
                vScale = s.textVScale,
                tracking = s.textTracking,
                lineHeight = s.textLineHeight,
                vertical = s.textVertical,
                warpStyle = s.textWarpStyle,
                warpBend = s.textWarpBend,
                warpHDist = s.textWarpHDist,
                warpVDist = s.textWarpVDist,
                extras = extras
            )
        }
    }

    LaunchedEffect(state.fitCameraSignal, s.canvasViewRef) {
        if (state.fitCameraSignal > 0 && s.canvasViewRef != null) {
            fitToSafeArea(0, s.activePanel)
        }
    }

    LaunchedEffect(s.activePanel) {
        if (s.activePanel != BottomPanel.DOCK && state.compareOriginal) {
            vm.dismissCompareOriginal()
        }
        val isProxyPanel = s.activePanel == BottomPanel.LIGHT_LIVE ||
            s.activePanel == BottomPanel.COLOR_LIVE ||
            s.activePanel == BottomPanel.LEVELS_LIVE ||
            s.activePanel == BottomPanel.COLOR_BAL_LIVE ||
            s.activePanel == BottomPanel.CURVES_LIVE ||
            s.activePanel == BottomPanel.BLUR_EDIT ||
            s.activePanel == BottomPanel.SHARPEN_EDIT ||
            s.activePanel == BottomPanel.LAYER_FX_EDIT ||
            s.activePanel == BottomPanel.CAMERA_LIGHT_LIVE ||
            s.activePanel == BottomPanel.GRADIENT_EDIT ||
            s.activePanel == BottomPanel.SHAPE_EDIT ||
            s.activePanel == BottomPanel.CINEMA_LOOK_EDIT ||
            s.activePanel == BottomPanel.MOTION_BLUR_EDIT ||
            s.activePanel == BottomPanel.RADIAL_BLUR_EDIT ||
            s.activePanel == BottomPanel.HSL_MIXER_LIVE ||
            s.activePanel == BottomPanel.POSTER_THRESH_LIVE ||
            s.activePanel == BottomPanel.IMAGE_RESIZE_EDIT ||
            s.activePanel == BottomPanel.SELECT_MODIFY_EDIT ||
            s.activePanel == BottomPanel.CONTENT_AWARE_MOVE_EDIT ||
            s.activePanel == BottomPanel.FILTER_GALLERY_EDIT ||
            s.activePanel == BottomPanel.LIGHT_DISTORT_EDIT ||
            s.activePanel == BottomPanel.TEXT_EDIT ||
            s.activePanel == BottomPanel.PUPPET_WARP_EDIT || s.activePanel == BottomPanel.BLEND_IF_EDIT || s.activePanel == BottomPanel.LENS_CORRECTION_EDIT || s.activePanel == BottomPanel.LUT_IMPORT_EDIT || s.activePanel == BottomPanel.SHADOWS_HIGHLIGHTS_EDIT || s.activePanel == BottomPanel.REPLACE_COLOR_EDIT || s.activePanel == BottomPanel.MATCH_COLOR_EDIT || s.activePanel == BottomPanel.CONTENT_AWARE_FILL_EDIT || s.activePanel == BottomPanel.CONTENT_AWARE_SCALE_EDIT || s.activePanel == BottomPanel.SELECT_COLOR_RANGE_EDIT || s.activePanel == BottomPanel.SELECT_SKY_EDIT || s.activePanel == BottomPanel.SELECT_FOCUS_AREA_EDIT ||
            s.activePanel == BottomPanel.LAYER_TRANSFORM ||
            s.activePanel == BottomPanel.LAYER_MASK_EDIT ||
            s.activePanel == BottomPanel.BW_PRO_EDIT ||
            s.activePanel == BottomPanel.PHOTO_FILTER_EDIT ||
            s.activePanel == BottomPanel.SELECTIVE_COLOR_EDIT ||
            s.activePanel == BottomPanel.CHANNEL_MIXER_EDIT ||
            s.activePanel == BottomPanel.GRADIENT_MAP_EDIT ||
            s.activePanel == BottomPanel.WARP_PRO_EDIT ||
            s.activePanel == BottomPanel.REFINE_EDGE_EDIT ||
            s.activePanel == BottomPanel.TRANSFORM_SELECTION_EDIT ||
            s.activePanel == BottomPanel.CANVAS_SIZE_EDIT ||
            s.activePanel == BottomPanel.STROKE_PRO_EDIT ||
            s.activePanel == BottomPanel.FADE_PRO_EDIT ||
            s.activePanel == BottomPanel.FILTER_STUDIO_PRO_EDIT ||
            s.activePanel == BottomPanel.ADJ_LAYER_PRO_EDIT ||
            s.activePanel == BottomPanel.FRAME_PRO_EDIT ||
            s.activePanel == BottomPanel.VECTOR_MASK_PRO_EDIT ||
            s.activePanel == BottomPanel.RENDER_STUDIO_PRO_EDIT ||
            s.activePanel == BottomPanel.ART_GALLERY_PRO_EDIT ||
            s.activePanel == BottomPanel.HDR_PRO_EDIT ||
            s.activePanel == BottomPanel.MESH_WARP_PRO_EDIT ||
            s.activePanel == BottomPanel.FREE_DISTORT_PRO_EDIT ||
            s.activePanel == BottomPanel.COLOR_TO_ALPHA_PRO_EDIT ||
            s.activePanel == BottomPanel.CAST_SHADOW_WRAP_PRO_EDIT ||
            s.activePanel == BottomPanel.TILT_IRIS_PRO_EDIT ||
            s.activePanel == BottomPanel.LOCAL_LIGHT_MASK_PRO_EDIT ||
            s.activePanel == BottomPanel.FREQ_SEP_PRO_EDIT ||
            s.activePanel == BottomPanel.PATTERN_FILL_PRO_EDIT ||
            s.activePanel == BottomPanel.LOGO_GEOMETRY_PRO_EDIT ||
            s.activePanel == BottomPanel.RETOUCH_MENU
        if (!isProxyPanel) {
            vm.endProxyPreview()
        }
        if (s.activePanel != BottomPanel.LIQUIFY_EDIT) {
            vm.cancelLiquify()
            s.liquifyCursorScreen = null
        }
    }

    LaunchedEffect(s.activePanel, state.activeTool, s.measuredBottomBarPx, s.curveOverlayExpanded, s.canvasViewRef) {
        if (s.canvasViewRef != null) {
            fitToSafeArea(s.pendingQuarterTurns, s.activePanel)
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
    val exportAtnLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null) vm.actionsExportAtnToUri(context, uri, pendingAtnExportSet)
    }
    val lutCubeExportLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri != null && s.pendingLutCubeText.isNotEmpty()) {
            runCatching { context.contentResolver.openOutputStream(uri)?.use { it.write(s.pendingLutCubeText.toByteArray(Charsets.UTF_8)) } }
            s.pendingLutCubeText = ""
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
    var lastColorSamplerMoveMs by remember { mutableLongStateOf(0L) }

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
            if (s.activePanel == BottomPanel.VANISHING_POINT_EDIT) {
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

    // Keep latest mirror state accessible to VulkanCanvasView touch callbacks
    val currentPanelState by rememberUpdatedState(s.activePanel)
    val currentMirrorModeState by rememberUpdatedState(s.selectedMirrorMode)

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
    ) {
        val isActiveLayerVisible = isLayerEffectivelyVisible(state.layers, state.docInfo?.activeLayerId)
        val directPreviewPair by vm.activeLayerPreview.collectAsState()
        val directHaptic = androidx.compose.ui.platform.LocalHapticFeedback.current
        var directSelectedLayerId by remember { mutableStateOf<ULong?>(null) }
        var directDragging by remember { mutableStateOf(false) }
        var directDragStartDocX by remember { mutableFloatStateOf(0f) }
        var directDragStartDocY by remember { mutableFloatStateOf(0f) }
        var directDragDx by remember { mutableFloatStateOf(0f) }
        var directDragDy by remember { mutableFloatStateOf(0f) }
        var directTotalDx by remember { mutableFloatStateOf(0f) }
        var directTotalDy by remember { mutableFloatStateOf(0f) }
        var directTotalScaleXPct by remember { mutableFloatStateOf(100f) }
        var directTotalScaleYPct by remember { mutableFloatStateOf(100f) }
        var directTotalRotDeg by remember { mutableFloatStateOf(0f) }
        var directHasPendingTransform by remember { mutableStateOf(false) }

        var directSmartGuides by remember { mutableStateOf<List<SmartGuideLine>>(emptyList()) }

        fun resetPendingDirectTransform() {
            directDragging = false
            directHasPendingTransform = false
            directTotalDx = 0f
            directTotalDy = 0f
            directTotalScaleXPct = 100f
            directTotalScaleYPct = 100f
            directTotalRotDeg = 0f
            directSmartGuides = emptyList()
            vm.clearActiveLayerPreview()
        }

        fun commitPendingDirectTransform(afterCommit: (() -> Unit)? = null) {
            if (!directHasPendingTransform) {
                afterCommit?.invoke()
                return
            }
            val finalDx = directTotalDx
            val finalDy = directTotalDy
            val finalScaleXPct = directTotalScaleXPct
            val finalScaleYPct = directTotalScaleYPct
            val finalRotDeg = directTotalRotDeg
            directDragging = false
            val moved = kotlin.math.abs(finalDx) >= 1f || kotlin.math.abs(finalDy) >= 1f
            val scaled = kotlin.math.abs(finalScaleXPct - 100f) >= 0.4f || kotlin.math.abs(finalScaleYPct - 100f) >= 0.4f
            val rotated = kotlin.math.abs(finalRotDeg) >= 0.4f
            if (moved || scaled || rotated) {
                vm.transformActiveLayerXY(
                    finalDx,
                    finalDy,
                    finalScaleXPct,
                    finalScaleYPct,
                    finalRotDeg,
                    showBusyDialog = false,
                    onFinished = { newId ->
                        if (directSelectedLayerId != null && newId != null) {
                            directSelectedLayerId = newId
                        }
                        directHasPendingTransform = false
                        directTotalDx = 0f
                        directTotalDy = 0f
                        directTotalScaleXPct = 100f
                        directTotalScaleYPct = 100f
                        directTotalRotDeg = 0f
                        directSmartGuides = emptyList()
                        afterCommit?.invoke()
                    }
                )
            } else {
                directHasPendingTransform = false
                directTotalDx = 0f
                directTotalDy = 0f
                directTotalScaleXPct = 100f
                directTotalScaleYPct = 100f
                directTotalRotDeg = 0f
                directSmartGuides = emptyList()
                vm.clearActiveLayerPreview()
                vm.refreshAllLayerBounds()
                afterCommit?.invoke()
            }
        }
        var directWasSnapX by remember { mutableStateOf(false) }
        var directWasSnapY by remember { mutableStateOf(false) }
        var focusMode by remember { mutableStateOf(false) }
        var cameraLocked by remember { mutableStateOf(false) }
        val currentCameraLocked by rememberUpdatedState(cameraLocked)

        // 3-second debounced background auto-save whenever document history changes
        LaunchedEffect(state.docInfo?.canUndo, state.layers.size) {
            if (state.docInfo?.canUndo == true) {
                kotlinx.coroutines.delay(3000L)
                vm.autoSaveDraft(context)
            }
        }

        // Lifecycle ON_STOP auto-save so OS background kill never loses work
        val lifecycleOwner = LocalLifecycleOwner.current
        DisposableEffect(lifecycleOwner) {
            val obs = LifecycleEventObserver { _, event ->
                if (event == Lifecycle.Event.ON_STOP && vm.uiState.value.docInfo?.canUndo == true) {
                    vm.autoSaveDraft(context)
                }
            }
            lifecycleOwner.lifecycle.addObserver(obs)
            onDispose { lifecycleOwner.lifecycle.removeObserver(obs) }
        }
        var lastAutoFitPanel by remember { mutableStateOf(s.activePanel) }

        LaunchedEffect(state.layers, s.activePanel) {
            if (s.activePanel == BottomPanel.DOCK) {
                vm.refreshAllLayerBounds()
            } else {
                if (directHasPendingTransform) {
                    commitPendingDirectTransform()
                }
                directSelectedLayerId = null
                directDragging = false
                directSmartGuides = emptyList()
            }
        }

        // Auto-refit canvas into remaining visible area when a bottom panel opens or closes
        LaunchedEffect(s.activePanel, s.measuredBottomBarPx) {
            if (s.activePanel != lastAutoFitPanel && s.measuredBottomBarPx > 16f) {
                lastAutoFitPanel = s.activePanel
                kotlinx.coroutines.delay(45L)
                val topPx = with(density) { 68.dp.toPx() }
                val botPx = s.measuredBottomBarPx + with(density) { 20.dp.toPx() }
                s.canvasViewRef?.fitToDocument(0, topPx, botPx)
            }
        }

        val currentDirectSelectedId by rememberUpdatedState(directSelectedLayerId)
        val currentAllLayerBounds by rememberUpdatedState(state.allLayerBounds)
        val currentLayersList by rememberUpdatedState(state.layers)

        val directSelectedBounds = remember(directSelectedLayerId, state.allLayerBounds) {
            val id = directSelectedLayerId ?: return@remember null
            state.allLayerBounds.firstOrNull { it.layerId == id }
        }
        val directSelectedLayerSummary = remember(directSelectedLayerId, state.layers) {
            val id = directSelectedLayerId ?: return@remember null
            state.layers.firstOrNull { it.id == id }
        }

        AndroidView(
            modifier = Modifier
                .fillMaxSize()
                .systemGestureExclusion(),
            factory = { ctx ->
                VulkanCanvasView(
                    context = ctx,
                    getDocSize = {
                        val d = vm.uiState.value.docInfo
                        (d?.width?.toInt() ?: 2048) to (d?.height?.toInt() ?: 2048)
                    },
                    getBrushSize = { vm.uiState.value.brushSize },
                    isDrawingActive = {
                        val st = vm.uiState.value
                        val t = st.activeTool
                        t == ActiveTool.BRUSH || t == ActiveTool.PENCIL || t == ActiveTool.ERASER || t == ActiveTool.BG_ERASER ||
                            t == ActiveTool.MIXER_BRUSH || t == ActiveTool.COLOR_REPLACE ||
                            t == ActiveTool.SMUDGE || t == ActiveTool.DODGE || t == ActiveTool.BURN ||
                            t == ActiveTool.SPONGE_SAT || t == ActiveTool.SPONGE_DESAT ||
                            t == ActiveTool.BLUR_BRUSH || t == ActiveTool.SHARPEN_BRUSH ||
                            t == ActiveTool.PAINT_ERASER ||
                            (t == ActiveTool.CLONE_STAMP && !st.pickingCloneSource)
                    },
                    isRetouchActive = {
                        val t = vm.uiState.value.activeTool
                        t == ActiveTool.SPOT_HEAL ||
                            t == ActiveTool.REMOVE_TOOL ||
                            t == ActiveTool.PATCH ||
                            t == ActiveTool.SELECT_QUICK ||
                            t == ActiveTool.SELECT_BRUSH_ADD ||
                            t == ActiveTool.SELECT_BRUSH_SUB ||
                            t == ActiveTool.SELECT_LASSO ||
                            t == ActiveTool.SELECT_MAGNETIC_LASSO ||
                            t == ActiveTool.ADJUST_BRUSH ||
                            t == ActiveTool.HISTORY_BRUSH ||
                            t == ActiveTool.ART_HISTORY_BRUSH ||
                            t == ActiveTool.PATTERN_STAMP ||
                            (t == ActiveTool.HEALING_BRUSH && !vm.uiState.value.pickingCloneSource)
                    },
                    isEyedropperActive = { vm.uiState.value.activeTool == ActiveTool.EYEDROPPER },
                    isRulerEnabled = { vm.uiState.value.rulerEnabled },
                    isMirrorDragActive = { currentPanelState == BottomPanel.MIRROR_EDIT },
                    isMirrorVerticalAxis = { currentMirrorModeState.isVerticalAxis },
                    isTextDragActive = { currentPanelState == BottomPanel.TEXT_EDIT },
                    isSelectRectActive = { val t = vm.uiState.value.activeTool; t == ActiveTool.SELECT_RECT || t == ActiveTool.SELECT_OBJECT },
                    isSelectWandActive = { vm.uiState.value.activeTool == ActiveTool.SELECT_WAND },
                    isBucketActive = { val t = vm.uiState.value.activeTool; t == ActiveTool.BUCKET || t == ActiveTool.RED_EYE || t == ActiveTool.MAGIC_ERASER },
                    isCloneSourcePickActive = {
                        val st = vm.uiState.value
                        (st.activeTool == ActiveTool.CLONE_STAMP || st.activeTool == ActiveTool.HEALING_BRUSH) && st.pickingCloneSource
                    },
                    isHandPanActive = { currentHandPanState },
                    onStrokeBegin = { sample ->
                        if (s.showToolPopover) s.showToolPopover = false
                        vm.beginLiveStroke(sample)
                    },
                    onStrokeMove = { samples -> vm.pushLiveStroke(samples) },
                    onStrokeEnd = { vm.finishLiveStroke() },
                    onStrokeCancel = { vm.cancelLiveStroke() },
                    onRetouchPreview = { pos ->
                        s.retouchCursor = pos
                        if (pos == null) {
                            if (s.retouchTrailPoints.isNotEmpty()) s.retouchTrailPoints.clear()
                        } else {
                            s.retouchTrailPoints.add(Offset(pos.first, pos.second))
                        }
                    },
                    onRetouchCommit = { samples ->
                        val t = vm.uiState.value.activeTool
                        if (t == ActiveTool.SELECT_LASSO || t == ActiveTool.SELECT_MAGNETIC_LASSO) {
                            vm.applyLassoSelection(samples, magnetic = (t == ActiveTool.SELECT_MAGNETIC_LASSO))
                        } else if (t == ActiveTool.SELECT_QUICK || t == ActiveTool.SELECT_BRUSH_ADD || t == ActiveTool.SELECT_BRUSH_SUB) {
                            vm.applySelectionStroke(samples, enhanceEdge = s.quickSelectEnhanceEdge)
                        } else if (t == ActiveTool.PENCIL) {
                            vm.applyPencilStroke(samples)
                        } else if (t == ActiveTool.BG_ERASER) {
                            vm.applyBackgroundEraser(samples)
                        } else if (t == ActiveTool.ADJUST_BRUSH) {
                            vm.applyAdjustmentBrush(samples)
                        } else if (t == ActiveTool.HISTORY_BRUSH) {
                            vm.applyHistoryBrush(samples)
                        } else if (t == ActiveTool.PAINT_ERASER) {
                            vm.applyPaintEraserStroke(samples)
                        } else if (t == ActiveTool.ART_HISTORY_BRUSH) {
                            vm.applyArtHistoryBrush(samples)
                        } else if (t == ActiveTool.HEALING_BRUSH) {
                            vm.applyHealingBrush(samples)
                        } else if (t == ActiveTool.REMOVE_TOOL) {
                            vm.applyRemoveTool(samples)
                        } else if (t == ActiveTool.PATCH && samples.size >= 2) {
                            val dx = (samples.last().x - samples.first().x).roundToInt()
                            val dy = (samples.last().y - samples.first().y).roundToInt()
                            vm.applyPatchTool(dx, dy)
                        } else {
                            if (vm.uiState.value.activeTool == ActiveTool.PATTERN_STAMP) {
                                vm.applyPatternStampStroke(
                                    samples = samples,
                                    patternId = s.patSelectedId,
                                    scale = s.patScalePct,
                                    angle = s.patAngleDeg,
                                    aligned = s.patStampAligned,
                                    impressionist = s.patStampImpressionist
                                )
                            } else {
                                vm.applyRetouchStroke(samples)
                            }
                        }
                    },
                    onRulerPreview = { preview -> s.rulerPreview = preview },
                    onRulerStrokeCommit = { samples -> vm.commitRulerStroke(samples) },
                    onEyedropperSample = { dx, dy -> vm.sampleColorAt(dx, dy) },
                    isColorSamplerMode = { currentPanelState == BottomPanel.COLOR_SAMPLERS_PRO_EDIT },
                    onColorSamplerTap = { dx, dy ->
                        if (s.movingColorSamplerIdx >= 0) {
                            vm.colorSamplersMovePro(s.movingColorSamplerIdx, dx, dy, s.colorSamplerSize) { s.colorSamplers = it }
                        } else {
                            vm.colorSamplersAddPro(dx, dy, s.colorSamplerSize) { s.colorSamplers = it }
                        }
                    },
                    onColorSamplerMove = { dx, dy ->
                        if (s.movingColorSamplerIdx >= 0) {
                            val now = android.os.SystemClock.uptimeMillis()
                            if (now - lastColorSamplerMoveMs >= 32L) {
                                lastColorSamplerMoveMs = now
                                vm.colorSamplersMovePro(s.movingColorSamplerIdx, dx, dy, s.colorSamplerSize, silent = true) { s.colorSamplers = it }
                            }
                        }
                    },
                    onColorSamplerUp = {
                        if (s.movingColorSamplerIdx >= 0) {
                            s.movingColorSamplerIdx = -1
                        }
                    },
                    onMirrorAxisDrag = { ratio ->
                        s.mirrorAxisRatio = ratio
                        s.panelHasUnsavedEdits = true
                        pushMirrorProxyPreview(currentMirrorModeState, ratio)
                    },
                    onTextPositionDrag = { nx, ny ->
                        s.textNormX = nx
                        s.textNormY = ny
                    },
                    onSelectRectPreview = { arr -> s.selectPreviewRect = arr },
                    onSelectRectCommit = { rx, ry, rw, rh ->
                        if (vm.uiState.value.activeTool == ActiveTool.SELECT_OBJECT) {
                            if (rw < 14 && rh < 14) vm.selectObjectAt(rx.toFloat(), ry.toFloat())
                            else vm.selectObjectRect(rx.toFloat(), ry.toFloat(), rw.toFloat(), rh.toFloat())
                        } else {
                            vm.selectRect(rx, ry, rw, rh)
                        }
                    },
                    onSelectWandTap = { dx, dy -> vm.selectMagicWand(dx, dy) },
                    onBucketTap = { dx, dy ->
                        if (s.showToolPopover) s.showToolPopover = false
                        when (vm.uiState.value.activeTool) {
                            ActiveTool.RED_EYE -> vm.applyRedEye(dx, dy)
                            ActiveTool.MAGIC_ERASER -> vm.applyMagicEraser(dx, dy)
                            else -> vm.applyPaintBucket(dx, dy, s.bucketTolerance.roundToInt(), s.bucketContiguous)
                        }
                    },
                    onTwoFingerUndo = {
                        if (s.activePanel == BottomPanel.PUPPET_WARP_EDIT && s.puppetUndoStack.isNotEmpty()) {
                            val prev = s.puppetUndoStack.last()
                            s.puppetRedoStack = s.puppetRedoStack + listOf(s.puppetPins)
                            s.puppetUndoStack = s.puppetUndoStack.dropLast(1)
                            s.puppetPins = prev
                            s.puppetSelectedIdx = s.puppetSelectedIdx.coerceIn(-1, prev.lastIndex)
                            if (prev.isEmpty()) vm.resetProxyPreview() else vm.updateProxyPuppetWarp(prev, s.puppetMode, s.puppetDensity, s.puppetExpansion)
                            if (s.puppetShowMesh) vm.fetchPuppetMeshSegments(prev, s.puppetMode, s.puppetDensity, s.puppetExpansion) { s.puppetMeshSegments = it }
                        } else {
                            vm.undo()
                        }
                    },
                    onThreeFingerRedo = {
                        if (s.activePanel == BottomPanel.PUPPET_WARP_EDIT && s.puppetRedoStack.isNotEmpty()) {
                            val next = s.puppetRedoStack.last()
                            s.puppetUndoStack = s.puppetUndoStack + listOf(s.puppetPins)
                            s.puppetRedoStack = s.puppetRedoStack.dropLast(1)
                            s.puppetPins = next
                            s.puppetSelectedIdx = s.puppetSelectedIdx.coerceIn(-1, next.lastIndex)
                            if (next.isEmpty()) vm.resetProxyPreview() else vm.updateProxyPuppetWarp(next, s.puppetMode, s.puppetDensity, s.puppetExpansion)
                            if (s.puppetShowMesh) vm.fetchPuppetMeshSegments(next, s.puppetMode, s.puppetDensity, s.puppetExpansion) { s.puppetMeshSegments = it }
                        } else {
                            vm.redo()
                        }
                    },
                    onCloneSourcePick = { dx, dy -> vm.setCloneSource(dx, dy) },
                    onLoupePointer = { sx, sy, dx, dy, active ->
                        val tool = vm.uiState.value.activeTool
                        val needsLoupe = tool == ActiveTool.EYEDROPPER ||
                            tool == ActiveTool.CLONE_STAMP ||
                            (vm.uiState.value.brushSize <= 24f && (
                                tool == ActiveTool.BRUSH || tool == ActiveTool.ERASER ||
                                tool == ActiveTool.SPOT_HEAL || tool == ActiveTool.SMUDGE ||
                                tool == ActiveTool.DODGE || tool == ActiveTool.BURN ||
                                tool == ActiveTool.SELECT_BRUSH_ADD || tool == ActiveTool.SELECT_BRUSH_SUB
                            ))
                        if (active && needsLoupe) {
                            s.loupeScreenPos = Offset(sx, sy)
                            val halfExt = if (tool == ActiveTool.EYEDROPPER) 12f else (vm.uiState.value.brushSize * 1.15f).coerceIn(12f, 44f)
                            vm.updateLoupe(dx, dy, halfExt)
                        } else if (s.loupeScreenPos != null) {
                            s.loupeScreenPos = null
                            vm.hideLoupe()
                        }
                    },
                    onCameraChanged = { s.cameraTick++ },
                    isDirectSelectActive = {
                        (currentPanelState == BottomPanel.DOCK || currentPanelState == BottomPanel.PEN_PATH_PRO_EDIT) &&
                            vm.uiState.value.activeTool == ActiveTool.NONE
                    },
                    onDirectTap = { dx, dy ->
                        if (s.showToolPopover) s.showToolPopover = false
                        if (currentPanelState == BottomPanel.PEN_PATH_PRO_EDIT) {
                            s.penPathPoints = s.penPathPoints + (dx to dy)
                            return@VulkanCanvasView
                        }
                        vm.hitTestAndSelectLayer(dx, dy) { entry ->
                            val layers = vm.uiState.value.layers
                            val matchedLayer = entry?.let { e -> layers.firstOrNull { it.id == e.layerId } }
                            val isProtectedLockedBg = entry == null ||
                                entry.locked ||
                                matchedLayer?.locked == true ||
                                matchedLayer?.lockPosition == true
                            // Never directly select locked layers or locked Background on canvas tap
                            directSelectedLayerId = if (!isProtectedLockedBg && (layers.size > 1 || entry!!.layerKind == "text")) {
                                entry!!.layerId
                            } else {
                                null
                            }
                        }
                    },
                    onDirectDoubleTap = { dx, dy ->
                        vm.hitTestAndSelectLayer(dx, dy) { entry ->
                            if (entry != null && entry.layerKind == "text") {
                                directSelectedLayerId = null
                                val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
                                vm.ensureStudioFontsLoaded(context)
                                vm.beginProxyPreview()
                                vm.inspectActiveTextLayer { style ->
                                    if (style != null) {
                                        s.applyInspectedTextStyle(style, docW)
                                    } else {
                                        s.resetTextProDefaults(docW)
                                        s.textEditLayerId = entry.layerId
                                        s.markTextStateCommitted()
                                    }
                                    s.activePanel = BottomPanel.TEXT_EDIT
                                }
                            } else if (entry != null && !entry.locked) {
                                directSelectedLayerId = entry.layerId
                            }
                        }
                    },
                    onDirectDragStart = { startDx, startDy ->
                        val selId = currentDirectSelectedId
                        val b = currentAllLayerBounds.firstOrNull { it.layerId == selId }
                        val sum = currentLayersList.firstOrNull { it.id == selId }
                        if (b != null && sum != null && !sum.locked && !b.locked) {
                            val pad = 24f
                            if (startDx >= b.x0 - pad && startDx <= b.x1 + pad && startDy >= b.y0 - pad && startDy <= b.y1 + pad) {
                                directDragging = true
                                directDragStartDocX = startDx
                                directDragStartDocY = startDy
                                directDragDx = 0f
                                directDragDy = 0f
                                directSmartGuides = emptyList()
                                directWasSnapX = false
                                directWasSnapY = false
                                vm.loadActiveLayerPreview()
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    },
                    onDirectDragMove = { curDx, curDy ->
                        val selId = currentDirectSelectedId
                        val b = currentAllLayerBounds.firstOrNull { it.layerId == selId }
                        val doc = vm.uiState.value.docInfo
                        if (b != null && doc != null) {
                            val rawDx = curDx - directDragStartDocX
                            val rawDy = curDy - directDragStartDocY
                            val z = s.canvasViewRef?.getCurrentZoom() ?: 1f
                            val snap = computeDirectSmartSnap(
                                active = b,
                                rawDx = rawDx,
                                rawDy = rawDy,
                                docW = doc.width.toFloat(),
                                docH = doc.height.toFloat(),
                                others = currentAllLayerBounds,
                                zoom = z
                            )
                            if ((snap.snappedX && !directWasSnapX) || (snap.snappedY && !directWasSnapY)) {
                                directHaptic.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                            }
                            directWasSnapX = snap.snappedX
                            directWasSnapY = snap.snappedY
                            directDragDx = snap.dx
                            directDragDy = snap.dy
                            directSmartGuides = snap.guides
                        }
                    },
                    isCameraLocked = { currentCameraLocked },
                    onDirectDragEnd = {
                        val finalDx = directDragDx
                        val finalDy = directDragDy
                        directDragging = false
                        directSmartGuides = emptyList()
                        directWasSnapX = false
                        directWasSnapY = false
                        directDragDx = 0f
                        directDragDy = 0f
                        vm.clearActiveLayerPreview()
                        if (kotlin.math.abs(finalDx) >= 1f || kotlin.math.abs(finalDy) >= 1f) {
                            vm.transformActiveLayer(finalDx, finalDy, 100f, 0f)
                        } else {
                            vm.refreshAllLayerBounds()
                        }
                    }
                ).also { s.canvasViewRef = it }
            }
        )

        // Parça A1: Direct Canvas Selection Box, Smart Guides & Floating Contextual Bar
        if (s.activePanel == BottomPanel.DOCK && state.activeTool == ActiveTool.NONE && directSelectedBounds != null && directSelectedLayerSummary != null) {
            DirectManipulationOverlay(
                canvasView = s.canvasViewRef,
                cameraRev = s.cameraTick,
                topHudOffset = topHudOffset,
                activeBounds = directSelectedBounds,
                allLayerBounds = currentAllLayerBounds,
                docWidth = state.docInfo?.width?.toInt() ?: 2048,
                docHeight = state.docInfo?.height?.toInt() ?: 2048,
                isDragging = directDragging,
                hasPendingTransform = directHasPendingTransform,
                dragDx = directTotalDx,
                dragDy = directTotalDy,
                dragScaleXPct = directTotalScaleXPct,
                dragScaleYPct = directTotalScaleYPct,
                dragRotDeg = directTotalRotDeg,
                dragPreviewBitmap = if (isActiveLayerVisible) directPreviewPair?.second else null,
                smartGuides = directSmartGuides,
                showFloatingBar = !s.showToolPopover && !s.showLayers,
                isTextLayer = directSelectedBounds.layerKind == "text",
                isLocked = directSelectedLayerSummary.locked,
                canDelete = state.layers.size > 1,
                onCommitTransform = { commitPendingDirectTransform() },
                onResetTransform = { resetPendingDirectTransform() },
                onEdit = {
                    val b = directSelectedBounds
                    commitPendingDirectTransform {
                        directSelectedLayerId = null
                        if (b.layerKind == "text") {
                            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
                            vm.ensureStudioFontsLoaded(context)
                            vm.beginProxyPreview()
                            vm.inspectActiveTextLayer { style ->
                                if (style != null) {
                                    s.applyInspectedTextStyle(style, docW)
                                } else {
                                    s.resetTextProDefaults(docW)
                                    s.textEditLayerId = b.layerId
                                    s.markTextStateCommitted()
                                }
                                s.activePanel = BottomPanel.TEXT_EDIT
                            }
                        } else {
                            s.resetTransformPro()
                            vm.beginProxyPreview()
                            vm.loadActiveLayerPreview(hideOriginal = false)
                            s.activePanel = BottomPanel.LAYER_TRANSFORM
                        }
                    }
                },
                onFlipHorizontal = {
                    commitPendingDirectTransform {
                        vm.applyTransformPro(
                            0f, 0f, 100f, 100f, 0f, 0f, 0f, 0f, 0f,
                            true, false, "center", "bicubic"
                        ) {
                            vm.refreshAllLayerBounds()
                        }
                    }
                },
                onDuplicate = {
                    commitPendingDirectTransform {
                        vm.duplicateActiveLayer()
                        vm.refreshAllLayerBounds()
                    }
                },
                onToggleLock = {
                    commitPendingDirectTransform {
                        vm.toggleLayerLocked(directSelectedLayerSummary.id, !directSelectedLayerSummary.locked)
                        vm.refreshAllLayerBounds()
                    }
                },
                onBringForward = {
                    commitPendingDirectTransform {
                        vm.moveLayerUp()
                        vm.refreshAllLayerBounds()
                    }
                },
                onDelete = {
                    resetPendingDirectTransform()
                    directSelectedLayerId = null
                    vm.deleteActiveLayer()
                    vm.refreshAllLayerBounds()
                },
                onGestureBegin = {
                    directDragging = true
                    directSmartGuides = emptyList()
                    if (!directHasPendingTransform) {
                        directTotalDx = 0f
                        directTotalDy = 0f
                        directTotalScaleXPct = 100f
                        directTotalScaleYPct = 100f
                        directTotalRotDeg = 0f
                        directHasPendingTransform = true
                        vm.loadActiveLayerPreview(hideOriginal = true)
                    }
                },
                onGestureUpdate = { dx, dy, scXPct, scYPct, rotDeg, guides ->
                    directTotalDx = dx
                    directTotalDy = dy
                    directTotalScaleXPct = scXPct
                    directTotalScaleYPct = scYPct
                    directTotalRotDeg = rotDeg
                    directSmartGuides = guides
                },
                onGestureRelease = {
                    directDragging = false
                    directSmartGuides = emptyList()
                },
                onTapOutside = { tapDocX, tapDocY ->
                    commitPendingDirectTransform {
                        vm.hitTestAndSelectLayer(tapDocX, tapDocY) { entry ->
                            val layers = vm.uiState.value.layers
                            val matchedLayer = entry?.let { e -> layers.firstOrNull { it.id == e.layerId } }
                            val isProtectedLockedBg = entry == null ||
                                entry.locked ||
                                matchedLayer?.locked == true ||
                                matchedLayer?.lockPosition == true
                            directSelectedLayerId = if (!isProtectedLockedBg && (layers.size > 1 || entry!!.layerKind == "text")) {
                                entry!!.layerId
                            } else {
                                null
                            }
                        }
                    }
                },
                onCameraChanged = { s.cameraTick++ }
            )
        }

        // v3.0.11 Fixed bottom-right "✓ Bitti" (Apply & Release) pill button above Bottom Dock
        AnimatedVisibility(
            visible = directSelectedLayerId != null && s.activePanel == BottomPanel.DOCK && !s.showLayers && !s.showToolPopover,
            enter = fadeIn() + scaleIn(initialScale = 0.9f),
            exit = fadeOut() + scaleOut(targetScale = 0.9f),
            modifier = Modifier
                .align(Alignment.BottomEnd)
                .navigationBarsPadding()
                .padding(end = 14.dp, bottom = 86.dp)
        ) {
            val isPending = directHasPendingTransform
            Surface(
                onClick = {
                    if (directHasPendingTransform) {
                        commitPendingDirectTransform {
                            directSelectedLayerId = null
                            vm.clearActiveLayerPreview()
                        }
                    } else {
                        resetPendingDirectTransform()
                        directSelectedLayerId = null
                        vm.clearActiveLayerPreview()
                    }
                },
                shape = RoundedCornerShape(22.dp),
                color = if (isPending) StudioV2Colors.Amber else Color(0xE614171F),
                contentColor = if (isPending) Color(0xFF0A0B0E) else Color.White,
                border = if (isPending) null else androidx.compose.foundation.BorderStroke(
                    1.2.dp,
                    StudioV2Colors.Amber.copy(alpha = 0.85f)
                ),
                shadowElevation = if (isPending) 6.dp else 4.dp,
                modifier = Modifier
                    .height(44.dp)
                    .widthIn(min = 88.dp)
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.Center
                ) {
                    Icon(
                        imageVector = Icons.Default.Check,
                        contentDescription = "Bitti",
                        modifier = Modifier.size(18.dp)
                    )
                    Spacer(Modifier.width(6.dp))
                    Text(
                        text = "Bitti",
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1
                    )
                }
            }
        }

        StudioInteractiveToolOverlays(
            vm = vm,
            state = state,
            s = s,
            topHudOffset = topHudOffset,
            directDragging = directDragging,
            directHasPendingTransform = directHasPendingTransform,
            loupeBitmap = loupeBitmap
        )

        StudioCropTransformOverlays(
            vm = vm,
            state = state,
            s = s,
            activeLayerPrev = activeLayerPrev
        )

        StudioTextOverlay(
            vm = vm,
            state = state,
            s = s,
            focusMode = focusMode,
            topHudOffset = topHudOffset
        )

        // v3.0.9 Interactive On-Canvas Vector Shape Overlay (extracted to VectorShapeOverlay.kt)
        if (s.activePanel == BottomPanel.SHAPE_EDIT) {
            VectorShapeOverlay(s = s, vm = vm, state = state, topHudOffset = topHudOffset)
        }
        LaunchedEffect(s.showLayers) {
            vm.setLayersDrawerOpen(s.showLayers)
        }
        LaunchedEffect(state.docInfo?.name, state.docInfo?.width, state.docInfo?.height) {
            s.detectedFaces = emptyList()
            s.selectedFaceIdx = 0
            s.movingColorSamplerIdx = -1
            if (state.docInfo != null) {
                vm.colorSamplersListAsync(s.colorSamplerSize) { s.colorSamplers = it }
            } else {
                s.colorSamplers = emptyList()
            }
        }
        LaunchedEffect(state.layers) {
            if (s.selectedLayerIds.isNotEmpty()) {
                val validIds = state.layers.map { it.id }.toSet()
                val pruned = s.selectedLayerIds.intersect(validIds)
                if (pruned != s.selectedLayerIds) {
                    s.selectedLayerIds = pruned
                }
            }
        }
        LaunchedEffect(s.showHistoryDrawer) {
            if (s.showHistoryDrawer) {
                vm.refreshHistoryPanel()
            }
        }
        LaunchedEffect(s.showLayers, state.layers, state.docInfo) {
            if (s.showLayers) {
                vm.refreshLayerThumbnails(force = true)
            }
        }

        StudioTopBarAndHud(
            vm = vm,
            state = state,
            s = s,
            focusMode = focusMode,
            onFocusModeChange = { focusMode = it },
            cameraLocked = cameraLocked,
            onCameraLockedChange = { cameraLocked = it },
            topHudOffset = topHudOffset,
            topDrawerOffset = topDrawerOffset,
            onDismissLivePanelIfActive = { dismissLivePanelIfActive() },
            onFitToSafeArea = { turns, panel -> fitToSafeArea(turns, panel) },
            onExportDoc = { filename -> exportDocLauncher.launch(filename) },
            onPickGalleryImage = { imageChooserLauncher.launch(buildDirectGalleryPickIntent(context)) },
            onOpenDocument = { openDocLauncher.launch(arrayOf("*/*")) }
        )

        StudioLayerDrawer(
            vm = vm,
            state = state,
            s = s,
            layerThumbs = layerThumbs,
            topDrawerOffset = topDrawerOffset,
            onExportSingleLayer = { filename -> exportSingleLayerLauncher.launch(filename) },
            onPickReplaceSmartObjectImage = { imageChooserLauncher.launch(buildDirectGalleryPickIntent(context)) }
        )

        StudioDialogsAndSheets(
            vm = vm,
            state = state,
            s = s,
            onGoHome = onGoHome,
            onClearGpuPreview = { clearGpuPreview() },
            onPushMirrorProxyPreview = { mode, ratio -> pushMirrorProxyPreview(mode, ratio) },
            onPerformCloseActivePanel = { performCloseActivePanel() },
            onExportDoc = { filename -> exportDocLauncher.launch(filename) },
            onLaunchLutCubeSave = { title -> lutCubeExportLauncher.launch("${title.trim().ifBlank { "StonebridgeCraft_LUT" }.replace(Regex("[^A-Za-z0-9_\\-]"), "_")}.cube") }
        )

        // Studio v2.0 Fixed 4+1 Bottom Dock & Focused Tool Host
        AnimatedVisibility(
            visible = !focusMode,
            enter = slideInVertically(tween(200)) { it / 3 } + fadeIn(tween(180)),
            exit = slideOutVertically(tween(160)) { it / 3 } + fadeOut(tween(150)),
            modifier = Modifier.align(Alignment.BottomCenter)
        ) {
        Surface(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = 10.dp, vertical = 8.dp)
                .onGloballyPositioned { coords ->
                    val h = coords.size.height.toFloat()
                    if (kotlin.math.abs(h - s.measuredBottomBarPx) > 4f) {
                        s.measuredBottomBarPx = h
                    }
                },
            shape = RoundedCornerShape(22.dp),
            color = StudioV2Colors.GlassBar,
            border = androidx.compose.foundation.BorderStroke(1.dp, StudioV2Colors.GlassBorder),
            tonalElevation = 10.dp
        ) {
            val bottomPanelActions = remember(context, vm, s, density) {
                BottomPanelHostActions(
                    context = context,
                    dockScrollState = dockScrollState,
                    drawScrollState = drawScrollState,
                    selectScrollState = selectScrollState,
                    adjustScrollState = adjustScrollState,
                    cropScrollState = cropScrollState,
                    effectScrollState = effectScrollState,
                    onImportFont = { importFontLauncher.launch(arrayOf("*/*")) },
                    onImportXmp = { importXmpLauncher.launch(arrayOf("*/*")) },
                    onImportLut = { importLutLauncher.launch(arrayOf("*/*")) },
                    onImportAbr = { importAbrLauncher.launch(arrayOf("*/*")) },
                    onPushCurveGpu = { y0, y1, y2, y3, y4 -> pushCurveGpu(y0, y1, y2, y3, y4) },
                    onPushMirrorProxyPreview = { mode, ratio -> pushMirrorProxyPreview(mode, ratio) },
                    onFitToSafeArea = { turns, panel -> fitToSafeArea(turns, panel) },
                    onClearGpuPreview = { clearGpuPreview() },
                    onClearAdjustGpuPreviewOnly = { clearAdjustGpuPreviewOnly() },
                    onPushGpuTransformPreview = { turns, fh, fv -> pushGpuTransformPreview(turns, fh, fv) },
                    onPickVpPasteImage = {
                        s.openAsLayer = true
                        imageChooserLauncher.launch(buildDirectGalleryPickIntent(context))
                    },
                    onPickPanoPhotos = { panoMultiPickerLauncher.launch("image/*") },
                    onPickHdrPhotos = { hdrMultiPickerLauncher.launch("image/*") },
                    onExportGifRequest = { gifExportLauncher.launch("StonebridgeCraft_anim.gif") },
                    onExportArtboardsPdf = { artboardPdfExportLauncher.launch("StonebridgeCraft_artboards.pdf") },
                    onExportSvg = { svgExportLauncher.launch("StonebridgeCraft_vector.svg") },
                    onPickFrameImage = { frameImagePickerLauncher.launch(buildDirectGalleryPickIntent(context)) },
                    onImportSwatches = { importSwatchesLauncher.launch(arrayOf("*/*")) },
                    onExportSwatches = { exportSwatchesLauncher.launch("StonebridgeCraft_kartela.aco") },
                    onImportGrd = { importGrdLauncher.launch(arrayOf("*/*")) },
                    onImportPat = { importPatLauncher.launch(arrayOf("*/*")) },
                    onExportPat = { exportPatLauncher.launch("StonebridgeCraft_desenler.pat") },
                    onImportAtn = { importAtnLauncher.launch(arrayOf("*/*")) },
                    onExportAtn = { setName ->
                        pendingAtnExportSet = setName
                        exportAtnLauncher.launch("StonebridgeCraft_eylemler.atn")
                    },
                    onImportAbrPro = { importAbrProLauncher.launch(arrayOf("*/*")) },
                    onImportBrushImage = { importBrushImageLauncher.launch(buildDirectGalleryPickIntent(context)) },
                    onExportLutCube = { s.showExportLutDialog = true }
                )
            }
            StudioBottomPanelHost(
                vm = vm,
                state = state,
                s = s,
                studioFonts = studioFonts,
                cinemaThumbs = cinemaThumbs,
                galleryThumbs = galleryThumbs,
                lightDistortThumbs = lightDistortThumbs,
                actions = bottomPanelActions
            )
        }
        }

        // Studio v2.0 Instant Command Palette (Fuzzy Search across all registered tools)
        if (s.showSearchPaletteV2) {
            StudioCommandPaletteV2(
                pinnedIds = s.pinnedToolIdsV2,
                onTogglePin = { id ->
                    s.pinnedToolIdsV2 = if (id in s.pinnedToolIdsV2) s.pinnedToolIdsV2 - id else s.pinnedToolIdsV2 + id
                },
                onSelectTool = { spec ->
                    s.lastWorkspaceV2 = spec.workspace
                    s.showSearchPaletteV2 = false
                    s.activeWorkspaceV2 = null
                    val ctx = StudioLaunchContext(
                        vm = vm,
                        state = state,
                        s = s,
                        context = context,
                        onPushMirrorProxyPreview = { mode, ratio -> pushMirrorProxyPreview(mode, ratio) },
                        onClearGpuPreview = { clearGpuPreview() }
                    )
                    spec.onLaunch(ctx)
                },
                onDismiss = { s.showSearchPaletteV2 = false }
            )
        }
    }
}
