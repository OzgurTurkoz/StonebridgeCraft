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
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.horizontalScroll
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
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.kastamonushop_ffi.PuppetPinPoint
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.roundToInt

@Stable
data class TextRunOverride(
    val start: Int,
    val end: Int,
    val colorHex: String? = null,
    val sizeScale: Float? = null,
    val bold: Boolean? = null,
    val italic: Boolean? = null,
    val underline: Boolean? = null,
    val strikethrough: Boolean? = null,
    val fontFamily: String? = null,
    val weight: Int? = null,
    val tracking: Float? = null,
    val kerning: Float? = null,
    val baselineShift: Float? = null,
    val horizontalScale: Float? = null,
    val verticalScale: Float? = null,
    val caps: String? = null,
    val baseline: String? = null
)

internal class StudioSessionState {
    var returnPanelAfterSubPanel by mutableStateOf<BottomPanel?>(null)
    var returnToolAfterSubPanel by mutableStateOf<ActiveTool?>(null)
    var textGestureInProgress by mutableStateOf(false)
    var ldKind by mutableStateOf("none")
    var ldAmount by mutableStateOf(50f)
    var ldDetail by mutableStateOf(45f)
    var ldX by mutableStateOf(35f)
    var ldY by mutableStateOf(30f)
    var ldVariant by mutableStateOf("moviePrime")
    var puppetPins by mutableStateOf<List<PuppetPinPoint>>(emptyList())
    var puppetSelectedIdx by mutableIntStateOf(-1)
    var puppetMode by mutableStateOf("normal")
    var puppetDensity by mutableStateOf("normal")
    var puppetExpansion by mutableFloatStateOf(2f)
    var puppetShowMesh by mutableStateOf(false)
    var puppetUndoStack by mutableStateOf<List<List<PuppetPinPoint>>>(emptyList())
    var puppetRedoStack by mutableStateOf<List<List<PuppetPinPoint>>>(emptyList())
    var resizeWidthText by mutableStateOf("1080")
    var resizeHeightText by mutableStateOf("1080")
    var resizeLockAspect by mutableStateOf(true)
    var resizeResample by mutableStateOf("lanczos")
    var loupeScreenPos by mutableStateOf<Offset?>(null)
    var loupeDocPos by mutableStateOf<Offset?>(null)
    var loupeHalfExtDocPx by mutableFloatStateOf(20f)
    var showLayers by mutableStateOf(false)
    var singleFingerPanMode by mutableStateOf(false)
    // v2.9.22 Parça 1: Multi-layer selection & single-layer export target
    var layerMultiSelectMode by mutableStateOf(false)
    var selectedLayerIds by mutableStateOf<Set<ULong>>(emptySet())
    var exportLayerTargetId by mutableStateOf<ULong?>(null)
    // v2.9.24 Parça 2: Safe Zone overlay & Swatches refresh
    var safeZoneMode by mutableStateOf("off")
    var swatchRefreshTick by mutableIntStateOf(0)
    var gradRefreshTick by mutableIntStateOf(0)
    // v2.9.26 Parça 3: Actions (.atn), Face Portrait AI, Color Sampler Pins
    var actionsRefreshTick by mutableIntStateOf(0)
    var actionsRecordingName by mutableStateOf<String?>(null)
    var detectedFaces by mutableStateOf<List<DetectedFaceUi>>(emptyList())
    var selectedFaceIdx by mutableIntStateOf(0)
    var faceMinScore by mutableFloatStateOf(0.50f)
    var faceSampleAllLayers by mutableStateOf(true)
    var faceSkinSmooth by mutableFloatStateOf(0f)
    var faceEyeBright by mutableFloatStateOf(0f)
    var faceTeethWhiten by mutableFloatStateOf(0f)
    var faceLight by mutableFloatStateOf(0f)
    var colorSamplers by mutableStateOf<List<ColorSamplerPinUi>>(emptyList())
    var colorSamplerSize by mutableIntStateOf(5)
    var movingColorSamplerIdx by mutableIntStateOf(-1)
    // v2.9.28 Parça 4: Pattern Stamp & Brush Texture
    var patStampAligned by mutableStateOf(true)
    var patStampImpressionist by mutableStateOf(false)
    var brushTextureEnabled by mutableStateOf(false)
    var brushTextureScale by mutableFloatStateOf(100f)
    var brushTexturePatternId by mutableStateOf("")
    var brushPresetsRefreshTick by mutableIntStateOf(0)
    var textProxyRefreshTick by mutableIntStateOf(0)
    var activePanel by mutableStateOf(BottomPanel.DOCK)
    var showHsvPicker by mutableStateOf(false)
    var showOpenMenu by mutableStateOf(false)
    var showExportMenu by mutableStateOf(false)
    var showBlendMenu by mutableStateOf(false)
    var pendingExportFormat by mutableStateOf("png")
    var openAsLayer by mutableStateOf(false)
    var canvasViewRef by mutableStateOf<VulkanCanvasView?>(null)
    var rulerPreview by mutableStateOf<RulerLinePreview?>(null)
    var retouchCursor by mutableStateOf<Pair<Float, Float>?>(null)
    val retouchTrailPoints = mutableStateListOf<Offset>()
    var cropNormL by mutableFloatStateOf(0.05f)
    var cropNormT by mutableFloatStateOf(0.05f)
    var cropNormR by mutableFloatStateOf(0.95f)
    var cropNormB by mutableFloatStateOf(0.95f)
    var cropFreeMode by mutableStateOf(false)
    var selectPreviewRect by mutableStateOf<FloatArray?>(null)
    var levelsBlackVal by mutableFloatStateOf(0f)
    var levelsGammaVal by mutableFloatStateOf(1f)
    var levelsWhiteVal by mutableFloatStateOf(255f)
    var cbCyanRedVal by mutableFloatStateOf(0f)
    var cbMagentaGreenVal by mutableFloatStateOf(0f)
    var cbYellowBlueVal by mutableFloatStateOf(0f)
    var curveBlackVal by mutableFloatStateOf(0.0f)
    var curveShadowVal by mutableFloatStateOf(0.25f)
    var curveMidVal by mutableFloatStateOf(0.50f)
    var curveHighVal by mutableFloatStateOf(0.75f)
    var curveWhiteVal by mutableFloatStateOf(1.0f)
    var curveOverlayExpanded by mutableStateOf(false)
    var curveFocusActiveLayer by mutableStateOf(false)
    var curveFocusBounds by mutableStateOf<FloatArray?>(null)
    var draggingCurveNode by mutableIntStateOf(-1)
    var pTl by mutableStateOf(Offset(0.12f, 0.12f))
    var pTr by mutableStateOf(Offset(0.88f, 0.12f))
    var pBr by mutableStateOf(Offset(0.88f, 0.88f))
    var pBl by mutableStateOf(Offset(0.12f, 0.88f))
    var draggingCornerIdx by mutableIntStateOf(-1)
    var layerDx by mutableFloatStateOf(0f)
    var layerDy by mutableFloatStateOf(0f)
    var layerScalePct by mutableFloatStateOf(100f)
    var layerScaleXPct by mutableFloatStateOf(100f)
    var layerScaleYPct by mutableFloatStateOf(100f)
    var layerLockAspect by mutableStateOf(false)
    var layerRotDeg by mutableFloatStateOf(0f)
    // Parça 4: Transform Pro, Warp Pro, Mask Props, Refine Edge Pro, Transform Selection, Matting
    var layerSkewX by mutableFloatStateOf(0f)
    var layerSkewY by mutableFloatStateOf(0f)
    var layerPerspX by mutableFloatStateOf(0f)
    var layerPerspY by mutableFloatStateOf(0f)
    var layerFlipH by mutableStateOf(false)
    var layerFlipV by mutableStateOf(false)
    var layerPivot by mutableStateOf("center")
    var layerInterp by mutableStateOf("bicubic")

    var warpStyle by mutableStateOf("arc")
    var warpBend by mutableFloatStateOf(0f)
    var warpHDist by mutableFloatStateOf(0f)
    var warpVDist by mutableFloatStateOf(0f)
    var warpVertical by mutableStateOf(false)
    var warpInterp by mutableStateOf("bicubic")

    var maskDensity by mutableFloatStateOf(100f)
    var maskFeather by mutableFloatStateOf(0f)
    var quickSelectEnhanceEdge by mutableStateOf(true)
    var vectorMaskDensity by mutableFloatStateOf(100f)
    var vectorMaskFeather by mutableFloatStateOf(0f)

    var mattingRadius by mutableFloatStateOf(2f)
    var mattingAmount by mutableFloatStateOf(80f)

    var reRadius by mutableFloatStateOf(0f)
    var reSmartRadius by mutableStateOf(true)
    var reSmooth by mutableFloatStateOf(0f)
    var reFeather by mutableFloatStateOf(0f)
    var reContrast by mutableFloatStateOf(0f)
    var reShiftEdge by mutableFloatStateOf(0f)
    var reDecontaminate by mutableStateOf(false)
    var reDecontamAmount by mutableFloatStateOf(0f)
    var reOutput by mutableStateOf("selection")
    var reViewMode by mutableStateOf("overlay")

    var selTxDx by mutableFloatStateOf(0f)
    var selTxDy by mutableFloatStateOf(0f)
    var selTxScaleX by mutableFloatStateOf(100f)
    var selTxScaleY by mutableFloatStateOf(100f)
    var selTxRot by mutableFloatStateOf(0f)
    var selTxSkewX by mutableFloatStateOf(0f)
    var selTxSkewY by mutableFloatStateOf(0f)
    var selTxPerspX by mutableFloatStateOf(0f)
    var selTxPerspY by mutableFloatStateOf(0f)
    var selTxFlipH by mutableStateOf(false)
    var selTxFlipV by mutableStateOf(false)
    var selTxPivot by mutableStateOf("center")

    fun resetTransformPro() {
        layerDx = 0f; layerDy = 0f; layerScaleXPct = 100f; layerScaleYPct = 100f
        layerRotDeg = 0f; layerSkewX = 0f; layerSkewY = 0f
        layerPerspX = 0f; layerPerspY = 0f; layerFlipH = false; layerFlipV = false
        layerPivot = "center"; layerInterp = "bicubic"
    }

    fun resetWarpPro() {
        warpStyle = "arc"; warpBend = 0f; warpHDist = 0f; warpVDist = 0f
        warpVertical = false; warpInterp = "bicubic"
    }

    fun resetRefineEdgePro() {
        reRadius = 0f; reSmartRadius = true; reSmooth = 0f; reFeather = 0f
        reContrast = 0f; reShiftEdge = 0f; reDecontaminate = false; reDecontamAmount = 0f
        reOutput = "selection"
        reViewMode = "overlay"
    }

