package com.kastamonushop.app

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.BitmapFactory
import android.graphics.Color as AndroidColor
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.ScrollState
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Redo
import androidx.compose.material.icons.automirrored.filled.RotateLeft
import androidx.compose.material.icons.automirrored.filled.RotateRight
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.viewmodel.compose.viewModel
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import com.kastamonushop.app.data.SavedPhotoItem
import com.kastamonushop.app.ui.canvas.RulerLinePreview
import com.kastamonushop.app.ui.canvas.VulkanCanvasView
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.kastamonushop_ffi.LayerSummary
import uniffi.kastamonushop_ffi.PuppetPinPoint
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.roundToInt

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

    fun pushGpuMirrorPreview(mode: MirrorModeOption, ratio: Float) {
        NativeSurfaceBridge.nativeSetPreview(mode.gpuId, ratio, false, false)
        NativeSurfaceBridge.nativeRenderFrame()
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
        NativeSurfaceBridge.nativeSetPreview(0, 0.5f, false, false)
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
        NativeSurfaceBridge.nativeSetPreview(0, 0.5f, flipH, flipV)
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
            BottomPanel.CAMERA_LIGHT_LIVE, BottomPanel.LENS_CORRECTION_EDIT, BottomPanel.LUT_IMPORT_EDIT -> {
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
            BottomPanel.MIRROR_EDIT -> kotlin.math.abs(s.mirrorAxisRatio - 0.5f) > 0.005f || s.selectedMirrorMode != MIRROR_MODES.first() || s.panelHasUnsavedEdits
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
        if (s.showExportProDialog) {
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
            s.activePanel == BottomPanel.PUPPET_WARP_EDIT || s.activePanel == BottomPanel.BLEND_IF_EDIT || s.activePanel == BottomPanel.LENS_CORRECTION_EDIT || s.activePanel == BottomPanel.LUT_IMPORT_EDIT || s.activePanel == BottomPanel.CONTENT_AWARE_FILL_EDIT || s.activePanel == BottomPanel.CONTENT_AWARE_SCALE_EDIT || s.activePanel == BottomPanel.SELECT_COLOR_RANGE_EDIT || s.activePanel == BottomPanel.SELECT_SKY_EDIT || s.activePanel == BottomPanel.SELECT_FOCUS_AREA_EDIT ||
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
    val exportAtnLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/octet-stream")
    ) { uri ->
        if (uri != null) {
            vm.actionsExportAtnToUri(context, uri, pendingAtnExportSet)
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
                        pushGpuMirrorPreview(currentMirrorModeState, ratio)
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

        // Parça 9: Interactive 4-Corner Perspective Crop & 3D Vanishing Point Overlay
        AnimatedVisibility(
            visible = s.activePanel == BottomPanel.VANISHING_POINT_EDIT,
            enter = fadeIn(tween(180)),
            exit = fadeOut(tween(140))
        ) {
            val docW = (state.docInfo?.width ?: 2048u).toFloat()
            val docH = (state.docInfo?.height ?: 2048u).toFloat()
            QuadPerspectiveOverlay(
                canvasView = s.canvasViewRef,
                cameraTick = s.cameraTick,
                corners = s.perspCorners,
                accentColor = if (s.activePanel == BottomPanel.VANISHING_POINT_EDIT) Color(0xFF22D3EE) else StudioDesignTokens.Accent,
                isVpCloneMode = s.activePanel == BottomPanel.VANISHING_POINT_EDIT && s.vpMode == "clone",
                vpPickingSource = s.vpPickingCloneSource,
                vpCloneSource = s.vpCloneSource,
                vpCloneStrokes = s.vpCloneStrokes,
                onCornerMove = { idx, nx, ny ->
                    if (idx in 0..3 && s.perspCorners.size == 4) {
                        val clampedX = nx.coerceIn(-docW * 0.25f, docW * 1.25f)
                        val clampedY = ny.coerceIn(-docH * 0.25f, docH * 1.25f)
                        val mut = s.perspCorners.toMutableList()
                        mut[idx] = clampedX to clampedY
                        s.perspCorners = mut
                    }
                },
                onVpSetSource = { dx, dy ->
                    s.vpCloneSource = dx to dy
                    s.vpPickingCloneSource = false
                    vm.showActionHud("3D Klon kaynağı ayarlandı")
                },
                onVpCloneStrokeStart = { dx, dy ->
                    s.vpCloneStrokes = s.vpCloneStrokes + listOf(listOf(dx to dy))
                },
                onVpCloneStrokeAppend = { dx, dy ->
                    val list = s.vpCloneStrokes
                    if (list.isEmpty()) {
                        s.vpCloneStrokes = listOf(listOf(dx to dy))
                    } else {
                        s.vpCloneStrokes = list.dropLast(1) + listOf(list.last() + (dx to dy))
                    }
                }
            )
        }

        // v2.9.12 Interactive Local Light Mask Overlay (Linear / Radial)
        if (s.activePanel == BottomPanel.LOCAL_LIGHT_MASK_PRO_EDIT) {
            val lDocW = (state.docInfo?.width ?: 2048u).toFloat()
            val lDocH = (state.docInfo?.height ?: 2048u).toFloat()
            LocalLightMaskOverlay(
                canvasView = s.canvasViewRef,
                cameraTick = s.cameraTick,
                docW = lDocW,
                docH = lDocH,
                mode = s.llmMode,
                x0Norm = s.llmX0,
                y0Norm = s.llmY0,
                x1Norm = s.llmX1,
                y1Norm = s.llmY1,
                onHandlesChanged = { nx0, ny0, nx1, ny1 ->
                    s.llmX0 = nx0; s.llmY0 = ny0; s.llmX1 = nx1; s.llmY1 = ny1
                }
            )
        }
        // v3.0.6 Real Rust Engine Proxy Mesh Warp + Interactive Grid Overlay
        if (s.activePanel == BottomPanel.MESH_WARP_PRO_EDIT) {
            MeshWarpGridOverlay(
                canvasView = s.canvasViewRef,
                cameraTick = s.cameraTick,
                cols = s.meshWarpCols,
                rows = s.meshWarpRows,
                points = s.meshWarpPoints,
                onPointDragged = { idx, nx, ny ->
                    if (idx in s.meshWarpPoints.indices) {
                        val copy = s.meshWarpPoints.toMutableList()
                        copy[idx] = nx to ny
                        s.meshWarpPoints = copy
                    }
                }
            )
        }

        // v3.0.6 Real Rust Engine Proxy Free Distort + Interactive 4-Corner Quad Overlay
        if (s.activePanel == BottomPanel.FREE_DISTORT_PRO_EDIT) {
            QuadPerspectiveOverlay(
                canvasView = s.canvasViewRef,
                cameraTick = s.cameraTick,
                corners = s.freeDistortQuad,
                accentColor = Color(0xFFF59E0B),
                isVpCloneMode = false,
                vpPickingSource = false,
                vpCloneSource = null,
                vpCloneStrokes = emptyList(),
                onCornerMove = { idx, nx, ny ->
                    if (idx in s.freeDistortQuad.indices) {
                        val copy = s.freeDistortQuad.toMutableList()
                        copy[idx] = nx to ny
                        s.freeDistortQuad = copy
                    }
                },
                onVpSetSource = { _, _ -> },
                onVpCloneStrokeStart = { _, _ -> },
                onVpCloneStrokeAppend = { _, _ -> }
            )
        }

        // v2.9.10 Color to Alpha Tap-on-Canvas Eyedropper Overlay
        if (s.activePanel == BottomPanel.COLOR_TO_ALPHA_PRO_EDIT && s.c2aPickingColor) {
            val view = s.canvasViewRef
            val cDocW = (state.docInfo?.width ?: 2048u).toFloat().coerceAtLeast(1f)
            val cDocH = (state.docInfo?.height ?: 2048u).toFloat().coerceAtLeast(1f)
            if (view != null) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(view, cDocW, cDocH) {
                            awaitPointerEventScope {
                                while (true) {
                                    val down = awaitFirstDown(requireUnconsumed = false)
                                    down.consume()
                                    val (dx, dy) = view.screenToDoc(down.position.x, down.position.y)
                                    vm.sampleColorAtNorm((dx / cDocW).coerceIn(0f, 1f), (dy / cDocH).coerceIn(0f, 1f)) { info ->
                                        s.c2aColorHex = String.format("#%02X%02X%02X", info.r.toInt(), info.g.toInt(), info.b.toInt())
                                        s.c2aPickingColor = false
                                    }
                                }
                            }
                        }
                )
            }
        }

        // v2.9.10 Tilt-Shift / Iris Blur Interactive Focus Handle Overlay
        if (s.activePanel == BottomPanel.TILT_IRIS_PRO_EDIT) {
            val tiW = (state.docInfo?.width ?: 2048u).toFloat().coerceAtLeast(1f)
            val tiH = (state.docInfo?.height ?: 2048u).toFloat().coerceAtLeast(1f)
            BlurFocusHandleOverlay(
                canvasView = s.canvasViewRef,
                cameraTick = s.cameraTick,
                docW = tiW,
                docH = tiH,
                mode = s.tiMode,
                centerXNorm = s.tiCenterXNorm,
                centerYNorm = s.tiCenterYNorm,
                radiusNorm = s.tiRadiusNorm,
                angleDeg = s.tiAngleDeg,
                onUpdate = { cx, cy, rad, ang ->
                    s.tiCenterXNorm = cx
                    s.tiCenterYNorm = cy
                    s.tiRadiusNorm = rad
                    s.tiAngleDeg = ang
                }
            )
        }

        // Parça 10 Live Symmetry & Mandala Axis Guide Overlay (touch-transparent while painting!)
        val symDrawingActive = s.activePanel == BottomPanel.SYMMETRY_PRO_EDIT ||
            s.activePanel == BottomPanel.DRAW_MENU ||
            s.activePanel == BottomPanel.RETOUCH_MENU ||
            state.activeTool != ActiveTool.NONE
        if (s.symMode != "off" && s.symShowGuide && symDrawingActive) {
            val symDocW = (state.docInfo?.width ?: 2048u).toFloat()
            val symDocH = (state.docInfo?.height ?: 2048u).toFloat()
            SymmetryGuideOverlay(
                canvasView = s.canvasViewRef,
                cameraTick = s.cameraTick,
                docW = symDocW,
                docH = symDocH,
                mode = s.symMode,
                centerXNorm = s.symCenterXNorm,
                centerYNorm = s.symCenterYNorm,
                rotationDeg = s.symRotationDeg,
                segments = s.symSegments,
                draggable = s.activePanel == BottomPanel.SYMMETRY_PRO_EDIT,
                onCenterDragged = { nx, ny ->
                    s.symCenterXNorm = nx
                    s.symCenterYNorm = ny
                    vm.applySymmetryPro(
                        mode = s.symMode,
                        centerX = nx * symDocW,
                        centerY = ny * symDocH,
                        rotationDeg = s.symRotationDeg,
                        segments = s.symSegments
                    )
                }
            )
        }


        // v2.9.16 Interactive Vector Node Editor Overlay
        if (s.activePanel == BottomPanel.VECTOR_NODE_PRO_EDIT && s.vnKnots.isNotEmpty()) {
            VectorNodeOverlay(
                canvasView = s.canvasViewRef,
                cameraTick = s.cameraTick,
                knots = s.vnKnots,
                selectedSubpath = s.vnSelectedSubpath,
                selectedKnot = s.vnSelectedKnot,
                onSelectKnot = { sp, kn ->
                    s.vnSelectedSubpath = sp
                    s.vnSelectedKnot = kn
                },
                onMoveKnotCommit = { sp, kn, dx, dy ->
                    vm.vectorMoveAnchorPro(sp, kn, dx, dy) {
                        vm.loadActiveVectorPathAsync { src, knots ->
                            s.vnSource = src
                            s.vnKnots = knots
                        }
                    }
                },
                onMoveHandleCommit = { sp, kn, handle, tx, ty ->
                    vm.vectorMoveHandlePro(sp, kn, handle, tx, ty) {
                        vm.loadActiveVectorPathAsync { src, knots ->
                            s.vnSource = src
                            s.vnKnots = knots
                        }
                    }
                }
            )
        }

        // Parça 8: Design Grid, Custom Guides & Live Pen Bezier Path Overlay
        Parca8CanvasOverlays(
            canvasView = s.canvasViewRef,
            cameraTick = s.cameraTick,
            docW = (state.docInfo?.width ?: 2048u).toFloat(),
            docH = (state.docInfo?.height ?: 2048u).toFloat(),
            gridEnabled = s.designGridEnabled,
            gridDivisions = s.designGridDivisions,
            vGuides = s.customVGuides,
            hGuides = s.customHGuides,
            penModeActive = s.activePanel == BottomPanel.PEN_PATH_PRO_EDIT,
            penPoints = s.penPathPoints,
            penClosed = s.penPathClosed
        )

        // Live Selection Box & Active Selection Indicator
        s.selectPreviewRect?.let { r ->
            Canvas(modifier = Modifier.fillMaxSize()) {
                val left = min(r[0], r[2])
                val top = min(r[1], r[3])
                val w = kotlin.math.abs(r[2] - r[0])
                val h = kotlin.math.abs(r[3] - r[1])
                if (state.selectEllipse) {
                    drawOval(
                        color = Color(0xFF4F9CFF),
                        topLeft = Offset(left, top),
                        size = Size(w, h),
                        style = Stroke(width = 3f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(12f, 8f)))
                    )
                } else {
                    drawRect(
                        color = Color(0xFF4F9CFF),
                        topLeft = Offset(left, top),
                        size = Size(w, h),
                        style = Stroke(width = 3f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(12f, 8f)))
                    )
                }
            }
        }
        // Active selection pixel mask & organic contour are rendered at 60 FPS directly in blit.wgsl
        // Clone Stamp Source Crosshair
        if (state.activeTool == ActiveTool.CLONE_STAMP || state.activeTool == ActiveTool.HEALING_BRUSH) {
            state.cloneSourceDoc?.let { (cx, cy) ->
                val view = s.canvasViewRef
                if (view != null) {
                    val _tick = s.cameraTick
                    val (sx, sy) = view.docToScreen(cx, cy)
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        drawCircle(color = Color(0xFF2ED573), radius = 14f, center = Offset(sx, sy), style = Stroke(width = 2.5f))
                        drawLine(Color(0xFF2ED573), Offset(sx - 20f, sy), Offset(sx + 20f, sy), strokeWidth = 2.5f)
                        drawLine(Color(0xFF2ED573), Offset(sx, sy - 20f), Offset(sx, sy + 20f), strokeWidth = 2.5f)
                    }
                }
            }
        }

        // Live Brush Size Preview Circle in center of screen when dragging Boyut slider
        if (s.showBrushSizeCircle) {
            val z = s.canvasViewRef?.getCurrentZoom() ?: 1f
            val rPx = (state.brushSize * z * 0.5f).coerceIn(4f, 260f)
            Canvas(modifier = Modifier.fillMaxSize()) {
                val c = Offset(size.width * 0.5f, size.height * 0.42f)
                drawCircle(color = Color(0x334F9CFF), radius = rPx, center = c)
                drawCircle(color = Color.White, radius = rPx, center = c, style = Stroke(width = 2.5f))
            }
        }

        // Live Ruler Straight-Line Guide Overlay
        s.rulerPreview?.let { line ->
            Canvas(modifier = Modifier.fillMaxSize()) {
                val guideColor = if (line.isSnapped) Color(0xFF2ED573) else Color(0xFF4F9CFF)
                drawLine(
                    color = guideColor,
                    start = Offset(line.startX, line.startY),
                    end = Offset(line.endX, line.endY),
                    strokeWidth = 4f,
                    pathEffect = if (line.isSnapped) null else PathEffect.dashPathEffect(floatArrayOf(16f, 10f))
                )
                drawCircle(color = Color.White, radius = 8f, center = Offset(line.startX, line.startY))
                drawCircle(color = guideColor, radius = 8f, center = Offset(line.endX, line.endY))
            }
            val topStartBusyByHigherPriority = (directDragging || directHasPendingTransform) ||
                s.activePanel == BottomPanel.TEXT_EDIT || s.activePanel == BottomPanel.SHAPE_EDIT
            if (!topStartBusyByHigherPriority) {
                Surface(
                    modifier = Modifier
                        .align(Alignment.TopStart)
                        .statusBarsPadding()
                        .padding(top = topHudOffset, start = 12.dp, end = 160.dp)
                        .heightIn(min = 36.dp)
                        .widthIn(max = 172.dp),
                    shape = RoundedCornerShape(18.dp),
                    color = if (line.isSnapped) Color(0xDD1E462F) else Color(0xDD1A2333)
                ) {
                    Box(
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                        contentAlignment = Alignment.CenterStart
                    ) {
                        Text(
                            text = if (line.isSnapped) "Cetvel · ${line.angleDeg}° (Hizalandı)" else "Cetvel · ${line.angleDeg}°",
                            color = Color.White,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            softWrap = false,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                }
            }
        }

        // 60 FPS Dashed Mirror Axis Overlay with Finger Drag Handle
        if (s.activePanel == BottomPanel.MIRROR_EDIT) {
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            val viewRef = s.canvasViewRef
            val tick = s.cameraTick
            if (viewRef != null && tick >= 0) {
                val (p0, p1) = if (s.selectedMirrorMode.isVerticalAxis) {
                    val ax = docW * s.mirrorAxisRatio
                    viewRef.docToScreen(ax, 0f) to viewRef.docToScreen(ax, docH)
                } else {
                    val ay = docH * s.mirrorAxisRatio
                    viewRef.docToScreen(0f, ay) to viewRef.docToScreen(docW, ay)
                }
                val midX = (p0.first + p1.first) * 0.5f
                val midY = (p0.second + p1.second) * 0.5f
                Canvas(modifier = Modifier.fillMaxSize()) {
                    val dash = PathEffect.dashPathEffect(floatArrayOf(18f, 12f))
                    drawLine(
                        color = Color(0x99000000),
                        start = Offset(p0.first, p0.second),
                        end = Offset(p1.first, p1.second),
                        strokeWidth = 6f,
                        pathEffect = dash
                    )
                    drawLine(
                        color = Color.White,
                        start = Offset(p0.first, p0.second),
                        end = Offset(p1.first, p1.second),
                        strokeWidth = 3f,
                        pathEffect = dash
                    )
                    // Center drag handle ring so user knows they can drag right on the photo
                    drawCircle(color = Color(0xCC19191E), radius = 16f, center = Offset(midX, midY))
                    drawCircle(color = Color.White, radius = 16f, center = Offset(midX, midY), style = Stroke(width = 3f))
                    drawCircle(color = Color(0xFF4F9CFF), radius = 6f, center = Offset(midX, midY))
                }
            }
        }

        // Isolated 60 FPS Live Stroke Ribbon Trail (does NOT trigger StudioScreen recomposition!)
        RetouchTrailOverlay(
            trailPoints = s.retouchTrailPoints,
            activeTool = state.activeTool,
            brushSize = state.brushSize,
            zoomProvider = { s.canvasViewRef?.getCurrentZoom() ?: 1f }
        )
        val canShowAnglePill = !focusMode && !s.showLayers && !s.showHistoryDrawer && !s.showOpenMenu && !s.showExportProDialog && s.activeWorkspaceV2 == null
        if (s.activePanel == BottomPanel.TEXT_EDIT && canShowAnglePill) {
            val degInt = s.textRotationDeg.roundToInt()
            val isLevel = degInt == 0 || degInt == 90 || degInt == -90 || degInt == 180 || degInt == -180
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .padding(top = topHudOffset, start = 12.dp, end = 160.dp),
                contentAlignment = Alignment.TopStart
            ) {
                Surface(
                    shape = RoundedCornerShape(18.dp),
                    color = if (isLevel) Color(0xE6143326) else Color(0xE6141720),
                    border = androidx.compose.foundation.BorderStroke(1.dp, if (isLevel) Color(0xFF10B981) else Color(0x55FFFFFF)),
                    modifier = Modifier
                        .heightIn(min = 36.dp)
                        .widthIn(max = 172.dp)
                ) {
                    Box(
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                        contentAlignment = Alignment.CenterStart
                    ) {
                        Text(
                            text = if (isLevel) "Açı: ${degInt}° (Düz ✓) • ${s.textSizePx.roundToInt()}px" else "Açı: ${degInt}° • ${s.textSizePx.roundToInt()}px",
                            color = if (isLevel) Color(0xFF6EE7B7) else Color.White,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            softWrap = false,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                }
            }
        }
        // Fix #5 (v2.8.1): Show symmetry axis guides ONLY while actively in Draw/Brush/Pencil/Eraser mode!
        if (state.symmetryMode != "off" && (s.activePanel == BottomPanel.DRAW_MENU || state.activeTool in setOf(ActiveTool.BRUSH, ActiveTool.PENCIL, ActiveTool.ERASER, ActiveTool.MIXER_BRUSH, ActiveTool.COLOR_REPLACE))) {
            SymmetryAxisOverlay(
                mode = state.symmetryMode,
                canvasViewRef = s.canvasViewRef,
                docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat(),
                docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat(),
                cameraTick = s.cameraTick
            )
        }

        // v2.9.90 Root-Fixed Crop Physics (Zero Auto-Zoom, Signed Projection, Dynamic Hit Area, Outer Pan)
        if (s.activePanel == BottomPanel.CROP_RATIO_EDIT) {
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            val viewRef = s.canvasViewRef
            val tick = s.cameraTick
            val cropHaptic = androidx.compose.ui.platform.LocalHapticFeedback.current
            val outerHitPx = with(density) { 52.dp.toPx() }
            val minCornerInnerPx = with(density) { 18.dp.toPx() }
            val minEdgeInnerPx = with(density) { 14.dp.toPx() }
            if (viewRef != null && tick >= 0) {
                val (sx0, sy0) = viewRef.docToScreen(docW * s.cropNormL, docH * s.cropNormT)
                val (sx1, sy1) = viewRef.docToScreen(docW * s.cropNormR, docH * s.cropNormB)
                val left = min(sx0, sx1)
                val top = min(sy0, sy1)
                val boxW = abs(sx1 - sx0)
                val boxH = abs(sy1 - sy0)
                Canvas(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(docW, docH, s.cropFreeMode, s.selectedCropPreset, outerHitPx) {
                            awaitPointerEventScope {
                                while (true) {
                                    val firstDown = awaitFirstDown(requireUnconsumed = false)
                                    val pos0 = firstDown.position
                                    val (curX0, curY0) = viewRef.docToScreen(docW * s.cropNormL, docH * s.cropNormT)
                                    val (curX1, curY1) = viewRef.docToScreen(docW * s.cropNormR, docH * s.cropNormB)
                                    val cL = min(curX0, curX1)
                                    val cT = min(curY0, curY1)
                                    val cR = kotlin.math.max(curX0, curX1)
                                    val cB = kotlin.math.max(curY0, curY1)
                                    val curW = (cR - cL).coerceAtLeast(1f)
                                    val curH = (cB - cT).coerceAtLeast(1f)
                                    val isInsideBox = pos0.x in cL..cR && pos0.y in cT..cB
                                    val cornerHit = if (isInsideBox) {
                                        min(outerHitPx, min(curW, curH) * 0.28f).coerceAtLeast(minCornerInnerPx)
                                    } else {
                                        outerHitPx
                                    }
                                    val edgeBand = if (isInsideBox) {
                                        min(outerHitPx * 0.65f, min(curW, curH) * 0.20f).coerceAtLeast(minEdgeInnerPx)
                                    } else {
                                        outerHitPx * 0.80f
                                    }
                                    val midX = (cL + cR) * 0.5f
                                    val midY = (cT + cB) * 0.5f
                                    val corners = listOf(Offset(cL, cT), Offset(cR, cT), Offset(cR, cB), Offset(cL, cB))
                                    val edges = listOf(
                                        5 to Offset(midX, cT),
                                        6 to Offset(cR, midY),
                                        7 to Offset(midX, cB),
                                        8 to Offset(cL, midY)
                                    )
                                    var bestTarget = -1
                                    var bestDist = cornerHit
                                    corners.forEachIndexed { i, c ->
                                        val d = kotlin.math.hypot((pos0.x - c.x).toDouble(), (pos0.y - c.y).toDouble()).toFloat()
                                        if (d < bestDist) { bestDist = d; bestTarget = i }
                                    }
                                    if (bestTarget == -1) {
                                        var bestEdgeDist = edgeBand
                                        edges.forEach { (id, pt) ->
                                            val d = kotlin.math.hypot((pos0.x - pt.x).toDouble(), (pos0.y - pt.y).toDouble()).toFloat()
                                            if (d < bestEdgeDist) { bestEdgeDist = d; bestTarget = id }
                                        }
                                        if (bestTarget == -1) {
                                            val dTop = if (pos0.x in (cL - edgeBand)..(cR + edgeBand)) abs(pos0.y - cT) else Float.MAX_VALUE
                                            val dRight = if (pos0.y in (cT - edgeBand)..(cB + edgeBand)) abs(pos0.x - cR) else Float.MAX_VALUE
                                            val dBottom = if (pos0.x in (cL - edgeBand)..(cR + edgeBand)) abs(pos0.y - cB) else Float.MAX_VALUE
                                            val dLeft = if (pos0.y in (cT - edgeBand)..(cB + edgeBand)) abs(pos0.x - cL) else Float.MAX_VALUE
                                            val minE = min(min(dTop, dRight), min(dBottom, dLeft))
                                            if (minE < edgeBand) {
                                                bestTarget = when (minE) {
                                                    dTop -> 5
                                                    dRight -> 6
                                                    dBottom -> 7
                                                    else -> 8
                                                }
                                            }
                                        }
                                    }
                                    val (dx0, dy0) = viewRef.screenToDoc(pos0.x, pos0.y)
                                    var lastDocX = dx0
                                    var lastDocY = dy0
                                    var lastScreenX = pos0.x
                                    var lastScreenY = pos0.y
                                    val dragTarget = when {
                                        bestTarget in 0..3 || bestTarget in 5..8 -> bestTarget
                                        isInsideBox -> 4
                                        else -> -1
                                    }
                                    if (dragTarget in 0..3 || dragTarget in 5..8) {
                                        cropHaptic.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                                    }
                                    val handleDocX = when (dragTarget) {
                                        0, 3, 8 -> s.cropNormL * docW
                                        1, 2, 6 -> s.cropNormR * docW
                                        else -> dx0
                                    }
                                    val handleDocY = when (dragTarget) {
                                        0, 1, 5 -> s.cropNormT * docH
                                        2, 3, 7 -> s.cropNormB * docH
                                        else -> dy0
                                    }
                                    val grabOffsetDocX = dx0 - handleDocX
                                    val grabOffsetDocY = dy0 - handleDocY
                                    var pinchActive = false
                                    var prevDist = 0f
                                    var prevCentroid = Offset.Zero

                                    while (true) {
                                        val ev = awaitPointerEvent()
                                        val pressed = ev.changes.filter { it.pressed }
                                        if (pressed.isEmpty()) break
                                        if (pressed.size >= 2) {
                                            val p0 = pressed[0].position
                                            val p1 = pressed[1].position
                                            val dist = kotlin.math.hypot((p1.x - p0.x).toDouble(), (p1.y - p0.y).toDouble()).toFloat().coerceAtLeast(1f)
                                            val centroid = Offset((p0.x + p1.x) * 0.5f, (p0.y + p1.y) * 0.5f)
                                            if (pinchActive && prevDist > 1f) {
                                                val zf = (dist / prevDist).coerceIn(0.85f, 1.18f)
                                                viewRef.applyExternalPinchPan(zf, centroid.x - prevCentroid.x, centroid.y - prevCentroid.y, centroid.x, centroid.y)
                                            }
                                            prevDist = dist
                                            prevCentroid = centroid
                                            pinchActive = true
                                            pressed.forEach { it.consume() }
                                        } else if (!pinchActive && dragTarget == -1) {
                                            val ch = pressed[0]
                                            ch.consume()
                                            val panDx = ch.position.x - lastScreenX
                                            val panDy = ch.position.y - lastScreenY
                                            lastScreenX = ch.position.x
                                            lastScreenY = ch.position.y
                                            if (abs(panDx) > 0.25f || abs(panDy) > 0.25f) {
                                                viewRef.applyExternalPinchPan(1f, panDx, panDy, ch.position.x, ch.position.y)
                                            }
                                        } else if (!pinchActive) {
                                            val ch = pressed[0]
                                            ch.consume()
                                            val (dx, dy) = viewRef.screenToDoc(ch.position.x, ch.position.y)
                                            val minFrac = 0.08f
                                            val lockedRatio = if (s.cropFreeMode) null else (s.selectedCropPreset.ratio ?: (docW / docH.coerceAtLeast(1f)))
                                            if (dragTarget == 4) {
                                                val dnx = (dx - lastDocX) / docW
                                                val dny = (dy - lastDocY) / docH
                                                lastDocX = dx
                                                lastDocY = dy
                                                val wFrac = s.cropNormR - s.cropNormL
                                                val hFrac = s.cropNormB - s.cropNormT
                                                val nl = (s.cropNormL + dnx).coerceIn(0f, (1f - wFrac).coerceAtLeast(0f))
                                                val nt = (s.cropNormT + dny).coerceIn(0f, (1f - hFrac).coerceAtLeast(0f))
                                                s.cropNormL = nl; s.cropNormR = nl + wFrac
                                                s.cropNormT = nt; s.cropNormB = nt + hFrac
                                            } else {
                                                val adjX = dx - grabOffsetDocX
                                                val adjY = dy - grabOffsetDocY
                                                val nx = (adjX / docW).coerceIn(0f, 1f)
                                                val ny = (adjY / docH).coerceIn(0f, 1f)
                                                if (lockedRatio == null) {
                                                    when (dragTarget) {
                                                        0 -> { s.cropNormL = nx.coerceAtMost(s.cropNormR - minFrac); s.cropNormT = ny.coerceAtMost(s.cropNormB - minFrac) }
                                                        1 -> { s.cropNormR = nx.coerceAtLeast(s.cropNormL + minFrac); s.cropNormT = ny.coerceAtMost(s.cropNormB - minFrac) }
                                                        2 -> { s.cropNormR = nx.coerceAtLeast(s.cropNormL + minFrac); s.cropNormB = ny.coerceAtLeast(s.cropNormT + minFrac) }
                                                        3 -> { s.cropNormL = nx.coerceAtMost(s.cropNormR - minFrac); s.cropNormB = ny.coerceAtLeast(s.cropNormT + minFrac) }
                                                        5 -> { s.cropNormT = ny.coerceAtMost(s.cropNormB - minFrac) }
                                                        6 -> { s.cropNormR = nx.coerceAtLeast(s.cropNormL + minFrac) }
                                                        7 -> { s.cropNormB = ny.coerceAtLeast(s.cropNormT + minFrac) }
                                                        8 -> { s.cropNormL = nx.coerceAtMost(s.cropNormR - minFrac) }
                                                    }
                                                } else if (dragTarget in 0..3) {
                                                    val anchorX = if (dragTarget == 0 || dragTarget == 3) s.cropNormR * docW else s.cropNormL * docW
                                                    val anchorY = if (dragTarget == 0 || dragTarget == 1) s.cropNormB * docH else s.cropNormT * docH
                                                    val signedW = if (dragTarget == 0 || dragTarget == 3) (anchorX - adjX) else (adjX - anchorX)
                                                    val signedH = if (dragTarget == 0 || dragTarget == 1) (anchorY - adjY) else (adjY - anchorY)
                                                    val projW = ((signedW + signedH * lockedRatio) * 0.5f).coerceAtLeast(docW * minFrac)
                                                    val projH = (projW / lockedRatio).coerceAtLeast(docH * minFrac)
                                                    val maxW = if (dragTarget == 0 || dragTarget == 3) anchorX else (docW - anchorX)
                                                    val maxH = if (dragTarget == 0 || dragTarget == 1) anchorY else (docH - anchorY)
                                                    val scaleFit = min(1f, min(maxW / projW.coerceAtLeast(1f), maxH / projH.coerceAtLeast(1f)))
                                                    val fw = (projW * scaleFit) / docW
                                                    val fh = (projH * scaleFit) / docH
                                                    when (dragTarget) {
                                                        0 -> { s.cropNormL = (s.cropNormR - fw).coerceIn(0f, 1f); s.cropNormT = (s.cropNormB - fh).coerceIn(0f, 1f) }
                                                        1 -> { s.cropNormR = (s.cropNormL + fw).coerceIn(0f, 1f); s.cropNormT = (s.cropNormB - fh).coerceIn(0f, 1f) }
                                                        2 -> { s.cropNormR = (s.cropNormL + fw).coerceIn(0f, 1f); s.cropNormB = (s.cropNormT + fh).coerceIn(0f, 1f) }
                                                        3 -> { s.cropNormL = (s.cropNormR - fw).coerceIn(0f, 1f); s.cropNormB = (s.cropNormT + fh).coerceIn(0f, 1f) }
                                                    }
                                                } else {
                                                    // Locked-aspect edge drag with signed distance (never flips across opposite edge)
                                                    when (dragTarget) {
                                                        5, 7 -> {
                                                            val anchorY = if (dragTarget == 5) s.cropNormB * docH else s.cropNormT * docH
                                                            val maxH = if (dragTarget == 5) anchorY else (docH - anchorY)
                                                            val centerX = (s.cropNormL + s.cropNormR) * 0.5f * docW
                                                            val maxW = min(centerX, docW - centerX) * 2f
                                                            val signedH = (if (dragTarget == 5) (anchorY - adjY) else (adjY - anchorY)).coerceAtLeast(docH * minFrac)
                                                            val rawW = (signedH * lockedRatio).coerceAtLeast(docW * minFrac)
                                                            val scaleFit = min(1f, min(maxW / rawW.coerceAtLeast(1f), maxH / signedH.coerceAtLeast(1f)))
                                                            val fw = (rawW * scaleFit) / docW
                                                            val fh = (signedH * scaleFit) / docH
                                                            val cnx = (s.cropNormL + s.cropNormR) * 0.5f
                                                            s.cropNormL = (cnx - fw * 0.5f).coerceIn(0f, (1f - fw).coerceAtLeast(0f))
                                                            s.cropNormR = (s.cropNormL + fw).coerceIn(0f, 1f)
                                                            if (dragTarget == 5) s.cropNormT = (s.cropNormB - fh).coerceIn(0f, 1f)
                                                            else s.cropNormB = (s.cropNormT + fh).coerceIn(0f, 1f)
                                                        }
                                                        6, 8 -> {
                                                            val anchorX = if (dragTarget == 8) s.cropNormR * docW else s.cropNormL * docW
                                                            val maxW = if (dragTarget == 8) anchorX else (docW - anchorX)
                                                            val centerY = (s.cropNormT + s.cropNormB) * 0.5f * docH
                                                            val maxH = min(centerY, docH - centerY) * 2f
                                                            val signedW = (if (dragTarget == 8) (anchorX - adjX) else (adjX - anchorX)).coerceAtLeast(docW * minFrac)
                                                            val rawH = (signedW / lockedRatio).coerceAtLeast(docH * minFrac)
                                                            val scaleFit = min(1f, min(maxW / signedW.coerceAtLeast(1f), maxH / rawH.coerceAtLeast(1f)))
                                                            val fw = (signedW * scaleFit) / docW
                                                            val fh = (rawH * scaleFit) / docH
                                                            val cny = (s.cropNormT + s.cropNormB) * 0.5f
                                                            s.cropNormT = (cny - fh * 0.5f).coerceIn(0f, (1f - fh).coerceAtLeast(0f))
                                                            s.cropNormB = (s.cropNormT + fh).coerceIn(0f, 1f)
                                                            if (dragTarget == 8) s.cropNormL = (s.cropNormR - fw).coerceIn(0f, 1f)
                                                            else s.cropNormR = (s.cropNormL + fw).coerceIn(0f, 1f)
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        })
                ) {
                    val dim = Color(0x88000000)
                    drawRect(dim, topLeft = Offset(0f, 0f), size = Size(size.width, top.coerceAtLeast(0f)))
                    drawRect(dim, topLeft = Offset(0f, top + boxH), size = Size(size.width, (size.height - top - boxH).coerceAtLeast(0f)))
                    drawRect(dim, topLeft = Offset(0f, top), size = Size(left.coerceAtLeast(0f), boxH))
                    drawRect(dim, topLeft = Offset(left + boxW, top), size = Size((size.width - left - boxW).coerceAtLeast(0f), boxH))
                    val gridColor = Color(0x66FFFFFF)
                    when (s.cropGridMode) {
                        "thirds" -> {
                            for (i in 1..2) {
                                val gx = left + boxW * (i / 3f)
                                val gy = top + boxH * (i / 3f)
                                drawLine(gridColor, Offset(gx, top), Offset(gx, top + boxH), strokeWidth = 1.5f)
                                drawLine(gridColor, Offset(left, gy), Offset(left + boxW, gy), strokeWidth = 1.5f)
                            }
                        }
                        "golden" -> {
                            listOf(0.382f, 0.618f).forEach { r ->
                                val gx = left + boxW * r
                                val gy = top + boxH * r
                                drawLine(gridColor, Offset(gx, top), Offset(gx, top + boxH), strokeWidth = 1.5f)
                                drawLine(gridColor, Offset(left, gy), Offset(left + boxW, gy), strokeWidth = 1.5f)
                            }
                        }
                        "diagonal" -> {
                            drawLine(gridColor, Offset(left, top), Offset(left + boxW, top + boxH), strokeWidth = 1.5f)
                            drawLine(gridColor, Offset(left + boxW, top), Offset(left, top + boxH), strokeWidth = 1.5f)
                        }
                        else -> Unit
                    }
                    drawRect(color = Color(0xDDFFFFFF), topLeft = Offset(left, top), size = Size(boxW, boxH), style = Stroke(width = 2.5f))
                    // Google Photos-style thick white L-shaped corner brackets
                    val armLen = min(46f, min(boxW, boxH) * 0.28f).coerceAtLeast(14f)
                    val bracketStroke = 9f
                    val rEdge = left + boxW
                    val bEdge = top + boxH
                    // Top-Left L
                    drawLine(Color.White, Offset(left, top), Offset(left + armLen, top), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    drawLine(Color.White, Offset(left, top), Offset(left, top + armLen), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    // Top-Right L
                    drawLine(Color.White, Offset(rEdge, top), Offset(rEdge - armLen, top), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    drawLine(Color.White, Offset(rEdge, top), Offset(rEdge, top + armLen), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    // Bottom-Right L
                    drawLine(Color.White, Offset(rEdge, bEdge), Offset(rEdge - armLen, bEdge), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    drawLine(Color.White, Offset(rEdge, bEdge), Offset(rEdge, bEdge - armLen), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    // Bottom-Left L
                    drawLine(Color.White, Offset(left, bEdge), Offset(left + armLen, bEdge), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    drawLine(Color.White, Offset(left, bEdge), Offset(left, bEdge - armLen), strokeWidth = bracketStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    // 4 short white edge midpoint bars
                    val hBarHalf = min(22f, boxW * 0.14f).coerceAtLeast(8f)
                    val vBarHalf = min(22f, boxH * 0.14f).coerceAtLeast(8f)
                    val midX = left + boxW * 0.5f
                    val midY = top + boxH * 0.5f
                    val edgeStroke = 7f
                    drawLine(Color.White, Offset(midX - hBarHalf, top), Offset(midX + hBarHalf, top), strokeWidth = edgeStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    drawLine(Color.White, Offset(midX - hBarHalf, bEdge), Offset(midX + hBarHalf, bEdge), strokeWidth = edgeStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    drawLine(Color.White, Offset(left, midY - vBarHalf), Offset(left, midY + vBarHalf), strokeWidth = edgeStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                    drawLine(Color.White, Offset(rEdge, midY - vBarHalf), Offset(rEdge, midY + vBarHalf), strokeWidth = edgeStroke, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                }
            }
        }

        // Clean loading indicator while decoding/baking heavy 12MP images
        if (state.isBusy) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color(0x66111217)),
                contentAlignment = Alignment.Center
            ) {
                Surface(
                    shape = RoundedCornerShape(18.dp),
                    color = Color(0xEE1E2028),
                    tonalElevation = 10.dp
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 20.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(20.dp),
                            strokeWidth = 2.5.dp,
                            color = MaterialTheme.colorScheme.primary
                        )
                        Text("İşleniyor...", color = Color.White, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                        TextButton(
                            onClick = { vm.cancelActiveJobsPro() },
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                        ) {
                            Text("İptal", color = Color(0xFFFF8A8A), fontSize = 12.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                }
            }
        }

        // Live Retouch brush ring indicator while dragging
        s.retouchCursor?.let { (cx, cy) ->
            val zoom = s.canvasViewRef?.getCurrentZoom() ?: 1f
            val rPx = (state.brushSize * 0.5f * zoom).coerceIn(10f, 180f)
            Canvas(modifier = Modifier.fillMaxSize()) {
                drawCircle(color = Color(0x88000000), radius = rPx + 2f, center = Offset(cx, cy), style = Stroke(width = 4f))
                drawCircle(color = Color.White, radius = rPx, center = Offset(cx, cy), style = Stroke(width = 2.5f))
            }
        }

        // 60 FPS Live Draggable Text Preview overlay
        // Interactive 60 FPS Full-Canvas Draggable Tone Curve Overlay (toggled by tapping the mini curve box)
        if (s.activePanel == BottomPanel.CURVES_LIVE && s.curveOverlayExpanded) {
            val view = s.canvasViewRef
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            if (view != null) {
                val _tick = s.cameraTick
                val (rawL, rawT) = view.docToScreen(0f, 0f)
                val (rawR, rawB) = view.docToScreen(docW, docH)
                val boxL = min(rawL, rawR)
                val boxR = kotlin.math.max(rawL, rawR)
                val boxT = min(rawT, rawB)
                val boxB = kotlin.math.max(rawT, rawB)
                val boxW = (boxR - boxL).coerceAtLeast(120f)
                val boxH = (boxB - boxT).coerceAtLeast(120f)

                fun evalMonotoneCurve(x: Float, pts: List<Pair<Float, Float>>): Float {
                    if (pts.isEmpty()) return x.coerceIn(0f, 1f)
                    if (pts.size == 1) return pts[0].second.coerceIn(0f, 1f)
                    val sorted = pts.sortedBy { it.first }
                    if (x <= sorted.first().first) return sorted.first().second.coerceIn(0f, 1f)
                    if (x >= sorted.last().first) return sorted.last().second.coerceIn(0f, 1f)
                    val n = sorted.size
                    val sec = FloatArray(n - 1)
                    for (i in 0 until n - 1) {
                        val dx = (sorted[i + 1].first - sorted[i].first).coerceAtLeast(1e-4f)
                        sec[i] = (sorted[i + 1].second - sorted[i].second) / dx
                    }
                    val tang = FloatArray(n)
                    tang[0] = sec[0]
                    tang[n - 1] = sec[n - 2]
                    for (i in 1 until n - 1) {
                        tang[i] = if (sec[i - 1] * sec[i] <= 0f) 0f else (sec[i - 1] + sec[i]) * 0.5f
                    }
                    var seg = 0
                    while (seg < n - 2 && x > sorted[seg + 1].first) seg++
                    val x0 = sorted[seg].first
                    val x1 = sorted[seg + 1].first
                    val dx = (x1 - x0).coerceAtLeast(1e-4f)
                    val t = ((x - x0) / dx).coerceIn(0f, 1f)
                    val t2 = t * t
                    val t3 = t2 * t
                    val h00 = 2f * t3 - 3f * t2 + 1f
                    val h10 = t3 - 2f * t2 + t
                    val h01 = -2f * t3 + 3f * t2
                    val h11 = t3 - t2
                    return (h00 * sorted[seg].second + h10 * dx * tang[seg] + h01 * sorted[seg + 1].second + h11 * dx * tang[seg + 1]).coerceIn(0f, 1f)
                }

                fun nodeScreen(pt: Pair<Float, Float>): Offset =
                    Offset(boxL + pt.first * boxW, boxB - pt.second * boxH)

                val chColor = when (s.curveChannelIdx) {
                    1 -> Color(0xFFFF5252)
                    2 -> Color(0xFF4ADE80)
                    3 -> Color(0xFF60A5FA)
                    else -> Color.White
                }
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(boxL, boxT, boxW, boxH, s.curveChannelIdx, s.curveEyedropperMode) {
                            detectDragGestures(
                                onDragStart = { pos ->
                                    if (s.curveEyedropperMode in 1..3 && pos.x in boxL..boxR && pos.y in boxT..boxB) {
                                        val nx = ((pos.x - boxL) / boxW).coerceIn(0f, 1f)
                                        val ny = ((pos.y - boxT) / boxH).coerceIn(0f, 1f)
                                        val mode = s.curveEyedropperMode
                                        vm.sampleColorAtNorm(nx, ny) { info ->
                                            s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                                            s.curveRedoStack = emptyList()
                                            val lum = (info.luma.toInt() / 255f).coerceIn(0.02f, 0.98f)
                                            when (mode) {
                                                1 -> { // Black point
                                                    val pts = s.curveRgbNodes.toMutableList()
                                                    pts[0] = (lum.coerceAtMost(0.45f)) to 0f
                                                    s.curveRgbNodes = pts.sortedBy { it.first }
                                                }
                                                2 -> { // Gray point (neutralize R/G/B toward luma)
                                                    val rIn = (info.r.toInt() / 255f).coerceIn(0.05f, 0.95f)
                                                    val gIn = (info.g.toInt() / 255f).coerceIn(0.05f, 0.95f)
                                                    val bIn = (info.b.toInt() / 255f).coerceIn(0.05f, 0.95f)
                                                    s.curveRedNodes = listOf(0f to 0f, rIn to lum, 1f to 1f)
                                                    s.curveGreenNodes = listOf(0f to 0f, gIn to lum, 1f to 1f)
                                                    s.curveBlueNodes = listOf(0f to 0f, bIn to lum, 1f to 1f)
                                                }
                                                3 -> { // White point
                                                    val pts = s.curveRgbNodes.toMutableList()
                                                    pts[pts.lastIndex] = (lum.coerceAtLeast(0.55f)) to 1f
                                                    s.curveRgbNodes = pts.sortedBy { it.first }
                                                }
                                            }
                                            s.curveEyedropperMode = 0
                                            vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                                            vm.refreshHistogram(force = true)
                                        }
                                        s.draggingCurveNode = -1
                                        return@detectDragGestures
                                    }

                                    val nodes = s.activeCurveNodes()
                                    var bestIdx = -1
                                    var bestDist = 96f
                                    nodes.forEachIndexed { i, pt ->
                                        val sp = nodeScreen(pt)
                                        val d = kotlin.math.hypot((pos.x - sp.x).toDouble(), (pos.y - sp.y).toDouble()).toFloat()
                                        if (d < bestDist) {
                                            bestDist = d
                                            bestIdx = i
                                        }
                                    }
                                    if (bestIdx == -1 && pos.x in (boxL - 28f)..(boxR + 28f) && pos.y in (boxT - 28f)..(boxB + 28f)) {
                                        // Insert a new arbitrary control point (up to 16)
                                        val nx = ((pos.x - boxL) / boxW).coerceIn(0.03f, 0.97f)
                                        val ny = ((boxB - pos.y) / boxH).coerceIn(0f, 1f)
                                        if (nodes.size < 16) {
                                            s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                                            s.curveRedoStack = emptyList()
                                            val updated = (nodes + (nx to ny)).sortedBy { it.first }
                                            s.setActiveCurveNodes(updated)
                                            bestIdx = updated.indexOfFirst { kotlin.math.abs(it.first - nx) < 0.002f && kotlin.math.abs(it.second - ny) < 0.002f }
                                            vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                                        }
                                    } else if (bestIdx >= 0) {
                                        s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                                        s.curveRedoStack = emptyList()
                                    }
                                    s.draggingCurveNode = bestIdx
                                    s.curveSelectedNodeIdx = bestIdx
                                },
                                onDragEnd = {
                                    s.draggingCurveNode = -1
                                    vm.refreshHistogram(force = true)
                                },
                                onDragCancel = { s.draggingCurveNode = -1 },
                                onDrag = { change, _ ->
                                    val idx = s.draggingCurveNode
                                    val nodes = s.activeCurveNodes()
                                    if (idx in nodes.indices) {
                                        change.consume()
                                        val ny = ((boxB - change.position.y) / boxH).coerceIn(0f, 1f)
                                        val nx = if (idx == 0) {
                                            ((change.position.x - boxL) / boxW).coerceIn(0f, (nodes[1].first - 0.03f).coerceAtLeast(0f))
                                        } else if (idx == nodes.lastIndex) {
                                            ((change.position.x - boxL) / boxW).coerceIn((nodes[idx - 1].first + 0.03f).coerceAtMost(1f), 1f)
                                        } else {
                                            val mid = (nodes[idx - 1].first + nodes[idx + 1].first) * 0.5f
                                            val lo = (nodes[idx - 1].first + 0.025f).coerceAtMost(mid)
                                            val hi = (nodes[idx + 1].first - 0.025f).coerceAtLeast(mid)
                                            ((change.position.x - boxL) / boxW).coerceIn(lo, hi)
                                        }
                                        val updated = nodes.toMutableList().apply { this[idx] = nx to ny }
                                        s.setActiveCurveNodes(updated)
                                        vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                                        vm.refreshHistogram()
                                    }
                                }
                            )
                        })
                ) {
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        // Live RGB / Luma Histogram directly behind the Curves grid (Madde 2)
                        val hist = state.histogram
                        if (hist != null && hist.luma.size >= 2) {
                            fun drawHistArea(bins: List<Float>, fill: Color) {
                                val hp = Path()
                                val step = boxW / (bins.size - 1).toFloat()
                                hp.moveTo(boxL, boxB)
                                bins.forEachIndexed { i, v ->
                                    hp.lineTo(boxL + i * step, boxB - v.coerceIn(0f, 1f) * boxH * 0.42f)
                                }
                                hp.lineTo(boxR, boxB)
                                hp.close()
                                drawPath(hp, color = fill)
                            }
                            when (s.curveChannelIdx) {
                                1 -> drawHistArea(hist.red, Color(0x38FF5252))
                                2 -> drawHistArea(hist.green, Color(0x384ADE80))
                                3 -> drawHistArea(hist.blue, Color(0x3860A5FA))
                                else -> {
                                    drawHistArea(hist.red, Color(0x1CFF5252))
                                    drawHistArea(hist.green, Color(0x1C4ADE80))
                                    drawHistArea(hist.blue, Color(0x1C60A5FA))
                                    drawHistArea(hist.luma, Color(0x28FFFFFF))
                                }
                            }
                        }

                        drawRect(
                            color = Color(0xCCFFFFFF),
                            topLeft = Offset(boxL, boxT),
                            size = Size(boxW, boxH),
                            style = Stroke(width = 2.2f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(14f, 10f)))
                        )
                        for (g in 1..3) {
                            val t = g / 4f
                            drawLine(Color(0x28FFFFFF), Offset(boxL + boxW * t, boxT), Offset(boxL + boxW * t, boxB), 1f)
                            drawLine(Color(0x28FFFFFF), Offset(boxL, boxT + boxH * t), Offset(boxR, boxT + boxH * t), 1f)
                        }
                        drawLine(Color(0x44FFFFFF), Offset(boxL, boxB), Offset(boxR, boxT), 1.5f)

                        val nodes = s.activeCurveNodes()
                        val path = Path()
                        val steps = 72
                        for (i in 0..steps) {
                            val x = i.toFloat() / steps.toFloat()
                            val y = evalMonotoneCurve(x, nodes)
                            val sx = boxL + x * boxW
                            val sy = boxB - y * boxH
                            if (i == 0) path.moveTo(sx, sy) else path.lineTo(sx, sy)
                        }
                        drawPath(path, color = Color(0xBB000000), style = Stroke(width = 6.5f))
                        drawPath(path, color = chColor, style = Stroke(width = 3.2f))

                        nodes.forEachIndexed { i, node ->
                            val pt = nodeScreen(node)
                            val active = s.draggingCurveNode == i || s.curveSelectedNodeIdx == i
                            drawCircle(
                                color = if (active) Color(0xCCF59E0B) else Color(0x77FFFFFF),
                                radius = if (active) 30f else 22f,
                                center = pt
                            )
                            drawCircle(
                                color = if (active) Color(0xFFF59E0B) else Color.White,
                                radius = if (active) 28f else 20f,
                                center = pt,
                                style = Stroke(width = 2.5f)
                            )
                            drawCircle(color = Color.White, radius = 5f, center = pt)
                        }
                    }
                }
            }
        }

        // v2.3.0 Parça 2: HSL Targeted Adjustment Tool (TAT) — touch photo to auto-pick HSL color band & drag left/right
        if (s.activePanel == BottomPanel.HSL_MIXER_LIVE && s.hslTatActive && !s.singleFingerPanMode) {
            val view = s.canvasViewRef
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            if (view != null) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(docW, docH, s.hslTatParamIdx) {
                            detectDragGestures(
                                onDragStart = { pos ->
                                    val (dx, dy) = view.screenToDoc(pos.x, pos.y)
                                    val nx = (dx / docW).coerceIn(0f, 1f)
                                    val ny = (dy / docH).coerceIn(0f, 1f)
                                    vm.sampleColorAtNorm(nx, ny) { info ->
                                        s.hslBandIdx = info.hslBand.toInt().coerceIn(0, 7)
                                    }
                                },
                                onDrag = { change, dragAmount ->
                                    change.consume()
                                    val delta = (dragAmount.x * 0.45f)
                                    val idx = s.hslBandIdx.coerceIn(0, 7)
                                    when (s.hslTatParamIdx) {
                                        0 -> s.hslHue = s.hslHue.toMutableList().apply { this[idx] = (this[idx] + delta).coerceIn(-100f, 100f) }
                                        2 -> s.hslLum = s.hslLum.toMutableList().apply { this[idx] = (this[idx] + delta).coerceIn(-100f, 100f) }
                                        else -> s.hslSat = s.hslSat.toMutableList().apply { this[idx] = (this[idx] + delta).coerceIn(-100f, 100f) }
                                    }
                                    vm.updateProxyHslMixer(s.hslHue, s.hslSat, s.hslLum)
                                }
                            )
                        }
                )
            }
        }

        // Interactive 60 FPS 4-Corner Perspective Crop Overlay
        if (s.activePanel == BottomPanel.PERSPECTIVE_CROP_EDIT) {
            val view = s.canvasViewRef
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            if (view != null) {
                val _tick = s.cameraTick
                fun toScreen(n: Offset): Offset {
                    val (sx, sy) = view.docToScreen(n.x * docW, n.y * docH)
                    return Offset(sx, sy)
                }
                val sTl = toScreen(s.pTl)
                val sTr = toScreen(s.pTr)
                val sBr = toScreen(s.pBr)
                val sBl = toScreen(s.pBl)

                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(docW, docH, _tick) {
                            detectDragGestures(
                                onDragStart = { pos ->
                                    val pts = listOf(toScreen(s.pTl), toScreen(s.pTr), toScreen(s.pBr), toScreen(s.pBl))
                                    var bestIdx = -1
                                    var bestDist = 96f
                                    pts.forEachIndexed { i, pt ->
                                        val d = kotlin.math.hypot((pos.x - pt.x).toDouble(), (pos.y - pt.y).toDouble()).toFloat()
                                        if (d < bestDist) {
                                            bestDist = d
                                            bestIdx = i
                                        }
                                    }
                                    s.draggingCornerIdx = bestIdx
                                },
                                onDragEnd = { s.draggingCornerIdx = -1; s.loupeScreenPos = null; vm.hideLoupe() },
                                onDragCancel = { s.draggingCornerIdx = -1; s.loupeScreenPos = null; vm.hideLoupe() },
                                onDrag = { change, dragAmount ->
                                    if (s.draggingCornerIdx in 0..3) {
                                        change.consume()
                                        val z = view.getCurrentZoom().coerceAtLeast(0.05f)
                                        val dnX = dragAmount.x / (docW * z)
                                        val dnY = dragAmount.y / (docH * z)
                                        val cornerPt = when (s.draggingCornerIdx) {
                                            0 -> { s.pTl = Offset((s.pTl.x + dnX).coerceIn(0f, 1f), (s.pTl.y + dnY).coerceIn(0f, 1f)); s.pTl }
                                            1 -> { s.pTr = Offset((s.pTr.x + dnX).coerceIn(0f, 1f), (s.pTr.y + dnY).coerceIn(0f, 1f)); s.pTr }
                                            2 -> { s.pBr = Offset((s.pBr.x + dnX).coerceIn(0f, 1f), (s.pBr.y + dnY).coerceIn(0f, 1f)); s.pBr }
                                            else -> { s.pBl = Offset((s.pBl.x + dnX).coerceIn(0f, 1f), (s.pBl.y + dnY).coerceIn(0f, 1f)); s.pBl }
                                        }
                                        s.loupeScreenPos = change.position
                                        vm.updateLoupe(cornerPt.x * docW, cornerPt.y * docH, (min(docW, docH) * 0.035f).coerceIn(16f, 64f))
                                    }
                                }
                            )
                        })
                ) {
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        val quad = Path().apply {
                            moveTo(sTl.x, sTl.y)
                            lineTo(sTr.x, sTr.y)
                            lineTo(sBr.x, sBr.y)
                            lineTo(sBl.x, sBl.y)
                            close()
                        }
                        drawPath(quad, color = Color(0xFF4F9CFF), style = Stroke(width = 4f))
                        // 3x3 perspective grid inside the quad
                        for (k in 1..2) {
                            val t = k / 3f
                            val topPt = Offset(sTl.x + (sTr.x - sTl.x) * t, sTl.y + (sTr.y - sTl.y) * t)
                            val botPt = Offset(sBl.x + (sBr.x - sBl.x) * t, sBl.y + (sBr.y - sBl.y) * t)
                            drawLine(Color(0x88FFFFFF), topPt, botPt, strokeWidth = 1.5f)
                            val leftPt = Offset(sTl.x + (sBl.x - sTl.x) * t, sTl.y + (sBl.y - sTl.y) * t)
                            val rightPt = Offset(sTr.x + (sBr.x - sTr.x) * t, sTr.y + (sBr.y - sTr.y) * t)
                            drawLine(Color(0x88FFFFFF), leftPt, rightPt, strokeWidth = 1.5f)
                        }
                        listOf(sTl, sTr, sBr, sBl).forEachIndexed { i, pt ->
                            val active = s.draggingCornerIdx == i
                            drawCircle(
                                color = if (active) Color(0xFF2ED573) else Color(0xFF4F9CFF),
                                radius = if (active) 24f else 18f,
                                center = pt
                            )
                            drawCircle(color = Color.White, radius = 8f, center = pt)
                        }
                    }
                }
            }
        }

        val curActiveLayerId = state.layers.firstOrNull { it.isActive }?.id
        LaunchedEffect(s.activePanel, curActiveLayerId) {
            if (s.activePanel == BottomPanel.LAYER_TRANSFORM && curActiveLayerId != null) {
                s.resetTransformPro()
                vm.loadActiveLayerPreview(hideOriginal = false)
            }
        }

        // Interactive 60 FPS Active Layer Move / Free XY Stretch / Rotate Overlay (8 handles: 4 corners + 4 edges)
        if (s.activePanel == BottomPanel.LAYER_TRANSFORM) {
            val view = s.canvasViewRef
            val prev = activeLayerPrev
            if (view != null && prev != null) {
                val _tick = s.cameraTick
                val b = prev.first
                val baseW = (b.x1 - b.x0).coerceAtLeast(10).toFloat()
                val baseH = (b.y1 - b.y0).coerceAtLeast(10).toFloat()
                val z = view.getCurrentZoom().coerceAtLeast(0.05f)
                val cxDoc = (b.x0 + b.x1) * 0.5f + s.layerDx
                val cyDoc = (b.y0 + b.y1) * 0.5f + s.layerDy
                val curWDoc = baseW * (s.layerScaleXPct / 100f)
                val curHDoc = baseH * (s.layerScaleYPct / 100f)
                val (sCx, sCy) = view.docToScreen(cxDoc, cyDoc)
                val boxW = curWDoc * z
                val boxH = curHDoc * z
                val handleHitPx = with(density) { 26.dp.toPx() }

                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(b, z, s.layerLockAspect) {
                            awaitPointerEventScope {
                                while (true) {
                                    val down = awaitFirstDown(requireUnconsumed = false)
                                    val p0 = down.position
                                    val cW = baseW * (s.layerScaleXPct / 100f) * z
                                    val cH = baseH * (s.layerScaleYPct / 100f) * z
                                    val (cx0, cy0) = view.docToScreen((b.x0 + b.x1) * 0.5f + s.layerDx, (b.y0 + b.y1) * 0.5f + s.layerDy)
                                    val rad = Math.toRadians(s.layerRotDeg.toDouble())
                                    val cosR = kotlin.math.cos(rad).toFloat()
                                    val sinR = kotlin.math.sin(rad).toFloat()
                                    fun toScreenLocal(lx: Float, ly: Float) = Offset(cx0 + lx * cosR - ly * sinR, cy0 + lx * sinR + ly * cosR)
                                    val hw = cW * 0.5f; val hh = cH * 0.5f
                                    // 0=TL, 1=TR, 2=BR, 3=BL, 4=Top, 5=Right, 6=Bottom, 7=Left
                                    val handles = listOf(
                                        toScreenLocal(-hw, -hh), toScreenLocal(hw, -hh),
                                        toScreenLocal(hw, hh), toScreenLocal(-hw, hh),
                                        toScreenLocal(0f, -hh), toScreenLocal(hw, 0f),
                                        toScreenLocal(0f, hh), toScreenLocal(-hw, 0f)
                                    )
                                    var grab = -1
                                    var bestD = handleHitPx
                                    handles.forEachIndexed { idx, pt ->
                                        val d = hypot((p0.x - pt.x).toDouble(), (p0.y - pt.y).toDouble()).toFloat()
                                        if (d < bestD) { bestD = d; grab = idx }
                                    }
                                    val dx0 = p0.x - cx0
                                    val dy0 = p0.y - cy0
                                    val localX0 = dx0 * cosR + dy0 * sinR
                                    val localY0 = -dx0 * sinR + dy0 * cosR
                                    val insideBox = grab >= 0 || (
                                        kotlin.math.abs(localX0) <= hw + handleHitPx &&
                                            kotlin.math.abs(localY0) <= hh + handleHitPx
                                        )
                                    var prevSingle = p0
                                    var prevDist = 0f
                                    var prevAngle = 0f
                                    var prevMid = Offset.Zero
                                    var wasMulti = false
                                    var multiCameraMode = false

                                    while (true) {
                                        val ev = awaitPointerEvent()
                                        val active = ev.changes.filter { it.pressed }
                                        if (active.isEmpty()) break
                                        if (active.size >= 2) {
                                            val a0 = active[0].position
                                            val a1 = active[1].position
                                            val mid = Offset((a0.x + a1.x) * 0.5f, (a0.y + a1.y) * 0.5f)
                                            val dist = hypot((a1.x - a0.x).toDouble(), (a1.y - a0.y).toDouble()).toFloat().coerceAtLeast(1f)
                                            val ang = kotlin.math.atan2((a1.y - a0.y).toDouble(), (a1.x - a0.x).toDouble()).toFloat()
                                            if (!wasMulti) {
                                                val mdx = mid.x - cx0
                                                val mdy = mid.y - cy0
                                                val mLx = mdx * cosR + mdy * sinR
                                                val mLy = -mdx * sinR + mdy * cosR
                                                val midInBox = kotlin.math.abs(mLx) <= hw + handleHitPx * 1.4f &&
                                                    kotlin.math.abs(mLy) <= hh + handleHitPx * 1.4f
                                                multiCameraMode = !insideBox && !midInBox
                                            } else if (prevDist > 1f) {
                                                val zf = (dist / prevDist).coerceIn(0.85f, 1.18f)
                                                if (multiCameraMode) {
                                                    view.applyExternalPinchPan(zf, mid.x - prevMid.x, mid.y - prevMid.y, mid.x, mid.y)
                                                    s.cameraTick++
                                                } else {
                                                    val curZ = view.getCurrentZoom().coerceAtLeast(0.05f)
                                                    s.layerScaleXPct = (s.layerScaleXPct * zf).coerceIn(10f, 450f)
                                                    s.layerScaleYPct = (s.layerScaleYPct * zf).coerceIn(10f, 450f)
                                                    s.layerScalePct = (s.layerScaleXPct + s.layerScaleYPct) * 0.5f
                                                    s.layerDx += (mid.x - prevMid.x) / curZ
                                                    s.layerDy += (mid.y - prevMid.y) / curZ
                                                    var dAng = Math.toDegrees((ang - prevAngle).toDouble()).toFloat()
                                                    if (dAng > 180f) dAng -= 360f
                                                    if (dAng < -180f) dAng += 360f
                                                    val nextRot = s.layerRotDeg + dAng
                                                    s.layerRotDeg = ((nextRot + 180f) % 360f + 360f) % 360f - 180f
                                                    vm.updateProxyTransformPro(
                                                        s.layerDx, s.layerDy, s.layerScaleXPct, s.layerScaleYPct,
                                                        s.layerRotDeg, s.layerSkewX, s.layerSkewY,
                                                        s.layerPerspX, s.layerPerspY, s.layerFlipH, s.layerFlipV,
                                                        s.layerPivot, s.layerInterp
                                                    )
                                                }
                                            }
                                            prevDist = dist; prevAngle = ang; prevMid = mid; wasMulti = true
                                            active.forEach { it.consume() }
                                        } else if (!wasMulti) {
                                            val ch = active[0]
                                            val prevPt = prevSingle
                                            val dxs = ch.position.x - prevSingle.x
                                            val dys = ch.position.y - prevSingle.y
                                            prevSingle = ch.position
                                            if (!insideBox) {
                                                // Outside blue transform box: pan the canvas camera freely!
                                                view.applyExternalPinchPan(1f, dxs, dys)
                                                s.cameraTick++
                                                ch.consume()
                                            } else {
                                                val curZ = view.getCurrentZoom().coerceAtLeast(0.05f)
                                                if (grab < 0) {
                                                    s.layerDx += dxs / curZ
                                                    s.layerDy += dys / curZ
                                                } else if (grab in 0..3) {
                                                    // Corner handles: smooth center-distance ratio (prevents 450% jumps!)
                                                    val (curCx, curCy) = view.docToScreen(
                                                        (b.x0 + b.x1) * 0.5f + s.layerDx,
                                                        (b.y0 + b.y1) * 0.5f + s.layerDy
                                                    )
                                                    val prevDistC = hypot((prevPt.x - curCx).toDouble(), (prevPt.y - curCy).toDouble()).toFloat().coerceAtLeast(16f)
                                                    val newDistC = hypot((ch.position.x - curCx).toDouble(), (ch.position.y - curCy).toDouble()).toFloat().coerceAtLeast(16f)
                                                    val ratio = (newDistC / prevDistC).coerceIn(0.85f, 1.18f)
                                                    if (s.layerLockAspect) {
                                                        val nextX = (s.layerScaleXPct * ratio).coerceIn(10f, 450f)
                                                        val nextY = (s.layerScaleYPct * ratio).coerceIn(10f, 450f)
                                                        s.layerScaleXPct = nextX
                                                        s.layerScaleYPct = nextY
                                                        s.layerScalePct = (nextX + nextY) * 0.5f
                                                    } else {
                                                        val rRad = Math.toRadians(s.layerRotDeg.toDouble())
                                                        val cR = kotlin.math.cos(rRad).toFloat()
                                                        val sR = kotlin.math.sin(rRad).toFloat()
                                                        val dlx = (dxs * cR + dys * sR) / curZ
                                                        val dly = (-dxs * sR + dys * cR) / curZ
                                                        val sxSign = if (grab == 0 || grab == 3) -1f else 1f
                                                        val sySign = if (grab == 0 || grab == 1) -1f else 1f
                                                        val oldW = (baseW * (s.layerScaleXPct / 100f)).coerceAtLeast(8f)
                                                        val oldH = (baseH * (s.layerScaleYPct / 100f)).coerceAtLeast(8f)
                                                        val rx = ((oldW + dlx * sxSign) / oldW).coerceIn(0.85f, 1.18f)
                                                        val ry = ((oldH + dly * sySign) / oldH).coerceIn(0.85f, 1.18f)
                                                        s.layerScaleXPct = (s.layerScaleXPct * rx).coerceIn(10f, 450f)
                                                        s.layerScaleYPct = (s.layerScaleYPct * ry).coerceIn(10f, 450f)
                                                        s.layerScalePct = (s.layerScaleXPct + s.layerScaleYPct) * 0.5f
                                                    }
                                                } else {
                                                    // Edge handles (4..7): stretch along single axis
                                                    val rRad = Math.toRadians(s.layerRotDeg.toDouble())
                                                    val cR = kotlin.math.cos(rRad).toFloat()
                                                    val sR = kotlin.math.sin(rRad).toFloat()
                                                    val dlx = (dxs * cR + dys * sR) / curZ
                                                    val dly = (-dxs * sR + dys * cR) / curZ
                                                    val sxSign = when (grab) { 7 -> -1f; 5 -> 1f; else -> 0f }
                                                    val sySign = when (grab) { 4 -> -1f; 6 -> 1f; else -> 0f }
                                                    val oldW = baseW * (s.layerScaleXPct / 100f)
                                                    val oldH = baseH * (s.layerScaleYPct / 100f)
                                                    val newW = (oldW + dlx * sxSign).coerceIn(baseW * 0.10f, baseW * 4.5f)
                                                    val newH = (oldH + dly * sySign).coerceIn(baseH * 0.10f, baseH * 4.5f)
                                                    val realDW = newW - oldW
                                                    val realDH = newH - oldH
                                                    s.layerScaleXPct = (newW / baseW) * 100f
                                                    s.layerScaleYPct = (newH / baseH) * 100f
                                                    s.layerScalePct = (s.layerScaleXPct + s.layerScaleYPct) * 0.5f
                                                    val shiftLocalX = realDW * 0.5f * sxSign
                                                    val shiftLocalY = realDH * 0.5f * sySign
                                                    s.layerDx += shiftLocalX * cR - shiftLocalY * sR
                                                    s.layerDy += shiftLocalX * sR + shiftLocalY * cR
                                                }
                                                vm.updateProxyTransformPro(
                                                    s.layerDx, s.layerDy, s.layerScaleXPct, s.layerScaleYPct,
                                                    s.layerRotDeg, s.layerSkewX, s.layerSkewY,
                                                    s.layerPerspX, s.layerPerspY, s.layerFlipH, s.layerFlipV,
                                                    s.layerPivot, s.layerInterp
                                                )
                                                ch.consume()
                                            }
                                        }
                                    }
                                }
                            }
                        })
                ) {
                    val boxWDp = with(density) { boxW.toDp() }
                    val boxHDp = with(density) { boxH.toDp() }
                    Box(
                        modifier = Modifier
                            .offset {
                                androidx.compose.ui.unit.IntOffset(
                                    (sCx - boxW * 0.5f).roundToInt(),
                                    (sCy - boxH * 0.5f).roundToInt()
                                )
                            }
                            .size(boxWDp, boxHDp)
                            .graphicsLayer { rotationZ = s.layerRotDeg }
                            .border(2.dp, Color(0xFF4F9CFF), RoundedCornerShape(4.dp))
                    )
                    // Draw 4 corner handles + 4 edge stretch handles on top (always crisp regardless of scale!)
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        val _t = s.cameraTick
                        if (_t < 0) return@Canvas
                        val rad = Math.toRadians(s.layerRotDeg.toDouble())
                        val cosR = kotlin.math.cos(rad).toFloat()
                        val sinR = kotlin.math.sin(rad).toFloat()
                        val hw = boxW * 0.5f; val hh = boxH * 0.5f
                        fun pt(lx: Float, ly: Float) = Offset(sCx + lx * cosR - ly * sinR, sCy + lx * sinR + ly * cosR)
                        val corners = listOf(pt(-hw, -hh), pt(hw, -hh), pt(hw, hh), pt(-hw, hh))
                        val edges = listOf(pt(0f, -hh), pt(hw, 0f), pt(0f, hh), pt(-hw, 0f))
                        corners.forEach { c ->
                            drawCircle(Color.White, radius = 10f, center = c)
                            drawCircle(Color(0xFF4F9CFF), radius = 6.5f, center = c)
                        }
                        edges.forEach { e ->
                            drawCircle(Color.White, radius = 8f, center = e)
                            drawCircle(Color(0xFF2ED573), radius = 5f, center = e)
                        }
                    }
                }
            }
        }

        // v2.9.93 120 FPS GPU Live Text Dragging Overlay (1:1 finger physics + try/finally safety net + 10%..1000% scale)
        if (s.activePanel == BottomPanel.TEXT_EDIT) {
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            val viewRef = s.canvasViewRef
            val tick = s.cameraTick
            val liveTextBitmap by vm.liveTextPreviewBitmap.collectAsState()
            if (viewRef != null && tick >= 0) {
                var textBoxSelected by remember { mutableStateOf(true) }
                val hapticText = androidx.compose.ui.platform.LocalHapticFeedback.current
                val textHandleHitPx = with(density) { 30.dp.toPx() }
                val textRotArmPx = with(density) { 28.dp.toPx() }
                val latestLiveTextBounds by rememberUpdatedState(state.liveTextBoundsDoc)
                var textGestureActive by remember { mutableStateOf(false) }
                var liveTextDxPx by remember { mutableFloatStateOf(0f) }
                var liveTextDyPx by remember { mutableFloatStateOf(0f) }
                var liveTextScaleX by remember { mutableFloatStateOf(1f) }
                var liveTextScaleY by remember { mutableFloatStateOf(1f) }
                var liveTextRotDelta by remember { mutableFloatStateOf(0f) }

                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(
                            if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(docW, docH) {
                                awaitPointerEventScope {
                                    while (true) {
                                        val firstDown = awaitFirstDown(requireUnconsumed = false)
                                        val zNow = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                        val liveB = latestLiveTextBounds?.takeIf { it.x1 > it.x0 && it.y1 > it.y0 }
                                        val (tx0, ty0) = if (liveB != null) {
                                            viewRef.docToScreen((liveB.x0 + liveB.x1) * 0.5f, (liveB.y0 + liveB.y1) * 0.5f)
                                        } else {
                                            viewRef.docToScreen(docW * s.textNormX, docH * s.textNormY)
                                        }
                                        val lineList = s.textDraft.ifBlank { "Metin" }.lines()
                                        val maxCols = (lineList.maxOfOrNull { it.length } ?: 5).coerceAtLeast(3)
                                        val hsFactor = (s.textHScale / 100f).coerceIn(0.10f, 10.0f)
                                        val vsFactor = (s.textVScale / 100f).coerceIn(0.10f, 10.0f)
                                        val hitHalfW = if (liveB != null) {
                                            (((liveB.x1 - liveB.x0) * 0.5f) * zNow + 10f).coerceAtLeast(24f)
                                        } else {
                                            (maxCols * s.textSizePx * 0.42f * zNow * hsFactor).coerceIn(60f, 420f)
                                        }
                                        val hitHalfH = if (liveB != null) {
                                            (((liveB.y1 - liveB.y0) * 0.5f) * zNow + 8f).coerceAtLeast(20f)
                                        } else {
                                            (lineList.size.coerceAtLeast(1) * s.textSizePx * 0.78f * zNow * vsFactor).coerceIn(48f, 340f)
                                        }
                                        val tRad = Math.toRadians(s.textRotationDeg.toDouble()) + viewRef.getRotationRad().toDouble()
                                        val cosP = kotlin.math.cos(tRad).toFloat()
                                        val sinP = kotlin.math.sin(tRad).toFloat()
                                        val cosN = kotlin.math.cos(-tRad).toFloat()
                                        val sinN = kotlin.math.sin(-tRad).toFloat()
                                        fun tPt(lx: Float, ly: Float) = Offset(tx0 + lx * cosP - ly * sinP, ty0 + lx * sinP + ly * cosP)
                                        val tHandles = listOf(
                                            tPt(-hitHalfW, -hitHalfH),
                                            tPt(hitHalfW, -hitHalfH),
                                            tPt(hitHalfW, hitHalfH),
                                            tPt(-hitHalfW, hitHalfH),
                                            tPt(0f, -hitHalfH),
                                            tPt(hitHalfW, 0f),
                                            tPt(0f, hitHalfH),
                                            tPt(-hitHalfW, 0f),
                                            tPt(0f, -hitHalfH - textRotArmPx)
                                        )
                                        val cornerHit = min(textHandleHitPx, min(hitHalfW, hitHalfH) * 0.65f).coerceAtLeast(with(density) { 16.dp.toPx() })
                                        val edgeHit = min(textHandleHitPx, min(hitHalfW, hitHalfH) * 0.75f).coerceAtLeast(with(density) { 18.dp.toPx() })
                                        var grab = -1
                                        if (textBoxSelected) {
                                            var bestD = Float.MAX_VALUE
                                            tHandles.forEachIndexed { idx, pt ->
                                                val limit = when (idx) {
                                                    in 0..3 -> cornerHit
                                                    in 4..7 -> edgeHit
                                                    else -> textHandleHitPx
                                                }
                                                val d = hypot((firstDown.position.x - pt.x).toDouble(), (firstDown.position.y - pt.y).toDouble()).toFloat()
                                                if (d < limit && d < bestD) { bestD = d; grab = idx }
                                            }
                                        }
                                        val relX0 = firstDown.position.x - tx0
                                        val relY0 = firstDown.position.y - ty0
                                        val localX0 = relX0 * cosN - relY0 * sinN
                                        val localY0 = relX0 * sinN + relY0 * cosN
                                        val insideBody = kotlin.math.abs(localX0) <= hitHalfW && kotlin.math.abs(localY0) <= hitHalfH
                                        val firstOnText = grab >= 0 || insideBody
                                        textBoxSelected = firstOnText

                                        val initAng = kotlin.math.atan2(relY0.toDouble(), relX0.toDouble()).toFloat()
                                        val initSizePx = s.textSizePx
                                        val initHScale = s.textHScale
                                        val initVScale = s.textVScale
                                        val initRotDeg = s.textRotationDeg
                                        val initNormX = s.textNormX
                                        val initNormY = s.textNormY

                                        var prevSingle = firstDown.position
                                        var totalSingleMove = 0f
                                        var twoFingerMode = 0 // 0=none, 1=text pinch/rotate, 2=canvas camera pinch/pan
                                        var initTwoDist = 1f
                                        var initTwoAng = 0f
                                        var prevDist = 1f
                                        var prevMid = Offset.Zero
                                        var gpuHiddenStarted = false
                                        var committedChange = false

                                        fun startGpuGestureIfNeeded() {
                                            if (!gpuHiddenStarted) {
                                                gpuHiddenStarted = true
                                                textGestureActive = true
                                                s.textGestureInProgress = true
                                                vm.setLiveTextHiddenInProxy(true)
                                            }
                                        }

                                        try {
                                            while (true) {
                                                val ev = awaitPointerEvent()
                                                val pressed = ev.changes.filter { it.pressed }
                                                if (pressed.isEmpty()) {
                                                    s.textSnapX = false
                                                    s.textSnapY = false
                                                    if (gpuHiddenStarted) {
                                                        val cz = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                                        val cosC = kotlin.math.cos(-viewRef.getRotationRad().toDouble()).toFloat()
                                                        val sinC = kotlin.math.sin(-viewRef.getRotationRad().toDouble()).toFloat()
                                                        val optDxDoc = (liveTextDxPx * cosC - liveTextDyPx * sinC) / cz
                                                        val optDyDoc = (liveTextDxPx * sinC + liveTextDyPx * cosC) / cz
                                                        vm.applyOptimisticLiveTextBounds(
                                                            dxDoc = optDxDoc,
                                                            dyDoc = optDyDoc,
                                                            scaleX = liveTextScaleX,
                                                            scaleY = liveTextScaleY
                                                        )
                                                        if (kotlin.math.abs(liveTextDxPx) > 0.25f || kotlin.math.abs(liveTextDyPx) > 0.25f) {
                                                            val docDx = (liveTextDxPx * cosC - liveTextDyPx * sinC) / cz
                                                            val docDy = (liveTextDxPx * sinC + liveTextDyPx * cosC) / cz
                                                            s.textNormX = (initNormX + docDx / docW).coerceIn(0.02f, 0.98f)
                                                            s.textNormY = (initNormY + docDy / docH).coerceIn(0.02f, 0.98f)
                                                            committedChange = true
                                                        }
                                                        if (twoFingerMode == 1 || grab in 0..3) {
                                                            val nextSize = (initSizePx * liveTextScaleX).coerceIn(12f, 520f)
                                                            if (kotlin.math.abs(nextSize - initSizePx) > 0.05f) {
                                                                s.textSizePx = nextSize
                                                                committedChange = true
                                                            }
                                                        } else if (grab == 5 || grab == 7) {
                                                            val nextH = (initHScale * liveTextScaleX).coerceIn(10f, 1000f)
                                                            if (kotlin.math.abs(nextH - initHScale) > 0.05f) {
                                                                s.textHScale = nextH
                                                                committedChange = true
                                                            }
                                                        } else if (grab == 4 || grab == 6) {
                                                            val nextV = (initVScale * liveTextScaleY).coerceIn(10f, 1000f)
                                                            if (kotlin.math.abs(nextV - initVScale) > 0.05f) {
                                                                s.textVScale = nextV
                                                                committedChange = true
                                                            }
                                                        }
                                                        if (kotlin.math.abs(liveTextRotDelta) > 0.05f) {
                                                            var deg = (initRotDeg + liveTextRotDelta) % 360f
                                                            if (deg > 180f) deg -= 360f
                                                            if (deg < -180f) deg += 360f
                                                            s.textRotationDeg = deg
                                                            committedChange = true
                                                        }
                                                    } else if (grab < 0 && insideBody && twoFingerMode == 0 && totalSingleMove < 12f && s.textEditLayerId != null) {
                                                        val (hitDocX, hitDocY) = viewRef.screenToDoc(firstDown.position.x, firstDown.position.y)
                                                        vm.hitTestTextPro(hitDocX, hitDocY) { charIdx ->
                                                            s.textSelectionStart = charIdx
                                                            s.textSelectionEnd = charIdx
                                                        }
                                                    }
                                                    break
                                                }
                                                if (pressed.size >= 2) {
                                                    val p0 = pressed[0].position
                                                    val p1 = pressed[1].position
                                                    val mid = Offset((p0.x + p1.x) * 0.5f, (p0.y + p1.y) * 0.5f)
                                                    val dist = kotlin.math.hypot((p1.x - p0.x).toDouble(), (p1.y - p0.y).toDouble()).toFloat().coerceAtLeast(1f)
                                                    val angle = kotlin.math.atan2((p1.y - p0.y).toDouble(), (p1.x - p0.x).toDouble()).toFloat()
                                                    if (twoFingerMode == 0) {
                                                        twoFingerMode = if (firstOnText) 1 else 2
                                                        textBoxSelected = (twoFingerMode == 1)
                                                        initTwoDist = dist.coerceAtLeast(24f)
                                                        initTwoAng = angle
                                                        prevDist = dist
                                                        prevMid = mid
                                                        if (twoFingerMode == 1) startGpuGestureIfNeeded()
                                                    } else {
                                                        val dPan = mid - prevMid
                                                        if (twoFingerMode == 1) {
                                                            startGpuGestureIfNeeded()
                                                            liveTextDxPx += dPan.x
                                                            liveTextDyPx += dPan.y
                                                            val factor = (dist / initTwoDist).coerceIn(12f / initSizePx, 520f / initSizePx)
                                                            liveTextScaleX = factor
                                                            liveTextScaleY = factor
                                                            var dAng = Math.toDegrees((angle - initTwoAng).toDouble()).toFloat()
                                                            if (dAng > 180f) dAng -= 360f
                                                            if (dAng < -180f) dAng += 360f
                                                            var deg = (initRotDeg + dAng) % 360f
                                                            if (deg > 180f) deg -= 360f
                                                            if (deg < -180f) deg += 360f
                                                            val snapTargets = floatArrayOf(-180f, -90f, 0f, 90f, 180f)
                                                            for (st in snapTargets) {
                                                                if (kotlin.math.abs(deg - st) < 4.0f) {
                                                                    val sn = if (st == -180f) 180f else st
                                                                    if (kotlin.math.abs((initRotDeg + liveTextRotDelta) - sn) >= 0.5f) {
                                                                        hapticText.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                                                                    }
                                                                    dAng = sn - initRotDeg
                                                                    break
                                                                }
                                                            }
                                                            liveTextRotDelta = dAng
                                                        } else {
                                                            val scaleStep = (dist / prevDist.coerceAtLeast(1f)).coerceIn(0.82f, 1.22f)
                                                            s.textSnapX = false
                                                            s.textSnapY = false
                                                            viewRef.applyExternalPinchPan(scaleStep, dPan.x, dPan.y, mid.x, mid.y)
                                                            s.cameraTick++
                                                        }
                                                        prevDist = dist
                                                        prevMid = mid
                                                    }
                                                    pressed.forEach { it.consume() }
                                                } else if (twoFingerMode == 0) {
                                                    val p = pressed[0]
                                                    val pan = p.position - prevSingle
                                                    totalSingleMove += pan.getDistance()
                                                    prevSingle = p.position
                                                    if (pan != Offset.Zero) {
                                                        if (grab in 0..8) {
                                                            startGpuGestureIfNeeded()
                                                            val rx = p.position.x - tx0
                                                            val ry = p.position.y - ty0
                                                            val localXNow = rx * cosN - ry * sinN
                                                            val localYNow = rx * sinN + ry * cosN
                                                            when (grab) {
                                                                in 0..3 -> {
                                                                    // 4 Corners: 1:1 proportional finger distance
                                                                    val dX = if (grab == 1 || grab == 2) (localXNow - localX0) else (localX0 - localXNow)
                                                                    val dY = if (grab == 2 || grab == 3) (localYNow - localY0) else (localY0 - localYNow)
                                                                    val f = ((((hitHalfW + dX).coerceAtLeast(14f) / hitHalfW) + ((hitHalfH + dY).coerceAtLeast(12f) / hitHalfH)) * 0.5f)
                                                                        .coerceIn(12f / initSizePx, 520f / initSizePx)
                                                                    liveTextScaleX = f
                                                                    liveTextScaleY = f
                                                                }
                                                                5, 7 -> {
                                                                    // Right/Left green handles: 1:1 horizontal stretch (10%..1000%)
                                                                    val dX = if (grab == 5) (localXNow - localX0) else (localX0 - localXNow)
                                                                    liveTextScaleX = ((hitHalfW + dX).coerceAtLeast(14f) / hitHalfW)
                                                                        .coerceIn(10f / initHScale, 1000f / initHScale)
                                                                }
                                                                4, 6 -> {
                                                                    // Top/Bottom green handles: 1:1 vertical stretch (10%..1000%)
                                                                    val dY = if (grab == 6) (localYNow - localY0) else (localY0 - localYNow)
                                                                    liveTextScaleY = ((hitHalfH + dY).coerceAtLeast(12f) / hitHalfH)
                                                                        .coerceIn(10f / initVScale, 1000f / initVScale)
                                                                }
                                                                8 -> {
                                                                    // Top rotation arm: 360° smooth rotation with 4° haptic snap
                                                                    val curAng = kotlin.math.atan2(ry.toDouble(), rx.toDouble()).toFloat()
                                                                    var dAng = Math.toDegrees((curAng - initAng).toDouble()).toFloat()
                                                                    if (dAng > 180f) dAng -= 360f
                                                                    if (dAng < -180f) dAng += 360f
                                                                    var deg = (initRotDeg + dAng) % 360f
                                                                    if (deg > 180f) deg -= 360f
                                                                    if (deg < -180f) deg += 360f
                                                                    val snapTargets = floatArrayOf(-180f, -90f, 0f, 90f, 180f)
                                                                    for (st in snapTargets) {
                                                                        if (kotlin.math.abs(deg - st) < 4.0f) {
                                                                            val sn = if (st == -180f) 180f else st
                                                                            if (kotlin.math.abs((initRotDeg + liveTextRotDelta) - sn) >= 0.5f) {
                                                                                hapticText.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                                                                            }
                                                                            dAng = sn - initRotDeg
                                                                            break
                                                                        }
                                                                    }
                                                                    liveTextRotDelta = dAng
                                                                }
                                                            }
                                                            p.consume()
                                                        } else if (firstOnText) {
                                                            startGpuGestureIfNeeded()
                                                            liveTextDxPx += pan.x
                                                            liveTextDyPx += pan.y
                                                            val cz = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                                            val cosC = kotlin.math.cos(-viewRef.getRotationRad().toDouble()).toFloat()
                                                            val sinC = kotlin.math.sin(-viewRef.getRotationRad().toDouble()).toFloat()
                                                            val nx = (initNormX + ((liveTextDxPx * cosC - liveTextDyPx * sinC) / cz) / docW).coerceIn(0.02f, 0.98f)
                                                            val ny = (initNormY + ((liveTextDxPx * sinC + liveTextDyPx * cosC) / cz) / docH).coerceIn(0.02f, 0.98f)
                                                            val snapXNow = kotlin.math.abs(nx - 0.5f) < 0.016f
                                                            val snapYNow = kotlin.math.abs(ny - 0.5f) < 0.016f
                                                            if (snapXNow && !s.textSnapX) hapticText.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                                                            if (snapYNow && !s.textSnapY) hapticText.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                                                            s.textSnapX = snapXNow
                                                            s.textSnapY = snapYNow
                                                            p.consume()
                                                        } else {
                                                            s.textSnapX = false
                                                            s.textSnapY = false
                                                            viewRef.applyExternalPinchPan(1f, pan.x, pan.y)
                                                            s.cameraTick++
                                                            p.consume()
                                                        }
                                                    }
                                                }
                                            }
                                        } finally {
                                            val wasHidden = gpuHiddenStarted
                                            liveTextDxPx = 0f
                                            liveTextDyPx = 0f
                                            liveTextScaleX = 1f
                                            liveTextScaleY = 1f
                                            liveTextRotDelta = 0f
                                            textGestureActive = false
                                            s.textGestureInProgress = false
                                            if (wasHidden && !committedChange) {
                                                vm.setLiveTextHiddenInProxy(false)
                                            }
                                        }
                                    }
                                }
                            }
                        )
                ) {
                    if (textBoxSelected || textGestureActive || s.textSnapX || s.textSnapY) {
                        Canvas(modifier = Modifier.fillMaxSize()) {
                            val _camTick = s.cameraTick
                            if (_camTick < 0) return@Canvas
                            val zDraw = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                            val liveB = state.liveTextBoundsDoc?.takeIf { it.x1 > it.x0 && it.y1 > it.y0 }
                            val (baseCx, baseCy) = if (liveB != null) {
                                viewRef.docToScreen((liveB.x0 + liveB.x1) * 0.5f, (liveB.y0 + liveB.y1) * 0.5f)
                            } else {
                                viewRef.docToScreen(docW * s.textNormX, docH * s.textNormY)
                            }
                            val tcx = baseCx + (if (textGestureActive) liveTextDxPx else 0f)
                            val tcy = baseCy + (if (textGestureActive) liveTextDyPx else 0f)
                            val lns = s.textDraft.ifBlank { "Metin" }.lines()
                            val mCols = (lns.maxOfOrNull { it.length } ?: 5).coerceAtLeast(3)
                            val hsF = (s.textHScale / 100f).coerceIn(0.10f, 10.0f)
                            val vsF = (s.textVScale / 100f).coerceIn(0.10f, 10.0f)
                            val rawHalfW = if (liveB != null) ((liveB.x1 - liveB.x0) * 0.5f) * zDraw else (mCols * s.textSizePx * 0.42f * zDraw * hsF).coerceIn(50f, 410f)
                            val rawHalfH = if (liveB != null) ((liveB.y1 - liveB.y0) * 0.5f) * zDraw else (lns.size.coerceAtLeast(1) * s.textSizePx * 0.78f * zDraw * vsF).coerceIn(40f, 332f)
                            val baseHw = if (liveB != null) (rawHalfW + 10f).coerceAtLeast(24f) else (rawHalfW + 10f).coerceIn(60f, 420f)
                            val baseHh = if (liveB != null) (rawHalfH + 8f).coerceAtLeast(20f) else (rawHalfH + 8f).coerceIn(48f, 340f)
                            val effScaleX = if (textGestureActive) liveTextScaleX else 1f
                            val effScaleY = if (textGestureActive) liveTextScaleY else 1f
                            val effRotDelta = if (textGestureActive) liveTextRotDelta else 0f
                            val canvasRotDeg = Math.toDegrees(viewRef.getRotationRad().toDouble()).toFloat()

                            // 120 FPS GPU bitmap preview while dragging
                            val editTextTargetId = s.textEditLayerId ?: state.docInfo?.activeLayerId
                            val isTextTargetVisible = isLayerEffectivelyVisible(state.layers, editTextTargetId)
                            val bmp = liveTextBitmap
                            if (textGestureActive && bmp != null && isTextTargetVisible) {
                                withTransform({
                                    translate(left = tcx, top = tcy)
                                    rotate(degrees = s.textRotationDeg + canvasRotDeg + effRotDelta, pivot = Offset.Zero)
                                    scale(scaleX = effScaleX, scaleY = effScaleY, pivot = Offset.Zero)
                                }) {
                                    if (s.textBgEnabled) {
                                        val bgPadX = s.textBgPadding.coerceIn(4f, 120f) * zDraw
                                        val bgPadY = bgPadX * 0.7f
                                        val bgRad = s.textBgRadius.coerceIn(0f, 80f) * zDraw
                                        val bgCol = runCatching { Color(android.graphics.Color.parseColor(s.textBgColor)) }
                                            .getOrElse { Color.Black }
                                            .copy(alpha = s.textBgOpacity.coerceIn(0.05f, 1f))
                                        drawRoundRect(
                                            color = bgCol,
                                            topLeft = Offset(-rawHalfW - bgPadX, -rawHalfH - bgPadY),
                                            size = Size((rawHalfW + bgPadX) * 2f, (rawHalfH + bgPadY) * 2f),
                                            cornerRadius = androidx.compose.ui.geometry.CornerRadius(bgRad, bgRad)
                                        )
                                    }
                                    drawImage(
                                        image = bmp,
                                        dstOffset = androidx.compose.ui.unit.IntOffset(
                                            (-rawHalfW).roundToInt(),
                                            (-rawHalfH).roundToInt()
                                        ),
                                        dstSize = IntSize(
                                            (rawHalfW * 2f).roundToInt().coerceAtLeast(1),
                                            (rawHalfH * 2f).roundToInt().coerceAtLeast(1)
                                        )
                                    )
                                }
                            }

                            if (textBoxSelected) {
                                val hw = (baseHw * effScaleX).coerceAtLeast(14f)
                                val hh = (baseHh * effScaleY).coerceAtLeast(12f)
                                val rad = Math.toRadians((s.textRotationDeg + effRotDelta).toDouble()) + viewRef.getRotationRad().toDouble()
                                val cR = kotlin.math.cos(rad).toFloat()
                                val sR = kotlin.math.sin(rad).toFloat()
                                fun rotPt(lx: Float, ly: Float) = Offset(tcx + lx * cR - ly * sR, tcy + lx * sR + ly * cR)
                                val corners = listOf(rotPt(-hw, -hh), rotPt(hw, -hh), rotPt(hw, hh), rotPt(-hw, hh))
                                val mids = listOf(rotPt(0f, -hh), rotPt(hw, 0f), rotPt(0f, hh), rotPt(-hw, 0f))
                                val pTopMid = mids[0]
                                val pRotArm = rotPt(0f, -hh - textRotArmPx)
                                val accent = StudioDesignTokens.Accent
                                val greenStretch = Color(0xFF10B981)
                                for (i in 0..3) {
                                    val a = corners[i]
                                    val bPt = corners[(i + 1) % 4]
                                    drawLine(Color(0x88000000), a, bPt, strokeWidth = 3.5f)
                                    drawLine(accent, a, bPt, strokeWidth = 1.8f)
                                }
                                // Top rotation arm
                                drawLine(Color(0x88000000), pTopMid, pRotArm, strokeWidth = 3.2f)
                                drawLine(accent, pTopMid, pRotArm, strokeWidth = 1.8f)
                                drawCircle(Color.White, radius = 10f, center = pRotArm)
                                drawCircle(accent, radius = 10f, center = pRotArm, style = Stroke(width = 2.5f))
                                drawCircle(accent, radius = 3.5f, center = pRotArm)
                                // 4 Corner round handles (white + amber ring)
                                for (c in corners) {
                                    drawCircle(Color.White, radius = 9f, center = c)
                                    drawCircle(accent, radius = 9f, center = c, style = Stroke(width = 2.5f))
                                }
                                // 4 Edge midpoint round handles (green + white ring)
                                for (m in mids) {
                                    drawCircle(greenStretch, radius = 8f, center = m)
                                    drawCircle(Color.White, radius = 8f, center = m, style = Stroke(width = 2f))
                                }
                            }
                            if (s.textSnapX || s.textSnapY) {
                                val (pL, pT) = viewRef.docToScreen(0f, 0f)
                                val (pR, pB) = viewRef.docToScreen(docW, docH)
                                val left = min(pL, pR)
                                val right = kotlin.math.max(pL, pR)
                                val top = min(pT, pB)
                                val bottom = kotlin.math.max(pT, pB)
                                val (cx, cy) = viewRef.docToScreen(docW * 0.5f, docH * 0.5f)
                                if (s.textSnapX) {
                                    drawLine(Color(0xCCF59E0B), Offset(cx, top), Offset(cx, bottom), strokeWidth = 2f)
                                }
                                if (s.textSnapY) {
                                    drawLine(Color(0xCCF59E0B), Offset(left, cy), Offset(right, cy), strokeWidth = 2f)
                                }
                            }
                        }
                    }
                }
            }
        }
        // v2.9.57: Interactive On-Canvas Drag & Pinch-Scale for Render Pro (Tree / Flame / Picture Frame)
        if (s.activePanel == BottomPanel.RENDER_STUDIO_PRO_EDIT &&
            s.renderProCmd in setOf("filter.render.tree", "filter.render.flame", "filter.render.pictureFrame")
        ) {
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            val viewRef = s.canvasViewRef
            if (viewRef != null) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(
                            if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(docW, docH, s.renderProCmd) {
                                awaitPointerEventScope {
                                    while (true) {
                                        val firstDown = awaitFirstDown(requireUnconsumed = false)
                                        var prevSingle = firstDown.position
                                        var isPinch = false
                                        var prevDist = 0f
                                        var prevMid = Offset.Zero
                                        while (true) {
                                            val ev = awaitPointerEvent()
                                            val pressed = ev.changes.filter { it.pressed }
                                            if (pressed.isEmpty()) break
                                            if (pressed.size >= 2) {
                                                val p0 = pressed[0].position
                                                val p1 = pressed[1].position
                                                val mid = Offset((p0.x + p1.x) * 0.5f, (p0.y + p1.y) * 0.5f)
                                                val dist = kotlin.math.hypot((p1.x - p0.x).toDouble(), (p1.y - p0.y).toDouble()).toFloat().coerceAtLeast(1f)
                                                if (!isPinch) {
                                                    isPinch = true
                                                    prevDist = dist
                                                    prevMid = mid
                                                } else {
                                                    val scaleFactor = (dist / prevDist.coerceAtLeast(1f)).coerceIn(0.82f, 1.22f)
                                                    val dPan = mid - prevMid
                                                    val cz = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                                    s.renderScale = (s.renderScale * scaleFactor).coerceIn(0.25f, 2.5f)
                                                    if (dPan != Offset.Zero) {
                                                        s.renderOffsetXNorm = (s.renderOffsetXNorm + (dPan.x / cz) / docW).coerceIn(-0.9f, 0.9f)
                                                        s.renderOffsetYNorm = (s.renderOffsetYNorm + (dPan.y / cz) / docH).coerceIn(-0.9f, 0.9f)
                                                    }
                                                    s.panelHasUnsavedEdits = true
                                                    vm.updateProxyFilterPro(s.renderProCmd, buildRenderProJson(s))
                                                    prevDist = dist
                                                    prevMid = mid
                                                }
                                                pressed.forEach { it.consume() }
                                            } else if (!isPinch) {
                                                val pt = pressed[0]
                                                val pan = pt.position - prevSingle
                                                prevSingle = pt.position
                                                if (pan != Offset.Zero) {
                                                    val cz = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                                    s.renderOffsetXNorm = (s.renderOffsetXNorm + (pan.x / cz) / docW).coerceIn(-0.9f, 0.9f)
                                                    s.renderOffsetYNorm = (s.renderOffsetYNorm + (pan.y / cz) / docH).coerceIn(-0.9f, 0.9f)
                                                    s.panelHasUnsavedEdits = true
                                                    vm.updateProxyFilterPro(s.renderProCmd, buildRenderProJson(s))
                                                    pt.consume()
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        )
                )
            }
        }
        if (s.activePanel == BottomPanel.PUPPET_WARP_EDIT) {
            PuppetWarpCanvasOverlay(
                canvasViewRef = s.canvasViewRef,
                cameraTick = s.cameraTick,
                docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat(),
                docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat(),
                pins = s.puppetPins,
                selectedIdx = s.puppetSelectedIdx,
                showMesh = s.puppetShowMesh,
                meshSegments = s.puppetMeshSegments,
                handPanEnabled = s.singleFingerPanMode,
                onSelectPin = { s.puppetSelectedIdx = it },
                onPushUndo = { snapshot ->
                    s.puppetUndoStack = (s.puppetUndoStack + listOf(snapshot)).takeLast(state.historyLimit.coerceAtLeast(40))
                    s.puppetRedoStack = emptyList()
                },
                onAddPin = { dx, dy ->
                    s.puppetUndoStack = (s.puppetUndoStack + listOf(s.puppetPins)).takeLast(state.historyLimit.coerceAtLeast(40))
                    s.puppetRedoStack = emptyList()
                    val next = s.puppetPins + PuppetPinPoint(dx, dy, dx, dy, null, 0)
                    s.puppetPins = next
                    s.puppetSelectedIdx = next.lastIndex
                },
                onDeletePin = { idx ->
                    if (idx in s.puppetPins.indices) {
                        s.puppetUndoStack = (s.puppetUndoStack + listOf(s.puppetPins)).takeLast(state.historyLimit.coerceAtLeast(40))
                        s.puppetRedoStack = emptyList()
                        val next = s.puppetPins.toMutableList().apply { removeAt(idx) }
                        s.puppetPins = next
                        s.puppetSelectedIdx = if (next.isEmpty()) -1 else (idx.coerceAtMost(next.lastIndex))
                        if (next.isEmpty()) vm.resetProxyPreview() else vm.updateProxyPuppetWarp(next, s.puppetMode, s.puppetDensity, s.puppetExpansion)
                    }
                },
                onMovePin = { idx, nx, ny ->
                    if (idx in s.puppetPins.indices) {
                        val updated = s.puppetPins.toMutableList()
                        val old = updated[idx]
                        updated[idx] = PuppetPinPoint(old.srcX, old.srcY, nx, ny, old.rotateDeg, old.depth)
                        s.puppetPins = updated
                        vm.updateProxyPuppetWarp(updated, s.puppetMode, s.puppetDensity, s.puppetExpansion)
                        if (s.puppetShowMesh) vm.fetchPuppetMeshSegments(updated, s.puppetMode, s.puppetDensity, s.puppetExpansion) { s.puppetMeshSegments = it }
                    }
                },
                onRestorePins = { prev ->
                    s.puppetPins = prev
                    if (prev.isEmpty()) vm.resetProxyPreview() else vm.updateProxyPuppetWarp(prev, s.puppetMode, s.puppetDensity, s.puppetExpansion)
                },
                onPinchPan = { dPanX, dPanY, zoomScale, cx, cy ->
                    s.canvasViewRef?.applyExternalPinchPan(zoomScale, dPanX, dPanY)
                    s.cameraTick++
                }
            )
        }

        // v0.9.5 Interactive On-Canvas Gradient Start/End Drag Overlay (60 FPS Live Proxy)
        if (s.activePanel == BottomPanel.GRADIENT_EDIT) {
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            val viewRef = s.canvasViewRef
            val tick = s.cameraTick
            if (viewRef != null && tick >= 0) {
                val (ax, ay) = viewRef.docToScreen(docW * s.gradFromNormX, docH * s.gradFromNormY)
                val (bx, by) = viewRef.docToScreen(docW * s.gradToNormX, docH * s.gradToNormY)
                val startCol = remember(s.gradStartHex) { runCatching { Color(AndroidColor.parseColor(s.gradStartHex)) }.getOrDefault(Color(0xFF4F9CFF)) }
                val endCol = remember(s.gradEndHex) { runCatching { Color(AndroidColor.parseColor(s.gradEndHex)) }.getOrDefault(Color(0xFFFF4D4F)) }
                androidx.compose.foundation.Canvas(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(docW, docH, s.gradStyle, s.gradStops, s.gradReverse, s.gradDither, s.gradOpacity) {
                            detectDragGestures(
                                onDragStart = { pos ->
                                    val dA = kotlin.math.hypot(pos.x - ax, pos.y - ay)
                                    val dB = kotlin.math.hypot(pos.x - bx, pos.y - by)
                                    val (dx, dy) = viewRef.screenToDoc(pos.x, pos.y)
                                    if (dA > 70f && dB > 70f) {
                                        s.gradFromNormX = (dx / docW).coerceIn(0f, 1f)
                                        s.gradFromNormY = (dy / docH).coerceIn(0f, 1f)
                                        s.gradToNormX = s.gradFromNormX
                                        s.gradToNormY = s.gradFromNormY
                                    }
                                },
                                onDrag = { change, _ ->
                                    change.consume()
                                    val p = change.position
                                    val (dx, dy) = viewRef.screenToDoc(p.x, p.y)
                                    val nx = (dx / docW).coerceIn(0f, 1f)
                                    val ny = (dy / docH).coerceIn(0f, 1f)
                                    val (curAx, curAy) = viewRef.docToScreen(docW * s.gradFromNormX, docH * s.gradFromNormY)
                                    val (curBx, curBy) = viewRef.docToScreen(docW * s.gradToNormX, docH * s.gradToNormY)
                                    if (kotlin.math.hypot(p.x - curAx, p.y - curAy) < kotlin.math.hypot(p.x - curBx, p.y - curBy)) {
                                        s.gradFromNormX = nx
                                        s.gradFromNormY = ny
                                    } else {
                                        s.gradToNormX = nx
                                        s.gradToNormY = ny
                                    }
                                    vm.updateProxyGradientPro(
                                        docW * s.gradFromNormX, docH * s.gradFromNormY,
                                        docW * s.gradToNormX, docH * s.gradToNormY,
                                        s.gradStyle, s.gradStops, s.gradReverse, s.gradDither, s.gradOpacity
                                    )
                                }
                            )
                        })
                ) {
                    drawLine(Color.White.copy(alpha = 0.85f), Offset(ax, ay), Offset(bx, by), strokeWidth = 3f)
                    drawCircle(Color.White, radius = 16f, center = Offset(ax, ay))
                    drawCircle(startCol, radius = 12f, center = Offset(ax, ay))
                    drawCircle(Color.White, radius = 16f, center = Offset(bx, by))
                    drawCircle(endCol, radius = 12f, center = Offset(bx, by))
                }
            }
        }

        // v0.9.5 Interactive On-Canvas Vector Shape Draw/Resize Overlay (60 FPS Live Proxy)
        if (s.activePanel == BottomPanel.SHAPE_EDIT) {
            val viewRef = s.canvasViewRef
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            if (viewRef != null) {
                val shapeDensity = LocalDensity.current
                val handleHitPx = with(shapeDensity) { 28.dp.toPx() }
                val rotArmPx = with(shapeDensity) { 40.dp.toPx() }
                val twoFingerMarginPx = with(shapeDensity) { 44.dp.toPx() }
                val shapeHaptic = androidx.compose.ui.platform.LocalHapticFeedback.current
                var shapeSmartGuides by remember { mutableStateOf<List<SmartGuideLine>>(emptyList()) }
                val curOtherBounds by rememberUpdatedState(state.allLayerBounds)

                fun dispatchShapeProxy() {
                    if (s.shapeKind == "custom") {
                        if (s.customShapePreset.isNotBlank()) {
                            vm.updateProxyShapePreset(
                                s.customShapePreset, s.customShapeGroup,
                                docW * s.shapeX0Norm, docH * s.shapeY0Norm,
                                docW * s.shapeX1Norm, docH * s.shapeY1Norm,
                                s.shapeFillHex, s.shapeStrokeHex, s.shapeStrokeWidth, s.customShapeKeepAspect,
                                rotationDeg = s.shapeRotDeg
                            )
                        }
                    } else {
                        vm.updateProxyShape(
                            s.shapeKind,
                            docW * s.shapeX0Norm, docH * s.shapeY0Norm,
                            docW * s.shapeX1Norm, docH * s.shapeY1Norm,
                            s.shapeFillHex, s.shapeStrokeHex, s.shapeStrokeWidth, s.shapeCornerRadius, s.shapeSides,
                            rotationDeg = s.shapeRotDeg
                        )
                    }
                }

                val shapeWPx = abs(s.shapeX1Norm - s.shapeX0Norm) * docW
                val shapeHPx = abs(s.shapeY1Norm - s.shapeY0Norm) * docH
                val shapeMaxDim = kotlin.math.max(shapeWPx, shapeHPx)
                val isShape1to1Now = s.shapeKind != "line" && shapeMaxDim > 4f &&
                    (abs(shapeWPx - shapeHPx) / shapeMaxDim) < 0.005f

                androidx.compose.foundation.Canvas(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(docW, docH, s.shapeKind, s.customShapePreset, s.customShapeGroup, s.customShapeKeepAspect, s.shapeFillHex, s.shapeStrokeHex, s.shapeStrokeWidth, s.shapeCornerRadius, s.shapeSides) {
                            if (s.shapeKind == "line") {
                                var dragMode = 5 // 1=start, 3=end, 5=body move
                                var lastDocX = 0f
                                var lastDocY = 0f
                                detectDragGestures(
                                    onDragStart = { pos ->
                                        val (c0x, c0y) = viewRef.docToScreen(docW * s.shapeX0Norm, docH * s.shapeY0Norm)
                                        val (c1x, c1y) = viewRef.docToScreen(docW * s.shapeX1Norm, docH * s.shapeY1Norm)
                                        val (dx, dy) = viewRef.screenToDoc(pos.x, pos.y)
                                        lastDocX = dx
                                        lastDocY = dy
                                        val d0 = hypot(pos.x - c0x, pos.y - c0y)
                                        val d1 = hypot(pos.x - c1x, pos.y - c1y)
                                        dragMode = when {
                                            d0 <= handleHitPx -> 1
                                            d1 <= handleHitPx -> 3
                                            else -> 5
                                        }
                                    },
                                    onDrag = { change, _ ->
                                        change.consume()
                                        val (dx, dy) = viewRef.screenToDoc(change.position.x, change.position.y)
                                        val nx = (dx / docW).coerceIn(0f, 1f)
                                        val ny = (dy / docH).coerceIn(0f, 1f)
                                        when (dragMode) {
                                            1 -> { s.shapeX0Norm = nx; s.shapeY0Norm = ny }
                                            3 -> { s.shapeX1Norm = nx; s.shapeY1Norm = ny }
                                            else -> {
                                                val dnx = (dx - lastDocX) / docW
                                                val dny = (dy - lastDocY) / docH
                                                lastDocX = dx
                                                lastDocY = dy
                                                val bx0 = min(s.shapeX0Norm, s.shapeX1Norm)
                                                val bx1 = kotlin.math.max(s.shapeX0Norm, s.shapeX1Norm)
                                                val by0 = min(s.shapeY0Norm, s.shapeY1Norm)
                                                val by1 = kotlin.math.max(s.shapeY0Norm, s.shapeY1Norm)
                                                val loX = -0.2f - bx0
                                                val hiX = (1.2f - bx1).coerceAtLeast(loX)
                                                val loY = -0.2f - by0
                                                val hiY = (1.2f - by1).coerceAtLeast(loY)
                                                val cdx = dnx.coerceIn(loX, hiX)
                                                val cdy = dny.coerceIn(loY, hiY)
                                                s.shapeX0Norm += cdx
                                                s.shapeX1Norm += cdx
                                                s.shapeY0Norm += cdy
                                                s.shapeY1Norm += cdy
                                            }
                                        }
                                        dispatchShapeProxy()
                                    }
                                )
                            } else {
                                // v3.0.8: 9-Handle Zero-Jump Proportional Scale, Local-Axis Stretch, 360° Rotate + Smart Guides + 2-Finger Pinch/Rotate
                                awaitPointerEventScope {
                                    while (true) {
                                        val down = awaitFirstDown(requireUnconsumed = false)
                                        down.consume()

                                        val nx0 = min(s.shapeX0Norm, s.shapeX1Norm)
                                        val nx1 = kotlin.math.max(s.shapeX0Norm, s.shapeX1Norm)
                                        val ny0 = min(s.shapeY0Norm, s.shapeY1Norm)
                                        val ny1 = kotlin.math.max(s.shapeY0Norm, s.shapeY1Norm)
                                        s.shapeX0Norm = nx0; s.shapeX1Norm = nx1; s.shapeY0Norm = ny0; s.shapeY1Norm = ny1

                                        val initCx = (nx0 + nx1) * 0.5f * docW
                                        val initCy = (ny0 + ny1) * 0.5f * docH
                                        val initW = ((nx1 - nx0) * docW).coerceAtLeast(16f)
                                        val initH = ((ny1 - ny0) * docH).coerceAtLeast(16f)
                                        val initRotDeg = s.shapeRotDeg

                                        val initRotRad = Math.toRadians(initRotDeg.toDouble())
                                        val cInit = kotlin.math.cos(initRotRad).toFloat()
                                        val sInit = kotlin.math.sin(initRotRad).toFloat()

                                        fun initCornerScreen(lx: Float, ly: Float): Offset {
                                            val rx = lx * cInit - ly * sInit
                                            val ry = lx * sInit + ly * cInit
                                            val (sx, sy) = viewRef.docToScreen(initCx + rx, initCy + ry)
                                            return Offset(sx, sy)
                                        }

                                        val h0 = initCornerScreen(-initW * 0.5f, -initH * 0.5f)
                                        val h1 = initCornerScreen(initW * 0.5f, -initH * 0.5f)
                                        val h2 = initCornerScreen(initW * 0.5f, initH * 0.5f)
                                        val h3 = initCornerScreen(-initW * 0.5f, initH * 0.5f)
                                        val h4 = Offset((h0.x + h1.x) * 0.5f, (h0.y + h1.y) * 0.5f)
                                        val h5 = Offset((h1.x + h2.x) * 0.5f, (h1.y + h2.y) * 0.5f)
                                        val h6 = Offset((h2.x + h3.x) * 0.5f, (h2.y + h3.y) * 0.5f)
                                        val h7 = Offset((h3.x + h0.x) * 0.5f, (h3.y + h0.y) * 0.5f)
                                        val uV = Offset(h0.x - h3.x, h0.y - h3.y)
                                        val uL = hypot(uV.x.toDouble(), uV.y.toDouble()).toFloat().coerceAtLeast(1f)
                                        val h8 = Offset(h4.x + (uV.x / uL) * rotArmPx, h4.y + (uV.y / uL) * rotArmPx)
                                        val handles = listOf(h0, h1, h2, h3, h4, h5, h6, h7, h8)

                                        val (boxCx, boxCy) = viewRef.docToScreen(initCx, initCy)
                                        val canvasRotDeg = Math.toDegrees(viewRef.getRotationRad().toDouble()).toFloat()
                                        val phi = Math.toRadians((initRotDeg + canvasRotDeg).toDouble()).toFloat()
                                        val cosNeg = kotlin.math.cos(-phi)
                                        val sinNeg = kotlin.math.sin(-phi)

                                        val screenHalfW = hypot((h1.x - h0.x).toDouble(), (h1.y - h0.y).toDouble()).toFloat() * 0.5f
                                        val screenHalfH = hypot((h3.x - h0.x).toDouble(), (h3.y - h0.y).toDouble()).toFloat() * 0.5f

                                        var grab = -1
                                        var bestD = handleHitPx
                                        handles.forEachIndexed { idx, pt ->
                                            val d = hypot((down.position.x - pt.x).toDouble(), (down.position.y - pt.y).toDouble()).toFloat()
                                            if (d < bestD) {
                                                bestD = d
                                                grab = idx
                                            }
                                        }

                                        val relX0 = down.position.x - boxCx
                                        val relY0 = down.position.y - boxCy
                                        val localX0 = relX0 * cosNeg - relY0 * sinNeg
                                        val localY0 = relX0 * sinNeg + relY0 * cosNeg
                                        val startInside = grab >= 0 || (abs(localX0) <= screenHalfW && abs(localY0) <= screenHalfH)

                                        val d0 = hypot(relX0.toDouble(), relY0.toDouble()).toFloat().coerceAtLeast(20f)
                                        val initAng = kotlin.math.atan2(relY0.toDouble(), relX0.toDouble()).toFloat()

                                        val initBoundsEntry = uniffi.kastamonushop_ffi.LayerBoundsEntry(
                                            layerId = ULong.MAX_VALUE,
                                            name = "",
                                            layerKind = "shape",
                                            locked = false,
                                            x0 = (initCx - initW * 0.5f).roundToInt(),
                                            y0 = (initCy - initH * 0.5f).roundToInt(),
                                            x1 = (initCx + initW * 0.5f).roundToInt(),
                                            y1 = (initCy + initH * 0.5f).roundToInt(),
                                            orientedCx = initCx,
                                            orientedCy = initCy,
                                            orientedW = initW,
                                            orientedH = initH,
                                            rotDeg = initRotDeg
                                        )

                                        var prevSingle = down.position
                                        var totalSingleMove = 0f
                                        var rawDx = 0f
                                        var rawDy = 0f
                                        var curCx = initCx
                                        var curCy = initCy
                                        var curW = initW
                                        var curH = initH
                                        var curRotDeg = initRotDeg
                                        var wasSnapX = false
                                        var wasSnapY = false

                                        var twoFingerMode = 0 // 0=none, 1=shape pinch/rotate, 2=canvas pinch/pan
                                        var initTwoDist = 1f
                                        var initTwoAng = 0f
                                        var initTwoW = initW
                                        var initTwoH = initH
                                        var initTwoRot = initRotDeg
                                        var prevTwoDist = 1f
                                        var prevMid = Offset.Zero

                                        fun commitShapeRect(cx: Float, cy: Float, w: Float, h: Float, rotDeg: Float) {
                                            s.shapeX0Norm = (cx - w * 0.5f) / docW
                                            s.shapeX1Norm = (cx + w * 0.5f) / docW
                                            s.shapeY0Norm = (cy - h * 0.5f) / docH
                                            s.shapeY1Norm = (cy + h * 0.5f) / docH
                                            s.shapeRotDeg = rotDeg
                                            dispatchShapeProxy()
                                        }

                                        while (true) {
                                            val ev = awaitPointerEvent()
                                            val pressed = ev.changes.filter { it.pressed }
                                            if (pressed.isEmpty()) {
                                                shapeSmartGuides = emptyList()
                                                break
                                            }

                                            if (pressed.size >= 2) {
                                                val a0 = pressed[0].position
                                                val a1 = pressed[1].position
                                                val mid = Offset((a0.x + a1.x) * 0.5f, (a0.y + a1.y) * 0.5f)
                                                val dist = hypot((a1.x - a0.x).toDouble(), (a1.y - a0.y).toDouble()).toFloat().coerceAtLeast(1f)
                                                val ang = kotlin.math.atan2((a1.y - a0.y).toDouble(), (a1.x - a0.x).toDouble()).toFloat()

                                                if (twoFingerMode == 0) {
                                                    val (curSCx, curSCy) = viewRef.docToScreen(curCx, curCy)
                                                    val curPhi = Math.toRadians((curRotDeg + Math.toDegrees(viewRef.getRotationRad().toDouble())).toDouble()).toFloat()
                                                    val cN = kotlin.math.cos(-curPhi)
                                                    val sN = kotlin.math.sin(-curPhi)
                                                    val zNow = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                                    val curHalfSW = curW * 0.5f * zNow
                                                    val curHalfSH = curH * 0.5f * zNow
                                                    val a0LocX = (a0.x - curSCx) * cN - (a0.y - curSCy) * sN
                                                    val a0LocY = (a0.x - curSCx) * sN + (a0.y - curSCy) * cN
                                                    val a1LocX = (a1.x - curSCx) * cN - (a1.y - curSCy) * sN
                                                    val a1LocY = (a1.x - curSCx) * sN + (a1.y - curSCy) * cN
                                                    val p0In = abs(a0LocX) <= curHalfSW + twoFingerMarginPx &&
                                                        abs(a0LocY) <= curHalfSH + twoFingerMarginPx
                                                    val p1In = abs(a1LocX) <= curHalfSW + twoFingerMarginPx &&
                                                        abs(a1LocY) <= curHalfSH + twoFingerMarginPx
                                                    twoFingerMode = if (p0In && p1In) 1 else 2
                                                    initTwoDist = dist.coerceAtLeast(20f)
                                                    initTwoAng = ang
                                                    initTwoW = curW
                                                    initTwoH = curH
                                                    initTwoRot = curRotDeg
                                                    prevTwoDist = dist
                                                    prevMid = mid
                                                    shapeSmartGuides = emptyList()
                                                } else {
                                                    val dPan = mid - prevMid
                                                    if (twoFingerMode == 1) {
                                                        val z = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                                        val factor = (dist / initTwoDist).coerceIn(0.10f, 5.0f)
                                                        curW = (initTwoW * factor).coerceIn(16f, docW * 2f)
                                                        curH = (initTwoH * factor).coerceIn(16f, docH * 2f)
                                                        val cRot = viewRef.getRotationRad()
                                                        val cR = kotlin.math.cos(-cRot)
                                                        val sR = kotlin.math.sin(-cRot)
                                                        curCx = (curCx + (dPan.x * cR - dPan.y * sR) / z).coerceIn(-docW * 0.2f, docW * 1.2f)
                                                        curCy = (curCy + (dPan.x * sR + dPan.y * cR) / z).coerceIn(-docH * 0.2f, docH * 1.2f)
                                                        var dAng = Math.toDegrees((ang - initTwoAng).toDouble()).toFloat()
                                                        if (dAng > 180f) dAng -= 360f
                                                        if (dAng < -180f) dAng += 360f
                                                        val (snapped, trig) = snapAngle90(initTwoRot + dAng, curRotDeg)
                                                        if (trig) shapeHaptic.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                                                        curRotDeg = snapped
                                                        commitShapeRect(curCx, curCy, curW, curH, curRotDeg)
                                                    } else {
                                                        val step = (dist / prevTwoDist.coerceAtLeast(16f)).coerceIn(0.88f, 1.14f)
                                                        viewRef.applyExternalPinchPan(step, dPan.x, dPan.y, mid.x, mid.y)
                                                        s.cameraTick++
                                                    }
                                                    prevTwoDist = dist
                                                    prevMid = mid
                                                }
                                                pressed.forEach { it.consume() }
                                            } else if (twoFingerMode != 0) {
                                                twoFingerMode = 0
                                                prevSingle = pressed[0].position
                                                pressed[0].consume()
                                            } else {
                                                val ch = pressed[0]
                                                val pan = ch.position - prevSingle
                                                prevSingle = ch.position
                                                totalSingleMove += pan.getDistance()

                                                if (pan != Offset.Zero) {
                                                    if (startInside) {
                                                        if (totalSingleMove >= 2f) {
                                                            when (grab) {
                                                                in 0..3 -> {
                                                                    // 4 Amber Corners: zero-jump proportional scale (exact aspect ratio preserved)
                                                                    val dNow = hypot((ch.position.x - boxCx).toDouble(), (ch.position.y - boxCy).toDouble()).toFloat()
                                                                    val factor = (dNow / d0).coerceIn(0.10f, 5.0f)
                                                                    curW = (initW * factor).coerceIn(16f, docW * 2f)
                                                                    curH = (initH * factor).coerceIn(16f, docH * 2f)
                                                                    shapeSmartGuides = emptyList()
                                                                    commitShapeRect(curCx, curCy, curW, curH, curRotDeg)
                                                                }
                                                                5, 7 -> {
                                                                    // Right / Left Turquoise Handles: local-X independent stretch (zero shear)
                                                                    val rx = ch.position.x - boxCx
                                                                    val ry = ch.position.y - boxCy
                                                                    val localXNow = rx * cosNeg - ry * sinNeg
                                                                    val factorX = (abs(localXNow) / abs(localX0).coerceAtLeast(20f)).coerceIn(0.10f, 5.0f)
                                                                    curW = (initW * factorX).coerceIn(16f, docW * 2f)
                                                                    shapeSmartGuides = emptyList()
                                                                    commitShapeRect(curCx, curCy, curW, curH, curRotDeg)
                                                                }
                                                                4, 6 -> {
                                                                    // Top / Bottom Turquoise Handles: local-Y independent stretch (zero shear)
                                                                    val rx = ch.position.x - boxCx
                                                                    val ry = ch.position.y - boxCy
                                                                    val localYNow = rx * sinNeg + ry * cosNeg
                                                                    val factorY = (abs(localYNow) / abs(localY0).coerceAtLeast(20f)).coerceIn(0.10f, 5.0f)
                                                                    curH = (initH * factorY).coerceIn(16f, docH * 2f)
                                                                    shapeSmartGuides = emptyList()
                                                                    commitShapeRect(curCx, curCy, curW, curH, curRotDeg)
                                                                }
                                                                8 -> {
                                                                    // Top Rotation Arm: smooth 360° + ±4° magnetic snap at 0°/±90°/180° + haptic
                                                                    val curAng = kotlin.math.atan2((ch.position.y - boxCy).toDouble(), (ch.position.x - boxCx).toDouble()).toFloat()
                                                                    var dAng = Math.toDegrees((curAng - initAng).toDouble()).toFloat()
                                                                    if (dAng > 180f) dAng -= 360f
                                                                    if (dAng < -180f) dAng += 360f
                                                                    val (snapped, trig) = snapAngle90(initRotDeg + dAng, curRotDeg)
                                                                    if (trig) shapeHaptic.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                                                                    curRotDeg = snapped
                                                                    shapeSmartGuides = emptyList()
                                                                    commitShapeRect(curCx, curCy, curW, curH, curRotDeg)
                                                                }
                                                                else -> {
                                                                    // Body Drag: canvas-rotation-aware delta + Smart Guides
                                                                    val z = viewRef.getCurrentZoom().coerceAtLeast(0.05f)
                                                                    val rotRad = viewRef.getRotationRad()
                                                                    val cR = kotlin.math.cos(-rotRad)
                                                                    val sR = kotlin.math.sin(-rotRad)
                                                                    rawDx += (pan.x * cR - pan.y * sR) / z
                                                                    rawDy += (pan.x * sR + pan.y * cR) / z
                                                                    val snap = computeDirectSmartSnap(
                                                                        active = initBoundsEntry,
                                                                        rawDx = rawDx,
                                                                        rawDy = rawDy,
                                                                        docW = docW,
                                                                        docH = docH,
                                                                        others = curOtherBounds,
                                                                        zoom = z,
                                                                        isPureMove = false
                                                                    )
                                                                    if ((snap.snappedX && !wasSnapX) || (snap.snappedY && !wasSnapY)) {
                                                                        shapeHaptic.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                                                                    }
                                                                    wasSnapX = snap.snappedX
                                                                    wasSnapY = snap.snappedY
                                                                    shapeSmartGuides = snap.guides
                                                                    curCx = (initCx + snap.dx).coerceIn(-docW * 0.2f, docW * 1.2f)
                                                                    curCy = (initCy + snap.dy).coerceIn(-docH * 0.2f, docH * 1.2f)
                                                                    commitShapeRect(curCx, curCy, curW, curH, curRotDeg)
                                                                }
                                                            }
                                                        }
                                                        ch.consume()
                                                    } else if (totalSingleMove >= 6f) {
                                                        viewRef.applyExternalPinchPan(1f, pan.x, pan.y)
                                                        s.cameraTick++
                                                        ch.consume()
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        })
                ) {
                    val _camT = s.cameraTick
                    if (_camT < 0) return@Canvas
                    if (s.shapeKind == "line") {
                        val (sx0, sy0) = viewRef.docToScreen(docW * s.shapeX0Norm, docH * s.shapeY0Norm)
                        val (sx1, sy1) = viewRef.docToScreen(docW * s.shapeX1Norm, docH * s.shapeY1Norm)
                        drawLine(Color(0xCC4F9CFF), Offset(sx0, sy0), Offset(sx1, sy1), strokeWidth = 2.5f)
                        listOf(Offset(sx0, sy0), Offset(sx1, sy1)).forEach { pt ->
                            drawCircle(Color.White, radius = 10f, center = pt)
                            drawCircle(Color(0xFF4F9CFF), radius = 6f, center = pt)
                        }
                    } else {
                        val dash = PathEffect.dashPathEffect(floatArrayOf(10f, 6f), 0f)
                        for (g in shapeSmartGuides) {
                            val guideColor = if (g.isCanvasCenter) Color(0xFFFF3B9A) else Color(0xFF22D3EE)
                            if (g.isVertical) {
                                val (gx0, gy0) = viewRef.docToScreen(g.docCoord, 0f)
                                val (gx1, gy1) = viewRef.docToScreen(g.docCoord, docH)
                                drawLine(
                                    color = guideColor,
                                    start = Offset(gx0, gy0),
                                    end = Offset(gx1, gy1),
                                    strokeWidth = 2.2f,
                                    pathEffect = if (g.isCanvasCenter) null else dash
                                )
                            } else {
                                val (gx0, gy0) = viewRef.docToScreen(0f, g.docCoord)
                                val (gx1, gy1) = viewRef.docToScreen(docW, g.docCoord)
                                drawLine(
                                    color = guideColor,
                                    start = Offset(gx0, gy0),
                                    end = Offset(gx1, gy1),
                                    strokeWidth = 2.2f,
                                    pathEffect = if (g.isCanvasCenter) null else dash
                                )
                            }
                        }

                        val cx = (s.shapeX0Norm + s.shapeX1Norm) * 0.5f * docW
                        val cy = (s.shapeY0Norm + s.shapeY1Norm) * 0.5f * docH
                        val halfW = (abs(s.shapeX1Norm - s.shapeX0Norm) * docW * 0.5f).coerceAtLeast(8f)
                        val halfH = (abs(s.shapeY1Norm - s.shapeY0Norm) * docH * 0.5f).coerceAtLeast(8f)
                        val rotRad = Math.toRadians(s.shapeRotDeg.toDouble())
                        val cR = kotlin.math.cos(rotRad).toFloat()
                        val sR = kotlin.math.sin(rotRad).toFloat()

                        fun docCornerScreen(lx: Float, ly: Float): Offset {
                            val rx = lx * cR - ly * sR
                            val ry = lx * sR + ly * cR
                            val (sx, sy) = viewRef.docToScreen(cx + rx, cy + ry)
                            return Offset(sx, sy)
                        }

                        val p0 = docCornerScreen(-halfW, -halfH)
                        val p1 = docCornerScreen(halfW, -halfH)
                        val p2 = docCornerScreen(halfW, halfH)
                        val p3 = docCornerScreen(-halfW, halfH)
                        val pTop = Offset((p0.x + p1.x) * 0.5f, (p0.y + p1.y) * 0.5f)
                        val pRight = Offset((p1.x + p2.x) * 0.5f, (p1.y + p2.y) * 0.5f)
                        val pBottom = Offset((p2.x + p3.x) * 0.5f, (p2.y + p3.y) * 0.5f)
                        val pLeft = Offset((p3.x + p0.x) * 0.5f, (p3.y + p0.y) * 0.5f)
                        val upVec = Offset(p0.x - p3.x, p0.y - p3.y)
                        val upLen = hypot(upVec.x.toDouble(), upVec.y.toDouble()).toFloat().coerceAtLeast(1f)
                        val pRot = Offset(pTop.x + (upVec.x / upLen) * rotArmPx, pTop.y + (upVec.y / upLen) * rotArmPx)

                        val accent = StudioDesignTokens.Accent
                        val turquoiseStretch = Color(0xFF14B8A6)
                        val corners = listOf(p0, p1, p2, p3)
                        for (i in 0..3) {
                            val a = corners[i]
                            val bPt = corners[(i + 1) % 4]
                            drawLine(color = Color(0x88000000), start = a, end = bPt, strokeWidth = 3.5f)
                            drawLine(color = accent, start = a, end = bPt, strokeWidth = 1.8f)
                        }

                        // Rotation arm + top round handle (grab = 8)
                        drawLine(color = Color(0x88000000), start = pTop, end = pRot, strokeWidth = 3.2f)
                        drawLine(color = accent, start = pTop, end = pRot, strokeWidth = 1.8f)
                        drawCircle(color = Color.White, radius = 10f, center = pRot)
                        drawCircle(color = accent, radius = 10f, center = pRot, style = Stroke(width = 2.5f))
                        drawCircle(color = accent, radius = 3.5f, center = pRot)

                        // 4 Amber Corner Handles (0..3)
                        for (c in corners) {
                            drawCircle(color = Color.White, radius = 9f, center = c)
                            drawCircle(color = accent, radius = 9f, center = c, style = Stroke(width = 2.5f))
                        }

                        // 4 Turquoise Edge Midpoint Handles (4..7)
                        for (m in listOf(pTop, pRight, pBottom, pLeft)) {
                            drawCircle(color = turquoiseStretch, radius = 8f, center = m)
                            drawCircle(color = Color.White, radius = 8f, center = m, style = Stroke(width = 2f))
                        }
                    }
                }
                if (s.shapeKind != "line") {
                    val wPct = (abs(s.shapeX1Norm - s.shapeX0Norm) * 100f).roundToInt()
                    val hPct = (abs(s.shapeY1Norm - s.shapeY0Norm) * 100f).roundToInt()
                    val rotInt = normalizeDeg(s.shapeRotDeg).roundToInt()
                    val hudText = if (isShape1to1Now || wPct == hPct) {
                        "$wPct% · ${rotInt}°"
                    } else {
                        "$wPct%×$hPct% · ${rotInt}°"
                    }
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .statusBarsPadding()
                            .padding(top = topHudOffset, start = 12.dp),
                        contentAlignment = Alignment.TopStart
                    ) {
                        Surface(
                            shape = RoundedCornerShape(18.dp),
                            color = if (isShape1to1Now) Color(0xE6143326) else Color(0xE6141822),
                            border = androidx.compose.foundation.BorderStroke(
                                1.dp,
                                if (isShape1to1Now) Color(0xFF10B981) else StudioDesignTokens.Accent
                            ),
                            modifier = Modifier
                                .heightIn(min = 36.dp)
                                .widthIn(max = 188.dp)
                        ) {
                            Box(
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                                contentAlignment = Alignment.CenterStart
                            ) {
                                Text(
                                    text = hudText,
                                    color = if (isShape1to1Now) Color(0xFF6EE7B7) else Color.White,
                                    fontSize = 11.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    maxLines = 1,
                                    softWrap = false,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                        }
                    }
                }
            }
        }

        // v0.9.8 Interactive 60 FPS On-Canvas Liquify Drag Overlay
        if (s.activePanel == BottomPanel.LIQUIFY_EDIT) {
            val viewRef = s.canvasViewRef
            if (viewRef != null) {
                androidx.compose.foundation.Canvas(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(
                            if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(s.liquifyTool, s.liquifySize, s.liquifyPressure) {
                            awaitPointerEventScope {
                                while (true) {
                                    val firstDown = awaitFirstDown(requireUnconsumed = false)
                                var singleStrokeActive = false
                                var pinchActive = false
                                var prevDist = 0f
                                var prevCentroid = Offset.Zero
                                val downPos = firstDown.position

                                while (true) {
                                    val event = awaitPointerEvent()
                                    val pressed = event.changes.filter { it.pressed }
                                    if (pressed.isEmpty()) {
                                        if (singleStrokeActive) {
                                            vm.onLiquifyEnd()
                                        }
                                        s.liquifyCursorScreen = null
                                        break
                                    }
                                    if (pressed.size >= 2) {
                                        if (singleStrokeActive) {
                                            vm.onLiquifyEnd()
                                            singleStrokeActive = false
                                        }
                                        s.liquifyCursorScreen = null
                                        val p0 = pressed[0].position
                                        val p1 = pressed[1].position
                                        val dist = kotlin.math.hypot((p1.x - p0.x).toDouble(), (p1.y - p0.y).toDouble()).toFloat().coerceAtLeast(1f)
                                        val centroid = Offset((p0.x + p1.x) * 0.5f, (p0.y + p1.y) * 0.5f)
                                        if (pinchActive && prevDist > 1f) {
                                            val zf = (dist / prevDist).coerceIn(0.85f, 1.18f)
                                            viewRef.applyExternalPinchPan(zf, centroid.x - prevCentroid.x, centroid.y - prevCentroid.y, centroid.x, centroid.y)
                                        }
                                        prevDist = dist
                                        prevCentroid = centroid
                                        pinchActive = true
                                        pressed.forEach { it.consume() }
                                    } else if (!pinchActive) {
                                        val ch = pressed[0]
                                        val pos = ch.position
                                        ch.consume()
                                        if (!singleStrokeActive) {
                                            val moved = kotlin.math.hypot((pos.x - downPos.x).toDouble(), (pos.y - downPos.y).toDouble()).toFloat()
                                            if (moved > 3f || s.liquifyTool == "bloat" || s.liquifyTool == "pucker" || s.liquifyTool == "twirlCw") {
                                                singleStrokeActive = true
                                                s.liquifyCursorScreen = pos
                                                val (dx0, dy0) = viewRef.screenToDoc(downPos.x, downPos.y)
                                                vm.onLiquifyStartPro(s.liquifyTool, s.liquifySize, s.liquifyPressure, s.liquifyDensity, s.liquifyRate, dx0, dy0)
                                                val (dx, dy) = viewRef.screenToDoc(pos.x, pos.y)
                                                vm.onLiquifyMove(dx, dy)
                                            }
                                        } else {
                                            s.liquifyCursorScreen = pos
                                            val (dx, dy) = viewRef.screenToDoc(pos.x, pos.y)
                                            vm.onLiquifyMove(dx, dy)
                                        }
                                    }
                                }
                                }
                            }
                        }
                        )
                ) {
                    val cur = s.liquifyCursorScreen
                    if (cur != null) {
                        val rPx = (s.liquifySize * 0.5f * viewRef.getCurrentZoom()).coerceIn(10f, 360f)
                        drawCircle(Color.White.copy(alpha = 0.85f), radius = rPx, center = cur, style = Stroke(width = 2.2f))
                        drawCircle(Color(0x884F9CFF), radius = (rPx - 2f).coerceAtLeast(4f), center = cur, style = Stroke(width = 1.2f))
                    }
                }
            }
        }

        // v2.4.0 Parça 3 (Blok 1): Global 1-Tap Floating Selection Pill — clear or invert selection from ANY tool!
        if (state.selectionBounds != null) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .padding(top = topHudOffset + 48.dp, start = 12.dp, end = 12.dp),
                contentAlignment = Alignment.TopCenter
            ) {
                Surface(
                    shape = RoundedCornerShape(20.dp),
                    color = Color(0xE6141720),
                    border = androidx.compose.foundation.BorderStroke(1.dp, Color(0x66F59E0B)),
                    shadowElevation = 6.dp
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        // Pinned left: × Bırak never scrolls off-screen
                        Row(
                            modifier = Modifier
                                .heightIn(min = 44.dp)
                                .clip(RoundedCornerShape(14.dp))
                                .background(Color(0x2EFF5252))
                                .clickable { vm.deselect() }
                                .padding(horizontal = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Icon(Icons.Default.Close, contentDescription = "Bırak", tint = Color(0xFFFF8A8A), modifier = Modifier.size(14.dp))
                            Text("Bırak", color = Color(0xFFFFB4B4), fontSize = 11.sp, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
                        }
                        Spacer(Modifier.width(4.dp))
                        Box(Modifier.width(1.dp).height(16.dp).background(Color(0x33FFFFFF)))
                        Spacer(Modifier.width(4.dp))
                        Row(
                            modifier = Modifier.horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Box(
                                modifier = Modifier
                                    .heightIn(min = 44.dp)
                                    .clip(RoundedCornerShape(14.dp))
                                    .clickable { vm.selectInverse() }
                                    .padding(horizontal = 8.dp),
                                contentAlignment = Alignment.Center
                            ) {
                                Text("Ters Çevir", color = Color(0xFFF59E0B), fontSize = 11.sp, fontWeight = FontWeight.Medium, maxLines = 1, softWrap = false)
                            }
                            Box(Modifier.width(1.dp).height(14.dp).background(Color(0x33FFFFFF)))
                            Box(
                                modifier = Modifier
                                    .heightIn(min = 44.dp)
                                    .clip(RoundedCornerShape(14.dp))
                                    .clickable { vm.floatSelectionPro(copy = false) }
                                    .padding(horizontal = 8.dp),
                                contentAlignment = Alignment.Center
                            ) {
                                Text("Yüzdür", color = Color(0xFF93C5FD), fontSize = 11.sp, fontWeight = FontWeight.Medium, maxLines = 1, softWrap = false)
                            }
                            Box(Modifier.width(1.dp).height(14.dp).background(Color(0x33FFFFFF)))
                            Box(
                                modifier = Modifier
                                    .heightIn(min = 44.dp)
                                    .clip(RoundedCornerShape(14.dp))
                                    .clickable { vm.floatSelectionPro(copy = true) }
                                    .padding(horizontal = 8.dp),
                                contentAlignment = Alignment.Center
                            ) {
                                Text("Kopya", color = Color(0xFF6EE7B7), fontSize = 11.sp, fontWeight = FontWeight.Medium, maxLines = 1, softWrap = false)
                            }
                            Box(Modifier.width(1.dp).height(14.dp).background(Color(0x33FFFFFF)))
                            Box(
                                modifier = Modifier
                                    .heightIn(min = 44.dp)
                                    .clip(RoundedCornerShape(14.dp))
                                    .clickable { vm.dropFloatingSelectionPro() }
                                    .padding(horizontal = 8.dp),
                                contentAlignment = Alignment.Center
                            ) {
                                Text("Sabitle", color = Color(0xFFE2E8F0), fontSize = 11.sp, fontWeight = FontWeight.Medium, maxLines = 1, softWrap = false)
                            }
                        }
                    }
                }
            }
        }

        // v2.4.0 Parça 3 (Blok 2): Liquify Lasso Freeze Touch Overlay
        if (s.activePanel == BottomPanel.LIQUIFY_EDIT && s.liquifyTool == "lassoFreeze" && !s.singleFingerPanMode) {
            val viewRef = s.canvasViewRef
            if (viewRef != null) {
                Canvas(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(viewRef, s.liquifyTool) {
                            detectDragGestures(
                                onDragStart = { pos -> s.liquifyLassoPoints = listOf(pos) },
                                onDrag = { change, _ ->
                                    change.consume()
                                    val prev = s.liquifyLassoPoints.lastOrNull()
                                    if (prev == null || kotlin.math.hypot((change.position.x - prev.x).toDouble(), (change.position.y - prev.y).toDouble()) > 6.0) {
                                        s.liquifyLassoPoints = s.liquifyLassoPoints + change.position
                                    }
                                },
                                onDragEnd = {
                                    val pts = s.liquifyLassoPoints
                                    s.liquifyLassoPoints = emptyList()
                                    if (pts.size >= 3) {
                                        val docPts = pts.map { p ->
                                            val (dx, dy) = viewRef.screenToDoc(p.x, p.y)
                                            uniffi.kastamonushop_ffi.StrokeSample(dx, dy, 1f, 0f, 0f)
                                        }
                                        vm.liquifyLassoMask(docPts, freeze = true)
                                    }
                                },
                                onDragCancel = { s.liquifyLassoPoints = emptyList() }
                            )
                        }
                ) {
                    if (s.liquifyLassoPoints.size >= 2) {
                        val path = Path().apply {
                            moveTo(s.liquifyLassoPoints.first().x, s.liquifyLassoPoints.first().y)
                            s.liquifyLassoPoints.drop(1).forEach { lineTo(it.x, it.y) }
                        }
                        drawPath(path, color = Color(0xFFFF4D6D), style = Stroke(width = 3f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(12f, 8f))))
                    }
                }
            }
        }

        // v2.4.0 Parça 3 (Blok 5a): CAF Green/Red Sampling Brush Overlay
        if (s.activePanel == BottomPanel.CONTENT_AWARE_FILL_EDIT && s.cafBrushActive && !s.singleFingerPanMode) {
            val viewRef = s.canvasViewRef
            if (viewRef != null) {
                Canvas(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(viewRef, s.cafBrushAdd, s.cafBrushSize) {
                            detectDragGestures(
                                onDragStart = { pos -> s.cafActiveScreenStroke = listOf(pos) },
                                onDrag = { change, _ ->
                                    change.consume()
                                    s.cafActiveScreenStroke = s.cafActiveScreenStroke + change.position
                                },
                                onDragEnd = {
                                    val pts = s.cafActiveScreenStroke
                                    s.cafActiveScreenStroke = emptyList()
                                    if (pts.isNotEmpty()) {
                                        val docPts = pts.map { p ->
                                            val (dx, dy) = viewRef.screenToDoc(p.x, p.y)
                                            uniffi.kastamonushop_ffi.StrokeSample(dx, dy, 1f, 0f, 0f)
                                        }
                                        val entry = uniffi.kastamonushop_ffi.CafSamplingStrokeInput(s.cafBrushAdd, s.cafBrushSize, docPts)
                                        s.cafStrokes = (s.cafStrokes + entry).takeLast(state.historyLimit.coerceAtLeast(32))
                                        if (s.cafBrushAdd && s.cafSampling != "custom") s.cafSampling = "custom"
                                        vm.updateProxyContentAwareFillPro(
                                            s.cafSampling, s.cafColorAdaptation, s.cafRotationAdaptation,
                                            s.cafScale, s.cafMirror, s.cafSampleAllLayers, s.cafStrokes
                                        )
                                    }
                                },
                                onDragCancel = { s.cafActiveScreenStroke = emptyList() }
                            )
                        }
                ) {
                    val col = if (s.cafBrushAdd) Color(0x664ADE80) else Color(0x66FF5252)
                    val rPx = (s.cafBrushSize * 0.5f * viewRef.getCurrentZoom()).coerceIn(8f, 120f)
                    s.cafActiveScreenStroke.forEach { pt -> drawCircle(col, radius = rPx, center = pt) }
                }
            }
        }

        // v2.4.0 Parça 3 (Blok 5b): CAS Blue Protect Mask Brush Overlay
        if (s.activePanel == BottomPanel.CONTENT_AWARE_SCALE_EDIT && s.casBrushActive && !s.singleFingerPanMode) {
            val viewRef = s.canvasViewRef
            if (viewRef != null) {
                Canvas(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(viewRef, s.casBrushAdd, s.casBrushSize) {
                            detectDragGestures(
                                onDragStart = { pos -> s.casActiveScreenStroke = listOf(pos) },
                                onDrag = { change, _ ->
                                    change.consume()
                                    s.casActiveScreenStroke = s.casActiveScreenStroke + change.position
                                },
                                onDragEnd = {
                                    val pts = s.casActiveScreenStroke
                                    s.casActiveScreenStroke = emptyList()
                                    if (pts.isNotEmpty()) {
                                        val docPts = pts.map { p ->
                                            val (dx, dy) = viewRef.screenToDoc(p.x, p.y)
                                            uniffi.kastamonushop_ffi.StrokeSample(dx, dy, 1f, 0f, 0f)
                                        }
                                        val entry = uniffi.kastamonushop_ffi.CafSamplingStrokeInput(s.casBrushAdd, s.casBrushSize, docPts)
                                        s.casProtectStrokes = (s.casProtectStrokes + entry).takeLast(state.historyLimit.coerceAtLeast(32))
                                        vm.updateProxyContentAwareScalePro(s.casScaleX, s.casScaleY, s.casAmount, s.casProtectSkinTones, s.casProtectStrokes)
                                    }
                                },
                                onDragCancel = { s.casActiveScreenStroke = emptyList() }
                            )
                        }
                ) {
                    val col = if (s.casBrushAdd) Color(0x6660A5FA) else Color(0x66FF5252)
                    val rPx = (s.casBrushSize * 0.5f * viewRef.getCurrentZoom()).coerceIn(8f, 120f)
                    s.casActiveScreenStroke.forEach { pt -> drawCircle(col, radius = rPx, center = pt) }
                }
            }
        }

        // v2.4.0 Parça 3 (Blok 5c): Content-Aware Move Direct Finger Drag on Canvas
        if (s.activePanel == BottomPanel.CONTENT_AWARE_MOVE_EDIT && !s.singleFingerPanMode) {
            val viewRef = s.canvasViewRef
            if (viewRef != null) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(viewRef, s.camMoveMode, s.camMoveStructure, s.camMoveColor, s.camMoveScale, s.camMoveRotate, s.camMoveSampleAll) {
                            detectDragGestures(
                                onDrag = { change, dragAmount ->
                                    change.consume()
                                    val zoom = viewRef.getCurrentZoom().coerceAtLeast(0.1f)
                                    s.camMoveDx = (s.camMoveDx + dragAmount.x / zoom).coerceIn(-1200f, 1200f)
                                    s.camMoveDy = (s.camMoveDy + dragAmount.y / zoom).coerceIn(-1200f, 1200f)
                                    vm.updateProxyContentAwareMove(
                                        s.camMoveDx, s.camMoveDy, s.camMoveMode,
                                        s.camMoveStructure.roundToInt(), s.camMoveColor.roundToInt(),
                                        s.camMoveScale, s.camMoveRotate, s.camMoveSampleAll
                                    )
                                }
                            )
                        }
                )
            }
        }

        // v0.9.9.5 Floating Touch-Point Magnifier / Loupe (Fine Brush, Eyedropper, Clone Stamp, Perspective Crop)
        val lPos = s.loupeScreenPos
        val lBmp = loupeBitmap
        if (lPos != null && lBmp != null) {
            FloatingLoupeOverlay(
                fingerScreenPos = lPos,
                loupeBitmap = lBmp,
                isEyedropper = state.activeTool == ActiveTool.EYEDROPPER,
                eyedropperColorHex = state.colorHex
            )
        }

        // Exit Save Confirmation Dialog ("Bu fotoğrafı kaydetmek istiyor musun?")
        if (s.showExitSaveDialog) {
            AlertDialog(
                onDismissRequest = { s.showExitSaveDialog = false },
                containerColor = Color(0xFF232530),
                titleContentColor = Color.White,
                textContentColor = Color(0xFFD8DCE8),
                title = { Text("Fotoğrafı Kaydet", fontWeight = FontWeight.SemiBold) },
                text = { Text("Bu fotoğrafı kaydetmek istiyor musun? Evet dersen Kaydedilen Fotoğraflar bölümüne eklenir.") },
                confirmButton = {
                    Button(
                        onClick = {
                            s.showExitSaveDialog = false
                            clearGpuPreview()
                            vm.quickSaveToGallery(context) {
                                onGoHome()
                            }
                        }
                    ) {
                        Text("Evet")
                    }
                },
                dismissButton = {
                    OutlinedButton(
                        onClick = {
                            s.showExitSaveDialog = false
                            clearGpuPreview()
                            onGoHome()
                        }
                    ) {
                        Text("Hayır", color = Color.White)
                    }
                }
            )
        }

        LaunchedEffect(state.docInfo?.name, state.layers.size) {
            vm.refreshOpenDocuments()
        }

        // v2.9.34 Parça 6: Multi-Document Tab Strip (visible automatically when 2+ documents are open)
        if (state.openDocuments.size > 1) {
            Surface(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .statusBarsPadding()
                    .padding(top = 64.dp, start = 8.dp, end = 8.dp)
                    .fillMaxWidth(),
                shape = RoundedCornerShape(14.dp),
                color = StudioV2Colors.GlassBar,
                border = androidx.compose.foundation.BorderStroke(1.dp, StudioV2Colors.GlassBorder)
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 6.dp, vertical = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    state.openDocuments.forEach { tab ->
                        val active = tab.isActive
                        Surface(
                            shape = RoundedCornerShape(10.dp),
                            color = if (active) Color(0x334F9CFF) else Color(0xFF1A1E29),
                            border = androidx.compose.foundation.BorderStroke(
                                1.dp,
                                if (active) Color(0xFF4F9CFF) else Color(0x22FFFFFF)
                            )
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                modifier = Modifier.padding(start = 10.dp, end = 2.dp)
                            ) {
                                Text(
                                    text = if (tab.dirty) "${tab.name} •" else tab.name,
                                    color = if (active) Color(0xFF93C5FD) else Color.White,
                                    fontSize = 11.sp,
                                    fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier
                                        .widthIn(max = 120.dp)
                                        .clickable {
                                            if (!active) {
                                                dismissLivePanelIfActive()
                                                vm.switchDocumentTabPro(tab.index)
                                            }
                                        }
                                        .padding(vertical = 8.dp)
                                )
                                IconButton(
                                    onClick = {
                                        if (tab.dirty) {
                                            s.confirmDestructiveAction = "${tab.name} sekmesinde kaydedilmemiş değişiklikler var. Kapatılsın mı?" to {
                                                dismissLivePanelIfActive()
                                                vm.closeDocumentTabPro(tab.index)
                                            }
                                        } else {
                                            dismissLivePanelIfActive()
                                            vm.closeDocumentTabPro(tab.index)
                                        }
                                    },
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(Icons.Default.Close, contentDescription = "Sekmeyi Kapat", tint = Color(0xFFB4BCD0), modifier = Modifier.size(14.dp))
                                }
                            }
                        }
                    }
                    IconButton(
                        onClick = {
                            dismissLivePanelIfActive()
                            val w = state.docInfo?.width?.toInt()?.coerceIn(256, 4096) ?: 1920
                            val h = state.docInfo?.height?.toInt()?.coerceIn(256, 4096) ?: 1080
                            vm.newDocumentTabPro("Belge ${state.openDocuments.size + 1}", w, h)
                        },
                        modifier = Modifier.size(44.dp)
                    ) {
                        Icon(Icons.Default.Add, contentDescription = "Yeni Sekme", tint = Color(0xFF93C5FD), modifier = Modifier.size(18.dp))
                    }
                }
            }
        }

        // Studio v2.0 Minimal Floating OLED Top Bar (with Tek El + Ortala built-in)
        Surface(
            modifier = Modifier
                .align(Alignment.TopCenter)
                .statusBarsPadding()
                .padding(horizontal = 8.dp, vertical = 6.dp)
                .fillMaxWidth(),
            shape = RoundedCornerShape(18.dp),
            color = StudioV2Colors.GlassBar,
            border = androidx.compose.foundation.BorderStroke(1.dp, StudioV2Colors.GlassBorder),
            tonalElevation = 6.dp
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 4.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceEvenly
            ) {
                TopBarButton(
                    icon = Icons.Default.Home,
                    label = "Ana",
                    onClick = {
                        dismissLivePanelIfActive()
                        s.showExitSaveDialog = true
                    }
                )

                TopBarButton(
                    icon = Icons.AutoMirrored.Filled.Undo,
                    label = "Geri",
                    enabled = when (s.activePanel) {
                        BottomPanel.LIQUIFY_EDIT -> state.liquifyCanUndo
                        BottomPanel.PUPPET_WARP_EDIT -> s.puppetUndoStack.isNotEmpty()
                        BottomPanel.CURVES_LIVE -> s.curveUndoStack.isNotEmpty()
                        else -> state.docInfo?.canUndo == true
                    },
                    onClick = {
                        when (s.activePanel) {
                            BottomPanel.LIQUIFY_EDIT -> vm.liquifyUndo()
                            BottomPanel.CURVES_LIVE -> {
                                if (s.curveUndoStack.isNotEmpty()) {
                                    val prev = s.curveUndoStack.last()
                                    s.curveRedoStack = s.curveRedoStack + s.snapshotCurve()
                                    s.curveUndoStack = s.curveUndoStack.dropLast(1)
                                    s.restoreCurve(prev)
                                    if (s.isCurvesIdentity()) vm.resetProxyPreview() else vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                                    vm.refreshHistogram(force = true)
                                }
                            }
                            BottomPanel.PUPPET_WARP_EDIT -> {
                                if (s.puppetUndoStack.isNotEmpty()) {
                                    val prev = s.puppetUndoStack.last()
                                    s.puppetRedoStack = s.puppetRedoStack + listOf(s.puppetPins)
                                    s.puppetUndoStack = s.puppetUndoStack.dropLast(1)
                                    s.puppetPins = prev
                                    s.puppetSelectedIdx = s.puppetSelectedIdx.coerceIn(-1, prev.lastIndex)
                                    if (prev.isEmpty()) vm.resetProxyPreview() else vm.updateProxyPuppetWarp(prev, s.puppetMode, s.puppetDensity, s.puppetExpansion)
                                }
                            }
                            else -> {
                                if (s.activePanel == BottomPanel.MIRROR_EDIT || s.activePanel == BottomPanel.CROP_MENU) {
                                    dismissLivePanelIfActive()
                                }
                                vm.undo()
                                vm.showActionHud("Geri alındı")
                            }
                        }
                    }
                )

                TopBarButton(
                    icon = Icons.AutoMirrored.Filled.Redo,
                    label = "İleri",
                    enabled = when (s.activePanel) {
                        BottomPanel.LIQUIFY_EDIT -> state.liquifyCanRedo
                        BottomPanel.PUPPET_WARP_EDIT -> s.puppetRedoStack.isNotEmpty()
                        BottomPanel.CURVES_LIVE -> s.curveRedoStack.isNotEmpty()
                        else -> state.docInfo?.canRedo == true
                    },
                    onClick = {
                        when (s.activePanel) {
                            BottomPanel.LIQUIFY_EDIT -> vm.liquifyRedo()
                            BottomPanel.CURVES_LIVE -> {
                                if (s.curveRedoStack.isNotEmpty()) {
                                    val next = s.curveRedoStack.last()
                                    s.curveUndoStack = s.curveUndoStack + s.snapshotCurve()
                                    s.curveRedoStack = s.curveRedoStack.dropLast(1)
                                    s.restoreCurve(next)
                                    if (s.isCurvesIdentity()) vm.resetProxyPreview() else vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                                    vm.refreshHistogram(force = true)
                                }
                            }
                            BottomPanel.PUPPET_WARP_EDIT -> {
                                if (s.puppetRedoStack.isNotEmpty()) {
                                    val next = s.puppetRedoStack.last()
                                    s.puppetUndoStack = s.puppetUndoStack + listOf(s.puppetPins)
                                    s.puppetRedoStack = s.puppetRedoStack.dropLast(1)
                                    s.puppetPins = next
                                    s.puppetSelectedIdx = s.puppetSelectedIdx.coerceIn(-1, next.lastIndex)
                                    if (next.isEmpty()) vm.resetProxyPreview() else vm.updateProxyPuppetWarp(next, s.puppetMode, s.puppetDensity, s.puppetExpansion)
                                }
                            }
                            else -> {
                                if (s.activePanel == BottomPanel.MIRROR_EDIT || s.activePanel == BottomPanel.CROP_MENU) {
                                    dismissLivePanelIfActive()
                                }
                                vm.redo()
                                vm.showActionHud("İleri alındı")
                            }
                        }
                    }
                )



                TopBarButton(
                    icon = Icons.Default.Layers,
                    label = "Katman",
                    selected = s.showLayers,
                    onClick = { s.showLayers = !s.showLayers }
                )

                Box {
                    TopBarButton(
                        icon = Icons.Default.Save,
                        label = "Kaydet",
                        onClick = { s.showExportMenu = true }
                    )
                    DropdownMenu(
                        expanded = s.showExportMenu,
                        onDismissRequest = { s.showExportMenu = false }
                    ) {
                        DropdownMenuItem(
                            text = { Text("Dışa Aktar Pro (Kalite & Boyut)...", fontWeight = FontWeight.Bold, color = Color(0xFF4F9CFF)) },
                            onClick = {
                                s.showExportMenu = false
                                s.showExportProDialog = true
                            }
                        )
                        DropdownMenuItem(
                            text = { Text("Cihaz Galerisine Kaydet (PNG)", fontWeight = FontWeight.SemiBold, color = MaterialTheme.colorScheme.primary) },
                            onClick = {
                                s.showExportMenu = false
                                vm.saveToDeviceGallery(context)
                            }
                        )
                        HorizontalDivider()
                        listOf(
                            "png" to "PNG Dosya Olarak Kaydet (.png)",
                            "jpg" to "JPEG Resim (.jpg)",
                            "psd" to "Photoshop Katmanlı (.psd)",
                            "pcraft" to "StonebridgeCraft Proje (.pcraft)",
                            "webp" to "WebP (.webp)"
                        ).forEach { (ext, label) ->
                            DropdownMenuItem(
                                text = { Text(label) },
                                onClick = {
                                    s.showExportMenu = false
                                    s.pendingExportFormat = ext
                                    exportDocLauncher.launch(buildUniqueExportFilename(ext))
                                }
                            )
                        }
                    }
                }

                Box {
                    TopBarButton(
                        icon = Icons.Default.MoreVert,
                        label = "Diğer",
                        selected = s.showOpenMenu || s.singleFingerPanMode,
                        onClick = { s.showOpenMenu = true }
                    )
                    DropdownMenu(
                        expanded = s.showOpenMenu,
                        onDismissRequest = { s.showOpenMenu = false },
                        containerColor = Color(0xF5151822)
                    ) {
                        val twoFingerActive = !s.singleFingerPanMode
                        @Composable
                        fun MoreTile(
                            icon: ImageVector,
                            label: String,
                            badge: String? = null,
                            active: Boolean = false,
                            accent: Boolean = false,
                            onClick: () -> Unit
                        ) {
                            Surface(
                                modifier = Modifier
                                    .width(86.dp)
                                    .heightIn(min = 66.dp)
                                    .clip(RoundedCornerShape(12.dp))
                                    .clickable(onClick = onClick),
                                shape = RoundedCornerShape(12.dp),
                                color = when {
                                    active -> StudioDesignTokens.Accent.copy(alpha = 0.22f)
                                    accent -> Color(0xFF1F273B)
                                    else -> Color(0xFF1A1E2B)
                                },
                                border = androidx.compose.foundation.BorderStroke(
                                    1.dp,
                                    if (active) StudioDesignTokens.Accent else Color(0x22FFFFFF)
                                )
                            ) {
                                Column(
                                    modifier = Modifier.padding(horizontal = 6.dp, vertical = 8.dp),
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                    verticalArrangement = Arrangement.spacedBy(4.dp)
                                ) {
                                    Icon(
                                        imageVector = icon,
                                        contentDescription = label,
                                        tint = when {
                                            active -> StudioDesignTokens.Accent
                                            accent -> Color(0xFF93C5FD)
                                            else -> Color.White
                                        },
                                        modifier = Modifier.size(21.dp)
                                    )
                                    Text(
                                        text = label,
                                        color = if (active) StudioDesignTokens.Accent else Color(0xFFE2E8F0),
                                        fontSize = 10.sp,
                                        fontWeight = if (active || accent) FontWeight.SemiBold else FontWeight.Medium,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                        textAlign = TextAlign.Center
                                    )
                                    if (!badge.isNullOrBlank()) {
                                        Text(
                                            text = badge,
                                            color = if (active) Color(0xFF4ADE80) else Color(0xFF94A3B8),
                                            fontSize = 8.5.sp,
                                            fontWeight = FontWeight.Bold,
                                            maxLines = 1
                                        )
                                    }
                                }
                            }
                        }

                        Column(
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                MoreTile(
                                    icon = Icons.Default.Pinch,
                                    label = "2 Parmak",
                                    badge = if (twoFingerActive) "AÇIK" else "KAPALI",
                                    active = twoFingerActive,
                                    onClick = {
                                        s.showOpenMenu = false
                                        s.singleFingerPanMode = !s.singleFingerPanMode
                                        vm.showStatus(
                                            if (!s.singleFingerPanMode) "İki parmak hareket modu AÇIK — 2 parmakla kaydır ve yakınlaştır"
                                            else "İki parmak hareket modu KAPALI — tek parmakla tuvali kaydırabilirsin",
                                            2400L
                                        )
                                    }
                                )
                                MoreTile(
                                    icon = Icons.Default.CenterFocusStrong,
                                    label = "Ortala",
                                    onClick = {
                                        s.showOpenMenu = false
                                        fitToSafeArea(s.pendingQuarterTurns, s.activePanel)
                                    }
                                )
                                MoreTile(
                                    icon = Icons.Default.Fullscreen,
                                    label = "Odak",
                                    onClick = {
                                        s.showOpenMenu = false
                                        focusMode = true
                                    }
                                )
                            }
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                MoreTile(
                                    icon = Icons.Default.PhotoLibrary,
                                    label = "Fotoğraf",
                                    onClick = {
                                        s.showOpenMenu = false
                                        s.openAsLayer = false
                                        imageChooserLauncher.launch(buildDirectGalleryPickIntent(context))
                                    }
                                )
                                MoreTile(
                                    icon = Icons.Default.AddPhotoAlternate,
                                    label = "Katman",
                                    onClick = {
                                        s.showOpenMenu = false
                                        s.openAsLayer = true
                                        imageChooserLauncher.launch(buildDirectGalleryPickIntent(context))
                                    }
                                )
                                MoreTile(
                                    icon = Icons.Default.FolderOpen,
                                    label = "Proje Aç",
                                    onClick = {
                                        s.showOpenMenu = false
                                        s.openAsLayer = false
                                        openDocLauncher.launch(arrayOf("*/*"))
                                    }
                                )
                            }
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                MoreTile(
                                    icon = Icons.Default.SaveAs,
                                    label = "Taslak",
                                    accent = true,
                                    onClick = {
                                        s.showOpenMenu = false
                                        vm.saveProjectDraft(context)
                                    }
                                )
                                MoreTile(
                                    icon = Icons.Default.History,
                                    label = "Geçmiş",
                                    onClick = {
                                        s.showOpenMenu = false
                                        s.showHistoryDrawer = true
                                    }
                                )
                                MoreTile(
                                    icon = Icons.Default.IosShare,
                                    label = "Dışa Aktar",
                                    accent = true,
                                    onClick = {
                                        s.showOpenMenu = false
                                        s.showExportProDialog = true
                                    }
                                )
                            }
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                MoreTile(
                                    icon = Icons.Default.AspectRatio,
                                    label = "Güvenli Alan",
                                    badge = when (s.safeZoneMode) {
                                        "reels" -> "REELS"
                                        "youtube" -> "YOUTUBE"
                                        "instagram" -> "POST 4:5"
                                        else -> "KAPALI"
                                    },
                                    active = s.safeZoneMode != "off",
                                    onClick = {
                                        s.showOpenMenu = false
                                        s.safeZoneMode = when (s.safeZoneMode) {
                                            "off" -> "reels"
                                            "reels" -> "youtube"
                                            "youtube" -> "instagram"
                                            else -> "off"
                                        }
                                        val msg = when (s.safeZoneMode) {
                                            "reels" -> "Reels / Story güvenli alan kılavuzu AÇIK"
                                            "youtube" -> "YouTube kapak güvenli alan kılavuzu AÇIK"
                                            "instagram" -> "Instagram 4:5 güvenli alan kılavuzu AÇIK"
                                            else -> "Güvenli alan kılavuzu kapatıldı"
                                        }
                                        vm.showStatus(msg, 2200L)
                                    }
                                )
                            }
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                MoreTile(
                                    icon = Icons.Default.Replay,
                                    label = "Son Filtre",
                                    onClick = {
                                        s.showOpenMenu = false
                                        vm.repeatLastFilterPro()
                                    }
                                )
                                MoreTile(
                                    icon = Icons.Default.Tab,
                                    label = "Yeni Sekme",
                                    badge = if (state.openDocuments.size > 1) "${state.openDocuments.size}" else null,
                                    onClick = {
                                        s.showOpenMenu = false
                                        dismissLivePanelIfActive()
                                        val w = state.docInfo?.width?.toInt()?.coerceIn(256, 4096) ?: 1920
                                        val h = state.docInfo?.height?.toInt()?.coerceIn(256, 4096) ?: 1080
                                        vm.newDocumentTabPro("Belge ${state.openDocuments.size + 1}", w, h)
                                    }
                                )
                                MoreTile(
                                    icon = Icons.Default.StickyNote2,
                                    label = "Not & Kanal",
                                    active = s.activePanel == BottomPanel.NOTES_VARS_CHANNELS_PRO_EDIT,
                                    onClick = {
                                        s.showOpenMenu = false
                                        s.activePanel = BottomPanel.NOTES_VARS_CHANNELS_PRO_EDIT
                                    }
                                )
                            }
                        }
                    }
                }
            }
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
        if (s.showHistoryDrawer) {
            VisualHistoryDrawer(
                vm = vm,
                state = state,
                onOpenFade = {
                    s.activeWorkspaceV2 = null
                    s.activePanel = BottomPanel.FADE_PRO_EDIT
                },
                onDismiss = { s.showHistoryDrawer = false }
            )
        }
        if (s.showExportProDialog) {
            ExportProDialog(
                vm = vm,
                state = state,
                s = s,
                onDismiss = { s.showExportProDialog = false },
                onLaunchSavePicker = { ext ->
                    s.pendingExportFromPro = true
                    s.pendingExportFormat = ext
                    exportDocLauncher.launch(buildUniqueExportFilename(ext))
                }
            )
        }
        LaunchedEffect(s.showLayers, state.layers, state.docInfo) {
            if (s.showLayers) {
                vm.refreshLayerThumbnails(force = true)
            }
        }

        // Floating Quick Mask Mode control bar (v1.8.2)
        if (state.quickMaskMode) {
            Surface(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .statusBarsPadding()
                    .padding(top = topDrawerOffset),
                shape = RoundedCornerShape(18.dp),
                color = Color(0xEE2B1620),
                tonalElevation = 8.dp
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Text("Hızlı Maske", color = Color(0xFFFF6B81), fontSize = 11.sp, fontWeight = FontWeight.Bold)
                    ProPill(
                        selected = state.colorHex.equals("#000000", ignoreCase = true),
                        onClick = { vm.updateBrush(colorHex = "#000000"); vm.setTool(ActiveTool.BRUSH) },
                        label = { Text("Çıkar", fontSize = 11.sp) }
                    )
                    ProPill(
                        selected = state.colorHex.equals("#FFFFFF", ignoreCase = true),
                        onClick = { vm.updateBrush(colorHex = "#FFFFFF"); vm.setTool(ActiveTool.BRUSH) },
                        label = { Text("Ekle", fontSize = 11.sp) }
                    )
                    TextButton(onClick = { vm.toggleQuickMaskMode(false) }) {
                        Text("Seçime Dön", color = Color(0xFFFFD600), fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
            }
        }

        // Floating Mask Paint Mode control bar (Siyah: Gizle / Beyaz: Göster / Bitir)
        if (state.maskPaintMode) {
            Surface(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .statusBarsPadding()
                    .padding(top = topDrawerOffset),
                shape = RoundedCornerShape(18.dp),
                color = Color(0xEE1E2636),
                tonalElevation = 8.dp
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Text("Maske", color = Color(0xFF4F9CFF), fontSize = 11.sp, fontWeight = FontWeight.Bold)
                    ProPill(
                        selected = state.colorHex.equals("#000000", ignoreCase = true),
                        onClick = { vm.updateBrush(colorHex = "#000000"); vm.setTool(ActiveTool.BRUSH) },
                        label = { Text("Gizle", fontSize = 11.sp) }
                    )
                    ProPill(
                        selected = state.colorHex.equals("#FFFFFF", ignoreCase = true),
                        onClick = { vm.updateBrush(colorHex = "#FFFFFF"); vm.setTool(ActiveTool.BRUSH) },
                        label = { Text("Göster", fontSize = 11.sp) }
                    )
                    TextButton(onClick = { vm.exitMaskPaintMode() }) {
                        Text("Bitir", color = Color(0xFFFFD600), fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
            }
        }

        // Safety pill if every layer is currently hidden
        if (state.layers.isNotEmpty() && state.layers.none { it.visible }) {
            Surface(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .statusBarsPadding()
                    .padding(top = topDrawerOffset)
                    .clickable {
                        val target = state.layers.lastOrNull { it.isBackground } ?: state.layers.last()
                        vm.toggleLayerVisibility(target.id, true)
                    },
                shape = RoundedCornerShape(18.dp),
                color = Color(0xEE3A2418),
                tonalElevation = 6.dp
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Icon(Icons.Default.VisibilityOff, contentDescription = null, tint = Color(0xFFFFD600), modifier = Modifier.size(16.dp))
                    Text("Tüm katmanlar gizli — Göster", color = Color.White, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                }
            }
        }

        // Interactive On-Canvas Drag Overlay for Content-Aware Move / Extend (v1.8.0)
        if (s.activePanel == BottomPanel.CONTENT_AWARE_MOVE_EDIT) {
            val view = s.canvasViewRef
            val bounds = state.selectionBounds
            if (view != null && bounds != null) {
                val _tick = s.cameraTick
                val z = view.getCurrentZoom().coerceAtLeast(0.05f)
                val (ox0, oy0) = view.docToScreen(bounds.x0.toFloat(), bounds.y0.toFloat())
                val (ox1, oy1) = view.docToScreen(bounds.x1.toFloat(), bounds.y1.toFloat())
                val cxDoc = (bounds.x0 + bounds.x1) * 0.5f + s.camMoveDx
                val cyDoc = (bounds.y0 + bounds.y1) * 0.5f + s.camMoveDy
                val wDoc = (bounds.x1 - bounds.x0).coerceAtLeast(8) * (s.camMoveScale / 100f)
                val hDoc = (bounds.y1 - bounds.y0).coerceAtLeast(8) * (s.camMoveScale / 100f)
                val (tCx, tCy) = view.docToScreen(cxDoc, cyDoc)
                val hw = wDoc * z * 0.5f
                val hh = hDoc * z * 0.5f
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .then(
                            if (s.singleFingerPanMode) Modifier else Modifier.pointerInput(bounds, z) {
                                detectDragGestures(
                                    onDragEnd = {
                                        vm.updateProxyContentAwareMove(
                                            s.camMoveDx, s.camMoveDy, s.camMoveMode,
                                            s.camMoveStructure.roundToInt(), s.camMoveColor.roundToInt(),
                                            s.camMoveScale, s.camMoveRotate, s.camMoveSampleAll
                                        )
                                    }
                                ) { change, dragAmount ->
                                    change.consume()
                                    s.camMoveDx += dragAmount.x / z
                                    s.camMoveDy += dragAmount.y / z
                                }
                            }
                        )
                ) {
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        // Original selection dashed box
                        drawRect(
                            color = Color(0x88FFFFFF),
                            topLeft = Offset(ox0, oy0),
                            size = Size((ox1 - ox0).coerceAtLeast(2f), (oy1 - oy0).coerceAtLeast(2f)),
                            style = Stroke(width = 2f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(10f, 8f)))
                        )
                        // Destination box (rotated & scaled around destination center)
                        val rad = Math.toRadians(s.camMoveRotate.toDouble())
                        val cosR = kotlin.math.cos(rad).toFloat()
                        val sinR = kotlin.math.sin(rad).toFloat()
                        fun rotPt(lx: Float, ly: Float) = Offset(tCx + lx * cosR - ly * sinR, tCy + lx * sinR + ly * cosR)
                        val p0 = rotPt(-hw, -hh); val p1 = rotPt(hw, -hh)
                        val p2 = rotPt(hw, hh); val p3 = rotPt(-hw, hh)
                        val quad = Path().apply { moveTo(p0.x, p0.y); lineTo(p1.x, p1.y); lineTo(p2.x, p2.y); lineTo(p3.x, p3.y); close() }
                        val accent = if (s.camMoveMode == "extend") Color(0xFF2ED573) else Color(0xFF4F9CFF)
                        drawPath(quad, color = accent.copy(alpha = 0.16f))
                        drawPath(quad, color = accent, style = Stroke(width = 3f))
                        drawLine(accent.copy(alpha = 0.7f), Offset((ox0 + ox1) * 0.5f, (oy0 + oy1) * 0.5f), Offset(tCx, tCy), strokeWidth = 2f)
                        drawCircle(accent, radius = 7f, center = Offset(tCx, tCy))
                    }
                }
            }
        }

        // Right Floating Layers Drawer (v2.5.1: 2-tab layout so layers list is ALWAYS spacious & visible)
        if (s.showLayers) {
            val activeLayer = state.layers.firstOrNull { it.isActive }
            var layersDrawerTab by remember { mutableIntStateOf(0) } // 0: Katmanlar, 1: Özellikler
            Surface(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .statusBarsPadding()
                    .padding(end = 10.dp, top = topDrawerOffset, bottom = 104.dp)
                    .width(276.dp)
                    .fillMaxHeight(0.72f),
                shape = RoundedCornerShape(16.dp),
                color = MaterialTheme.colorScheme.surface.copy(alpha = 0.96f),
                tonalElevation = 8.dp
            ) {
                Column(modifier = Modifier.padding(12.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("Katmanlar (${state.layers.size})", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp, color = Color.White)
                        Row {
                            IconButton(onClick = { vm.addLayer() }, modifier = Modifier.size(44.dp)) {
                                Icon(Icons.Default.Add, contentDescription = "Yeni Katman", tint = Color.White, modifier = Modifier.size(19.dp))
                            }
                            IconButton(onClick = { vm.deleteActiveLayer() }, modifier = Modifier.size(44.dp)) {
                                Icon(Icons.Default.Delete, contentDescription = "Katmanı Sil", tint = Color(0xFFFF6B6B), modifier = Modifier.size(19.dp))
                            }
                        }
                    }

                    // 2-Tab Switcher: Katmanlar (Default) | Özellikler (Pro Controls)
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(top = 4.dp, bottom = 6.dp),
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        ProPill(
                            selected = layersDrawerTab == 0,
                            onClick = { layersDrawerTab = 0 },
                            label = { Text("Katmanlar", fontSize = 10.5.sp) }
                        )
                        ProPill(
                            selected = layersDrawerTab == 1,
                            onClick = { layersDrawerTab = 1 },
                            label = { Text("Özellikler", fontSize = 10.5.sp) }
                        )
                        ProPill(
                            selected = s.layerMultiSelectMode,
                            onClick = {
                                s.layerMultiSelectMode = !s.layerMultiSelectMode
                                if (!s.layerMultiSelectMode) s.selectedLayerIds = emptySet()
                                else layersDrawerTab = 0
                            },
                            label = {
                                Text(
                                    if (s.selectedLayerIds.isNotEmpty()) "Çoklu (${s.selectedLayerIds.size})" else "Çoklu Seç",
                                    fontSize = 10.5.sp
                                )
                            }
                        )
                    }

                    // v2.9.88: Global Efekt Hedef Modu (Sadece Seçili Katman ↔ Tüm Katmanlar)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(bottom = 6.dp)
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        ProPill(
                            selected = !state.effectTargetAllLayers,
                            onClick = { vm.setEffectTargetAllLayers(false) },
                            label = { Text("Sadece Seçili Katman", fontSize = 10.sp) }
                        )
                        ProPill(
                            selected = state.effectTargetAllLayers,
                            onClick = { vm.setEffectTargetAllLayers(true) },
                            label = { Text("Tüm Katmanlar", fontSize = 10.sp) }
                        )
                    }

                    if (layersDrawerTab == 1) {
                        // Tab 1: Scrollable Pro Properties for Active Layer
                        Column(
                            modifier = Modifier.weight(1f).verticalScroll(rememberScrollState()),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            // v2.9.22 Quick Layer Actions: Copy/Paste Style + Export Single Layer PNG
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                ProPill(
                                    selected = false,
                                    onClick = { vm.copyActiveLayerStyle() },
                                    label = { Text("Stili Kopyala", fontSize = 10.sp) }
                                )
                                ProPill(
                                    selected = state.hasCopiedStyle,
                                    onClick = { vm.pasteLayerStyleToActive() },
                                    label = { Text("Stili Yapıştır", fontSize = 10.sp) }
                                )
                                ProPill(
                                    selected = false,
                                    onClick = {
                                        val active = state.layers.firstOrNull { it.isActive }
                                        if (active != null) {
                                            s.exportLayerTargetId = active.id
                                            val safeName = active.name.replace(Regex("[^a-zA-Z0-9_-]"), "_").ifBlank { "katman" }
                                            exportSingleLayerLauncher.launch("${safeName}.png")
                                        }
                                    },
                                    label = { Text("Katmanı PNG Aktar", fontSize = 10.sp) }
                                )
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                IconButton(
                                    onClick = {
                                        s.showLayers = false
                                        vm.setTool(ActiveTool.NONE)
                                        s.resetTransformPro()
                                        vm.beginProxyPreview()
                                        s.activePanel = BottomPanel.LAYER_TRANSFORM
                                    },
                                    modifier = Modifier.size(32.dp)
                                ) {
                                    Icon(Icons.Default.OpenWith, contentDescription = "Dönüştür", tint = MaterialTheme.colorScheme.primary, modifier = Modifier.size(18.dp))
                                }
                                IconButton(
                                    onClick = {
                                        s.showLayers = false
                                        vm.setTool(ActiveTool.NONE)
                                        s.showFxFineTune = false
                                        vm.beginLayerProxyPreview()
                                        s.activePanel = BottomPanel.LAYER_FX_EDIT
                                    },
                                    modifier = Modifier.size(32.dp)
                                ) {
                                    Icon(Icons.Default.AutoAwesome, contentDescription = "Efekt (fx)", tint = Color(0xFFFFD54F), modifier = Modifier.size(18.dp))
                                }
                                IconButton(onClick = { vm.moveLayerUp() }, modifier = Modifier.size(44.dp)) {
                                    Icon(Icons.Default.ArrowUpward, contentDescription = "Yukarı", tint = Color.White, modifier = Modifier.size(18.dp))
                                }
                                IconButton(onClick = { vm.moveLayerDown() }, modifier = Modifier.size(44.dp)) {
                                    Icon(Icons.Default.ArrowDownward, contentDescription = "Aşağı", tint = Color.White, modifier = Modifier.size(18.dp))
                                }
                                IconButton(onClick = { vm.duplicateActiveLayer() }, modifier = Modifier.size(44.dp)) {
                                    Icon(Icons.Default.ContentCopy, contentDescription = "Çoğalt", tint = Color.White, modifier = Modifier.size(17.dp))
                                }
                                IconButton(onClick = { vm.mergeLayerDown() }, modifier = Modifier.size(44.dp)) {
                                    Icon(Icons.Default.MergeType, contentDescription = "Birleştir", tint = Color.White, modifier = Modifier.size(18.dp))
                                }
                            }

                            Row(
                                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(5.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                val isActiveGroup = activeLayer?.isGroup == true
                                val isActiveClipped = activeLayer?.clipped == true
                                val hasActiveMask = activeLayer?.hasMask == true
                                ProPill(
                                    selected = hasActiveMask || state.maskPaintMode,
                                    onClick = { s.showLayers = false; s.activePanel = BottomPanel.LAYER_MASK_EDIT },
                                    label = { Text(if (hasActiveMask) "Maske ✓" else "Maske", fontSize = 10.sp) }
                                )
                                ProPill(
                                    selected = isActiveClipped,
                                    onClick = { vm.toggleClippingMask() },
                                    label = { Text(if (isActiveClipped) "↳ Kırp" else "Kırpma", fontSize = 10.sp) }
                                )
                                ProPill(
                                    selected = state.isolatedLayerIds.isNotEmpty(),
                                    onClick = { vm.toggleIsolateActiveLayerPro() },
                                    label = { Text(if (state.isolatedLayerIds.isNotEmpty()) "İzole ✓" else "İzole Et", fontSize = 10.sp) }
                                )
                                ProPill(
                                    selected = isActiveGroup,
                                    onClick = { if (isActiveGroup) vm.ungroupActiveLayer() else vm.groupActiveLayer() },
                                    label = { Text(if (isActiveGroup) "Dağıt" else "Grupla", fontSize = 10.sp) }
                                )
                                ProPill(
                                    selected = s.activePanel == BottomPanel.BLEND_IF_EDIT,
                                    onClick = {
                                        s.showLayers = false
                                        vm.setTool(ActiveTool.NONE)
                                        s.blendIfThisBlack = 0f; s.blendIfThisWhite = 255f
                                        s.blendIfUnderBlack = 0f; s.blendIfUnderWhite = 255f; s.blendIfFeather = 20f
                                        vm.beginLayerProxyPreview()
                                        s.activePanel = BottomPanel.BLEND_IF_EDIT
                                    },
                                    label = { Text("Blend If", fontSize = 10.sp) }
                                )
                                if (activeLayer?.isText == true) {
                                    ProPill(selected = false, onClick = { vm.rasterizeActiveTextLayer() }, label = { Text("Rasterleştir", fontSize = 10.sp) })
                                }
                                if (state.selectionBounds != null) {
                                    ProPill(selected = false, onClick = { vm.layerViaCopy() }, label = { Text("Seçimden Katman", fontSize = 10.sp) })
                                }
                            }

                            if (activeLayer != null) {
                                LayerProControlsSection(
                                    activeLayer = activeLayer,
                                    state = state,
                                    vm = vm,
                                    onOpenMatting = {
                                        s.showLayers = false
                                        vm.setTool(ActiveTool.NONE)
                                        s.activePanel = BottomPanel.LAYER_MATTING_EDIT
                                    },
                                    onPickReplaceSmartObject = {
                                        s.replaceSmartObjectPending = true
                                        imageChooserLauncher.launch(buildDirectGalleryPickIntent(context))
                                    },
                                    onOpenWarp = {
                                        s.showLayers = false
                                        vm.setTool(ActiveTool.NONE)
                                        s.resetWarpPro()
                                        vm.beginProxyPreview()
                                        vm.updateProxyWarpPro(s.warpStyle, s.warpBend, s.warpHDist, s.warpVDist, s.warpVertical, s.warpInterp)
                                        s.activePanel = BottomPanel.WARP_PRO_EDIT
                                    },
                                    onOpenTransform = {
                                        s.showLayers = false
                                        vm.setTool(ActiveTool.NONE)
                                        s.resetTransformPro()
                                        vm.beginProxyPreview()
                                        s.activePanel = BottomPanel.LAYER_TRANSFORM
                                    }
                                )
                            }
                        }
                    } else {
                        // Tab 0 (Default): Compact Opacity + Blend + Quick Order + FULL SPACIOUS LAYERS LIST
                        if (activeLayer != null) {
                            CompactSliderRow(
                                label = "Opaklık",
                                valueText = "${(activeLayer.opacity * 100).toInt()}%",
                                value = activeLayer.opacity,
                                range = 0f..1f,
                                defaultValue = 1f
                            ) {
                                vm.setLayerOpacity(activeLayer.id, it)
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(4.dp)
                            ) {
                                Box(modifier = Modifier.weight(1f)) {
                                    val currentOpt = BEGINNER_BLEND_MODES.firstOrNull {
                                        it.engineName.equals(activeLayer.blendMode, ignoreCase = true)
                                    }
                                    OutlinedButton(
                                        onClick = { s.showBlendMenu = true },
                                        modifier = Modifier.fillMaxWidth().height(32.dp),
                                        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)
                                    ) {
                                        Text(
                                            text = currentOpt?.labelTr ?: localizeEngineLabelTr(activeLayer.blendMode),
                                            fontSize = 10.5.sp,
                                            color = Color.White,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                    }
                                    DropdownMenu(
                                        expanded = s.showBlendMenu,
                                        onDismissRequest = { s.showBlendMenu = false }
                                    ) {
                                        BEGINNER_BLEND_MODES.forEach { opt ->
                                            DropdownMenuItem(
                                                text = {
                                                    Column {
                                                        Text(opt.labelTr, fontWeight = FontWeight.Medium, fontSize = 13.sp)
                                                        Text(opt.hintTr, fontSize = 10.sp, color = Color.Gray)
                                                    }
                                                },
                                                onClick = {
                                                    s.showBlendMenu = false
                                                    vm.setLayerBlendMode(activeLayer.id, opt.engineName)
                                                }
                                            )
                                        }
                                    }
                                }
                                IconButton(onClick = { vm.moveLayerUp() }, modifier = Modifier.size(44.dp)) {
                                    Icon(Icons.Default.ArrowUpward, contentDescription = "Yukarı", tint = Color.White, modifier = Modifier.size(16.dp))
                                }
                                IconButton(onClick = { vm.moveLayerDown() }, modifier = Modifier.size(44.dp)) {
                                    Icon(Icons.Default.ArrowDownward, contentDescription = "Aşağı", tint = Color.White, modifier = Modifier.size(16.dp))
                                }
                                IconButton(onClick = { vm.duplicateActiveLayer() }, modifier = Modifier.size(44.dp)) {
                                    Icon(Icons.Default.ContentCopy, contentDescription = "Çoğalt", tint = Color.White, modifier = Modifier.size(15.dp))
                                }
                            }
                        }

                        HorizontalDivider(modifier = Modifier.padding(vertical = 6.dp))

                    LazyColumn(
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier.weight(1f)
                    ) {
                        val drawerLayers = if (state.isolatedLayerIds.isEmpty()) state.layers else state.layers.filter { it.id in state.isolatedLayerIds }
                        items(drawerLayers, key = { it.id.toLong() }) { layer ->
                            val isMultiPicked = layer.id in s.selectedLayerIds
                            val bg = when {
                                isMultiPicked -> StudioDesignTokens.Accent.copy(alpha = 0.28f)
                                layer.isActive -> MaterialTheme.colorScheme.primary.copy(alpha = 0.28f)
                                else -> MaterialTheme.colorScheme.surfaceVariant
                            }
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(bg)
                                    .clickable {
                                        if (s.layerMultiSelectMode) {
                                            s.selectedLayerIds = if (isMultiPicked) s.selectedLayerIds - layer.id else s.selectedLayerIds + layer.id
                                        } else {
                                            vm.selectLayer(layer.id)
                                        }
                                    }
                                    .padding(horizontal = 6.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                if (s.layerMultiSelectMode) {
                                    Icon(
                                        imageVector = if (isMultiPicked) Icons.Default.CheckBox else Icons.Default.CheckBoxOutlineBlank,
                                        contentDescription = "Çoklu Seç",
                                        tint = if (isMultiPicked) StudioDesignTokens.Accent else Color(0xFF94A3B8),
                                        modifier = Modifier.size(18.dp).padding(end = 2.dp)
                                    )
                                }
                                IconButton(
                                    onClick = { vm.toggleLayerVisibility(layer.id, !layer.visible) },
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(
                                        if (layer.visible) Icons.Default.Visibility else Icons.Default.VisibilityOff,
                                        contentDescription = "Görünürlük",
                                        tint = if (layer.visible) Color.White else Color.Gray,
                                        modifier = Modifier.size(18.dp)
                                    )
                                }
                                Column(modifier = Modifier.weight(1f).padding(start = (4 + layer.depth.toInt().coerceAtMost(3) * 12).dp)) {
                                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                        if (layer.clipped) {
                                            Text("↳", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = Color(0xFF4F9CFF))
                                        }
                                        if (layer.isGroup) {
                                            Icon(Icons.Default.Folder, contentDescription = null, tint = Color(0xFFFFD54F), modifier = Modifier.size(14.dp))
                                        }
                                        labelColorToCompose(layer.labelColor)?.let { dotCol ->
                                            Box(modifier = Modifier.size(8.dp).clip(CircleShape).background(dotCol))
                                        }
                                        Text(localizeEngineLabelTr(layer.name), fontSize = 13.sp, fontWeight = FontWeight.Medium, color = Color.White, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                        if (layer.isSmartObject) {
                                            Text("SO", fontSize = 10.sp, fontWeight = FontWeight.Bold, color = Color(0xFF38BDF8))
                                        }
                                        if (layer.lockTransparency) {
                                            Text("α", fontSize = 10.sp, fontWeight = FontWeight.Bold, color = StudioV2Colors.Amber)
                                        }
                                        if (layer.fxBadges.isNotEmpty()) {
                                            Text(
                                                text = "fx: " + layer.fxBadges.joinToString(" · "),
                                                fontSize = 10.sp,
                                                color = Color(0xFFFFD54F),
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis
                                            )
                                        }
                                    }
                                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                                        Text(
                                            "${localizeEngineLabelTr(layer.blendMode)} · ${(layer.opacity * 100).toInt()}%",
                                            fontSize = 10.sp,
                                            color = Color(0xFFB8BCC8)
                                        )
                                        if (layer.hasMask) {
                                            Text(
                                                text = if (layer.maskEnabled) "Maske" else "Maske (Kapalı)",
                                                fontSize = 10.sp,
                                                fontWeight = FontWeight.SemiBold,
                                                color = if (layer.maskEnabled) Color(0xFF2ED573) else Color(0xFFFF8A80)
                                            )
                                        }
                                    }
                                }
                                // Parça A3: Tactile vertical drag-to-reorder handle
                                var dragAccumPx by remember(layer.id) { mutableFloatStateOf(0f) }
                                Box(
                                    modifier = Modifier
                                        .size(34.dp)
                                        .clip(RoundedCornerShape(StudioDesignTokens.RadiusSm))
                                        .pointerInput(layer.id) {
                                            detectDragGestures(
                                                onDragStart = {
                                                    dragAccumPx = 0f
                                                    if (!layer.isActive) vm.selectLayer(layer.id)
                                                },
                                                onDrag = { change, dragAmount ->
                                                    change.consume()
                                                    dragAccumPx += dragAmount.y
                                                    if (dragAccumPx <= -44f) {
                                                        dragAccumPx = 0f
                                                        vm.moveLayerUp()
                                                    } else if (dragAccumPx >= 44f) {
                                                        dragAccumPx = 0f
                                                        vm.moveLayerDown()
                                                    }
                                                },
                                                onDragEnd = { dragAccumPx = 0f },
                                                onDragCancel = { dragAccumPx = 0f }
                                            )
                                        },
                                    contentAlignment = Alignment.Center
                                ) {
                                    Icon(
                                        imageVector = Icons.Default.DragHandle,
                                        contentDescription = "Sürükleyerek Sırala",
                                        tint = StudioDesignTokens.TextMuted,
                                        modifier = Modifier.size(18.dp)
                                    )
                                }
                                if (layer.isBackground) {
                                    IconButton(
                                        onClick = { vm.toggleLayerLocked(layer.id, !layer.locked) },
                                        modifier = Modifier.size(44.dp)
                                    ) {
                                        Icon(
                                            if (layer.locked) Icons.Default.Lock else Icons.Default.LockOpen,
                                            contentDescription = if (layer.locked) "Fotoğraf Kilitli" else "Fotoğraf Kilidi Açık",
                                            tint = if (layer.locked) Color(0xFFFFB74D) else Color(0xFF8E93A6),
                                            modifier = Modifier.size(16.dp)
                                        )
                                    }
                                }
                                Spacer(modifier = Modifier.width(4.dp))
                                // Mini layer preview box (checkerboard + layer content thumbnail)
                                val thumb = layerThumbs[layer.id]
                                Box(
                                    modifier = Modifier
                                        .size(42.dp)
                                        .clip(RoundedCornerShape(7.dp))
                                        .border(1.dp, Color(0xFF454A5C), RoundedCornerShape(7.dp)),
                                    contentAlignment = Alignment.Center
                                ) {
                                    Canvas(modifier = Modifier.fillMaxSize()) {
                                        val cell = 6.dp.toPx()
                                        val cols = (size.width / cell).toInt() + 1
                                        val rows = (size.height / cell).toInt() + 1
                                        for (ry in 0 until rows) {
                                            for (rx in 0 until cols) {
                                                val light = ((rx + ry) and 1) == 0
                                                drawRect(
                                                    color = if (light) Color(0xFFD6D8E0) else Color(0xFFA8ACB8),
                                                    topLeft = Offset(rx * cell, ry * cell),
                                                    size = Size(cell, cell)
                                                )
                                            }
                                        }
                                    }
                                    if (thumb != null) {
                                        Image(
                                            bitmap = thumb,
                                            contentDescription = "${layer.name} önizleme",
                                            contentScale = ContentScale.Fit,
                                            modifier = Modifier.fillMaxSize()
                                        )
                                    } else {
                                        Icon(
                                            imageVector = Icons.Default.Tune,
                                            contentDescription = null,
                                            tint = Color(0xFF2B2F3D),
                                            modifier = Modifier.size(18.dp)
                                        )
                                    }
                                }
                            }
                        }
                    }
                    if (s.layerMultiSelectMode && s.selectedLayerIds.size >= 2) {
                        val idsList = state.layers.filter { it.id in s.selectedLayerIds }.map { it.id }
                        HorizontalDivider(modifier = Modifier.padding(vertical = 6.dp))
                        Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(4.dp)
                            ) {
                                listOf(
                                    "leftEdges" to "Sol",
                                    "horizontalCenters" to "Y.Orta",
                                    "rightEdges" to "Sağ",
                                    "topEdges" to "Üst",
                                    "verticalCenters" to "D.Orta",
                                    "bottomEdges" to "Alt"
                                ).forEach { (edge, lbl) ->
                                    ProPill(
                                        selected = false,
                                        onClick = { vm.alignLayersMultiPro(edge, idsList) },
                                        label = { Text(lbl, fontSize = 9.5.sp) }
                                    )
                                }
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(5.dp)
                            ) {
                                if (idsList.size >= 3) {
                                    ProPill(
                                        selected = false,
                                        onClick = { vm.distributeLayersPro("horizontally", idsList) },
                                        label = { Text("Yatay Dağıt", fontSize = 9.5.sp) }
                                    )
                                    ProPill(
                                        selected = false,
                                        onClick = { vm.distributeLayersPro("vertically", idsList) },
                                        label = { Text("Dikey Dağıt", fontSize = 9.5.sp) }
                                    )
                                }
                                ProPill(
                                    selected = true,
                                    onClick = {
                                        vm.groupLayersMultiPro(idsList, "Grup") {
                                            s.selectedLayerIds = emptySet()
                                            s.layerMultiSelectMode = false
                                        }
                                    },
                                    label = { Text("Grupla (${idsList.size})", fontSize = 9.5.sp) }
                                )
                            }
                        }
                    }
                    }
                }
            }
        }

        // v2.9.24 Safe Zone Guide Overlay (Reels 9:16, YouTube 16:9, Instagram 4:5)
        if (s.safeZoneMode != "off" && s.canvasViewRef != null) {
            val szDash = remember { PathEffect.dashPathEffect(floatArrayOf(12f, 8f), 0f) }
            val dw = (state.docInfo?.width?.toInt() ?: 1080).toFloat().coerceAtLeast(1f)
            val dh = (state.docInfo?.height?.toInt() ?: 1920).toFloat().coerceAtLeast(1f)
            val cv = s.canvasViewRef
            Canvas(modifier = Modifier.fillMaxSize()) {
                @Suppress("UNUSED_VARIABLE")
                val tick = s.cameraTick
                if (cv == null) return@Canvas
                val (topFrac, botFrac, leftFrac, rightFrac) = when (s.safeZoneMode) {
                    "reels" -> listOf(0.14f, 0.22f, 0.06f, 0.16f)
                    "youtube" -> listOf(0.08f, 0.16f, 0.08f, 0.08f)
                    else -> listOf(0.10f, 0.10f, 0.08f, 0.08f)
                }
                val x0 = dw * leftFrac
                val y0 = dh * topFrac
                val x1 = dw * (1f - rightFrac)
                val y1 = dh * (1f - botFrac)
                val p0 = cv.docToScreen(x0, y0)
                val p1 = cv.docToScreen(x1, y0)
                val p2 = cv.docToScreen(x1, y1)
                val p3 = cv.docToScreen(x0, y1)
                val col = Color(0xCC38BDF8)
                drawLine(col, Offset(p0.first, p0.second), Offset(p1.first, p1.second), strokeWidth = 2.2f, pathEffect = szDash)
                drawLine(col, Offset(p1.first, p1.second), Offset(p2.first, p2.second), strokeWidth = 2.2f, pathEffect = szDash)
                drawLine(col, Offset(p2.first, p2.second), Offset(p3.first, p3.second), strokeWidth = 2.2f, pathEffect = szDash)
                drawLine(col, Offset(p3.first, p3.second), Offset(p0.first, p0.second), strokeWidth = 2.2f, pathEffect = szDash)
            }
            val szLabel = when (s.safeZoneMode) {
                "reels" -> "Güvenli Alan: Reels/Story  ✕"
                "youtube" -> "Güvenli Alan: YouTube  ✕"
                else -> "Güvenli Alan: Post 4:5  ✕"
            }
            if (!s.showLayers && !s.showHistoryDrawer) {
                Surface(
                    modifier = Modifier
                        .align(Alignment.TopStart)
                        .statusBarsPadding()
                        .padding(start = 12.dp, top = topHudOffset)
                        .heightIn(min = 44.dp)
                        .clickable { s.safeZoneMode = "off" },
                    shape = RoundedCornerShape(16.dp),
                    color = Color(0xDD0F172A),
                    border = androidx.compose.foundation.BorderStroke(1.dp, Color(0xAA38BDF8))
                ) {
                    Box(
                        modifier = Modifier.padding(horizontal = 12.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(szLabel, color = Color(0xFFBAE6FD), fontSize = 10.5.sp)
                    }
                }
            }
        }

        // v2.9.26 Parça 3: Live Face Detection & 5-Landmark Overlay
        if (s.activePanel == BottomPanel.FACE_PORTRAIT_PRO_EDIT && s.detectedFaces.isNotEmpty()) {
            val cv = s.canvasViewRef
            if (cv != null) {
                Canvas(modifier = Modifier.fillMaxSize()) {
                    val _camTick = s.cameraTick
                    s.detectedFaces.forEachIndexed { idx, f ->
                        val isSel = idx == s.selectedFaceIdx
                        val boxColor = if (isSel) Color(0xFFF59E0B) else Color(0xAA38BDF8)
                        val p0 = cv.docToScreen(f.x, f.y)
                        val p1 = cv.docToScreen(f.x + f.w, f.y)
                        val p2 = cv.docToScreen(f.x + f.w, f.y + f.h)
                        val p3 = cv.docToScreen(f.x, f.y + f.h)
                        val sw = if (isSel) 3.5f else 2f
                        drawLine(boxColor, Offset(p0.first, p0.second), Offset(p1.first, p1.second), strokeWidth = sw)
                        drawLine(boxColor, Offset(p1.first, p1.second), Offset(p2.first, p2.second), strokeWidth = sw)
                        drawLine(boxColor, Offset(p2.first, p2.second), Offset(p3.first, p3.second), strokeWidth = sw)
                        drawLine(boxColor, Offset(p3.first, p3.second), Offset(p0.first, p0.second), strokeWidth = sw)
                        if (isSel) {
                            listOf(f.rightEye, f.leftEye, f.nose, f.mouthRight, f.mouthLeft).forEach { (lx, ly) ->
                                val lp = cv.docToScreen(lx, ly)
                                drawCircle(Color(0xFF38BDF8), radius = 5.5f, center = Offset(lp.first, lp.second))
                                drawCircle(Color.White, radius = 2.2f, center = Offset(lp.first, lp.second))
                            }
                        }
                    }
                }
            }
        }

        // v2.9.26 Parça 3: Live Persistent Color Sampler Pins Overlay
        if (s.colorSamplers.isNotEmpty()) {
            val cv = s.canvasViewRef
            val samplerBgPaint = remember {
                android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
                    color = android.graphics.Color.argb(220, 15, 23, 42)
                    style = android.graphics.Paint.Style.FILL
                }
            }
            val samplerTxtPaint = remember {
                android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
                    textSize = 26f
                    isFakeBoldText = true
                }
            }
            if (cv != null) {
                Canvas(modifier = Modifier.fillMaxSize()) {
                    val _camTick = s.cameraTick
                    s.colorSamplers.forEach { pin ->
                        val sp = cv.docToScreen(pin.x, pin.y)
                        val cx = sp.first
                        val cy = sp.second
                        val isMoving = s.movingColorSamplerIdx == pin.index
                        val ringCol = if (isMoving) Color(0xFFF59E0B) else Color.White
                        drawCircle(Color(0xAA000000), radius = 14f, center = Offset(cx, cy))
                        drawCircle(Color(pin.r, pin.g, pin.b), radius = 9f, center = Offset(cx, cy))
                        drawCircle(ringCol, radius = 11f, center = Offset(cx, cy), style = Stroke(width = 2.2f))
                        drawLine(ringCol, Offset(cx - 18f, cy), Offset(cx - 11f, cy), strokeWidth = 2f)
                        drawLine(ringCol, Offset(cx + 11f, cy), Offset(cx + 18f, cy), strokeWidth = 2f)
                        drawLine(ringCol, Offset(cx, cy - 18f), Offset(cx, cy - 11f), strokeWidth = 2f)
                        drawLine(ringCol, Offset(cx, cy + 11f), Offset(cx, cy + 18f), strokeWidth = 2f)
                        drawIntoCanvas { canvas ->
                            samplerTxtPaint.color = if (isMoving) android.graphics.Color.rgb(245, 158, 11) else android.graphics.Color.WHITE
                            val tag = "#${pin.number}"
                            val tw = samplerTxtPaint.measureText(tag)
                            val bx = cx + 13f
                            val by = cy - 14f
                            canvas.nativeCanvas.drawRoundRect(
                                bx - 5f, by - 24f, bx + tw + 6f, by + 6f,
                                8f, 8f, samplerBgPaint
                            )
                            canvas.nativeCanvas.drawText(tag, bx, by, samplerTxtPaint)
                        }
                    }
                }
            }
        }

        // v2.9.26 Parça 3: Live Action Recording Quick-Stop Pill
        val recName = s.actionsRecordingName
        if (recName != null && !s.showLayers && !s.showHistoryDrawer) {
            Surface(
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .statusBarsPadding()
                    .padding(start = 12.dp, top = if (s.safeZoneMode != "off") topHudOffset + 50.dp else topHudOffset)
                    .heightIn(min = 44.dp)
                    .clickable {
                        vm.actionsRecordStopPro {
                            s.actionsRecordingName = null
                            s.actionsRefreshTick++
                        }
                    },
                shape = RoundedCornerShape(16.dp),
                color = Color(0xEE7F1D1D),
                border = androidx.compose.foundation.BorderStroke(1.dp, Color(0xFFFCA5A5))
            ) {
                Box(modifier = Modifier.padding(horizontal = 12.dp), contentAlignment = Alignment.Center) {
                    Text("● KAYITTA: $recName  ■ Durdur", color = Color.White, fontSize = 10.5.sp, fontWeight = FontWeight.Bold)
                }
            }
        }

        // v2.9.54: Symmetry badge moved into canShowTopBanners Column below HUD row

        // Status pill above bottom dock (multi-line actionable error support)
        state.statusMessage?.let { msg ->
            val isErrorMsg = "Çözüm:" in msg || "hatası" in msg.lowercase()
            Surface(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .padding(
                        start = 16.dp,
                        end = 16.dp,
                        bottom = if (s.measuredBottomBarPx > 10f) with(density) { s.measuredBottomBarPx.toDp() + 18.dp } else if (s.activePanel == BottomPanel.DOCK) 114.dp else 210.dp
                    )
                    .widthIn(max = 360.dp)
                    .clickable { vm.clearStatus() },
                shape = RoundedCornerShape(16.dp),
                color = if (isErrorMsg) Color(0xF2241612) else Color(0xEE111217),
                border = if (isErrorMsg) androidx.compose.foundation.BorderStroke(1.dp, Color(0xAAF59E0B)) else null,
                tonalElevation = 8.dp
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 9.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Text(
                        text = msg,
                        fontSize = 12.sp,
                        lineHeight = 16.sp,
                        maxLines = 4,
                        color = if (isErrorMsg) Color(0xFFFDE68A) else Color.White
                    )
                }
            }
        }

        // v1.7.2 PROCREATE-STYLE LEFT EDGE VERTICAL SIZE & OPACITY SIDEBAR
        if (s.activePanel == BottomPanel.DRAW_MENU || s.activePanel == BottomPanel.RETOUCH_MENU || s.activePanel == BottomPanel.SELECT_MENU) {
            LeftBrushSidebar(
                vm = vm,
                state = state,
                bucketTolerance = s.bucketTolerance,
                onBucketTolerance = { s.bucketTolerance = it },
                onBrushSizePreview = { s.brushSizePreviewTick++ },
                modifier = Modifier
                    .align(Alignment.CenterStart)
                    .padding(
                        start = 6.dp,
                        bottom = if (s.measuredBottomBarPx > 10f) with(density) { (s.measuredBottomBarPx * 0.5f).toDp() } else 90.dp
                    )
            )
        }

        // Tool settings are now integrated directly into DrawRetouchProStudioPanel drawer (v2.9.84).

        // v1.7.2 DIRECT 1-TAP PRO HSV COLOR WHEEL DIALOG
        if (s.showQuickColorWheel) {
            ProColorWheelDialog(
                initialHex = state.colorHex,
                initialOpacity = state.brushOpacity,
                showOpacity = true,
                onPickEyedropper = { vm.setTool(ActiveTool.EYEDROPPER) },
                onDismiss = { s.showQuickColorWheel = false },
                onConfirm = { pickedHex, pickedOpacity ->
                    vm.updateBrush(colorHex = pickedHex, opacity = pickedOpacity)
                    s.showQuickColorWheel = false
                }
            )
        }

        // Studio v2.0 Frosted-Glass Workspace Sheet (opens cleanly above fixed 4+1 dock)
        val openWs = s.activeWorkspaceV2
        if (openWs != null && (s.activePanel == BottomPanel.DOCK || s.activePanel == BottomPanel.DRAW_MENU || s.activePanel == BottomPanel.RETOUCH_MENU || s.activePanel == BottomPanel.SELECT_MENU)) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color(0x55000000))
                    .clickable(
                        interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() },
                        indication = null
                    ) { s.activeWorkspaceV2 = null }
            )
            StudioWorkspaceSheetV2(
                workspace = openWs,
                pinnedIds = s.pinnedToolIdsV2,
                gridState = s.workspaceGridStates[openWs] ?: androidx.compose.foundation.lazy.grid.rememberLazyGridState(),
                initialGroup = "Tümü",
                onTogglePin = { id ->
                    s.pinnedToolIdsV2 = if (id in s.pinnedToolIdsV2) s.pinnedToolIdsV2 - id else s.pinnedToolIdsV2 + id
                },
                onSelectTool = { spec ->
                    s.lastWorkspaceV2 = spec.workspace
                    s.activeWorkspaceV2 = null
                    val ctx = StudioLaunchContext(
                        vm = vm,
                        state = state,
                        s = s,
                        context = context,
                        onPushGpuMirrorPreview = { mode, ratio -> pushGpuMirrorPreview(mode, ratio) },
                        onClearGpuPreview = { clearGpuPreview() }
                    )
                    spec.onLaunch(ctx)
                },
                onDismiss = { s.activeWorkspaceV2 = null },
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .padding(bottom = 84.dp, start = 8.dp, end = 8.dp)
            )
        }

        // Parça A2: Interactive Zoom/Angle + Lock + Hold-to-Compare HUD Row
        if (!focusMode && !s.showLayers && !s.showHistoryDrawer && !s.showOpenMenu && !s.showExportProDialog && s.activeWorkspaceV2 == null) {
            val zPct = remember(s.cameraTick, state.docInfo) {
                ((s.canvasViewRef?.getCurrentZoom() ?: 1f) * 100f).roundToInt().coerceIn(5, 2400)
            }
            val rotDeg = remember(s.cameraTick) {
                s.canvasViewRef?.getCurrentRotationDeg() ?: 0
            }
            StudioCanvasHudRow(
                zoomPercent = zPct,
                rotationDeg = rotDeg,
                cameraLocked = cameraLocked,
                compareActive = state.compareOriginal,
                onResetView = { fitToSafeArea(s.pendingQuarterTurns, s.activePanel) },
                onToggleCameraLock = {
                    cameraLocked = !cameraLocked
                    vm.showActionHud(if (cameraLocked) "Zoom & Döndürme Kilitlendi" else "Kamera Kilidi Açıldı")
                },
                onCompareHold = { hold -> vm.setCompareOriginalHold(hold) },
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .statusBarsPadding()
                    .padding(top = topHudOffset, end = 12.dp)
            )
        }

        // Parça A2 + v2.9.40: Stacked Hidden Active Layer Banner & Paint Recovery Banner (never overlap!)
        val activeHiddenLayer = remember(state.layers) {
            state.layers.firstOrNull { it.isActive && !it.visible }
        }
        val canShowTopBanners = !focusMode && !s.showLayers && !s.showHistoryDrawer && !s.showOpenMenu && !s.showExportProDialog && s.activeWorkspaceV2 == null
        val showSymBanner = s.symMode != "off" && s.activePanel != BottomPanel.SYMMETRY_PRO_EDIT
        if (canShowTopBanners && (showSymBanner || activeHiddenLayer != null || state.paintRecoveryHint != null || state.colorBlindnessMode != "off")) {
            Column(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .statusBarsPadding()
                    .padding(
                        top = topHudOffset + if (state.selectionBounds != null) 100.dp else 48.dp,
                        start = 12.dp,
                        end = 12.dp
                    ),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                if (showSymBanner) {
                    val symLabel = when (s.symMode) {
                        "vertical" -> "Dikey"
                        "horizontal" -> "Yatay"
                        "dual" -> "Çift Eksen"
                        "diagonal" -> "Çapraz"
                        "radial" -> "Radyal (${s.symSegments})"
                        "mandala" -> "Mandala (${s.symSegments})"
                        else -> "Aktif"
                    }
                    Surface(
                        modifier = Modifier
                            .heightIn(min = 44.dp)
                            .clickable {
                                s.symMode = "off"
                                vm.applySymmetryPro("off", 0f, 0f, 0f, s.symSegments)
                            },
                        shape = RoundedCornerShape(22.dp),
                        color = Color(0xDD1E3A8A),
                        border = androidx.compose.foundation.BorderStroke(1.dp, Color(0xAA60A5FA))
                    ) {
                        Row(
                            modifier = Modifier
                                .heightIn(min = 44.dp)
                                .padding(horizontal = 12.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Text("Simetri: $symLabel", color = Color.White, fontSize = 11.5.sp, fontWeight = FontWeight.Medium)
                            Text("✕", color = Color(0xFFBFDBFE), fontSize = 12.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                }
                if (state.colorBlindnessMode != "off") {
                    val modeLabel = if (state.colorBlindnessMode == "protanopia") "Protanopi (Kırmızı)" else "Döteranopi (Yeşil)"
                    Surface(
                        shape = RoundedCornerShape(16.dp),
                        color = Color(0xF01C2130),
                        border = androidx.compose.foundation.BorderStroke(1.dp, Color(0xFFF59E0B)),
                        tonalElevation = 8.dp
                    ) {
                        Row(
                            modifier = Modifier
                                .heightIn(min = 44.dp)
                                .padding(horizontal = 12.dp, vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Icon(Icons.Default.Visibility, contentDescription = null, tint = Color(0xFFF59E0B), modifier = Modifier.size(16.dp))
                            Text(
                                "Renk Körlüğü Önizleme: $modeLabel",
                                color = Color.White,
                                fontSize = 11.5.sp,
                                fontWeight = FontWeight.Medium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f, fill = false)
                            )
                            TextButton(
                                onClick = { vm.setColorBlindnessProofPro("off") },
                                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 0.dp)
                            ) {
                                Text("Kapat", color = Color(0xFFF59E0B), fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
                            }
                        }
                    }
                }
                if (activeHiddenLayer != null) {
                    HiddenActiveLayerBanner(
                        layerName = localizeEngineLabelTr(activeHiddenLayer.name),
                        onMakeVisible = { vm.toggleLayerVisibility(activeHiddenLayer.id, true) }
                    )
                }
                state.paintRecoveryHint?.let { hintMsg ->
                    Surface(
                        shape = RoundedCornerShape(16.dp),
                        color = Color(0xF01C2130),
                        border = androidx.compose.foundation.BorderStroke(1.dp, Color(0xFF4F9CFF)),
                        tonalElevation = 8.dp
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Text(hintMsg, color = Color.White, fontSize = 11.5.sp, modifier = Modifier.weight(1f, fill = false), maxLines = 2, overflow = TextOverflow.Ellipsis)
                            Button(
                                onClick = {
                                    vm.addLayer()
                                    vm.dismissPaintRecoveryHint()
                                },
                                modifier = Modifier.heightIn(min = 44.dp),
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                            ) {
                                Text("Üstüne Çizim Katmanı Aç", fontSize = 11.sp)
                            }
                            IconButton(onClick = { vm.dismissPaintRecoveryHint() }, modifier = Modifier.size(44.dp)) {
                                Icon(Icons.Default.Close, contentDescription = "Kapat", tint = Color(0xFFB4BCD0), modifier = Modifier.size(16.dp))
                            }
                        }
                    }
                }
            }
        }

        // v2.9.39: Unsaved edits panel exit confirmation dialog
        s.pendingExitPanelConfirm?.let { panel ->
            AlertDialog(
                onDismissRequest = { s.pendingExitPanelConfirm = null },
                containerColor = StudioDesignTokens.Surface1,
                title = {
                    Text(
                        "${panelDisplayNameTr(panel)} özelliğinden çıkmak istiyor musunuz?",
                        color = Color.White,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Bold
                    )
                },
                text = {
                    Text("Uygulanmamış değişiklikleriniz kaybolacak.", color = StudioDesignTokens.TextSecondary, fontSize = 13.sp)
                },
                dismissButton = {
                    TextButton(onClick = { s.pendingExitPanelConfirm = null }) { Text("Devam Et") }
                },
                confirmButton = {
                    Button(onClick = {
                        s.pendingExitPanelConfirm = null
                        performCloseActivePanel()
                    }) { Text("Çık") }
                }
            )
        }

        // v2.9.39: Single reusable confirmation dialog for irreversible actions
        s.confirmDestructiveAction?.let { (message, action) ->
            AlertDialog(
                onDismissRequest = { s.confirmDestructiveAction = null },
                containerColor = StudioDesignTokens.Surface1,
                title = { Text("Onay", color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold) },
                text = { Text(message, color = StudioDesignTokens.TextSecondary, fontSize = 13.sp) },
                dismissButton = {
                    TextButton(onClick = { s.confirmDestructiveAction = null }) { Text("İptal") }
                },
                confirmButton = {
                    Button(onClick = {
                        s.confirmDestructiveAction = null
                        action()
                    }) { Text("Onayla") }
                }
            )
        }

        // Parça A2: Undo/Redo & Camera Action HUD Toast
        ActionHudToast(
            message = state.actionHudMessage,
            modifier = Modifier
                .align(Alignment.TopStart)
                .statusBarsPadding()
                .padding(top = topHudOffset, start = 12.dp)
        )

        // Parça A2: Focus Mode Exit Pill
        if (focusMode) {
            FocusModeExitPill(
                onExitFocus = { focusMode = false },
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .statusBarsPadding()
                    .padding(top = 12.dp, end = 12.dp)
            )
        }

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
            StudioBottomPanelHost(
                vm = vm,
                state = state,
                s = s,
                context = context,
                studioFonts = studioFonts,
                cinemaThumbs = cinemaThumbs,
                galleryThumbs = galleryThumbs,
                lightDistortThumbs = lightDistortThumbs,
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
                onPushGpuMirrorPreview = { mode, ratio -> pushGpuMirrorPreview(mode, ratio) },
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
                onImportBrushImage = { importBrushImageLauncher.launch(buildDirectGalleryPickIntent(context)) }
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
                        onPushGpuMirrorPreview = { mode, ratio -> pushGpuMirrorPreview(mode, ratio) },
                        onClearGpuPreview = { clearGpuPreview() }
                    )
                    spec.onLaunch(ctx)
                },
                onDismiss = { s.showSearchPaletteV2 = false }
            )
        }
    }
}