    fun resetTransformSelectionPro() {
        selTxDx = 0f; selTxDy = 0f; selTxScaleX = 100f; selTxScaleY = 100f
        selTxRot = 0f; selTxSkewX = 0f; selTxSkewY = 0f
        selTxPerspX = 0f; selTxPerspY = 0f; selTxFlipH = false; selTxFlipV = false
        selTxPivot = "center"
    }
    var showBrushFineTune by mutableStateOf(false)
    var brushSizePreviewTick by mutableIntStateOf(0)
    var showBrushSizeCircle by mutableStateOf(false)
    var fxKind by mutableStateOf("dropShadow")
    var fxColorHex by mutableStateOf("#000000")
    var fxSizeVal by mutableFloatStateOf(16f)
    var fxOpacityVal by mutableFloatStateOf(75f)
    var fxDistanceVal by mutableFloatStateOf(12f)
    var showFxFineTune by mutableStateOf(false)
    var blendIfThisBlack by mutableFloatStateOf(0f)
    var blendIfThisWhite by mutableFloatStateOf(255f)
    var blendIfUnderBlack by mutableFloatStateOf(0f)
    var blendIfUnderWhite by mutableFloatStateOf(255f)
    var blendIfFeather by mutableFloatStateOf(20f)
    var showExitSaveDialog by mutableStateOf(false)
    var textBoxSize by mutableStateOf(androidx.compose.ui.unit.IntSize.Zero)
    var camExposureVal by mutableFloatStateOf(0f)
    var camShadowsVal by mutableFloatStateOf(0f)
    var camHighlightsVal by mutableFloatStateOf(0f)
    var camVibranceVal by mutableFloatStateOf(0f)
    var camTempVal by mutableFloatStateOf(0f)
    var camTintVal by mutableFloatStateOf(0f)
    var camClarityVal by mutableFloatStateOf(0f)
    var camDehazeVal by mutableFloatStateOf(0f)
    var showCamFineTune by mutableStateOf(false)
    // v1.6.0 Lightroom RAW Pro extended states
    var camTabIdx by mutableIntStateOf(0)
    var camContrastVal by mutableFloatStateOf(0f)
    var camWhitesVal by mutableFloatStateOf(0f)
    var camBlacksVal by mutableFloatStateOf(0f)
    var camSatVal by mutableFloatStateOf(0f)
    var camTextureVal by mutableFloatStateOf(0f)
    var camSharpenVal by mutableFloatStateOf(0f)
    var camNoiseLumVal by mutableFloatStateOf(0f)
    var camNoiseColVal by mutableFloatStateOf(0f)
    var camGradeShadowHue by mutableFloatStateOf(220f)
    var camGradeShadowSat by mutableFloatStateOf(0f)
    var camGradeMidHue by mutableFloatStateOf(40f)
    var camGradeMidSat by mutableFloatStateOf(0f)
    var camGradeHighHue by mutableFloatStateOf(45f)
    var camGradeHighSat by mutableFloatStateOf(0f)
    var camCalRedHue by mutableFloatStateOf(0f)
    var camCalRedSat by mutableFloatStateOf(0f)
    var camCalGreenHue by mutableFloatStateOf(0f)
    var camCalGreenSat by mutableFloatStateOf(0f)
    var camCalBlueHue by mutableFloatStateOf(0f)
    var camCalBlueSat by mutableFloatStateOf(0f)
    var camVignetteVal by mutableFloatStateOf(0f)
    var camGrainVal by mutableFloatStateOf(0f)
    // v1.6.0 Lens Correction states
    var lensDistortion by mutableFloatStateOf(0f)
    var lensVignette by mutableFloatStateOf(0f)
    var lensRedCyan by mutableFloatStateOf(0f)
    var lensBlueYellow by mutableFloatStateOf(0f)
    var lensVertical by mutableFloatStateOf(0f)
    var lensHorizontal by mutableFloatStateOf(0f)
    // v1.6.0 .cube 3D LUT states
    var lutFileName by mutableStateOf("")
    var lutText by mutableStateOf("")
    var lutOpacity by mutableFloatStateOf(100f)
    // v3.1.0 Phase 6: Direct LUT, .cube Export, Shadows/Highlights, Replace Color, Match Color
    var lutApplyDirect by mutableStateOf(false)
    var showExportLutDialog by mutableStateOf(false)
    var pendingLutCubeText by mutableStateOf("")
    var shShadowAmount by mutableFloatStateOf(35f)
    var shShadowTone by mutableFloatStateOf(50f)
    var shShadowRadius by mutableFloatStateOf(30f)
    var shHighlightAmount by mutableFloatStateOf(0f)
    var shHighlightTone by mutableFloatStateOf(50f)
    var shHighlightRadius by mutableFloatStateOf(30f)
    var shColor by mutableFloatStateOf(20f)
    var shMidtone by mutableFloatStateOf(0f)
    var shBlackClip by mutableFloatStateOf(0.01f)
    var shWhiteClip by mutableFloatStateOf(0.01f)
    var rcColorHex by mutableStateOf("#FF4040")
    var rcFuzziness by mutableFloatStateOf(40f)
    var rcHue by mutableFloatStateOf(0f)
    var rcSaturation by mutableFloatStateOf(0f)
    var rcLightness by mutableFloatStateOf(0f)
    var rcLocalized by mutableStateOf(false)
    var rcRange by mutableFloatStateOf(100f)
    var rcSampleX by mutableFloatStateOf(-1f)
    var rcSampleY by mutableFloatStateOf(-1f)
    var rcSampleMode by mutableIntStateOf(0) // 0 = Tekli, 1 = + Ekle, 2 = - Çıkar
    var rcAddPoints by mutableStateOf<List<Pair<Float, Float>>>(emptyList())
    var rcSubtractPoints by mutableStateOf<List<Pair<Float, Float>>>(emptyList())
    var rcSampleOrder by mutableStateOf<List<String>>(emptyList())
    var mcSourceLayerId by mutableLongStateOf(-1L)
    var mcLuminance by mutableFloatStateOf(100f)
    var mcIntensity by mutableFloatStateOf(100f)
    var mcFade by mutableFloatStateOf(0f)
    var mcNeutralize by mutableStateOf(false)
    var mcUseSelectionInSource by mutableStateOf(false)
    var mcUseSelectionInTarget by mutableStateOf(false)
    var showEqualizeSelectionDialog by mutableStateOf(false)

    fun resetShadowsHighlights() {
        shShadowAmount = 35f; shShadowTone = 50f; shShadowRadius = 30f
        shHighlightAmount = 0f; shHighlightTone = 50f; shHighlightRadius = 30f
        shColor = 20f; shMidtone = 0f; shBlackClip = 0.01f; shWhiteClip = 0.01f
    }

    fun resetReplaceColor(hex: String = "#FF4040") {
        rcColorHex = hex; rcFuzziness = 40f; rcHue = 0f; rcSaturation = 0f
        rcLightness = 0f; rcLocalized = false; rcRange = 100f; rcSampleX = -1f; rcSampleY = -1f
        rcSampleMode = 0; rcAddPoints = emptyList(); rcSubtractPoints = emptyList(); rcSampleOrder = emptyList()
    }

    fun resetMatchColor() {
        mcSourceLayerId = -1L; mcLuminance = 100f; mcIntensity = 100f; mcFade = 0f; mcNeutralize = false
        mcUseSelectionInSource = false; mcUseSelectionInTarget = false
    }

    // Phase 7 (v3.2.0): Smart Blur, Morph Min/Max, Custom 5x5, Displace, Adaptive Wide Angle, Mezzotint/HSB-HSL/Video
    var smartBlurRadius by mutableFloatStateOf(3f)
    var smartBlurThreshold by mutableFloatStateOf(25f)
    var smartBlurQuality by mutableStateOf("medium")
    var smartBlurMode by mutableStateOf("normal")
    var morphKind by mutableStateOf("minimum")
    var morphRadius by mutableFloatStateOf(2f)
    var morphPreserve by mutableStateOf("roundness")
    var customKernel by mutableStateOf(List(25) { if (it == 12) 1f else 0f })
    var customKernelScale by mutableFloatStateOf(1f)
    var customKernelOffset by mutableFloatStateOf(0f)
    var displaceH by mutableFloatStateOf(10f)
    var displaceV by mutableFloatStateOf(10f)
    var displaceFit by mutableStateOf("stretch")
    var displaceUndefined by mutableStateOf("repeat")
    var displaceMapLayerId by mutableLongStateOf(-1L)
    var awaModel by mutableStateOf("auto")
    var awaFocalLength by mutableFloatStateOf(16f)
    var awaCropFactor by mutableFloatStateOf(1f)
    var awaScale by mutableFloatStateOf(100f)
    var awaConstraintsXy by mutableStateOf<List<Float>>(emptyList())
    var awaActiveOrientation by mutableStateOf("horizontal")
    var awaConstraintOrientations by mutableStateOf<List<String>>(emptyList())
    var mezzoVideoTab by mutableIntStateOf(0)
    var mezzotintType by mutableStateOf("fineDots")
    var mezzotintSeed by mutableIntStateOf(1)
    var hsbInputMode by mutableStateOf("rgb")
    var hsbRowOrder by mutableStateOf("hsl")
    var deinterlaceEliminate by mutableStateOf("evenFields")
    var deinterlaceCreateBy by mutableStateOf("interpolation")
    var quickEffectSelectedId by mutableStateOf("original")
    var quickEffectSelectedLabel by mutableStateOf("Orijinal")

    var fgProCategory by mutableStateOf("Artistic")
    var fgProSelectedKey by mutableStateOf("original")
    var fgProParams by mutableStateOf<Map<String, Any>>(emptyMap())
    var fgProStack by mutableStateOf<List<FilterGalleryStackEntry>>(emptyList())
    var fgProSelectedStackIndex by mutableIntStateOf(-1)

    fun resetSmartBlur() {
        smartBlurRadius = 3f; smartBlurThreshold = 25f; smartBlurQuality = "medium"; smartBlurMode = "normal"
    }

    fun resetMorphFilter(kind: String = "minimum") {
        morphKind = kind; morphRadius = 2f; morphPreserve = "roundness"
    }

    fun resetCustomKernel() {
        customKernel = List(25) { if (it == 12) 1f else 0f }
        customKernelScale = 1f; customKernelOffset = 0f
    }

    fun resetDisplace() {
        displaceH = 10f; displaceV = 10f; displaceFit = "stretch"; displaceUndefined = "repeat"; displaceMapLayerId = -1L
    }

    fun resetAdaptiveWideAngle() {
        awaModel = "auto"; awaFocalLength = 16f; awaCropFactor = 1f; awaScale = 100f
        awaConstraintsXy = emptyList(); awaConstraintOrientations = emptyList()
        awaActiveOrientation = "horizontal"
    }

    fun resetMezzotintVideo(tab: Int = 0) {
        mezzoVideoTab = tab; mezzotintType = "fineDots"; mezzotintSeed = 1
        hsbInputMode = "rgb"; hsbRowOrder = "hsl"
        deinterlaceEliminate = "evenFields"; deinterlaceCreateBy = "interpolation"
    }

    fun resetQuickEffects() {
        quickEffectSelectedId = "original"
        quickEffectSelectedLabel = "Orijinal"
    }

    fun resetFilterGalleryPro() {
        fgProCategory = "Artistic"
        fgProSelectedKey = "original"
        fgProParams = emptyMap()
        fgProStack = emptyList()
        fgProSelectedStackIndex = -1
    }
    // v1.6.0 Per-channel R/G/B Curves states
    var curveChannelIdx by mutableIntStateOf(0) // 0=RGB, 1=R, 2=G, 3=B
    var curveRedPts by mutableStateOf(listOf(0f, 0.25f, 0.50f, 0.75f, 1f))
    var curveGreenPts by mutableStateOf(listOf(0f, 0.25f, 0.50f, 0.75f, 1f))
    var curveBluePts by mutableStateOf(listOf(0f, 0.25f, 0.50f, 0.75f, 1f))
    // v1.6.0 3-Tone Color Balance states
    var cbToneIdx by mutableIntStateOf(1) // 0=Gölgeler, 1=Orta Tonlar, 2=Aydınlıklar
    var cbShadowCR by mutableFloatStateOf(0f)
    var cbShadowMG by mutableFloatStateOf(0f)
    var cbShadowYB by mutableFloatStateOf(0f)
    var cbHighCR by mutableFloatStateOf(0f)
    var cbHighMG by mutableFloatStateOf(0f)
    var cbHighYB by mutableFloatStateOf(0f)
    var gradFromNormX by mutableFloatStateOf(0.20f)
    var gradFromNormY by mutableFloatStateOf(0.20f)
    var gradToNormX by mutableFloatStateOf(0.80f)
    var gradToNormY by mutableFloatStateOf(0.80f)
    var gradStyle by mutableStateOf("linear")
    var gradStartHex by mutableStateOf("#4F9CFF")
    var gradEndHex by mutableStateOf("#FF4D4F")
    var gradOpacity by mutableFloatStateOf(85f)
    var shapeKind by mutableStateOf("roundedRect")
    var shapeX0Norm by mutableFloatStateOf(0.25f)
    var shapeY0Norm by mutableFloatStateOf(0.25f)
    var shapeX1Norm by mutableFloatStateOf(0.75f)
    var shapeY1Norm by mutableFloatStateOf(0.75f)
    var shapeRotDeg by mutableFloatStateOf(0f)
    var shapeFillHex by mutableStateOf("#4F9CFF")
    var shapeStrokeHex by mutableStateOf("#FFFFFF")
    var shapeStrokeWidth by mutableFloatStateOf(6f)
    var shapeCornerRadius by mutableFloatStateOf(0f)
    var shapeSides by mutableIntStateOf(6)
    var showShapeFineTune by mutableStateOf(false)
    var customShapePreset by mutableStateOf("")
    var customShapeGroup by mutableStateOf("")
    var customShapeKeepAspect by mutableStateOf(true)
    var presetLibraryTab by mutableIntStateOf(0)
    var panelHasUnsavedEdits by mutableStateOf(false)
    var pendingExitPanelConfirm by mutableStateOf<BottomPanel?>(null)
    var confirmDestructiveAction by mutableStateOf<Pair<String, () -> Unit>?>(null)
    var requestCloseActivePanelAction: (() -> Unit)? = null
    var liquifyTool by mutableStateOf("forwardWarp")
    var liquifySize by mutableFloatStateOf(120f)
    var liquifyPressure by mutableFloatStateOf(75f)
    var liquifyCursorScreen by mutableStateOf<Offset?>(null)
    var cinemaPreset by mutableStateOf("golden")
    var cinemaIntensity by mutableFloatStateOf(80f)
    var cinemaVignette by mutableFloatStateOf(-25f)
    var cinemaGrain by mutableFloatStateOf(12f)
    var motionBlurAngle by mutableFloatStateOf(0f)
    var motionBlurDistance by mutableFloatStateOf(24f)
    var radialBlurAmount by mutableFloatStateOf(14f)
    var radialBlurMethod by mutableStateOf("zoom")
    var hslBandIdx by mutableIntStateOf(0)
    var hslHue by mutableStateOf(List(8) { 0f })
    var hslSat by mutableStateOf(List(8) { 0f })
    var hslLum by mutableStateOf(List(8) { 0f })
    var bucketTolerance by mutableFloatStateOf(36f)
    var bucketContiguous by mutableStateOf(true)
    var posterMode by mutableStateOf(true)
    var posterLevels by mutableFloatStateOf(6f)
    var threshLevel by mutableFloatStateOf(128f)
    var posterTouched by mutableStateOf(false)
    var galleryKind by mutableStateOf("none")
    var galleryAmount by mutableFloatStateOf(45f)
    var galleryDetail by mutableFloatStateOf(50f)
    var textDraft by mutableStateOf("StonebridgeCraft")
    var textNormX by mutableFloatStateOf(0.50f)
    var textNormY by mutableFloatStateOf(0.50f)
    var textSizePx by mutableFloatStateOf(140f)
    var textColorHex by mutableStateOf("#FFFFFF")
    var textAlign by mutableStateOf("center")
    var textFontFamily by mutableStateOf("Montserrat")
    var textBold by mutableStateOf(false)
    var textItalic by mutableStateOf(false)
    var textTracking by mutableFloatStateOf(0f)
    var textLineHeight by mutableFloatStateOf(1.2f)
    var textVertical by mutableStateOf(false)
    var textEditLayerId by mutableStateOf<ULong?>(null)
    var textUnderline by mutableStateOf(false)
    var textStrike by mutableStateOf(false)
    var textCaps by mutableStateOf("normal")
    var textHScale by mutableFloatStateOf(100f)
    var textVScale by mutableFloatStateOf(100f)
    var textWarpStyle by mutableStateOf("none")
    var textWarpBend by mutableFloatStateOf(0f)
    var textWarpHDist by mutableFloatStateOf(0f)
    var textWarpVDist by mutableFloatStateOf(0f)
    // v2.2.0 Parça 1: Text Pro extras
    var textRotationDeg by mutableFloatStateOf(0f)
    var textOpacity by mutableFloatStateOf(1f)
    var textBlendMode by mutableStateOf("Normal")
    var textStrokeWidth by mutableFloatStateOf(0f)
    var textStrokeColor by mutableStateOf("#111318")
    var textShadowEnabled by mutableStateOf(false)
    var textShadowDist by mutableFloatStateOf(10f)
    var textShadowBlur by mutableFloatStateOf(12f)
    var textShadowAngle by mutableFloatStateOf(120f)
    var textShadowColor by mutableStateOf("#000000")
    var textGlowSize by mutableFloatStateOf(0f)
    var textGlowColor by mutableStateOf("#38BDF8")
    var textGradientEnabled by mutableStateOf(false)
    var textGradientEndColor by mutableStateOf("#F59E0B")
    var textGradientAngle by mutableFloatStateOf(90f)
    var textBgEnabled by mutableStateOf(false)
    var textBgColor by mutableStateOf("#111318")
    var textBgOpacity by mutableFloatStateOf(0.80f)
    var textBgRadius by mutableFloatStateOf(16f)
    var textBgPadding by mutableFloatStateOf(18f)
    var textBaselineShift by mutableFloatStateOf(0f)
    var textBoxWidthNorm by mutableFloatStateOf(0f)
    // v2.9.58 Metin Stüdyosu Parça 1: TextRun (kelime/aralık) & Gerçek Paragraf Motoru
    var textStyleRuns by mutableStateOf<List<TextRunOverride>>(emptyList())
    var textSelectionStart by mutableIntStateOf(0)
    var textSelectionEnd by mutableIntStateOf(0)
    var textFirstLineIndent by mutableFloatStateOf(0f)
    var textStartIndent by mutableFloatStateOf(0f)
    var textEndIndent by mutableFloatStateOf(0f)
    var textSpaceBefore by mutableFloatStateOf(0f)
    var textSpaceAfter by mutableFloatStateOf(0f)
    var textDirection by mutableStateOf("auto")
    var textHyphenate by mutableStateOf(false)
    // v2.9.60 Metin Stüdyosu Parça 2: Pro Karakter Tipografi, Kerning, Variable Font & Anti-Alias
    var textWeight by mutableIntStateOf(0)
    var textFauxBold by mutableStateOf(false)
    var textFauxItalic by mutableStateOf(false)
    var textBaselineMode by mutableStateOf("normal")
    var textKerningMode by mutableStateOf("metrics")
    var textAntiAlias by mutableStateOf("smooth")
    var textVarWght by mutableFloatStateOf(0f)
    var textVarWdth by mutableFloatStateOf(0f)
    var textVarSlnt by mutableFloatStateOf(0f)
    // v2.9.61 Metin Stüdyosu Parça 3: Yol Üstü Metin & Dairesel Logo Metni
    var textPathStartPx by mutableFloatStateOf(0f)
    var textPathFlip by mutableStateOf(false)
    var textPathCircleRadiusNorm by mutableFloatStateOf(0.32f)
    // v2.9.63: Persistent OpenType UI selection state across tab switches
    var textActiveOpenTypeFeatures by mutableStateOf<Set<String>>(emptySet())
    var textActiveNumeralStyle by mutableStateOf("default")

    fun serializeTextVariationsJson(): String {
        val obj = org.json.JSONObject()
        if (textVarWght >= 100f) obj.put("wght", textVarWght.coerceIn(100f, 900f).toDouble())
        if (textVarWdth >= 50f) obj.put("wdth", textVarWdth.coerceIn(50f, 200f).toDouble())
        if (kotlin.math.abs(textVarSlnt) > 0.05f) obj.put("slnt", textVarSlnt.coerceIn(-20f, 20f).toDouble())
        return if (obj.length() == 0) "" else obj.toString()
    }

    fun serializeTextStyleRunsJson(): String {
        if (textStyleRuns.isEmpty()) return ""
        val arr = org.json.JSONArray()
        textStyleRuns.forEach { r ->
            if (r.end <= r.start) return@forEach
            val obj = org.json.JSONObject()
            obj.put("start", r.start)
            obj.put("end", r.end)
            r.colorHex?.takeIf { it.isNotBlank() }?.let { obj.put("color", it) }
            r.sizeScale?.let { obj.put("sizeScale", it.coerceIn(0.4f, 3.0f).toDouble()) }
            r.bold?.let { obj.put("bold", it) }
            r.italic?.let { obj.put("italic", it) }
            r.underline?.let { obj.put("underline", it) }
            r.strikethrough?.let { obj.put("strikethrough", it) }
            r.fontFamily?.takeIf { it.isNotBlank() }?.let { obj.put("font", it) }
            r.weight?.let { obj.put("weight", it.coerceIn(100, 900)) }
            r.tracking?.let { obj.put("tracking", it.coerceIn(-200f, 500f).toDouble()) }
            r.kerning?.let { obj.put("kerning", it.coerceIn(-500f, 500f).toDouble()) }
            r.baselineShift?.let { obj.put("baselineShift", it.coerceIn(-100f, 100f).toDouble()) }
            r.horizontalScale?.let { obj.put("horizontalScale", it.coerceIn(25f, 300f).toDouble()) }
            r.verticalScale?.let { obj.put("verticalScale", it.coerceIn(25f, 300f).toDouble()) }
            r.caps?.takeIf { it.isNotBlank() }?.let { obj.put("caps", it) }
            r.baseline?.takeIf { it.isNotBlank() }?.let { obj.put("baseline", it) }
            if (obj.length() > 2) arr.put(obj)
        }
        return if (arr.length() == 0) "" else arr.toString()
    }