@Composable
private fun RetouchTrailOverlay(
    trailPoints: List<Offset>,
    activeTool: ActiveTool,
    brushSize: Float,
    zoomProvider: () -> Float
) {
    val trailColor = when (activeTool) {
        ActiveTool.REMOVE_TOOL -> Color(0x99FF2EA6)
        ActiveTool.SPOT_HEAL -> Color(0x88FF5A5F)
        ActiveTool.SELECT_BRUSH_SUB -> Color(0x88FF4D4F)
        ActiveTool.SELECT_QUICK -> Color(0x882ED573)
        ActiveTool.SELECT_LASSO -> Color(0xDD00E5FF)
        ActiveTool.SELECT_MAGNETIC_LASSO -> Color(0xDDFFD600)
        ActiveTool.ADJUST_BRUSH -> Color(0x88FFA502)
        ActiveTool.HEALING_BRUSH -> Color(0x882ED573)
        ActiveTool.HISTORY_BRUSH -> Color(0x8870A1FF)
        ActiveTool.PAINT_ERASER -> Color(0x886EE7B7)
        ActiveTool.ART_HISTORY_BRUSH -> Color(0x88C56CF0)
        else -> Color(0x884F9CFF)
    }
    Canvas(modifier = Modifier.fillMaxSize()) {
        val n = trailPoints.size
        if (n == 0) return@Canvas
        val strokeW = if (activeTool == ActiveTool.SELECT_LASSO || activeTool == ActiveTool.SELECT_MAGNETIC_LASSO) {
            6f
        } else {
            (brushSize * zoomProvider()).coerceIn(4f, 360f)
        }
        if (n == 1) {
            drawCircle(trailColor, radius = strokeW * 0.5f, center = trailPoints[0])
        } else {
            val p = Path().apply {
                moveTo(trailPoints[0].x, trailPoints[0].y)
                for (i in 1 until n) {
                    lineTo(trailPoints[i].x, trailPoints[i].y)
                }
            }
            drawPath(
                path = p,
                color = trailColor,
                style = Stroke(
                    width = strokeW,
                    cap = androidx.compose.ui.graphics.StrokeCap.Round,
                    join = androidx.compose.ui.graphics.StrokeJoin.Round
                )
            )
        }
    }
}