    fun toTextProExtras(): uniffi.kastamonushop_ffi.TextProExtras = uniffi.kastamonushop_ffi.TextProExtras(
        rotationDeg = textRotationDeg,
        opacity = textOpacity,
        blendMode = textBlendMode,
        strokeWidth = textStrokeWidth,
        strokeColor = textStrokeColor,
        shadowEnabled = textShadowEnabled,
        shadowDistance = textShadowDist,
        shadowBlur = textShadowBlur,
        shadowAngle = textShadowAngle,
        shadowColor = textShadowColor,
        glowSize = textGlowSize,
        glowColor = textGlowColor,
        gradientEnabled = textGradientEnabled,
        gradientEndColor = textGradientEndColor,
        gradientAngle = textGradientAngle,
        bgEnabled = textBgEnabled,
        bgColor = textBgColor,
        bgOpacity = textBgOpacity,
        bgRadius = textBgRadius,
        bgPadding = textBgPadding,
        baselineShift = textBaselineShift,
        boxWidthNorm = textBoxWidthNorm,
        runsJson = serializeTextStyleRunsJson(),
        firstLineIndent = textFirstLineIndent,
        startIndent = textStartIndent,
        endIndent = textEndIndent,
        spaceBefore = textSpaceBefore,
        spaceAfter = textSpaceAfter,
        direction = textDirection,
        hyphenate = textHyphenate,
        weight = textWeight.coerceIn(0, 900).toUInt(),
        fauxBold = textFauxBold,
        fauxItalic = textFauxItalic,
        baselineMode = textBaselineMode,
        kerningMode = textKerningMode,
        antiAlias = textAntiAlias,
        variationsJson = serializeTextVariationsJson()
    )
    var textSnapX by mutableStateOf(false)
    var textSnapY by mutableStateOf(false)
    var textSavedFingerprint by mutableIntStateOf(0)

    data class TextEditSnapshot(
        val text: String,
        val xNorm: Float,
        val yNorm: Float,
        val sizePx: Float,
        val rotDeg: Float,
        val colorHex: String,
        val fontName: String,
        val bold: Boolean,
        val italic: Boolean,
        val letterSpacing: Float,
        val warpStyle: String,
        val warpAmount: Float,
        val runs: List<TextRunOverride>
    )

    var textUndoStack by mutableStateOf<List<TextEditSnapshot>>(emptyList())
    var textRedoStack by mutableStateOf<List<TextEditSnapshot>>(emptyList())

    fun snapshotTextEdit(): TextEditSnapshot = TextEditSnapshot(
        text = textDraft,
        xNorm = textNormX,
        yNorm = textNormY,
        sizePx = textSizePx,
        rotDeg = textRotationDeg,
        colorHex = textColorHex,
        fontName = textFontFamily,
        bold = textBold,
        italic = textItalic,
        letterSpacing = textTracking,
        warpStyle = textWarpStyle,
        warpAmount = textWarpBend,
        runs = textStyleRuns.toList()
    )

    fun pushTextUndoSnapshot() {
        val snap = snapshotTextEdit()
        if (textUndoStack.lastOrNull() == snap) return
        textUndoStack = (textUndoStack + snap).takeLast(30)
        textRedoStack = emptyList()
    }

    fun restoreTextEdit(snap: TextEditSnapshot) {
        textDraft = snap.text
        textNormX = snap.xNorm
        textNormY = snap.yNorm
        textSizePx = snap.sizePx
        textRotationDeg = snap.rotDeg
        textColorHex = snap.colorHex
        textFontFamily = snap.fontName
        textBold = snap.bold
        textItalic = snap.italic
        textFauxBold = snap.bold
        textFauxItalic = snap.italic
        textTracking = snap.letterSpacing
        textWarpStyle = snap.warpStyle
        textWarpBend = snap.warpAmount
        textStyleRuns = snap.runs
        textProxyRefreshTick++
    }

    fun clearTextUndoHistory() {
        textUndoStack = emptyList()
        textRedoStack = emptyList()
    }

    fun computeTextStateFingerprint(): Int {
        val extras = toTextProExtras()
        return listOf(
            textDraft, textFontFamily, textSizePx, textColorHex, textAlign,
            textBold, textItalic, textUnderline, textStrike, textCaps,
            textHScale, textVScale, textTracking, textLineHeight, textVertical,
            textWarpStyle, textWarpBend, textWarpHDist, textWarpVDist,
            textNormX, textNormY, textStyleRuns, extras
        ).hashCode()
    }

    private fun parseTextStyleRunsJson(raw: String): List<TextRunOverride> {
        val trimmed = raw.trim()
        if (!trimmed.startsWith("[") || trimmed.length < 3) return emptyList()
        return runCatching {
            val arr = org.json.JSONArray(trimmed)
            val out = ArrayList<TextRunOverride>(arr.length())
            for (i in 0 until arr.length()) {
                val obj = arr.optJSONObject(i) ?: continue
                val start = obj.optInt("start", -1)
                val end = obj.optInt("end", -1)
                if (start < 0 || end <= start) continue
                out.add(
                    TextRunOverride(
                        start = start,
                        end = end,
                        colorHex = obj.optString("color").takeIf { it.isNotBlank() },
                        sizeScale = if (obj.has("sizeScale")) obj.optDouble("sizeScale", 1.0).toFloat().coerceIn(0.4f, 3.0f) else null,
                        bold = if (obj.has("bold")) obj.optBoolean("bold") else null,
                        italic = if (obj.has("italic")) obj.optBoolean("italic") else null,
                        underline = if (obj.has("underline")) obj.optBoolean("underline") else null,
                        strikethrough = if (obj.has("strikethrough")) obj.optBoolean("strikethrough") else null,
                        fontFamily = obj.optString("font").takeIf { it.isNotBlank() },
                        weight = if (obj.has("weight")) obj.optInt("weight").coerceIn(100, 900) else null,
                        tracking = if (obj.has("tracking")) obj.optDouble("tracking", 0.0).toFloat().coerceIn(-200f, 500f) else null,
                        kerning = if (obj.has("kerning")) obj.optDouble("kerning", 0.0).toFloat().coerceIn(-500f, 500f) else null,
                        baselineShift = if (obj.has("baselineShift")) obj.optDouble("baselineShift", 0.0).toFloat().coerceIn(-100f, 100f) else null,
                        horizontalScale = if (obj.has("horizontalScale")) obj.optDouble("horizontalScale", 100.0).toFloat().coerceIn(25f, 300f) else null,
                        verticalScale = if (obj.has("verticalScale")) obj.optDouble("verticalScale", 100.0).toFloat().coerceIn(25f, 300f) else null,
                        caps = obj.optString("caps").takeIf { it.isNotBlank() },
                        baseline = obj.optString("baseline").takeIf { it.isNotBlank() }
                    )
                )
            }
            out
        }.getOrDefault(emptyList())
    }

    fun markTextStateCommitted() {
        textSavedFingerprint = computeTextStateFingerprint()
        panelHasUnsavedEdits = false
    }

    fun applyInspectedTextStyle(existing: uniffi.kastamonushop_ffi.TextLayerStyle, docW: Float) {
        resetTextProDefaults(docW)
        textEditLayerId = existing.layerId
        textDraft = existing.text
        textFontFamily = existing.fontFamily.ifBlank { "Montserrat" }
        textSizePx = existing.sizePx.coerceIn(6f, 600f)
        textColorHex = existing.colorHex
        textAlign = existing.align
        textBold = existing.bold
        textItalic = existing.italic
        textUnderline = existing.underline
        textStrike = existing.strikethrough
        textCaps = existing.caps
        textHScale = existing.hScale
        textVScale = existing.vScale
        textTracking = existing.tracking
        textLineHeight = existing.lineHeight
        textVertical = existing.vertical
        textWarpStyle = existing.warpStyle
        textWarpBend = existing.warpBend
        textWarpHDist = existing.warpHDist
        textWarpVDist = existing.warpVDist
        textNormX = existing.normX
        textNormY = existing.normY

        val ex = existing.extras
        textRotationDeg = ex.rotationDeg
        textOpacity = ex.opacity.coerceIn(0.05f, 1f)
        textBlendMode = ex.blendMode.ifBlank { "Normal" }
        textStrokeWidth = ex.strokeWidth.coerceAtLeast(0f)
        textStrokeColor = ex.strokeColor.ifBlank { "#111318" }
        textShadowEnabled = ex.shadowEnabled
        textShadowDist = ex.shadowDistance
        textShadowBlur = ex.shadowBlur
        textShadowAngle = ex.shadowAngle
        textShadowColor = ex.shadowColor.ifBlank { "#000000" }
        textGlowSize = ex.glowSize.coerceAtLeast(0f)
        textGlowColor = ex.glowColor.ifBlank { "#38BDF8" }
        textGradientEnabled = ex.gradientEnabled
        textGradientEndColor = if (ex.gradientEnabled && ex.gradientEndColor.isNotBlank()) {
            ex.gradientEndColor
        } else if (existing.colorHex.equals("#F59E0B", ignoreCase = true)) {
            "#38BDF8"
        } else {
            "#F59E0B"
        }
        textGradientAngle = ex.gradientAngle
        textBgEnabled = ex.bgEnabled
        textBgColor = ex.bgColor.ifBlank { "#111318" }
        textBgOpacity = ex.bgOpacity.coerceIn(0.05f, 1f)
        textBgRadius = ex.bgRadius.coerceIn(0f, 80f)
        textBgPadding = ex.bgPadding.coerceIn(4f, 120f)
        textBaselineShift = ex.baselineShift
        textBoxWidthNorm = ex.boxWidthNorm.coerceIn(0f, 1f)
        textFirstLineIndent = ex.firstLineIndent
        textStartIndent = ex.startIndent
        textEndIndent = ex.endIndent
        textSpaceBefore = ex.spaceBefore
        textSpaceAfter = ex.spaceAfter
        textDirection = ex.direction.ifBlank { "auto" }
        textHyphenate = ex.hyphenate
        val inspectedWeight = ex.weight.toInt().coerceIn(0, 900)
        textWeight = if ((inspectedWeight == 400 && !existing.bold) || (inspectedWeight == 700 && existing.bold)) 0 else inspectedWeight
        textFauxBold = ex.fauxBold
        textFauxItalic = ex.fauxItalic
        textBaselineMode = ex.baselineMode.ifBlank { "normal" }
        textKerningMode = ex.kerningMode.ifBlank { "metrics" }
        textAntiAlias = ex.antiAlias.ifBlank { "smooth" }

        textStyleRuns = parseTextStyleRunsJson(ex.runsJson)
        val rawVars = ex.variationsJson.trim()
        if (rawVars.startsWith("{") && rawVars.length > 2) {
            runCatching {
                val obj = org.json.JSONObject(rawVars)
                if (obj.has("wght")) textVarWght = obj.optDouble("wght", 0.0).toFloat().coerceIn(0f, 900f)
                if (obj.has("wdth")) textVarWdth = obj.optDouble("wdth", 0.0).toFloat().coerceIn(0f, 200f)
                if (obj.has("slnt")) textVarSlnt = obj.optDouble("slnt", 0.0).toFloat().coerceIn(-20f, 20f)
            }
        }

        markTextStateCommitted()
    }

    // v2.3.0 Parça 2: Arbitrary-point Curves Pro (2..16 points per channel) + Eyedropper
    var curveRgbNodes by mutableStateOf(listOf(0f to 0f, 0.25f to 0.25f, 0.50f to 0.50f, 0.75f to 0.75f, 1f to 1f))
    var curveRedNodes by mutableStateOf(listOf(0f to 0f, 0.25f to 0.25f, 0.50f to 0.50f, 0.75f to 0.75f, 1f to 1f))
    var curveGreenNodes by mutableStateOf(listOf(0f to 0f, 0.25f to 0.25f, 0.50f to 0.50f, 0.75f to 0.75f, 1f to 1f))
    var curveBlueNodes by mutableStateOf(listOf(0f to 0f, 0.25f to 0.25f, 0.50f to 0.50f, 0.75f to 0.75f, 1f to 1f))
    var curveSelectedNodeIdx by mutableIntStateOf(-1)
    var curveEyedropperMode by mutableIntStateOf(0) // 0=off, 1=black, 2=gray, 3=white

    data class CurveSnapshot(
        val rgb: List<Pair<Float, Float>>,
        val red: List<Pair<Float, Float>>,
        val green: List<Pair<Float, Float>>,
        val blue: List<Pair<Float, Float>>
    )
    var curveUndoStack by mutableStateOf<List<CurveSnapshot>>(emptyList())
    var curveRedoStack by mutableStateOf<List<CurveSnapshot>>(emptyList())

    fun defaultCurveNodes(): List<Pair<Float, Float>> =
        listOf(0f to 0f, 0.25f to 0.25f, 0.50f to 0.50f, 0.75f to 0.75f, 1f to 1f)

    fun activeCurveNodes(): List<Pair<Float, Float>> = when (curveChannelIdx) {
        1 -> curveRedNodes
        2 -> curveGreenNodes
        3 -> curveBlueNodes
        else -> curveRgbNodes
    }

    fun setActiveCurveNodes(nodes: List<Pair<Float, Float>>) {
        val sorted = nodes.sortedBy { it.first }
        when (curveChannelIdx) {
            1 -> curveRedNodes = sorted
            2 -> curveGreenNodes = sorted
            3 -> curveBlueNodes = sorted
            else -> curveRgbNodes = sorted
        }
    }

    fun snapshotCurve(): CurveSnapshot = CurveSnapshot(
        rgb = curveRgbNodes.toList(),
        red = curveRedNodes.toList(),
        green = curveGreenNodes.toList(),
        blue = curveBlueNodes.toList()
    )

    fun restoreCurve(snap: CurveSnapshot) {
        curveRgbNodes = snap.rgb.toList()
        curveRedNodes = snap.red.toList()
        curveGreenNodes = snap.green.toList()
        curveBlueNodes = snap.blue.toList()
        curveSelectedNodeIdx = -1
    }

    fun resetActiveCurveChannel() {
        setActiveCurveNodes(defaultCurveNodes())
        curveSelectedNodeIdx = -1
    }

    fun resetAllCurves() {
        curveRgbNodes = defaultCurveNodes()
        curveRedNodes = defaultCurveNodes()
        curveGreenNodes = defaultCurveNodes()
        curveBlueNodes = defaultCurveNodes()
        curveChannelIdx = 0
        curveSelectedNodeIdx = -1
        curveEyedropperMode = 0
        curveFocusActiveLayer = false
        curveFocusBounds = null
        curveBlackVal = 0f; curveShadowVal = 0.25f; curveMidVal = 0.50f; curveHighVal = 0.75f; curveWhiteVal = 1f
        curveRedPts = listOf(0f, 0.25f, 0.50f, 0.75f, 1f)
        curveGreenPts = listOf(0f, 0.25f, 0.50f, 0.75f, 1f)
        curveBluePts = listOf(0f, 0.25f, 0.50f, 0.75f, 1f)
    }

    fun isCurvesIdentity(): Boolean {
        fun isLine(pts: List<Pair<Float, Float>>): Boolean =
            pts.all { kotlin.math.abs(it.first - it.second) < 0.005f }
        return isLine(curveRgbNodes) && isLine(curveRedNodes) && isLine(curveGreenNodes) && isLine(curveBlueNodes)
    }

    fun buildCurvesProJson(): String {
        fun fmt(pts: List<Pair<Float, Float>>): String =
            pts.sortedBy { it.first }.joinToString(",", "[", "]") { (x, y) ->
                "[${(x * 255f).toInt().coerceIn(0, 255)},${(y * 255f).toInt().coerceIn(0, 255)}]"
            }
        return "{\"points\":${fmt(curveRgbNodes)},\"red\":${fmt(curveRedNodes)},\"green\":${fmt(curveGreenNodes)},\"blue\":${fmt(curveBlueNodes)}}"
    }

    // v2.3.0 Parça 2: Levels Pro (RGB/R/G/B + Output Black/White)
    data class LevelsChannelState(
        val inBlack: Float = 0f,
        val gamma: Float = 1f,
        val inWhite: Float = 255f,
        val outBlack: Float = 0f,
        val outWhite: Float = 255f
    )
    var levelsChannelIdx by mutableIntStateOf(0) // 0=RGB, 1=R, 2=G, 3=B
    var levelsShowOutput by mutableStateOf(false)
    var levelsRgb by mutableStateOf(LevelsChannelState())
    var levelsRed by mutableStateOf(LevelsChannelState())
    var levelsGreen by mutableStateOf(LevelsChannelState())
    var levelsBlue by mutableStateOf(LevelsChannelState())

    fun activeLevelsChannel(): LevelsChannelState = when (levelsChannelIdx) {
        1 -> levelsRed; 2 -> levelsGreen; 3 -> levelsBlue; else -> levelsRgb
    }
    fun setActiveLevelsChannel(v: LevelsChannelState) {
        when (levelsChannelIdx) {
            1 -> levelsRed = v; 2 -> levelsGreen = v; 3 -> levelsBlue = v; else -> levelsRgb = v
        }
    }
    fun resetLevelsPro() {
        levelsChannelIdx = 0; levelsShowOutput = false
        levelsRgb = LevelsChannelState(); levelsRed = LevelsChannelState()
        levelsGreen = LevelsChannelState(); levelsBlue = LevelsChannelState()
        levelsBlackVal = 0f; levelsGammaVal = 1f; levelsWhiteVal = 255f
    }
    fun buildLevelsProJson(): String {
        fun fmtCh(c: LevelsChannelState): String {
            val g = String.format(java.util.Locale.US, "%.2f", c.gamma.coerceIn(0.1f, 9.99f))
            return "\"inBlack\":${c.inBlack.toInt().coerceIn(0, 250)},\"gamma\":$g,\"inWhite\":${c.inWhite.toInt().coerceIn(5, 255)},\"outBlack\":${c.outBlack.toInt().coerceIn(0, 255)},\"outWhite\":${c.outWhite.toInt().coerceIn(0, 255)}"
        }
        return "{${fmtCh(levelsRgb)},\"red\":{${fmtCh(levelsRed)}},\"green\":{${fmtCh(levelsGreen)}},\"blue\":{${fmtCh(levelsBlue)}}}"
    }

    // v2.3.0 Parça 2: Color Balance preserveLuminosity + reset
    var cbPreserveLuminosity by mutableStateOf(true)
    fun resetColorBalancePro() {
        cbToneIdx = 1; cbPreserveLuminosity = true
        cbShadowCR = 0f; cbShadowMG = 0f; cbShadowYB = 0f
        cbCyanRedVal = 0f; cbMagentaGreenVal = 0f; cbYellowBlueVal = 0f
        cbHighCR = 0f; cbHighMG = 0f; cbHighYB = 0f
    }

    // v2.3.0 Parça 2: HSL Targeted Adjustment Tool (TAT)
    var hslTatActive by mutableStateOf(false)
    var hslTatParamIdx by mutableIntStateOf(1) // 0=Ton, 1=Doygunluk, 2=Parlaklık
    fun resetHslPro() {
        hslBandIdx = 0; hslTatActive = false; hslTatParamIdx = 1
        hslHue = List(8) { 0f }; hslSat = List(8) { 0f }; hslLum = List(8) { 0f }
    }

    // v2.3.0 Parça 2: Camera RAW Pro focused slider index
    var camFocusParamIdx by mutableIntStateOf(0)

    // v2.3.0 Parça 2: Black & White Pro (6 channels + Tint)
    var bwWeights by mutableStateOf(listOf(40f, 60f, 40f, 60f, 20f, 80f)) // R,Y,G,C,B,M
    var bwSelectedChannel by mutableIntStateOf(0)
    var bwTintEnabled by mutableStateOf(false)
    var bwTintColorHex by mutableStateOf("#E1D3B3")
    fun resetBwPro() {
        bwWeights = listOf(40f, 60f, 40f, 60f, 20f, 80f)
        bwSelectedChannel = 0; bwTintEnabled = false; bwTintColorHex = "#E1D3B3"
    }
    fun buildBwProJson(): String =
        "{\"reds\":${bwWeights[0].toInt()},\"yellows\":${bwWeights[1].toInt()},\"greens\":${bwWeights[2].toInt()},\"cyans\":${bwWeights[3].toInt()},\"blues\":${bwWeights[4].toInt()},\"magentas\":${bwWeights[5].toInt()},\"tint\":$bwTintEnabled,\"tintColor\":\"$bwTintColorHex\"}"

    // v2.3.0 Parça 2: Photo Filter Pro
    var pfColorHex by mutableStateOf("#EC8A00")
    var pfDensity by mutableFloatStateOf(0f)
    var pfPreserveLum by mutableStateOf(true)
    fun resetPhotoFilterPro() { pfColorHex = "#EC8A00"; pfDensity = 0f; pfPreserveLum = true }
    fun buildPhotoFilterJson(): String =
        "{\"color\":\"$pfColorHex\",\"density\":${pfDensity.toInt().coerceIn(0, 100)},\"preserveLuminosity\":$pfPreserveLum}"