@Composable
private fun SymmetryAxisOverlay(
    mode: String,
    canvasViewRef: VulkanCanvasView?,
    docW: Float,
    docH: Float,
    cameraTick: Int
) {
    if (canvasViewRef == null) return
    Canvas(modifier = Modifier.fillMaxSize()) {
        if (cameraTick < 0) return@Canvas
        val (l, t) = canvasViewRef.docToScreen(0f, 0f)
        val (r, b) = canvasViewRef.docToScreen(docW, docH)
        val (cx, cy) = canvasViewRef.docToScreen(docW * 0.5f, docH * 0.5f)
        val dash = PathEffect.dashPathEffect(floatArrayOf(12f, 8f))
        val col = Color(0xBB00E5FF)
        if (mode == "vertical" || mode == "dual") {
            drawLine(col, Offset(cx, t), Offset(cx, b), strokeWidth = 2.2f, pathEffect = dash)
        }
        if (mode == "horizontal" || mode == "dual") {
            drawLine(col, Offset(l, cy), Offset(r, cy), strokeWidth = 2.2f, pathEffect = dash)
        }
        if (mode == "diagonal") {
            drawLine(col, Offset(l, t), Offset(r, b), strokeWidth = 2.2f, pathEffect = dash)
        }
    }
}

internal fun isLayerEffectivelyVisible(layers: List<LayerSummary>, targetId: ULong?): Boolean {
    if (targetId == null) return true
    val idx = layers.indexOfFirst { it.id == targetId }
    if (idx < 0) return true
    if (!layers[idx].visible) return false
    // engine.rs doc.walk() (pre-order) is reversed via .rev(), so state.layers is post-order:
    // every child's ancestor group appears at j > idx with strictly smaller depth.
    var curDepth = layers[idx].depth
    var j = idx + 1
    while (j < layers.size && curDepth > 0u) {
        val cand = layers[j]
        if (cand.depth < curDepth) {
            if (!cand.visible) return false
            curDepth = cand.depth
        }
        j++
    }
    return true
}