    // v2.3.0 Parça 2: Selective Color Pro (9 ranges x 4 CMYK)
    var selColRangeIdx by mutableIntStateOf(0)
    var selColParamIdx by mutableIntStateOf(0) // 0=C,1=M,2=Y,3=K
    var selColRelative by mutableStateOf(true)
    var selColMatrix by mutableStateOf(List(9) { listOf(0f, 0f, 0f, 0f) })
    fun resetSelectiveColorPro() {
        selColRangeIdx = 0; selColParamIdx = 0; selColRelative = true
        selColMatrix = List(9) { listOf(0f, 0f, 0f, 0f) }
    }
    fun buildSelectiveColorJson(): String {
        val keys = listOf("reds", "yellows", "greens", "cyans", "blues", "magentas", "whites", "neutrals", "blacks")
        val method = if (selColRelative) "relative" else "absolute"
        val entries = keys.indices.joinToString(",") { i ->
            val r = selColMatrix[i]
            "\"${keys[i]}\":[${r[0].toInt()},${r[1].toInt()},${r[2].toInt()},${r[3].toInt()}]"
        }
        return "{\"method\":\"$method\",$entries}"
    }

    // v2.3.0 Parça 2: Channel Mixer Pro
    var chMixOutIdx by mutableIntStateOf(0) // 0=Red, 1=Green, 2=Blue
    var chMixParamIdx by mutableIntStateOf(0) // 0=R, 1=G, 2=B, 3=Const
    var chMixMono by mutableStateOf(false)
    var chMixRows by mutableStateOf(listOf(
        listOf(100f, 0f, 0f, 0f),
        listOf(0f, 100f, 0f, 0f),
        listOf(0f, 0f, 100f, 0f)
    ))
    fun resetChannelMixerPro() {
        chMixOutIdx = 0; chMixParamIdx = 0; chMixMono = false
        chMixRows = listOf(listOf(100f, 0f, 0f, 0f), listOf(0f, 100f, 0f, 0f), listOf(0f, 0f, 100f, 0f))
    }
    fun buildChannelMixerJson(): String {
        fun fmt(r: List<Float>) = "[${r[0].toInt()},${r[1].toInt()},${r[2].toInt()},${r[3].toInt()}]"
        return if (chMixMono) {
            "{\"monochrome\":true,\"gray\":${fmt(chMixRows[0])},\"red\":${fmt(chMixRows[0])},\"green\":${fmt(chMixRows[1])},\"blue\":${fmt(chMixRows[2])}}"
        } else {
            "{\"monochrome\":false,\"red\":${fmt(chMixRows[0])},\"green\":${fmt(chMixRows[1])},\"blue\":${fmt(chMixRows[2])}}"
        }
    }

    // v2.3.0 Parça 2: Gradient Map Pro
    var gmShadowHex by mutableStateOf("#141B3A")
    var gmMidHex by mutableStateOf("#B84A39")
    var gmHighHex by mutableStateOf("#F7D488")
    var gmUseMid by mutableStateOf(true)
    var gmReverse by mutableStateOf(false)
    var gmPresetIdx by mutableIntStateOf(0)

    // v2.4.0 Parça 3: Liquify Pro (Density, Rate, Pin Edges, ReconstructAll, Lasso Freeze)
    var liquifyDensity by mutableFloatStateOf(65f)
    var liquifyRate by mutableFloatStateOf(75f)
    var liquifyPinEdges by mutableStateOf(true)
    var liquifyLassoPoints by mutableStateOf<List<Offset>>(emptyList())
    var liquifyReconstructPct by mutableFloatStateOf(0f)

    // v2.4.0 Parça 3: CAF Sampling Brush (Green Mask) & CAS Protect Brush (Blue Mask)
    var cafBrushActive by mutableStateOf(false)
    var cafBrushAdd by mutableStateOf(true)
    var cafBrushSize by mutableFloatStateOf(80f)
    var cafStrokes by mutableStateOf<List<uniffi.kastamonushop_ffi.CafSamplingStrokeInput>>(emptyList())
    var cafActiveScreenStroke by mutableStateOf<List<Offset>>(emptyList())

    var casBrushActive by mutableStateOf(false)
    var casBrushAdd by mutableStateOf(true)
    var casBrushSize by mutableFloatStateOf(90f)
    var casProtectStrokes by mutableStateOf<List<uniffi.kastamonushop_ffi.CafSamplingStrokeInput>>(emptyList())
    var casActiveScreenStroke by mutableStateOf<List<Offset>>(emptyList())
    fun resetGradientMapPro() {
        gmShadowHex = "#141B3A"; gmMidHex = "#B84A39"; gmHighHex = "#F7D488"
        gmUseMid = true; gmReverse = false; gmPresetIdx = 0
    }
    fun buildGradientMapJson(): String {
        val stops = if (gmUseMid) {
            "[[0.0,\"$gmShadowHex\"],[0.5,\"$gmMidHex\"],[1.0,\"$gmHighHex\"]]"
        } else {
            "[[0.0,\"$gmShadowHex\"],[1.0,\"$gmHighHex\"]]"
        }
        return "{\"stops\":$stops,\"reverse\":$gmReverse,\"dither\":false}"
    }

    fun resetTextProDefaults(docW: Float) {
        clearTextUndoHistory()
        textEditLayerId = null
        textDraft = "StonebridgeCraft"
        textFontFamily = "Montserrat"
        textColorHex = "#FFFFFF"
        textAlign = "center"
        textSizePx = (docW * 0.055f).coerceIn(24f, 180f)
        textNormX = 0.50f; textNormY = 0.50f
        textTracking = 0f; textLineHeight = 1.2f
        textVertical = false; textBold = false; textItalic = false
        textUnderline = false; textStrike = false
        textCaps = "normal"; textHScale = 100f; textVScale = 100f
        textWarpStyle = "none"; textWarpBend = 0f; textWarpHDist = 0f; textWarpVDist = 0f
        textRotationDeg = 0f; textOpacity = 1f; textBlendMode = "Normal"
        textStrokeWidth = 0f; textStrokeColor = "#111318"
        textShadowEnabled = false; textShadowDist = 10f; textShadowBlur = 12f; textShadowAngle = 120f; textShadowColor = "#000000"
        textGlowSize = 0f; textGlowColor = "#38BDF8"
        textGradientEnabled = false; textGradientEndColor = "#F59E0B"; textGradientAngle = 90f
        textBgEnabled = false; textBgColor = "#111318"; textBgOpacity = 0.80f; textBgRadius = 16f; textBgPadding = 18f
        textBaselineShift = 0f; textBoxWidthNorm = 0f
        textStyleRuns = emptyList(); textSelectionStart = 0; textSelectionEnd = 0
        textFirstLineIndent = 0f; textStartIndent = 0f; textEndIndent = 0f
        textSpaceBefore = 0f; textSpaceAfter = 0f
        textDirection = "auto"; textHyphenate = false
        textWeight = 0; textFauxBold = false; textFauxItalic = false
        textBaselineMode = "normal"; textKerningMode = "metrics"; textAntiAlias = "smooth"
        textVarWght = 0f; textVarWdth = 0f; textVarSlnt = 0f
        textPathStartPx = 0f; textPathFlip = false; textPathCircleRadiusNorm = 0.32f
        textActiveOpenTypeFeatures = emptySet(); textActiveNumeralStyle = "default"
        textSnapX = false; textSnapY = false
    }
    var cameraTick by mutableIntStateOf(0)
    var measuredBottomBarPx by mutableFloatStateOf(0f)
    var measuredLeftRailPx by mutableFloatStateOf(0f)
    var measuredRightPanelPx by mutableFloatStateOf(0f)
    var landscapePanelCollapsed by mutableStateOf(false)
    var showToolPopover by mutableStateOf(false)
    var showQuickColorWheel by mutableStateOf(false)
    var brightnessVal by mutableFloatStateOf(0f)
    var contrastVal by mutableFloatStateOf(0f)
    var hueVal by mutableFloatStateOf(0f)
    var saturationVal by mutableFloatStateOf(0f)
    var blurRadiusVal by mutableFloatStateOf(0f)
    var sharpenAmountVal by mutableFloatStateOf(0f)
    var selectedMirrorMode by mutableStateOf(MIRROR_MODES.first())
    var mirrorAxisRatio by mutableFloatStateOf(0.50f)
    var pendingQuarterTurns by mutableIntStateOf(0)
    var pendingFlipH by mutableStateOf(false)
    var pendingFlipV by mutableStateOf(false)
    var selectedCropPreset by mutableStateOf(CROP_PRESETS.first())
    var cropScale by mutableFloatStateOf(0.90f)
    // v1.8.0 Content-Aware Fill / Move / Scale state
    var cafSampling by mutableStateOf("auto")
    var cafColorAdaptation by mutableStateOf("default")
    var cafRotationAdaptation by mutableStateOf("none")
    var cafScale by mutableStateOf(false)
    var cafMirror by mutableStateOf(false)
    var cafSampleAllLayers by mutableStateOf(false)
    var cafOutput by mutableStateOf("current")
    var camMoveDx by mutableFloatStateOf(0f)
    var camMoveDy by mutableFloatStateOf(0f)
    var camMoveMode by mutableStateOf("move")
    var camMoveStructure by mutableFloatStateOf(4f)
    var camMoveColor by mutableFloatStateOf(0f)
    var camMoveScale by mutableFloatStateOf(100f)
    var camMoveRotate by mutableFloatStateOf(0f)
    var camMoveSampleAll by mutableStateOf(false)
    var casScaleX by mutableFloatStateOf(100f)
    var casScaleY by mutableFloatStateOf(100f)
    var casAmount by mutableFloatStateOf(100f)
    var casProtectSkinTones by mutableStateOf(true)
    // v1.8.2 Advanced Selection & Quick Mask state
    var crPreset by mutableStateOf("sampledColors")
    var crColorHex by mutableStateOf("#4F9CFF")
    var crFuzziness by mutableFloatStateOf(40f)
    var crInvert by mutableStateOf(false)
    var crMode by mutableStateOf("replace")
    var crSampleAll by mutableStateOf(true)
    var skyThreshold by mutableFloatStateOf(50f)
    var skySoftness by mutableFloatStateOf(50f)
    var skyMode by mutableStateOf("replace")
    var skySampleAll by mutableStateOf(true)
    var focusRange by mutableFloatStateOf(50f)
    var focusNoise by mutableFloatStateOf(0f)
    var focusMode by mutableStateOf("replace")
    var focusSampleAll by mutableStateOf(true)
    var selModifyOp by mutableStateOf("expand")
    var selModifyRadius by mutableFloatStateOf(8f)
    var selGrowTolerance by mutableFloatStateOf(32f)
    // v2.0.0 Studio v2.0 state (fixed 4+1 dock, frosted workspace sheet, command palette)
    var activeWorkspaceV2 by mutableStateOf<StudioWorkspace?>(null)
    var lastWorkspaceV2 by mutableStateOf<StudioWorkspace?>(null)
    val workspaceGridStates: Map<StudioWorkspace, androidx.compose.foundation.lazy.grid.LazyGridState> =
        StudioWorkspace.entries.associateWith { androidx.compose.foundation.lazy.grid.LazyGridState() }
    var lastDrawNonEraserTool by mutableStateOf(ActiveTool.BRUSH)
    var showSearchPaletteV2 by mutableStateOf(false)
    var pinnedToolIdsV2 by mutableStateOf<Set<String>>(ToolRegistryV2.defaultPinnedIds)
    // v2.6.0 Parça 5: Crop Pro, Canvas Size, Multi-Stop Gradient, Stroke, Fade, Filter Studio Pro, History & Export Pro
    var cropAngleDeg by mutableFloatStateOf(0f)
    var cropGridMode by mutableStateOf("thirds")
    var canvasSizeW by mutableIntStateOf(2048)
    var canvasSizeH by mutableIntStateOf(2048)
    var canvasSizeAnchor by mutableStateOf("center")
    var canvasSizeExt by mutableStateOf("transparent")
    var canvasSizeColorHex by mutableStateOf("#FFFFFF")
    var canvasRotateDeg by mutableFloatStateOf(0f)
    var gradStops by mutableStateOf(listOf("#4F9CFF", "#A855F7"))
    var gradActiveStopIdx by mutableIntStateOf(0)
    var gradReverse by mutableStateOf(false)
    var gradDither by mutableStateOf(true)
    var strokeWidthPx by mutableFloatStateOf(6f)
    var strokeColorHex by mutableStateOf("#FFFFFF")
    var strokeLocation by mutableStateOf("inside")
    var strokeOpacityPct by mutableFloatStateOf(100f)
    var strokeBlendMode by mutableStateOf("normal")
    var fadeOpacityPct by mutableFloatStateOf(100f)
    var fadeBlendMode by mutableStateOf("normal")
    var filterProTab by mutableIntStateOf(0)
    var filterProCmd by mutableStateOf("filter.blur.surfaceBlur")
    var filterProP1 by mutableFloatStateOf(8f)
    var filterProP2 by mutableFloatStateOf(20f)
    var filterProP3 by mutableFloatStateOf(0f)
    var filterProFlag by mutableStateOf(false)
    var filterProMode by mutableStateOf("gaussian")
    var filterProColorHex by mutableStateOf("#FFFFFF")
    var showHistoryDrawer by mutableStateOf(false)
    var showExportProDialog by mutableStateOf(false)
    var exportProFormat by mutableStateOf("jpg")
    var exportProQuality by mutableIntStateOf(92)
    var exportProScalePct by mutableIntStateOf(100)
    var exportProEstimatedBytes by mutableLongStateOf(-1L)
    var pendingExportFromPro by mutableStateOf(false)
    // v2.7.0 Parça 6: Shape Boolean, Non-Destructive Adjustment Layers, Frame Tool, Vector Mask Pro
    var adjLayerKind by mutableStateOf("brightnessContrast")
    var adjLayerP1 by mutableFloatStateOf(15f)
    var adjLayerP2 by mutableFloatStateOf(15f)
    var adjLayerP3 by mutableFloatStateOf(1f)
    var adjLayerColorHex by mutableStateOf("#F59E0B")
    var frameShape by mutableStateOf("rectangle")
    var frameNormCx by mutableFloatStateOf(0.50f)
    var frameNormCy by mutableFloatStateOf(0.50f)
    var frameNormW by mutableFloatStateOf(0.65f)
    var frameNormH by mutableFloatStateOf(0.65f)
    var vmaskShape by mutableStateOf("ellipse")
    var vmaskCx by mutableFloatStateOf(0.50f)
    var vmaskCy by mutableFloatStateOf(0.50f)
    var vmaskW by mutableFloatStateOf(0.72f)
    var vmaskH by mutableFloatStateOf(0.72f)
    var vmaskInvert by mutableStateOf(false)
    // v2.8.0 Parça 7: Render & 3D Lighting Pro, 47-Filter Art Gallery Pro, Smart Object Replace
    var renderProCmd by mutableStateOf("filter.render.lightingEffects")
    var renderProP1 by mutableFloatStateOf(16f)
    var renderProP2 by mutableFloatStateOf(50f)
    var renderProP3 by mutableFloatStateOf(100f)
    var renderProMode by mutableStateOf("vineWithFlowers")
    var flameType by mutableStateOf("candleLight")
    var flameStyle by mutableStateOf("normal")
    var flameLength by mutableFloatStateOf(320f)
    var flameWidth by mutableFloatStateOf(90f)
    var flameTurbulent by mutableFloatStateOf(25f)
    var flameOpacity by mutableFloatStateOf(80f)
    var flameColorHex by mutableStateOf("")
    var flameNewLayer by mutableStateOf(true)
    // v2.9.53 Parça 3: Lighting Effects & Relight Pro controls
    var lightFxType by mutableStateOf("spot")
    var lightFxIntensity by mutableFloatStateOf(75f)
    var lightFxAngle by mutableFloatStateOf(135f)
    var lightFxElevation by mutableFloatStateOf(45f)
    var lightFxCone by mutableFloatStateOf(45f)
    var lightFxHotspot by mutableFloatStateOf(50f)
    var lightFxGloss by mutableFloatStateOf(0f)
    var lightFxMetallic by mutableFloatStateOf(0f)
    var lightFxExposure by mutableFloatStateOf(0f)
    var lightFxAmbience by mutableFloatStateOf(8f)
    var lightFxTexture by mutableStateOf("none")
    var lightFxHeight by mutableFloatStateOf(50f)
    var lightFxWhiteHigh by mutableStateOf(true)
    var relightAngle by mutableFloatStateOf(45f)
    var relightElevation by mutableFloatStateOf(40f)
    var relightIntensity by mutableFloatStateOf(40f)
    var relightAmbient by mutableFloatStateOf(55f)
    var relightWarmth by mutableFloatStateOf(0f)
    var relightSoftness by mutableFloatStateOf(25f)
    // v2.9.57: Live on-canvas drag & pinch scale for Render Pro (Tree / Flame / Frame)
    var renderOffsetXNorm by mutableFloatStateOf(0f)
    var renderOffsetYNorm by mutableFloatStateOf(0f)
    var renderScale by mutableFloatStateOf(1f)
    var removeBgRefine by mutableStateOf(true)
    var removeBgSampleAll by mutableStateOf(false)
    var perspCorners by mutableStateOf<List<Pair<Float, Float>>>(emptyList())
    var perspInterp by mutableStateOf("bicubic")
    var vpTearOffEnabled by mutableStateOf(false)
    var vpTearOffEdge by mutableStateOf("right")
    var vpTearOffAngle by mutableFloatStateOf(90f)
    var vpTearOffDepth by mutableFloatStateOf(1.0f)
    var vpMode by mutableStateOf("paste")
    var vpPasteLayerId by mutableStateOf<ULong?>(null)
    var vpPasteOnSecondPlane by mutableStateOf(false)
    var vpPasteU by mutableFloatStateOf(0.25f)
    var vpPasteV by mutableFloatStateOf(0.25f)
    var vpPasteWidth by mutableFloatStateOf(0.55f)
    var vpCloneSource by mutableStateOf<Pair<Float, Float>?>(null)
    var vpCloneStrokes by mutableStateOf<List<List<Pair<Float, Float>>>>(emptyList())
    var vpPickingCloneSource by mutableStateOf(true)
    var vpCloneSize by mutableFloatStateOf(44f)
    var vpCloneHardness by mutableFloatStateOf(50f)
    var vpCloneOpacity by mutableFloatStateOf(100f)
    var vpNewLayer by mutableStateOf(true)

    fun resetPerspCorners(docW: Float, docH: Float) {
        val mx = docW * 0.14f
        val my = docH * 0.14f
        perspCorners = listOf(
            mx to my,
            (docW - mx) to my,
            (docW - mx) to (docH - my),
            mx to (docH - my)
        )
    }

    var brushSpacing by mutableFloatStateOf(0.15f)
    var brushScatter by mutableFloatStateOf(0f)
    var brushSizeJitter by mutableFloatStateOf(0f)
    var brushAngleJitter by mutableFloatStateOf(0f)
    var brushOpacityJitter by mutableFloatStateOf(0f)
    var brushSmoothing by mutableFloatStateOf(0f)
    var brushPulledString by mutableStateOf(false)
    var brushRoundness by mutableFloatStateOf(1f)
    var brushWetEdges by mutableStateOf(false)
    var brushNoise by mutableStateOf(false)
    var brushHueJitter by mutableFloatStateOf(0f)
    var brushSatJitter by mutableFloatStateOf(0f)
    var brushBrightJitter by mutableFloatStateOf(0f)
    var brushDualEnabled by mutableStateOf(false)
    var brushDualSize by mutableFloatStateOf(24f)
    var brushDualScatter by mutableFloatStateOf(0f)
    var penPathPoints by mutableStateOf<List<Pair<Float, Float>>>(emptyList())
    var penPathClosed by mutableStateOf(true)
    var penStrokeWidth by mutableFloatStateOf(6f)
    var designGridEnabled by mutableStateOf(false)
    var designGridDivisions by mutableIntStateOf(3)
    var customVGuides by mutableStateOf<List<Float>>(emptyList())
    var customHGuides by mutableStateOf<List<Float>>(emptyList())
    var replaceSmartObjectPending by mutableStateOf(false)

    // ==================== v2.9.8 PARÇA 10: PHOTOMERGE, HDR PRO & SYMMETRY PRO ====================
    var panoUris by mutableStateOf<List<android.net.Uri>>(emptyList())
    var panoLayout by mutableStateOf("auto")
    var panoBlend by mutableStateOf(true)
    var panoVignette by mutableStateOf(false)
    var panoGeoCorrect by mutableStateOf(false)
    var panoContentFill by mutableStateOf(false)
    var panoFocalMm by mutableFloatStateOf(0f)

    var hdrUris by mutableStateOf<List<android.net.Uri>>(emptyList())
    var hdrAlign by mutableStateOf(true)
    var hdrRemoveGhosts by mutableStateOf(false)
    var hdrMode by mutableStateOf("8")
    var hdrMethod by mutableStateOf("localAdaptation")
    var hdrRadius by mutableFloatStateOf(7f)
    var hdrStrength by mutableFloatStateOf(0.52f)
    var hdrGamma by mutableFloatStateOf(1.0f)
    var hdrExposure by mutableFloatStateOf(0f)
    var hdrDetail by mutableFloatStateOf(0f)
    var hdrShadow by mutableFloatStateOf(0f)
    var hdrHighlight by mutableFloatStateOf(0f)
    var hdrVibrance by mutableFloatStateOf(0f)
    var hdrSaturation by mutableFloatStateOf(0f)

    var symMode by mutableStateOf("off")
    var symCenterXNorm by mutableFloatStateOf(0.5f)
    var symCenterYNorm by mutableFloatStateOf(0.5f)
    var symRotationDeg by mutableFloatStateOf(0f)
    var symSegments by mutableIntStateOf(6)
    var symShowGuide by mutableStateOf(true)
    var symPathLabel by mutableStateOf<String?>(null)

    // ==================== v2.9.10 PARÇA 1: MESH WARP, FREE DISTORT, C2A, CAST SHADOW/LIGHT WRAP, TILT/IRIS ====================
    var meshWarpCols by mutableIntStateOf(4)
    var meshWarpRows by mutableIntStateOf(4)
    var meshWarpRect by mutableStateOf<List<Float>>(emptyList())
    var meshWarpPoints by mutableStateOf<List<Pair<Float, Float>>>(emptyList())
    var meshWarpInterp by mutableStateOf("bicubic")

    fun resetMeshWarpGrid(docW: Float, docH: Float, cols: Int = 4, rows: Int = 4, layerBounds: FloatArray? = null) {
        meshWarpCols = cols
        meshWarpRows = rows
        val validBounds = layerBounds != null && layerBounds.size == 4 &&
            (layerBounds[2] - layerBounds[0]) >= 8f && (layerBounds[3] - layerBounds[1]) >= 8f
        val x0 = if (validBounds) layerBounds!![0].coerceIn(0f, (docW - 8f).coerceAtLeast(0f)) else 0f
        val y0 = if (validBounds) layerBounds!![1].coerceIn(0f, (docH - 8f).coerceAtLeast(0f)) else 0f
        val x1 = if (validBounds) layerBounds!![2].coerceIn(x0 + 8f, docW.coerceAtLeast(x0 + 8f)) else docW
        val y1 = if (validBounds) layerBounds!![3].coerceIn(y0 + 8f, docH.coerceAtLeast(y0 + 8f)) else docH
        meshWarpRect = listOf(x0, y0, x1, y1)
        val pts = mutableListOf<Pair<Float, Float>>()
        for (r in 0 until rows) {
            val v = r.toFloat() / (rows - 1).coerceAtLeast(1).toFloat()
            for (c in 0 until cols) {
                val u = c.toFloat() / (cols - 1).coerceAtLeast(1).toFloat()
                pts.add((x0 + (x1 - x0) * u) to (y0 + (y1 - y0) * v))
            }
        }
        meshWarpPoints = pts
    }

    var freeDistortRect by mutableStateOf<List<Float>>(emptyList())
    var freeDistortQuad by mutableStateOf<List<Pair<Float, Float>>>(emptyList())
    var freeDistortInterp by mutableStateOf("bicubic")

    var autoAlignProjection by mutableStateOf("auto")
    var autoBlendMethod by mutableStateOf("stack")
    var autoBlendSeamlessTones by mutableStateOf(true)
    var autoBlendHaloControl by mutableFloatStateOf(0f)

    var pwPhase by mutableStateOf("warp")
    var pwStraighten by mutableStateOf("none")
    var pwSrcQuad by mutableStateOf<List<Pair<Float, Float>>>(emptyList())
    var pwDstQuad by mutableStateOf<List<Pair<Float, Float>>>(emptyList())

    fun resetPerspectiveWarpQuads(docW: Float, docH: Float) {
        val x0 = docW * 0.12f
        val y0 = docH * 0.12f
        val x1 = docW * 0.88f
        val y1 = docH * 0.88f
        val quad = listOf(x0 to y0, x1 to y0, x1 to y1, x0 to y1)
        pwSrcQuad = quad
        pwDstQuad = quad
        pwPhase = "warp"
        pwStraighten = "none"
    }

    fun pwSrcQuadFlat(): List<Float> = pwSrcQuad.flatMap { listOf(it.first, it.second) }
    fun pwDstQuadFlat(): List<Float> = pwDstQuad.flatMap { listOf(it.first, it.second) }

    fun resetFreeDistortQuad(docW: Float, docH: Float, layerBounds: FloatArray? = null) {
        val validBounds = layerBounds != null && layerBounds.size == 4 &&
            (layerBounds[2] - layerBounds[0]) >= 8f && (layerBounds[3] - layerBounds[1]) >= 8f
        val x0 = if (validBounds) layerBounds!![0].coerceIn(0f, (docW - 8f).coerceAtLeast(0f)) else 0f
        val y0 = if (validBounds) layerBounds!![1].coerceIn(0f, (docH - 8f).coerceAtLeast(0f)) else 0f
        val x1 = if (validBounds) layerBounds!![2].coerceIn(x0 + 8f, docW.coerceAtLeast(x0 + 8f)) else docW
        val y1 = if (validBounds) layerBounds!![3].coerceIn(y0 + 8f, docH.coerceAtLeast(y0 + 8f)) else docH
        freeDistortRect = listOf(x0, y0, x1, y1)
        freeDistortQuad = listOf(x0 to y0, x1 to y0, x1 to y1, x0 to y1)
    }

    var c2aColorHex by mutableStateOf("#FFFFFF")
    var c2aTransThresh by mutableFloatStateOf(0f)
    var c2aOpacThresh by mutableFloatStateOf(1f)
    var c2aPickingColor by mutableStateOf(false)

    var csWrapTab by mutableIntStateOf(0)
    var csAngleDeg by mutableFloatStateOf(0f)
    var csLengthPct by mutableFloatStateOf(55f)
    var csBlurPx by mutableFloatStateOf(0f)
    var csOpacity by mutableFloatStateOf(0.55f)
    var csOffsetYPx by mutableFloatStateOf(0f)
    var lwRadiusPx by mutableFloatStateOf(18f)
    var lwStrength by mutableFloatStateOf(0.45f)

    var tiMode by mutableStateOf("tiltShift")
    var tiCenterXNorm by mutableFloatStateOf(0.5f)
    var tiCenterYNorm by mutableFloatStateOf(0.5f)
    var tiRadiusNorm by mutableFloatStateOf(0.22f)
    var tiAngleDeg by mutableFloatStateOf(0f)
    var tiBlurPx by mutableFloatStateOf(0f)
    var tiFeather by mutableFloatStateOf(0.4f)

    // v2.9.12 — Parça 2: Bölgesel Işık Maskesi, Frekans Ayrıştırma, Desen Dolgu, Zaman Çizelgesi
    var llmMode by mutableStateOf("linear")
    var llmX0 by mutableFloatStateOf(0.25f)
    var llmY0 by mutableFloatStateOf(0.30f)
    var llmX1 by mutableFloatStateOf(0.75f)
    var llmY1 by mutableFloatStateOf(0.70f)
    var llmFeather by mutableFloatStateOf(0.45f)
    var llmInvert by mutableStateOf(false)
    var llmExposure by mutableFloatStateOf(0.65f)
    var llmContrast by mutableFloatStateOf(0.10f)
    var llmWarmth by mutableFloatStateOf(0.0f)
    var llmSaturation by mutableFloatStateOf(0.0f)
    var llmClarity by mutableFloatStateOf(0.15f)
    var llmTab by mutableIntStateOf(0)

    fun resetLocalLightMask() {
        llmMode = "linear"
        llmX0 = 0.25f
        llmY0 = 0.30f
        llmX1 = 0.75f
        llmY1 = 0.70f
        llmFeather = 0.45f
        llmInvert = false
        llmExposure = 0.65f
        llmContrast = 0.10f
        llmWarmth = 0.0f
        llmSaturation = 0.0f
        llmClarity = 0.15f
        llmTab = 0
    }

    var fsRadiusPx by mutableFloatStateOf(4f)
    var fsPreviewMode by mutableStateOf("low")

    var patSelectedId by mutableStateOf("Checkerboard")
    var patList by mutableStateOf<List<Pair<String, String>>>(emptyList())
    var patScalePct by mutableFloatStateOf(100f)
    var patAngleDeg by mutableFloatStateOf(0f)
    var patPhaseX by mutableFloatStateOf(0f)
    var patPhaseY by mutableFloatStateOf(0f)
    var patOpacity by mutableFloatStateOf(0.85f)
    var patNewName by mutableStateOf("Özel Desen")

    var tlActive by mutableStateOf(false)
    var tlFps by mutableFloatStateOf(6f)
    var tlCurrentFrame by mutableIntStateOf(0)
    var tlDuration by mutableIntStateOf(1)
    var tlPlaying by mutableStateOf(false)
    var tlLoop by mutableStateOf(true)
    var tlUseLayersAsFrames by mutableStateOf(true)
    var tlExportMaxDim by mutableIntStateOf(512)


    // v2.9.16 — 3. Parça: Artboard & Dilimleme, OpenType, Düğüm Düzenleyici, Logo Geometrisi
    var abTab by mutableIntStateOf(0)
    var abWidth by mutableFloatStateOf(1080f)
    var abHeight by mutableFloatStateOf(1080f)
    var abBgMode by mutableStateOf("white")
    var abSliceRows by mutableFloatStateOf(2f)
    var abSliceCols by mutableFloatStateOf(2f)
    var abSliceCount by mutableIntStateOf(0)
    var abPdfIncludeBg by mutableStateOf(true)
    var abPdfIncludeName by mutableStateOf(true)

    var otStdLig by mutableStateOf(true)
    var otDiscLig by mutableStateOf(false)
    var otSwash by mutableStateOf(false)
    var otStylAlt by mutableStateOf(false)
    var otCtxAlt by mutableStateOf(true)
    var otTitling by mutableStateOf(false)
    var otFractions by mutableStateOf(false)
    var otOldstyle by mutableStateOf(false)
    var otVertical by mutableStateOf(false)

    var vnSource by mutableStateOf("none")
    var vnKnots by mutableStateOf<List<VectorKnotUi>>(emptyList())
    var vnSelectedSubpath by mutableIntStateOf(0)
    var vnSelectedKnot by mutableIntStateOf(0)

    var lgTab by mutableIntStateOf(0)
    var lgRadialCount by mutableFloatStateOf(8f)
    var lgRadialRadius by mutableFloatStateOf(140f)
    var lgRadialStartAngle by mutableFloatStateOf(0f)
    var lgRadialRotateCopies by mutableStateOf(true)
    var lgOffsetPx by mutableFloatStateOf(0f)

}

data class VectorKnotUi(
    val subpath: Int,
    val knot: Int,
    val ax: Float,
    val ay: Float,
    val ix: Float,
    val iy: Float,
    val ox: Float,
    val oy: Float,
    val smooth: Boolean
)


data class DetectedFaceUi(
    val score: Float,
    val x: Float,
    val y: Float,
    val w: Float,
    val h: Float,
    val rightEye: Pair<Float, Float>,
    val leftEye: Pair<Float, Float>,
    val nose: Pair<Float, Float>,
    val mouthRight: Pair<Float, Float>,
    val mouthLeft: Pair<Float, Float>
)

data class ColorSamplerPinUi(
    val index: Int,
    val number: Int,
    val x: Float,
    val y: Float,
    val r: Int,
    val g: Int,
    val b: Int,
    val hex: String,
    val c: Int,
    val m: Int,
    val yk: Int,
    val k: Int
)

data class ActionItemUi(
    val name: String,
    val steps: Int,
    val set: String?
)

data class ActionStepUi(
    val index: Int,
    val id: String,
    val enabled: Boolean
)
