package com.kastamonushop.app.viewmodel

import android.content.ContentResolver
import android.content.ContentValues
import android.os.Environment
import android.provider.MediaStore
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Typeface
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.media.ExifInterface
import android.net.Uri
import android.provider.OpenableColumns
import java.nio.ByteBuffer
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.font.FontFamily
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import com.kastamonushop.app.data.SavedGalleryStore
import com.kastamonushop.app.data.ProjectDraftStore
import com.kastamonushop.app.data.QualityProfile
import com.kastamonushop.app.data.MacroRecipe
import com.kastamonushop.app.data.QualitySettingsStore
import com.kastamonushop.app.data.SavedPhotoItem
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.kastamonushop_ffi.AutoLevelsResult
import uniffi.kastamonushop_ffi.CafSamplingStrokeInput
import uniffi.kastamonushop_ffi.DocumentInfo
import uniffi.kastamonushop_ffi.HistogramData
import uniffi.kastamonushop_ffi.SampledColorInfo
import uniffi.kastamonushop_ffi.KastamonuEngine
import uniffi.kastamonushop_ffi.LayerSummary
import uniffi.kastamonushop_ffi.LayerBoundsEntry
import uniffi.kastamonushop_ffi.SelectionBounds
import uniffi.kastamonushop_ffi.StrokeSample
import uniffi.kastamonushop_ffi.TextLayerStyle
import uniffi.kastamonushop_ffi.AbrBrushSummary
import uniffi.kastamonushop_ffi.PuppetPinPoint
import uniffi.kastamonushop_ffi.createKastamonuEngine
import uniffi.kastamonushop_ffi.engineVersionInfo
import uniffi.kastamonushop_ffi.getLastGpuError
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

enum class ActiveTool {
    NONE,
    BRUSH,
    ERASER,
    PAINT_ERASER,
    EYEDROPPER,
    SPOT_HEAL,
    SMUDGE,
    DODGE,
    BURN,
    CLONE_STAMP,
    PATTERN_STAMP,
    SELECT_RECT,
    SELECT_WAND,
    SELECT_QUICK,
    SELECT_BRUSH_ADD,
    SELECT_BRUSH_SUB,
    BUCKET,
    MIXER_BRUSH,
    COLOR_REPLACE,
    SPONGE_SAT,
    SPONGE_DESAT,
    BLUR_BRUSH,
    SHARPEN_BRUSH,
    RED_EYE,
    PATCH,
    REMOVE_TOOL,
    SELECT_LASSO,
    SELECT_MAGNETIC_LASSO,
    PENCIL,
    MAGIC_ERASER,
    BG_ERASER,
    ADJUST_BRUSH,
    HISTORY_BRUSH,
    ART_HISTORY_BRUSH,
    HEALING_BRUSH,
    SELECT_OBJECT
}

data class OpenDocumentTab(
    val index: Int,
    val name: String,
    val width: Int,
    val height: Int,
    val layerCount: Int,
    val dirty: Boolean,
    val isActive: Boolean
)

data class ExportPresetItem(
    val name: String,
    val format: String,
    val quality: Int,
    val scalePct: Int
)

data class ToolPresetItem(
    val name: String,
    val tool: String
)

data class NoteItem(
    val index: Int,
    val text: String,
    val author: String
)

data class VariableDefItem(
    val name: String,
    val type: String
)

data class ChannelItem(
    val name: String,
    val kind: String,
    val visible: Boolean,
    val deletable: Boolean
)

data class CloneSourceSlotInfo(
    val index: Int,
    val hasOffset: Boolean,
    val scaleX: Int,
    val rotationDeg: Int,
    val isActive: Boolean
)

data class RecentCanvasSize(
    val width: Int,
    val height: Int,
    val dpi: Int,
    val bgMode: String
)

data class EditorUiState(
    val engineVersion: String = "",
    val docInfo: DocumentInfo? = null,
    val layers: List<LayerSummary> = emptyList(),
    val allLayerBounds: List<LayerBoundsEntry> = emptyList(),
    val qualityProfile: QualityProfile = QualityProfile.MEDIUM,
    val historyLimit: Int = 100,
    val actionHudMessage: String? = null,
    val savedPhotos: List<SavedPhotoItem> = emptyList(),
    val activeTool: ActiveTool = ActiveTool.NONE,
    val rulerEnabled: Boolean = false,
    val symmetryMode: String = "off",
    val brushSize: Float = 28f,
    val brushHardness: Float = 0.85f,
    val brushOpacity: Float = 1.0f,
    val brushFlow: Float = 1.0f,
    val retouchStrength: Float = 55f,
    val colorHex: String = "#FF4D4F",
    val bgColorHex: String = "#FFFFFF",
    val bwLayerId: ULong? = null,
    val invertLayerId: ULong? = null,
    val selectionBounds: SelectionBounds? = null,
    val selectEllipse: Boolean = false,
    val wandTolerance: Float = 32f,
    val wandSmartMode: Boolean = true,
    val wandContiguous: Boolean = true,
    val selectAddMode: Boolean = false,
    val selectSubtractMode: Boolean = false,
    val cloneSourceDoc: Pair<Float, Float>? = null,
    val pickingCloneSource: Boolean = false,
    val compareOriginal: Boolean = false,
    val liquifyCanUndo: Boolean = false,
    val liquifyCanRedo: Boolean = false,
    val maskPaintMode: Boolean = false,
    val maskViewMode: String = "off",
    val layersIsolated: Boolean = false,
    val objectSelectHardEdge: Boolean = true,
    val objectSelectSampleAll: Boolean = true,
    val statusMessage: String? = null,
    val isBusy: Boolean = false,
    val openDocuments: List<OpenDocumentTab> = emptyList(),
    val paintRecoveryHint: String? = null,
    val proxyEditTick: Long = 0L,
    val colorBlindnessMode: String = "off",
    val isolatedLayerIds: Set<ULong> = emptySet(),
    val fitCameraSignal: Int = 0,
    val brushSpacing: Float = 0.15f,
    val brushScatter: Float = 0f,
    val brushSizeJitter: Float = 0f,
    val brushAngleJitter: Float = 0f,
    val brushOpacityJitter: Float = 0f,
    val brushPresets: List<AbrBrushSummary> = emptyList(),
    val activeBrushPresetName: String? = null,
    val mixerWet: Float = 55f,
    val mixerLoad: Float = 50f,
    val mixerMix: Float = 50f,
    val mixerFlow: Float = 100f,
    val mixerSampleAll: Boolean = false,
    val colorReplaceMode: String = "color",
    val colorReplaceTolerance: Float = 32f,
    val patchMode: String = "source",
    val redEyePupilSize: Float = 50f,
    val redEyeDarken: Float = 55f,
    val hasCopiedStyle: Boolean = false,
    val removeCloseLoops: Boolean = true,
    val removeSampleAllLayers: Boolean = false,
    val removeNewLayer: Boolean = false,
    val quickMaskMode: Boolean = false,
    val magicEraserTolerance: Float = 50f,
    val magicEraserContiguous: Boolean = true,
    val magicEraserSampleAll: Boolean = false,
    val bgEraserTolerance: Float = 50f,
    val bgEraserLimits: String = "contiguous",
    val bgEraserProtectFg: Boolean = false,
    val adjBrushKind: String = "exposure",
    val adjBrushSubtract: Boolean = false,
    val artHistoryStyle: String = "tightMedium",
    val artHistoryArea: Float = 65f,
    val artHistoryTolerance: Float = 0f,
    val healingSampleAll: Boolean = false,
    val histogram: HistogramData? = null,
    // v2.4.0 Parça 3: 5-Slot Clone Source, Healing/SpotHeal/Patch/Retouch Pro
    val cloneSlot: Int = 0,
    val cloneScale: Float = 100f,
    val cloneAngle: Float = 0f,
    val cloneFlipH: Boolean = false,
    val cloneFlipV: Boolean = false,
    val cloneOverlay: Boolean = true,
    val cloneAligned: Boolean = true,
    val cloneSampleLayer: String = "current",
    val cloneBlendMode: String = "normal",
    val healingAligned: Boolean = true,
    val healingSampleLayer: String = "current",
    val healingMode: String = "normal",
    val spotHealType: String = "contentAware",
    val spotHealSampleAll: Boolean = false,
    val patchContentAware: Boolean = false,
    val patchStructure: Int = 4,
    val patchColor: Int = 0,
    val patchSampleAll: Boolean = false,
    val retouchRange: String = "midtones",
    val retouchProtectTones: Boolean = true,
    val smudgeFingerPainting: Boolean = false,
    val sharpenProtectDetail: Boolean = true,
    val retouchSampleAll: Boolean = false,
    // v2.6.0 Parça 5: Visual History & Snapshots
    val historyData: uniffi.kastamonushop_ffi.HistoryPanelData? = null,
    // v2.8.0 Parça 7: Smart Filters
    val activeSmartFilters: List<uniffi.kastamonushop_ffi.SmartFilterItem> = emptyList(),
    // v2.9.12: Async active layer transparency flag (computed on paintExecutor)
    val activeLayerHasTransparency: Boolean = true,
    // v2.9.88: Global layer effect targeting (false = Selected Layer Only, true = All Layers)
    val effectTargetAllLayers: Boolean = false,
    val effectTargetChangeTick: Int = 0,
    // v2.9.91: Exact unrotated document-space bounds of live text preview
    val liveTextBoundsDoc: uniffi.kastamonushop_ffi.LayerBounds? = null
)

class EditorViewModel : ViewModel() {
    private val engine: KastamonuEngine = createKastamonuEngine()
    private var statusAutoHideJob: Job? = null

    private val paintExecutor = Executors.newSingleThreadExecutor()
    private var lastLiveRenderMs = 0L
    private val pendingLock = Any()
    private val pendingSamples = ArrayList<StrokeSample>(64)
    @Volatile
    private var lastDispatchedSample: StrokeSample? = null
    private val drainScheduled = AtomicBoolean(false)

    // Coalesced live adjustment preview state
    @Volatile
    private var liveAdjustmentLayerId: ULong? = null
    private val pendingAdjParams = AtomicReference<String?>(null)
    private val adjDrainScheduled = AtomicBoolean(false)

    // Coalesced live pixel filter preview state
    private val pendingFilterUpdate = AtomicReference<Pair<String, String>?>(null)
    private val filterDrainScheduled = AtomicBoolean(false)

    // Coalesced layer opacity slider state
    private val pendingOpacityUpdate = AtomicReference<Pair<ULong, Float>?>(null)
    private val opacityDrainScheduled = AtomicBoolean(false)

    // Coalesced eyedropper sample state
    private val pendingSamplePt = AtomicReference<Pair<Float, Float>?>(null)
    private val sampleDrainScheduled = AtomicBoolean(false)

    // Prevents rapid Spot Healing swipes from piling up on paintExecutor
    private val spotHealInFlight = AtomicBoolean(false)

    // Coalesced 60 FPS Exact Proxy Preview queue (100% WYSIWYG parity for all adjustments & filters)
    private sealed class ProxyJob {
        data class Adjust(val kind: String, val paramsJson: String) : ProxyJob()
        data class Blur(val radius: Float) : ProxyJob()
        data class Sharpen(val amount: Float) : ProxyJob()
        data class LayerFx(
            val kind: String,
            val colorHex: String,
            val size: Float,
            val opacity: Float,
            val distance: Float
        ) : ProxyJob()
        data class CameraLight(
            val exposure: Float,
            val shadows: Float,
            val highlights: Float,
            val vibrance: Float,
            val temperature: Float,
            val tint: Float,
            val clarity: Float,
            val dehaze: Float
        ) : ProxyJob()
        data class Gradient(
            val fromX: Float,
            val fromY: Float,
            val toX: Float,
            val toY: Float,
            val style: String,
            val startHex: String,
            val endHex: String,
            val opacity: Float
        ) : ProxyJob()
        data class Shape(
            val kind: String,
            val x0: Float,
            val y0: Float,
            val x1: Float,
            val y1: Float,
            val fillHex: String,
            val strokeHex: String,
            val strokeWidth: Float,
            val cornerRadius: Float,
            val sides: UInt
        ) : ProxyJob()
        data class ShapePreset(
            val presetName: String,
            val groupName: String,
            val x0: Float,
            val y0: Float,
            val x1: Float,
            val y1: Float,
            val fillHex: String,
            val strokeHex: String,
            val strokeWidth: Float,
            val keepAspect: Boolean
        ) : ProxyJob()
        data class CinemaLook(
            val preset: String,
            val intensity: Float,
            val vignette: Float,
            val grain: Float
        ) : ProxyJob()
        data class MotionBlur(val angle: Float, val distance: Float) : ProxyJob()
        data class RadialBlur(val amount: Float, val method: String) : ProxyJob()
        data class HslMixer(val h: List<Float>, val s: List<Float>, val l: List<Float>) : ProxyJob()
        data class GalleryFilter(val kind: String, val amount: Float, val detail: Float) : ProxyJob()
        data class LightDistort(
            val kind: String,
            val amount: Float,
            val detail: Float,
            val paramX: Float,
            val paramY: Float,
            val variant: String
        ) : ProxyJob()
        data class TextPreview(
            val editLayerId: ULong?,
            val text: String,
            val x: Float,
            val y: Float,
            val sizePx: Float,
            val colorHex: String,
            val align: String,
            val fontFamily: String,
            val bold: Boolean,
            val italic: Boolean,
            val underline: Boolean,
            val strikethrough: Boolean,
            val caps: String,
            val hScale: Float,
            val vScale: Float,
            val tracking: Float,
            val lineHeight: Float,
            val vertical: Boolean,
            val warpStyle: String,
            val warpBend: Float,
            val warpHDist: Float,
            val warpVDist: Float
        ) : ProxyJob()
        data class PuppetWarp(val pins: List<PuppetPinPoint>, val mode: String, val density: String, val expansion: Float) : ProxyJob()
        data class BlendIf(val thisBlack: Int, val thisWhite: Int, val underBlack: Int, val underWhite: Int, val feather: Int) : ProxyJob()
        data class CameraRawJson(val paramsJson: String) : ProxyJob()
        data class LensCorrection(
            val distortion: Float,
            val vignetteAmount: Float,
            val redCyan: Float,
            val blueYellow: Float,
            val vertical: Float,
            val horizontal: Float
        ) : ProxyJob()
        data class ColorLookup(val fileName: String, val lutText: String, val opacity: Float) : ProxyJob()
        data class LayerStyleStack(val effectsJson: String) : ProxyJob()
        data class ContentAwareFill(
            val sampling: String,
            val colorAdaptation: String,
            val rotationAdaptation: String,
            val scale: Boolean,
            val mirror: Boolean,
            val sampleAllLayers: Boolean,
            val output: String
        ) : ProxyJob()
        data class ContentAwareScale(
            val scaleX: Float,
            val scaleY: Float,
            val amount: Float,
            val protectSkinTones: Boolean
        ) : ProxyJob()
        data class ContentAwareScalePro(
            val scaleX: Float,
            val scaleY: Float,
            val amount: Float,
            val protectSkinTones: Boolean,
            val protectStrokes: List<CafSamplingStrokeInput>
        ) : ProxyJob()
        data class ContentAwareFillPro(
            val sampling: String,
            val colorAdaptation: String,
            val rotationAdaptation: String,
            val scale: Boolean,
            val mirror: Boolean,
            val sampleAllLayers: Boolean,
            val strokes: List<CafSamplingStrokeInput>
        ) : ProxyJob()
        data class SelectSky(val threshold: Float, val softness: Float, val mode: String, val sampleAllLayers: Boolean) : ProxyJob()
        data class MaskProps(val densityPct: Float, val featherPx: Float) : ProxyJob()
        data class TransformPro(
            val dx: Float, val dy: Float, val scaleXPct: Float, val scaleYPct: Float,
            val rotateDeg: Float, val skewXDeg: Float, val skewYDeg: Float,
            val perspX: Float, val perspY: Float, val flipH: Boolean, val flipV: Boolean,
            val reference: String, val interpolation: String
        ) : ProxyJob()
        data class WarpPro(
            val style: String, val bend: Float, val hDistort: Float, val vDistort: Float,
            val vertical: Boolean, val interpolation: String
        ) : ProxyJob()
        data class RefineEdgePro(
            val radius: Float, val smartRadius: Boolean, val smooth: Float, val feather: Float,
            val contrast: Float, val shiftEdge: Float, val decontaminate: Boolean,
            val decontaminateAmount: Float, val output: String, val viewMode: String
        ) : ProxyJob()
        data class TransformSelection(
            val dx: Float, val dy: Float, val scaleXPct: Float, val scaleYPct: Float,
            val rotateDeg: Float, val skewXDeg: Float, val skewYDeg: Float,
            val perspX: Float, val perspY: Float, val flipH: Boolean, val flipV: Boolean,
            val reference: String
        ) : ProxyJob()
        data class ColorRange(val preset: String, val colorHex: String, val fuzziness: Float, val invert: Boolean, val mode: String, val sampleAllLayers: Boolean) : ProxyJob()
        data class FocusArea(val rangePct: Float, val noisePct: Float, val mode: String, val sampleAllLayers: Boolean) : ProxyJob()
        data class ImageResize(val width: Int, val height: Int, val resample: String) : ProxyJob()
        data class ModifySelection(val op: String, val radius: Float) : ProxyJob()
        data class TextProPreview(
            val editLayerId: ULong?,
            val text: String,
            val x: Float,
            val y: Float,
            val sizePx: Float,
            val colorHex: String,
            val align: String,
            val fontFamily: String,
            val bold: Boolean,
            val italic: Boolean,
            val underline: Boolean,
            val strikethrough: Boolean,
            val caps: String,
            val hScale: Float,
            val vScale: Float,
            val tracking: Float,
            val lineHeight: Float,
            val vertical: Boolean,
            val warpStyle: String,
            val warpBend: Float,
            val warpHDist: Float,
            val warpVDist: Float,
            val extras: uniffi.kastamonushop_ffi.TextProExtras
        ) : ProxyJob()
        data class ContentAwareMove(
            val dx: Float,
            val dy: Float,
            val mode: String,
            val structure: Int,
            val color: Int,
            val scalePct: Float,
            val rotateDeg: Float,
            val sampleAllLayers: Boolean
        ) : ProxyJob()
        data class GradientPro(
            val fromX: Float, val fromY: Float, val toX: Float, val toY: Float,
            val style: String, val stopsHex: List<String>, val reverse: Boolean,
            val dither: Boolean, val opacity: Float
        ) : ProxyJob()
        data class FilterPro(val cmdId: String, val paramsJson: String) : ProxyJob()
        data class RotateArbitrary(val angleDeg: Float) : ProxyJob()
        data class CanvasSize(val width: Int, val height: Int, val anchor: String, val extension: String, val colorHex: String) : ProxyJob()
        data class StrokePro(val widthPx: Float, val colorHex: String, val location: String, val opacityPct: Float, val blendMode: String) : ProxyJob()
        data class FadeLastEdit(val opacityPct: Float, val blendMode: String) : ProxyJob()
        data class AdjustmentLayerPro(val kind: String, val paramsJson: String) : ProxyJob()
        data class FrameLayerPro(val x: Int, val y: Int, val width: Int, val height: Int, val shape: String) : ProxyJob()
        data class VectorMaskPro(val shape: String, val cxNorm: Float, val cyNorm: Float, val wNorm: Float, val hNorm: Float, val invert: Boolean) : ProxyJob()
    }
    private data class StampedProxyJob(val gen: Long, val job: ProxyJob)
    private val proxyGeneration = java.util.concurrent.atomic.AtomicLong(0L)
    private val pendingProxyJob = AtomicReference<StampedProxyJob?>(null)
    @Volatile
    private var lastEnqueuedProxyJob: ProxyJob? = null
    @Volatile private var lastReplayProxyJob: ProxyJob? = null
    @Volatile private var lastLambdaProxyBlock: (() -> Unit)? = null
    private val proxyDrainScheduled = AtomicBoolean(false)

    private fun invalidateProxyQueue(): Long {
        val g = proxyGeneration.incrementAndGet()
        latestProxyJob?.cancel()
        latestProxyJob = null
        pendingProxyJob.set(null)
        pendingLambdaProxy.set(null)
        lastEnqueuedProxyJob = null
        lastReplayProxyJob = null
        lastLambdaProxyBlock = null
        return g
    }

    private fun enqueueProxyJob(job: ProxyJob) {
        if (job == lastEnqueuedProxyJob) return
        lastEnqueuedProxyJob = job
        lastReplayProxyJob = job
        lastLambdaProxyBlock = null
        _uiState.update { it.copy(proxyEditTick = it.proxyEditTick + 1L) }
        val gen = proxyGeneration.get()
        pendingProxyJob.set(StampedProxyJob(gen, job))
        if (proxyDrainScheduled.compareAndSet(false, true)) {
            paintExecutor.execute { drainPendingProxyJobs() }
        }
    }

    @Volatile
    private var lastWandTapDoc: Pair<Float, Float>? = null
    private val pendingWandTol = AtomicReference<Float?>(null)
    private val wandTolDrainScheduled = AtomicBoolean(false)

    private val _activeLayerPreview = MutableStateFlow<Pair<SelectionBounds, ImageBitmap?>?>(null)
    val activeLayerPreview: StateFlow<Pair<SelectionBounds, ImageBitmap?>?> = _activeLayerPreview.asStateFlow()

    private val _liveTextPreviewBitmap = MutableStateFlow<ImageBitmap?>(null)
    val liveTextPreviewBitmap: StateFlow<ImageBitmap?> = _liveTextPreviewBitmap.asStateFlow()

    fun setLiveTextHiddenInProxy(hidden: Boolean) {
        paintExecutor.execute {
            runCatching {
                engine.setLiveTextHiddenInProxy(hidden)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun applyOptimisticLiveTextBounds(dxDoc: Float, dyDoc: Float, scaleX: Float, scaleY: Float) {
        _uiState.update { cur ->
            val b = cur.liveTextBoundsDoc ?: return@update cur
            val cx = (b.x0 + b.x1) * 0.5f + dxDoc
            val cy = (b.y0 + b.y1) * 0.5f + dyDoc
            val hw = ((b.x1 - b.x0) * 0.5f * scaleX).coerceAtLeast(2f)
            val hh = ((b.y1 - b.y0) * 0.5f * scaleY).coerceAtLeast(2f)
            cur.copy(liveTextBoundsDoc = b.copy(x0 = cx - hw, y0 = cy - hh, x1 = cx + hw, y1 = cy + hh))
        }
    }

    @Volatile
    private var currentSavedPhotoId: String? = null
    @Volatile
    private var currentSavedDisplayName: String? = null

    private val _layerThumbnails = MutableStateFlow<Map<ULong, ImageBitmap>>(emptyMap())
    val layerThumbnails: StateFlow<Map<ULong, ImageBitmap>> = _layerThumbnails.asStateFlow()

    private val _loupeBitmap = MutableStateFlow<ImageBitmap?>(null)
    val loupeBitmap: StateFlow<ImageBitmap?> = _loupeBitmap.asStateFlow()

    private val _cinemaThumbs = MutableStateFlow<List<ImageBitmap>>(emptyList())
    val cinemaThumbs: StateFlow<List<ImageBitmap>> = _cinemaThumbs.asStateFlow()

    private val _galleryThumbs = MutableStateFlow<List<ImageBitmap>>(emptyList())
    val galleryThumbs: StateFlow<List<ImageBitmap>> = _galleryThumbs.asStateFlow()

    private val _lightDistortThumbs = MutableStateFlow<List<ImageBitmap>>(emptyList())
    val lightDistortThumbs: StateFlow<List<ImageBitmap>> = _lightDistortThumbs.asStateFlow()

    data class StudioFontOption(
        val family: String,
        val displayName: String,
        val category: String,
        val composeFont: FontFamily
    )

    private val _studioFonts = MutableStateFlow<List<StudioFontOption>>(emptyList())
    val studioFonts: StateFlow<List<StudioFontOption>> = _studioFonts.asStateFlow()

    @Volatile
    private var fontsInitialized = false

    fun ensureStudioFontsLoaded(context: Context) {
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

    fun importCustomFont(context: Context, uri: Uri, onImported: (String) -> Unit) {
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

    fun inspectActiveTextLayer(onResult: (TextLayerStyle?) -> Unit) {
        paintExecutor.execute {
            val st = runCatching { engine.getActiveTextLayerStyle() }.getOrNull()
            android.os.Handler(android.os.Looper.getMainLooper()).post { onResult(st) }
        }
    }

    fun addOrEditTextLayerPro(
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

    fun addOrEditTextLayer(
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

    fun convertTextShapePro(toParagraph: Boolean, onSuccess: () -> Unit = {}) {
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

    fun applyTextKernPairPro(caretChar: Int, deltaEm1000: Float, onSuccess: () -> Unit = {}) {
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

    fun setTextPathPlacementPro(startPx: Float, endPx: Float?, flip: Boolean, onSuccess: () -> Unit = {}) {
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

    fun setTextNumeralsPro(style: String, labelTr: String) {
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

    fun listTextStylesPro(paragraph: Boolean, onResult: (List<Pair<Int, String>>) -> Unit) {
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

    fun createTextStylePro(paragraph: Boolean, name: String, onDone: () -> Unit = {}) {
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

    fun applyTextStylePro(paragraph: Boolean, styleId: Int, name: String) {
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

    fun deleteTextStylePro(paragraph: Boolean, styleId: Int, onDone: () -> Unit = {}) {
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

    fun saveOrLoadDefaultTypeStylesPro(save: Boolean) {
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

    fun hitTestTextPro(docX: Float, docY: Float, onHit: (Int) -> Unit) {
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

    fun pasteLoremIpsumPro(onTextSynced: ((String) -> Unit)? = null) {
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

    fun replaceAllMissingFontsPro() {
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

    fun updateAllTextLayersPro() {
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

    fun fillTextInPathPro(onSuccess: () -> Unit = {}) {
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

    fun attachTextToCirclePathPro(radiusNorm: Float, startPx: Float, flip: Boolean, onSuccess: () -> Unit = {}) {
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

    fun updateProxyTextProPreview(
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

    fun updateProxyTextPreview(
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

    fun createTextSelectionMask(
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

    fun updateProxyPuppetWarp(
        pins: List<PuppetPinPoint>,
        mode: String,
        density: String = "normal",
        expansion: Float = 2f
    ) {
        enqueueProxyJob(ProxyJob.PuppetWarp(pins, mode, density, expansion))
    }

    fun fetchPuppetMeshSegments(
        pins: List<PuppetPinPoint>,
        mode: String,
        density: String,
        expansion: Float,
        onResult: (List<Float>) -> Unit
    ) {
        paintExecutor.execute {
            val segs = runCatching {
                engine.getPuppetMeshSegments(pins, mode, density, expansion)
            }.getOrDefault(emptyList())
            viewModelScope.launch(Dispatchers.Main) {
                onResult(segs)
            }
        }
    }

    fun applyPuppetWarp(
        pins: List<PuppetPinPoint>,
        mode: String,
        density: String = "normal",
        expansion: Float = 2f
    ) {
        invalidateProxyQueue()
        dismissCompareOriginal()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyPuppetWarp(pins, mode, density, expansion)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Kukla bükme uygulandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kukla bükme hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun resizeImage(width: Int, height: Int, resample: String, onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        dismissCompareOriginal()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.resizeImage(width.coerceIn(16, 8192).toUInt(), height.coerceIn(16, 8192).toUInt(), resample)
                val layers = engine.getLayers()
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        isBusy = false,
                        fitCameraSignal = it.fitCameraSignal + 1
                    )
                }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Boyutlandırıldı: ${info.width}×${info.height} px", 2000L)
                            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Boyutlandırma hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun rasterizeActiveTextLayer(onSuccess: () -> Unit = {}) {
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

    fun commitAndRasterizeTextPro(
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

    fun loadLightDistortThumbs() {
        paintExecutor.execute {
            runCatching {
                val raw = engine.renderLightDistortThumbs(80u)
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
                _lightDistortThumbs.value = out
            }
        }
    }

    fun updateProxyLightDistort(
        kind: String,
        amount: Float,
        detail: Float,
        paramX: Float,
        paramY: Float,
        variant: String
    ) {
        enqueueProxyJob(ProxyJob.LightDistort(kind, amount, detail, paramX, paramY, variant))
    }

    fun applyLightDistort(
        kind: String,
        amount: Float,
        detail: Float,
        paramX: Float,
        paramY: Float,
        variant: String,
        label: String
    ) {
        invalidateProxyQueue()
        dismissCompareOriginal()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyLightDistort(kind, amount, detail, paramX, paramY, variant)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("$label uygulandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Efekt hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun loadGalleryThumbs() {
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

    fun updateProxyGalleryFilter(kind: String, amount: Float, detail: Float) {
        enqueueProxyJob(ProxyJob.GalleryFilter(kind, amount, detail))
    }

    fun applyGalleryFilter(kind: String, amount: Float, detail: Float, label: String) {
        invalidateProxyQueue()
        dismissCompareOriginal()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyGalleryFilter(kind, amount, detail)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("$label uygulandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Filtre hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun loadCinemaThumbs() {
        paintExecutor.execute {
            runCatching {
                val raw = engine.renderCinemaLookThumbs(88u)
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
                _cinemaThumbs.value = out
            }
        }
    }
    private val pendingLoupeReq = AtomicReference<Triple<Float, Float, Float>?>(null)
    private val loupeDrainScheduled = AtomicBoolean(false)

    fun updateLoupe(docX: Float, docY: Float, halfExtentPx: Float) {
        pendingLoupeReq.set(Triple(docX, docY, halfExtentPx))
        if (loupeDrainScheduled.compareAndSet(false, true)) {
            paintExecutor.execute {
                while (true) {
                    val req = pendingLoupeReq.getAndSet(null)
                    if (req == null) {
                        loupeDrainScheduled.set(false)
                        if (pendingLoupeReq.get() == null) return@execute
                        if (!loupeDrainScheduled.compareAndSet(false, true)) return@execute
                        continue
                    }
                    runCatching {
                        val patch = engine.sampleLoupePatch(req.first, req.second, req.third, 64u)
                        if (patch != null) {
                            val w = patch.width.toInt()
                            val h = patch.height.toInt()
                            if (w > 0 && h > 0 && patch.rgba.size >= w * h * 4) {
                                val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
                                bmp.copyPixelsFromBuffer(ByteBuffer.wrap(patch.rgba))
                                _loupeBitmap.value = bmp.asImageBitmap()
                            }
                        }
                    }
                }
            }
        }
    }

    fun hideLoupe() {
        pendingLoupeReq.set(null)
        _loupeBitmap.value = null
    }

    private val _uiState = MutableStateFlow(
        EditorUiState(engineVersion = engineVersionInfo())
    )
    val uiState: StateFlow<EditorUiState> = _uiState.asStateFlow()

    init {
        refreshState()
        syncBrushToEngine()
    }

    override fun onCleared() {
        super.onCleared()
        paintExecutor.shutdown()
    }

    fun loadSavedGallery(context: Context) {
        viewModelScope.launch(Dispatchers.IO) {
            val items = SavedGalleryStore.list(context)
            _uiState.update { it.copy(savedPhotos = items) }
        }
    }

    fun deleteSavedPhoto(context: Context, id: String) {
        viewModelScope.launch(Dispatchers.IO) {
            val remaining = SavedGalleryStore.delete(context, id)
            _uiState.update { it.copy(savedPhotos = remaining) }
        }
    }

    fun showStatus(msg: String, autoHideMs: Long = 3000L) {
        statusAutoHideJob?.cancel()
        _uiState.update { it.copy(statusMessage = msg) }
        val effectiveMs = if ("Çözüm:" in msg && autoHideMs in 1L..4199L) 4200L else autoHideMs
        if (effectiveMs > 0) {
            statusAutoHideJob = viewModelScope.launch {
                delay(effectiveMs)
                _uiState.update { it.copy(statusMessage = null) }
            }
        }
    }

    fun refreshState() {
        paintExecutor.execute {
            runCatching {
                val info = engine.getDocumentInfo()
                val layers = engine.getLayers()
                val sel = engine.getSelectionBounds()
                _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = sel) }
                NativeSurfaceBridge.nativeRenderFrame()
                getLastGpuError()?.let { gpuErr -> showStatus(gpuErr, 6000L) }
            }.onFailure { err ->
                showStatus(err.message ?: "Bilinmeyen hata")
            }
        }
    }

    private val thumbRefreshScheduled = java.util.concurrent.atomic.AtomicBoolean(false)

    @Volatile
    private var layersDrawerOpen: Boolean = false

    fun setLayersDrawerOpen(open: Boolean) {
        layersDrawerOpen = open
        if (open) refreshLayerThumbnails(force = false)
    }

    fun refreshLayerThumbnails(force: Boolean = false) {
        if (!force && !layersDrawerOpen) return
        if (!thumbRefreshScheduled.compareAndSet(false, true)) return
        paintExecutor.execute {
            try {
                runCatching {
                    val layers = engine.getLayers()
                    val out = LinkedHashMap<ULong, ImageBitmap>(layers.size)
                    for (layer in layers) {
                        val thumb = runCatching { engine.getLayerThumbnail(layer.id, 88u) }.getOrNull() ?: continue
                        val w = thumb.width.toInt()
                        val h = thumb.height.toInt()
                        if (w > 0 && h > 0 && thumb.rgba.size >= w * h * 4) {
                            val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
                            bmp.copyPixelsFromBuffer(ByteBuffer.wrap(thumb.rgba))
                            out[layer.id] = bmp.asImageBitmap()
                        }
                    }
                    _layerThumbnails.value = out
                }
            } finally {
                thumbRefreshScheduled.set(false)
            }
        }
    }

    fun dismissCompareOriginal() {
        if (!_uiState.value.compareOriginal) return
        _uiState.update { it.copy(compareOriginal = false) }
        paintExecutor.execute {
            runCatching {
                engine.setCompareOriginal(false)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun setTool(tool: ActiveTool) {
        dismissCompareOriginal()
        _uiState.update {
            it.copy(
                activeTool = tool,
                pickingCloneSource = ((tool == ActiveTool.CLONE_STAMP || tool == ActiveTool.HEALING_BRUSH) && it.cloneSourceDoc == null)
            )
        }
    }

    fun requestPickCloneSource() {
        _uiState.update { it.copy(activeTool = ActiveTool.CLONE_STAMP, pickingCloneSource = true) }
        showStatus("Klonlanacak kaynak noktasına dokun", 2400L)
    }

    fun setCloneSource(docX: Float, docY: Float) {
        _uiState.update { it.copy(cloneSourceDoc = docX to docY, pickingCloneSource = false) }
        showStatus(if (_uiState.value.activeTool == ActiveTool.HEALING_BRUSH) "Düzeltme kaynağı seçildi — şimdi onaracağın yere sürükle" else "Klon kaynağı seçildi — şimdi boyamak istediğin yere sürükle", 2200L)
    }

    fun toggleSelectEllipse() {
        _uiState.update { it.copy(selectEllipse = !it.selectEllipse) }
    }

    fun toggleWandSmartMode() {
        val next = !_uiState.value.wandSmartMode
        _uiState.update { it.copy(wandSmartMode = next) }
        showStatus(
            if (next) "Akıllı Nesne Değneği açık: dokunduğun bütün nesneyi kenarlarıyla seçer"
            else "Renk Değneği açık: toleransa göre benzer renkleri seçer",
            2200L
        )
    }

    fun updateWandTolerance(tol: Float) {
        val clamped = tol.coerceIn(0f, 150f)
        _uiState.update { it.copy(wandTolerance = clamped) }
        if (!_uiState.value.wandSmartMode && lastWandTapDoc != null) {
            pendingWandTol.set(clamped)
            if (wandTolDrainScheduled.compareAndSet(false, true)) {
                paintExecutor.execute { drainPendingWandTolerance() }
            }
        }
    }

    private fun drainPendingWandTolerance() {
        while (true) {
            val nextTol = pendingWandTol.getAndSet(null)
            if (nextTol == null) {
                wandTolDrainScheduled.set(false)
                if (pendingWandTol.get() == null) return
                if (!wandTolDrainScheduled.compareAndSet(false, true)) return
                continue
            }
            val pt = lastWandTapDoc ?: continue
            val s = _uiState.value
            runCatching {
                val b = engine.selectMagicWand(pt.first.toInt(), pt.second.toInt(), nextTol.toInt().toUInt(), s.wandContiguous, "replace")
                val info = engine.getDocumentInfo()
                _uiState.update { it.copy(docInfo = info, selectionBounds = b) }
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun toggleWandContiguous() {
        val next = !_uiState.value.wandContiguous
        _uiState.update { it.copy(wandContiguous = next) }
        showStatus(
            if (next) "Bitişik açık: sadece dokunduğun bağlantılı bölge seçilir"
            else "Bitişik kapalı: fotoğraftaki tüm benzer renkler seçilir",
            2200L
        )
    }

    fun toggleSelectAddMode() {
        val next = !_uiState.value.selectAddMode
        _uiState.update { it.copy(selectAddMode = next, selectSubtractMode = false) }
        showStatus(
            if (next) "Ekle (+) açık: yeni dokunuşlar mevcut seçime eklenir"
            else "Yeni seçim modu: her dokunuş yeni seçim başlatır",
            2200L
        )
    }

    fun toggleSelectSubtractMode() {
        val next = !_uiState.value.selectSubtractMode
        _uiState.update { it.copy(selectSubtractMode = next, selectAddMode = false) }
        showStatus(
            if (next) "Çıkar (-) açık: dokunduğun yerler seçimden çıkarılır"
            else "Normal ekleme moduna dönüldü",
            2200L
        )
    }

    fun selectSubject() {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val b = engine.selectSubject()
                val info = engine.getDocumentInfo()
                _uiState.update { it.copy(docInfo = info, selectionBounds = b, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (b != null) "Ana konu otomatik seçildi" else "Konu bulunamadı — Akıllı Fırça veya Elle Ekle kullanabilirsin", 2400L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Konu seçim hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun applySelectionStroke(samples: List<StrokeSample>, enhanceEdge: Boolean = true) {
        if (samples.isEmpty()) return
        val s = _uiState.value
        val tool = s.activeTool
        val size = s.brushSize
        val sub = (tool == ActiveTool.SELECT_BRUSH_SUB) || (tool == ActiveTool.SELECT_QUICK && s.selectSubtractMode)
        if (tool == ActiveTool.SELECT_QUICK) {
            _uiState.update { it.copy(isBusy = true) }
        }
        paintExecutor.execute {
            try {
            runCatching {
                val b = when (tool) {
                    ActiveTool.SELECT_QUICK -> engine.selectQuickStrokePro(samples, size, sub, enhanceEdge)
                    ActiveTool.SELECT_BRUSH_ADD -> engine.paintSelectionStroke(samples, size, false)
                    ActiveTool.SELECT_BRUSH_SUB -> engine.paintSelectionStroke(samples, size, true)
                    else -> return@runCatching
                }
                val info = engine.getDocumentInfo()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, selectionBounds = b, isBusy = false) }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Seçim fırçası hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun selectRect(x: Int, y: Int, width: Int, height: Int) {
        val s = _uiState.value
        val mode = when { s.selectSubtractMode -> "subtract"; s.selectAddMode -> "add"; else -> "replace" }
        paintExecutor.execute {
            runCatching {
                val b = engine.selectRect(x, y, width.coerceAtLeast(1).toUInt(), height.coerceAtLeast(1).toUInt(), s.selectEllipse, mode)
                val infoSel = runCatching { engine.getDocumentInfo() }.getOrNull()
                _uiState.update { it.copy(docInfo = infoSel ?: it.docInfo, selectionBounds = b) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (s.selectEllipse) "Elips alan seçildi" else "Dikdörtgen alan seçildi", 1600L)
            }.onFailure { err ->
                showStatus("Seçim hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
        }
    }

    fun selectMagicWand(docX: Float, docY: Float) {
        lastWandTapDoc = docX to docY
        val s = _uiState.value
        val tol = s.wandTolerance.toInt().coerceIn(0, 255).toUInt()
        val mode = when { s.selectSubtractMode -> "subtract"; s.selectAddMode -> "add"; else -> "replace" }
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val b = if (s.wandSmartMode) {
                    engine.selectObjectAtPoint(docX.toInt(), docY.toInt(), mode)
                } else {
                    engine.selectMagicWand(docX.toInt(), docY.toInt(), tol, s.wandContiguous, mode)
                }
                _uiState.update { it.copy(selectionBounds = b, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(
                    if (b != null) {
                        if (s.wandSmartMode) "Nesne seçildi" else "Renk alanı seçildi"
                    } else "Seçilecek alan bulunamadı",
                    1600L
                )
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Değnek hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun selectInverse() {
        paintExecutor.execute {
            runCatching {
                val b = engine.selectInverse()
                val infoSel = runCatching { engine.getDocumentInfo() }.getOrNull()
                _uiState.update { it.copy(docInfo = infoSel ?: it.docInfo, selectionBounds = b) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Seçim tersine çevrildi", 1800L)
            }.onFailure { err ->
                showStatus("Ters seçim hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
        }
    }

    fun deselect() {
        paintExecutor.execute {
            runCatching {
                val info = engine.selectDeselect()
                _uiState.update { it.copy(docInfo = info, selectionBounds = null) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Seçim kaldırıldı", 1500L)
            }
        }
    }

    fun clearSelection() {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.clearSelectionPixels()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Seçili alan silindi", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Silme hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun fillSelection() {
        val hex = _uiState.value.colorHex
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.fillSelectionPixels(hex)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Seçili alan dolduruldu", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Doldurma hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun revealSelectionMask() {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.revealSelectionMask()
                val layers = engine.getLayers()
                val sel = engine.getSelectionBounds()
                _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = sel, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Seçim katman maskesine dönüştürüldü", 2200L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Maske hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun contentAwareRemove() {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.contentAwareRemove()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = null, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Nesne içeriğe duyarlı olarak silindi", 2200L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Nesne silme hatası: ${translateEngineErrorTr(err)}", 3800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun perspectiveCrop(
        tlX: Float, tlY: Float,
        trX: Float, trY: Float,
        brX: Float, brY: Float,
        blX: Float, blY: Float
    ) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.perspectiveCrop(tlX, tlY, trX, trY, brX, brY, blX, blY)
                val layers = engine.getLayers()
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        selectionBounds = null,
                        isBusy = false,
                        fitCameraSignal = it.fitCameraSignal + 1
                    )
                }
                showStatus("Perspektif düzeltildi (${info.width}×${info.height})", 2200L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Perspektif hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    // --- 60 FPS Exact Proxy Preview Engine ("Genel Güç") ---
    fun beginLayerProxyPreview() {
        dismissCompareOriginal()
        val gen = invalidateProxyQueue()
        paintExecutor.execute {
            if (gen != proxyGeneration.get()) return@execute
            runCatching {
                engine.beginLayerProxyPreview()
                if (gen == proxyGeneration.get()) NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun updateProxyLayerEffect(kind: String, colorHex: String, size: Float, opacity: Float, distance: Float) {
        enqueueProxyJob(ProxyJob.LayerFx(kind, colorHex, size, opacity, distance))
    }

    fun beginProxyPreview() {
        dismissCompareOriginal()
        val gen = invalidateProxyQueue()
        paintExecutor.execute {
            if (gen != proxyGeneration.get()) return@execute
            runCatching {
                engine.beginProxyPreview()
                if (gen == proxyGeneration.get()) NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun updateProxyAdjustment(kind: String, paramsJson: String) {
        enqueueProxyJob(ProxyJob.Adjust(kind, paramsJson))
    }

    fun updateProxyBlur(radius: Float) {
        enqueueProxyJob(ProxyJob.Blur(radius))
    }

    fun updateProxySharpen(amount: Float) {
        enqueueProxyJob(ProxyJob.Sharpen(amount))
    }

    private fun drainPendingProxyJobs() {
        if (_uiState.value.compareOriginal) {
            _uiState.update { it.copy(compareOriginal = false) }
        }
        while (true) {
            val stamped = pendingProxyJob.getAndSet(null)
            if (stamped == null) {
                proxyDrainScheduled.set(false)
                if (pendingProxyJob.get() == null) return
                if (!proxyDrainScheduled.compareAndSet(false, true)) return
                continue
            }
            // Drop stale preview jobs immediately if user closed/switched panel or committed Apply
            if (stamped.gen != proxyGeneration.get()) continue
            val job = stamped.job
            runCatching {
                when (job) {
                    is ProxyJob.Adjust -> engine.updateProxyAdjustment(job.kind, job.paramsJson)
                    is ProxyJob.Blur -> engine.updateProxyBlur(job.radius)
                    is ProxyJob.Sharpen -> engine.updateProxySharpen(job.amount)
                    is ProxyJob.LayerFx -> engine.updateProxyLayerEffect(job.kind, job.colorHex, job.size, job.opacity, job.distance)
                    is ProxyJob.CameraLight -> engine.updateProxyCameraLight(
                        job.exposure, job.shadows, job.highlights, job.vibrance,
                        job.temperature, job.tint, job.clarity, job.dehaze
                    )
                    is ProxyJob.Gradient -> engine.updateProxyGradient(
                        job.fromX, job.fromY, job.toX, job.toY,
                        job.style, job.startHex, job.endHex, job.opacity
                    )
                    is ProxyJob.Shape -> engine.updateProxyShape(
                        job.kind, job.x0, job.y0, job.x1, job.y1,
                        job.fillHex, job.strokeHex, job.strokeWidth, job.cornerRadius, job.sides
                    )
                    is ProxyJob.ShapePreset -> engine.updateProxyShapePreset(
                        job.presetName, job.groupName, job.x0, job.y0, job.x1, job.y1,
                        job.fillHex, job.strokeHex, job.strokeWidth, job.keepAspect
                    )
                    is ProxyJob.CinemaLook -> engine.updateProxyCinemaLook(job.preset, job.intensity, job.vignette, job.grain)
                    is ProxyJob.MotionBlur -> engine.updateProxyMotionBlur(job.angle, job.distance)
                    is ProxyJob.RadialBlur -> engine.updateProxyRadialBlur(job.amount, job.method)
                    is ProxyJob.HslMixer -> engine.updateProxyHslMixer(job.h, job.s, job.l)
                    is ProxyJob.GalleryFilter -> engine.updateProxyGalleryFilter(job.kind, job.amount, job.detail)
                    is ProxyJob.LightDistort -> engine.updateProxyLightDistort(job.kind, job.amount, job.detail, job.paramX, job.paramY, job.variant)
                    is ProxyJob.TextPreview -> engine.updateProxyTextPreview(
                        job.editLayerId, job.text, job.x, job.y, job.sizePx, job.colorHex, job.align,
                        job.fontFamily, job.bold, job.italic, job.underline, job.strikethrough,
                        job.caps, job.hScale, job.vScale, job.tracking, job.lineHeight, job.vertical,
                        job.warpStyle, job.warpBend, job.warpHDist, job.warpVDist
                    )
                    is ProxyJob.PuppetWarp -> engine.updateProxyPuppetWarp(job.pins, job.mode, job.density, job.expansion)
                    is ProxyJob.BlendIf -> engine.updateProxyBlendIf(
                        job.thisBlack.coerceIn(0, 255).toUByte(),
                        job.thisWhite.coerceIn(0, 255).toUByte(),
                        job.underBlack.coerceIn(0, 255).toUByte(),
                        job.underWhite.coerceIn(0, 255).toUByte(),
                        job.feather.coerceIn(0, 80).toUByte()
                    )
                    is ProxyJob.CameraRawJson -> engine.updateProxyCameraRawJson(job.paramsJson)
                    is ProxyJob.LensCorrection -> engine.updateProxyLensCorrection(
                        job.distortion, job.vignetteAmount, job.redCyan,
                        job.blueYellow, job.vertical, job.horizontal
                    )
                    is ProxyJob.ColorLookup -> engine.updateProxyColorLookup(job.fileName, job.lutText, job.opacity)
                    is ProxyJob.LayerStyleStack -> engine.updateProxyLayerStyleStack(job.effectsJson)
                    is ProxyJob.ContentAwareFill -> engine.updateProxyContentAwareFill(
                        job.sampling, job.colorAdaptation, job.rotationAdaptation,
                        job.scale, job.mirror, job.sampleAllLayers, job.output
                    )
                    is ProxyJob.ContentAwareScale -> engine.updateProxyContentAwareScale(
                        job.scaleX, job.scaleY, job.amount, job.protectSkinTones
                    )
                    is ProxyJob.ContentAwareScalePro -> engine.updateProxyContentAwareScalePro(
                        job.scaleX, job.scaleY, job.amount, job.protectSkinTones, job.protectStrokes
                    )
                    is ProxyJob.ContentAwareFillPro -> engine.updateProxyContentAwareFillPro(
                        job.sampling, job.colorAdaptation, job.rotationAdaptation,
                        job.scale, job.mirror, job.sampleAllLayers, job.strokes
                    )
                    is ProxyJob.SelectSky -> engine.updateProxySelectSky(
                        job.threshold, job.softness, job.mode, job.sampleAllLayers
                    )
                    is ProxyJob.ColorRange -> engine.updateProxyColorRange(
                        job.preset, job.colorHex, job.fuzziness, job.invert, job.mode, job.sampleAllLayers
                    )
                    is ProxyJob.FocusArea -> engine.updateProxyFocusArea(
                        job.rangePct, job.noisePct, job.mode, job.sampleAllLayers
                    )
                    is ProxyJob.ImageResize -> engine.updateProxyImageResize(
                        job.width.coerceIn(16, 8192).toUInt(),
                        job.height.coerceIn(16, 8192).toUInt(),
                        job.resample
                    )
                    is ProxyJob.ModifySelection -> engine.updateProxyModifySelection(
                        job.op, job.radius
                    )
                    is ProxyJob.TextProPreview -> {
                        engine.updateProxyTextProPreview(
                            job.editLayerId, job.text, job.x, job.y, job.sizePx, job.colorHex, job.align, job.fontFamily,
                            job.bold, job.italic, job.underline, job.strikethrough, job.caps, job.hScale, job.vScale,
                            job.tracking, job.lineHeight, job.vertical, job.warpStyle, job.warpBend, job.warpHDist, job.warpVDist,
                            job.extras
                        )
                        if (stamped.gen == proxyGeneration.get()) {
                            val bounds = engine.getLiveTextBoundsDoc()
                            val thumb = engine.getLiveTextPreviewThumb()
                            val bmp = thumb?.let { t ->
                                runCatching {
                                    val w = t.width.toInt().coerceAtLeast(1)
                                    val h = t.height.toInt().coerceAtLeast(1)
                                    val pixels = IntArray(w * h)
                                    val bytes = t.rgba
                                    if (bytes.size >= w * h * 4) {
                                        for (i in 0 until w * h) {
                                            val o = i * 4
                                            val r = bytes[o].toInt() and 0xFF
                                            val g = bytes[o + 1].toInt() and 0xFF
                                            val b = bytes[o + 2].toInt() and 0xFF
                                            val a = bytes[o + 3].toInt() and 0xFF
                                            pixels[i] = (a shl 24) or (r shl 16) or (g shl 8) or b
                                        }
                                        Bitmap.createBitmap(pixels, w, h, Bitmap.Config.ARGB_8888).asImageBitmap()
                                    } else null
                                }.getOrNull()
                            }
                            _liveTextPreviewBitmap.value = bmp
                            _uiState.update { it.copy(liveTextBoundsDoc = bounds) }
                        }
                    }
                    is ProxyJob.ContentAwareMove -> engine.updateProxyContentAwareMove(
                        job.dx, job.dy, job.mode,
                        job.structure.coerceIn(1, 7).toUByte(),
                        job.color.coerceIn(0, 10).toUByte(),
                        job.scalePct, job.scalePct, job.rotateDeg, job.sampleAllLayers
                    )
                    is ProxyJob.MaskProps -> engine.updateProxyMaskProps(job.densityPct, job.featherPx)
                    is ProxyJob.TransformPro -> engine.updateProxyTransformPro(
                        job.dx, job.dy, job.scaleXPct, job.scaleYPct, job.rotateDeg,
                        job.skewXDeg, job.skewYDeg, job.perspX, job.perspY,
                        job.flipH, job.flipV, job.reference, job.interpolation
                    )
                    is ProxyJob.WarpPro -> engine.updateProxyWarpPro(
                        job.style, job.bend, job.hDistort, job.vDistort, job.vertical, job.interpolation
                    )
                    is ProxyJob.RefineEdgePro -> engine.updateProxyRefineEdge(
                        job.radius, job.smartRadius, job.smooth, job.feather, job.contrast,
                        job.shiftEdge, job.decontaminate, job.decontaminateAmount, job.output, job.viewMode
                    )
                    is ProxyJob.TransformSelection -> engine.updateProxyTransformSelection(
                        job.dx, job.dy, job.scaleXPct, job.scaleYPct, job.rotateDeg,
                        job.skewXDeg, job.skewYDeg, job.perspX, job.perspY,
                        job.flipH, job.flipV, job.reference
                    )
                    is ProxyJob.GradientPro -> engine.updateProxyGradientPro(
                        job.fromX, job.fromY, job.toX, job.toY,
                        job.style, job.stopsHex, job.reverse, job.dither, job.opacity
                    )
                    is ProxyJob.FilterPro -> engine.updateProxyFilterPro(
                        job.cmdId, job.paramsJson
                    )
                    is ProxyJob.RotateArbitrary -> engine.updateProxyRotateArbitrary(job.angleDeg)
                    is ProxyJob.CanvasSize -> engine.updateProxyCanvasSize(
                        job.width.coerceIn(16, 16384).toUInt(),
                        job.height.coerceIn(16, 16384).toUInt(),
                        job.anchor, job.extension, job.colorHex
                    )
                    is ProxyJob.StrokePro -> engine.updateProxyStrokePro(
                        job.widthPx, job.colorHex, job.location, job.opacityPct, job.blendMode
                    )
                    is ProxyJob.FadeLastEdit -> engine.updateProxyFadeLastEdit(
                        job.opacityPct, job.blendMode
                    )
                    is ProxyJob.AdjustmentLayerPro -> engine.updateProxyAdjustmentLayerPro(
                        job.kind, job.paramsJson
                    )
                    is ProxyJob.FrameLayerPro -> engine.updateProxyFrameLayerPro(
                        job.x, job.y, job.width, job.height, job.shape
                    )
                    is ProxyJob.VectorMaskPro -> engine.updateProxyVectorMaskShapePro(
                        job.shape, job.cxNorm, job.cyNorm, job.wNorm, job.hNorm, job.invert
                    )
                }
                if (stamped.gen == proxyGeneration.get()) {
                    NativeSurfaceBridge.nativeRenderFrame()
                }
            }
        }
    }


    fun updateProxyCameraLight(
        exposure: Float,
        shadows: Float,
        highlights: Float,
        vibrance: Float,
        temperature: Float,
        tint: Float,
        clarity: Float,
        dehaze: Float
    ) {
        enqueueProxyJob(ProxyJob.CameraLight(exposure, shadows, highlights, vibrance, temperature, tint, clarity, dehaze))
    }

    fun applyCameraLight(
        exposure: Float,
        shadows: Float,
        highlights: Float,
        vibrance: Float,
        temperature: Float,
        tint: Float,
        clarity: Float,
        dehaze: Float
    ) {
        invalidateProxyQueue()
        dismissCompareOriginal()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyCameraLight(
                    exposure, shadows, highlights, vibrance, temperature, tint, clarity, dehaze
                )
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Kamera Işık uygulandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kamera Işık hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyGradient(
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

    fun applyGradientFill(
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

    fun updateProxyShape(
        kind: String,
        x0: Float,
        y0: Float,
        x1: Float,
        y1: Float,
        fillHex: String,
        strokeHex: String,
        strokeWidth: Float,
        cornerRadius: Float,
        sides: Int
    ) {
        enqueueProxyJob(
            ProxyJob.Shape(kind, x0, y0, x1, y1, fillHex, strokeHex, strokeWidth, cornerRadius, sides.coerceIn(3, 12).toUInt())
        )
    }

    fun updateProxyShapePreset(
        presetName: String,
        groupName: String,
        x0: Float,
        y0: Float,
        x1: Float,
        y1: Float,
        fillHex: String,
        strokeHex: String,
        strokeWidth: Float,
        keepAspect: Boolean
    ) {
        if (presetName.isBlank()) return
        enqueueProxyJob(
            ProxyJob.ShapePreset(presetName, groupName, x0, y0, x1, y1, fillHex, strokeHex, strokeWidth, keepAspect)
        )
    }

    fun createShapeLayer(
        kind: String,
        x0: Float,
        y0: Float,
        x1: Float,
        y1: Float,
        fillHex: String,
        strokeHex: String,
        strokeWidth: Float,
        cornerRadius: Float,
        sides: Int
    ) {
        invalidateProxyQueue()
        dismissCompareOriginal()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.createShapeLayer(
                    kind, x0, y0, x1, y1, fillHex, strokeHex, strokeWidth, cornerRadius, sides.coerceIn(3, 12).toUInt()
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


    // Coalesced 60 FPS Liquify live drag state
    private val pendingLiquifyPt = AtomicReference<Pair<Float, Float>?>(null)
    private val liquifyDrainScheduled = AtomicBoolean(false)

    fun beginLiquify() {
        dismissCompareOriginal()
        invalidateProxyQueue()
        pendingLiquifyPt.set(null)
        paintExecutor.execute {
            runCatching {
                engine.beginLiquifySession()
                _uiState.update { it.copy(liquifyCanUndo = false, liquifyCanRedo = false) }
                NativeSurfaceBridge.nativeRenderFrame()
            }.onFailure { err ->
                showStatus("Sıvılaştırma başlatılamadı: ${translateEngineErrorTr(err)}", 2600L)
            }
        }
    }

    fun onLiquifyStart(tool: String, size: Float, pressure: Float, density: Float, docX: Float, docY: Float) {
        pendingLiquifyPt.set(null)
        paintExecutor.execute {
            runCatching {
                engine.liquifyStrokeBegin(tool, size, pressure, density, docX, docY)
                val hs = engine.getLiquifyHistoryState()
                _uiState.update { it.copy(liquifyCanUndo = hs.canUndo, liquifyCanRedo = hs.canRedo) }
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun onLiquifyMove(docX: Float, docY: Float) {
        pendingLiquifyPt.set(docX to docY)
        if (liquifyDrainScheduled.compareAndSet(false, true)) {
            paintExecutor.execute {
                while (true) {
                    val pt = pendingLiquifyPt.getAndSet(null)
                    if (pt == null) {
                        liquifyDrainScheduled.set(false)
                        if (pendingLiquifyPt.get() == null) return@execute
                        if (!liquifyDrainScheduled.compareAndSet(false, true)) return@execute
                        continue
                    }
                    runCatching {
                        engine.liquifyStrokeMove(pt.first, pt.second)
                        NativeSurfaceBridge.nativeRenderFrame()
                    }
                }
            }
        }
    }

    fun onLiquifyEnd() {
        paintExecutor.execute {
            runCatching { engine.liquifyStrokeEnd() }
        }
    }

    fun resetLiquify() {
        pendingLiquifyPt.set(null)
        paintExecutor.execute {
            runCatching {
                engine.resetLiquifySession()
                val hs = engine.getLiquifyHistoryState()
                _uiState.update { it.copy(liquifyCanUndo = hs.canUndo, liquifyCanRedo = hs.canRedo) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Sıvılaştırma sıfırlandı", 1400L)
            }
        }
    }

    fun commitLiquify() {
        pendingLiquifyPt.set(null)
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.commitLiquifySession()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, liquifyCanUndo = false, liquifyCanRedo = false, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Sıvılaştırma uygulandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Sıvılaştırma hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun liquifyUndo() {
        pendingLiquifyPt.set(null)
        paintExecutor.execute {
            runCatching {
                val hs = engine.liquifyUndo()
                _uiState.update { it.copy(liquifyCanUndo = hs.canUndo, liquifyCanRedo = hs.canRedo) }
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun liquifyRedo() {
        pendingLiquifyPt.set(null)
        paintExecutor.execute {
            runCatching {
                val hs = engine.liquifyRedo()
                _uiState.update { it.copy(liquifyCanUndo = hs.canUndo, liquifyCanRedo = hs.canRedo) }
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun cancelLiquify() {
        pendingLiquifyPt.set(null)
        _uiState.update { it.copy(liquifyCanUndo = false, liquifyCanRedo = false) }
        paintExecutor.execute {
            runCatching {
                engine.cancelLiquifySession()
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }


    fun applyAutoEnhance(mode: String, label: String) {
        dismissCompareOriginal()
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyAutoEnhance(mode)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("$label uygulandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Oto İyileştirme hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyCinemaLook(preset: String, intensity: Float, vignette: Float, grain: Float) {
        enqueueProxyJob(ProxyJob.CinemaLook(preset, intensity, vignette, grain))
    }

    fun applyCinemaLook(preset: String, intensity: Float, vignette: Float, grain: Float) {
        invalidateProxyQueue()
        dismissCompareOriginal()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyCinemaLook(preset, intensity, vignette, grain)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Sinema stili uygulandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Sinema stili hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyMotionBlur(angle: Float, distance: Float) {
        enqueueProxyJob(ProxyJob.MotionBlur(angle, distance))
    }

    fun applyMotionBlur(angle: Float, distance: Float) {
        invalidateProxyQueue()
        dismissCompareOriginal()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyMotionBlur(angle, distance)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Hareket bulanıklığı uygulandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Hareket bulanıklığı hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyRadialBlur(amount: Float, method: String) {
        enqueueProxyJob(ProxyJob.RadialBlur(amount, method))
    }

    fun applyRadialBlur(amount: Float, method: String) {
        invalidateProxyQueue()
        dismissCompareOriginal()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyRadialBlur(amount, method)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Radyal bulanıklık uygulandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Radyal bulanıklık hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }


    fun smartRemoveBackground() {
        dismissCompareOriginal()
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.smartRemoveBackground()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = null, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Arka plan tek dokunuşla silindi", 2200L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus(err.message ?: "Arka plan silinemedi", 3000L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun smartPortraitBlur(radius: Float = 18f) {
        dismissCompareOriginal()
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.smartPortraitBlur(radius)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = null, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Portre arka plan bulanıklığı uygulandı", 2200L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus(err.message ?: "Portre bulanıklığı uygulanamadı", 3000L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyHslMixer(h: List<Float>, s: List<Float>, l: List<Float>) {
        enqueueProxyJob(ProxyJob.HslMixer(h, s, l))
    }

    fun applyHslMixer(h: List<Float>, s: List<Float>, l: List<Float>) {
        invalidateProxyQueue()
        dismissCompareOriginal()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyHslMixer(h, s, l)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("HSL Renk Mikseri uygulandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("HSL hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun applyPaintBucket(docX: Float, docY: Float, tolerance: Int, contiguous: Boolean) {
        dismissCompareOriginal()
        val hex = _uiState.value.colorHex
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyPaintBucket(docX.toInt(), docY.toInt(), hex, tolerance.coerceIn(0, 255).toUInt(), contiguous)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Boya kovası uygulandı", 1400L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Boya kovası hatası: ${translateEngineErrorTr(err)}", 2400L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun resetProxyPreview() {
        dismissCompareOriginal()
        val gen = invalidateProxyQueue()
        paintExecutor.execute {
            if (gen != proxyGeneration.get()) return@execute
            runCatching {
                engine.resetProxyPreview()
                if (gen == proxyGeneration.get()) NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun endProxyPreview() {
        invalidateProxyQueue()
        histogramRefreshPending.set(false)
        _liveTextPreviewBitmap.value = null
        _uiState.update { it.copy(liveTextBoundsDoc = null) }
        paintExecutor.execute {
            runCatching {
                engine.endProxyPreview()
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    // ==================== v2.3.0 PARÇA 2: LIVE HISTOGRAM, TAT SAMPLER & AUTO LEVELS ====================
    private val histogramRefreshPending = java.util.concurrent.atomic.AtomicBoolean(false)
    @Volatile private var lastHistogramMs: Long = 0L

    fun refreshHistogram(force: Boolean = false) {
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

    fun clearHistogram() {
        histogramRefreshPending.set(false)
        _uiState.update { it.copy(histogram = null) }
    }

    fun sampleColorAtNorm(nx: Float, ny: Float, onResult: (SampledColorInfo) -> Unit) {
        paintExecutor.execute {
            val info = runCatching { engine.sampleColorAtNorm(nx, ny) }.getOrNull()
            if (info != null) {
                viewModelScope.launch(Dispatchers.Main) { onResult(info) }
            }
        }
    }

    fun computeAutoLevels(onResult: (AutoLevelsResult) -> Unit) {
        paintExecutor.execute {
            val res = runCatching { engine.computeAutoLevels() }.getOrNull()
            if (res != null) {
                viewModelScope.launch(Dispatchers.Main) { onResult(res) }
            }
        }
    }

    // --- Independent Active Layer Move / Scale / Rotate ---
    private var latestProxyJob: kotlinx.coroutines.Job? = null
    private val filterThumbCache = object : LinkedHashMap<String, ImageBitmap>(48, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, ImageBitmap>?): Boolean = size > 48
    }

    private val pendingLambdaProxy = AtomicReference<Pair<Long, () -> Unit>?>(null)
    private val lambdaProxyDrainScheduled = AtomicBoolean(false)

    private fun drainPendingLambdaProxy() {
        try {
            while (true) {
                val item = pendingLambdaProxy.getAndSet(null) ?: break
                if (item.first != proxyGeneration.get()) continue
                item.second.invoke()
            }
        } finally {
            lambdaProxyDrainScheduled.set(false)
            if (pendingLambdaProxy.get() != null && lambdaProxyDrainScheduled.compareAndSet(false, true)) {
                paintExecutor.execute { drainPendingLambdaProxy() }
            }
        }
    }

    /**
     * v2.9.14 Single-Flight Leading-Edge Conflating Mailbox:
     * Executes immediately (0 ms delay) when paintExecutor is idle, and coalesces
     * intermediate drag events into a single pending slot while busy — eliminating
     * trailing-debounce starvation during continuous finger drags.
     */
    private fun launchLatestProxy(@Suppress("UNUSED_PARAMETER") conflateMs: Long = 0L, block: () -> Unit) {
        lastLambdaProxyBlock = block
        lastReplayProxyJob = null
        val gen = proxyGeneration.get()
        pendingLambdaProxy.set(gen to block)
        if (lambdaProxyDrainScheduled.compareAndSet(false, true)) {
            paintExecutor.execute { drainPendingLambdaProxy() }
        }
    }

    fun replayLastProxyPreview() {
        val job = lastReplayProxyJob
        val lambda = lastLambdaProxyBlock
        lastEnqueuedProxyJob = null
        if (job != null) {
            enqueueProxyJob(job)
        } else if (lambda != null) {
            launchLatestProxy(block = lambda)
        }
    }

    suspend fun loadFilterProThumbnail(cmdId: String, paramsJson: String = "{}"): ImageBitmap? {
        val doc = _uiState.value.docInfo ?: return null
        val key = "${doc.name}_${doc.width}x${doc.height}_${doc.layerCount}_${cmdId}_${paramsJson}"
        synchronized(filterThumbCache) {
            filterThumbCache[key]?.let { return it }
        }
        return withContext(Dispatchers.IO) {
            runCatching {
                val thumb = runOnEngineBlocking { engine.renderFilterProThumbnail(cmdId, paramsJson, 88u) }
                val w = thumb.width.toInt().coerceAtLeast(1)
                val h = thumb.height.toInt().coerceAtLeast(1)
                val pixels = IntArray(w * h)
                val bytes = thumb.rgba
                for (i in 0 until w * h) {
                    val o = i * 4
                    val r = bytes[o].toInt() and 0xFF
                    val g = bytes[o + 1].toInt() and 0xFF
                    val b = bytes[o + 2].toInt() and 0xFF
                    val a = bytes[o + 3].toInt() and 0xFF
                    pixels[i] = (a shl 24) or (r shl 16) or (g shl 8) or b
                }
                val bmp = Bitmap.createBitmap(pixels, w, h, Bitmap.Config.ARGB_8888).asImageBitmap()
                synchronized(filterThumbCache) {
                    filterThumbCache[key] = bmp
                }
                bmp
            }.getOrNull()
        }
    }

    private var actionHudJob: kotlinx.coroutines.Job? = null

    fun showActionHud(msg: String, durationMs: Long = 1350L) {
        actionHudJob?.cancel()
        _uiState.update { it.copy(actionHudMessage = msg) }
        actionHudJob = viewModelScope.launch {
            kotlinx.coroutines.delay(durationMs)
            _uiState.update { it.copy(actionHudMessage = null) }
        }
    }

    private fun <T> runOnEngineBlocking(block: () -> T): T {
        val future = java.util.concurrent.CompletableFuture<T>()
        paintExecutor.execute {
            try {
                future.complete(block())
            } catch (t: Throwable) {
                future.completeExceptionally(t)
            }
        }
        return try {
            future.get()
        } catch (e: java.util.concurrent.ExecutionException) {
            throw (e.cause ?: e)
        }
    }

    fun initQualityProfile(context: Context) {
        val loaded = QualitySettingsStore.load(context)
        val histLimit = QualitySettingsStore.loadHistoryLimit(context)
        _uiState.update { it.copy(qualityProfile = loaded, historyLimit = histLimit) }
        paintExecutor.execute {
            runCatching {
                engine.setProxyQuality(loaded.proxyMaxDim.toUInt())
                engine.setHistoryLimit(histLimit.toUInt())
            }
        }
    }

    fun setQualityProfile(context: Context, profile: QualityProfile) {
        QualitySettingsStore.save(context, profile)
        _uiState.update { it.copy(qualityProfile = profile) }
        paintExecutor.execute {
            runCatching { engine.setProxyQuality(profile.proxyMaxDim.toUInt()) }
        }
        showStatus("Önizleme kalitesi: ${profile.labelTr.substringBefore(" (")} (${profile.proxyMaxDim}px)", 2200L)
    }

    fun setHistoryLimit(context: Context, steps: Int) {
        val clamped = steps.coerceIn(20, 250)
        QualitySettingsStore.saveHistoryLimit(context, clamped)
        _uiState.update { it.copy(historyLimit = clamped) }
        paintExecutor.execute {
            runCatching { engine.setHistoryLimit(clamped.toUInt()) }
        }
        showStatus("Geri alma limiti: $clamped adım", 2000L)
    }

    fun setCompareOriginalHold(active: Boolean) {
        if (_uiState.value.compareOriginal == active) return
        toggleCompareOriginal()
    }

    fun openPcraftFile(file: File) {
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

    private data class Tuple4<A, B, C, D>(val first: A, val second: B, val third: C, val fourth: D)

    fun saveProjectDraft(context: Context, title: String? = null, onDone: (Boolean) -> Unit = {}) {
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

    fun autoSaveDraft(context: Context) {
        if (_uiState.value.docInfo == null) return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching {
                val pcraftBytes = runOnEngineBlocking { engine.exportDocumentBytes("pcraft") }
                ProjectDraftStore.writeAutosave(context, pcraftBytes, null)
            }
        }
    }

    fun removeBackgroundPro(
        refine: Boolean,
        sampleAllLayers: Boolean,
        onSuccess: () -> Unit = {}
    ) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching { engine.removeBackgroundPro(refine, sampleAllLayers) }
                    .onSuccess { info ->
                        val layers = runCatching { engine.getLayers() }.getOrNull()
                        val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                        NativeSurfaceBridge.nativeRenderFrame()
                        _uiState.update { it.copy(docInfo = info, layers = layers ?: it.layers, allLayerBounds = bounds, isBusy = false) }
                        refreshLayerThumbnails(force = false)
                        showActionHud("Arka plan kaldırıldı (Maske)")
                        viewModelScope.launch(Dispatchers.Main) { onSuccess() }
                    }
                    .onFailure { err ->
                        _uiState.update { it.copy(isBusy = false) }
                        showStatus("Arka plan kaldırılamadı: ${translateEngineErrorTr(err)}", 3600L)
                    }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun applyPerspectiveCropPro(
        corners: List<Pair<Float, Float>>,
        width: Int?,
        height: Int?,
        interpolation: String,
        flattenUnsupported: Boolean,
        onSuccess: () -> Unit = {}
    ) {
        if (corners.size != 4) return
        val jsonCorners = corners.joinToString(prefix = "[", postfix = "]") { (x, y) ->
            String.format(java.util.Locale.US, "[%.2f,%.2f]", x, y)
        }
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    engine.applyPerspectiveCropPro(
                        jsonCorners,
                        width?.toUInt(),
                        height?.toUInt(),
                        interpolation,
                        flattenUnsupported
                    )
                }.onSuccess { info ->
                    val layers = runCatching { engine.getLayers() }.getOrNull()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update {
                        it.copy(
                            docInfo = info,
                            layers = layers ?: it.layers,
                            allLayerBounds = bounds,
                            isBusy = false,
                            fitCameraSignal = it.fitCameraSignal + 1
                        )
                    }
                    refreshLayerThumbnails(force = false)
                    showActionHud("Perspektif kırpıldı (${info.width}×${info.height})")
                    viewModelScope.launch(Dispatchers.Main) { onSuccess() }
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    val msg = err.message ?: ""
                    if (msg.contains("unsupported layers", ignoreCase = true)) {
                        showStatus("Metin/Akıllı Nesne katmanı var — 'Metin/SO Birleştir' seçeneğini açıp tekrar dene", 4200L)
                    } else {
                        showStatus("Perspektif kırpma hatası: ${translateEngineErrorTr(err)}", 3400L)
                    }
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    private fun buildVanishingPointJson(
        corners: List<Pair<Float, Float>>,
        tearOffEnabled: Boolean,
        tearOffEdge: String,
        tearOffAngle: Float,
        tearOffDepth: Float,
        mode: String,
        pasteLayerId: ULong?,
        pastePlane: Int,
        pasteU: Float,
        pasteV: Float,
        pasteWidth: Float,
        cloneSource: Pair<Float, Float>?,
        cloneStrokes: List<List<Pair<Float, Float>>>,
        cloneSize: Float,
        cloneHardness: Float,
        cloneOpacity: Float,
        newLayer: Boolean
    ): String {
        val planesArr = org.json.JSONArray()
        val cornersArr = org.json.JSONArray()
        corners.forEach { (x, y) ->
            cornersArr.put(org.json.JSONArray().put(x.toDouble()).put(y.toDouble()))
        }
        planesArr.put(org.json.JSONObject().put("corners", cornersArr))
        if (tearOffEnabled) {
            planesArr.put(
                org.json.JSONObject()
                    .put("from", 0)
                    .put("edge", tearOffEdge)
                    .put("angle", tearOffAngle.toDouble())
                    .put("depth", tearOffDepth.toDouble())
            )
        }
        val body = org.json.JSONObject()
            .put("planes", planesArr)
            .put("newLayer", newLayer)
        if (mode == "paste" && pasteLayerId != null) {
            val pasteItem = org.json.JSONObject()
                .put("plane", pastePlane)
                .put("layer", pasteLayerId.toLong())
                .put("at", org.json.JSONArray().put(pasteU.toDouble()).put(pasteV.toDouble()))
                .put("width", pasteWidth.toDouble())
            body.put("paste", org.json.JSONArray().put(pasteItem))
        } else if (mode == "clone" && cloneSource != null && cloneStrokes.isNotEmpty()) {
            val clonesArr = org.json.JSONArray()
            cloneStrokes.filter { it.isNotEmpty() }.forEach { stroke ->
                val ptsArr = org.json.JSONArray()
                stroke.forEach { (x, y) ->
                    ptsArr.put(org.json.JSONArray().put(x.toDouble()).put(y.toDouble()))
                }
                clonesArr.put(
                    org.json.JSONObject()
                        .put("source", org.json.JSONArray().put(cloneSource.first.toDouble()).put(cloneSource.second.toDouble()))
                        .put("points", ptsArr)
                        .put("size", cloneSize.toDouble())
                        .put("hardness", cloneHardness.toDouble())
                        .put("opacity", cloneOpacity.toDouble())
                )
            }
            if (clonesArr.length() > 0) body.put("clone", clonesArr)
        }
        return body.toString()
    }

    fun updateProxyVanishingPointPro(
        corners: List<Pair<Float, Float>>,
        tearOffEnabled: Boolean,
        tearOffEdge: String,
        tearOffAngle: Float,
        tearOffDepth: Float,
        mode: String,
        pasteLayerId: ULong?,
        pastePlane: Int,
        pasteU: Float,
        pasteV: Float,
        pasteWidth: Float,
        cloneSource: Pair<Float, Float>?,
        cloneStrokes: List<List<Pair<Float, Float>>>,
        cloneSize: Float,
        cloneHardness: Float,
        cloneOpacity: Float,
        newLayer: Boolean
    ) {
        if (corners.size != 4) return
        val paramsJson = buildVanishingPointJson(
            corners, tearOffEnabled, tearOffEdge, tearOffAngle, tearOffDepth,
            mode, pasteLayerId, pastePlane, pasteU, pasteV, pasteWidth,
            cloneSource, cloneStrokes, cloneSize, cloneHardness, cloneOpacity, newLayer
        )
        launchLatestProxy(24L) {
            runCatching {
                engine.updateProxyVanishingPoint(paramsJson)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    // ==================== v2.9.8 PARÇA 10: COMPUTATIONAL PHOTOGRAPHY & SYMMETRY PRO ====================
    private fun copyUrisToTempFiles(
        context: android.content.Context,
        uris: List<android.net.Uri>,
        prefix: String,
        normalizeToFirstSize: Boolean = false,
        maxDim: Int = 2048
    ): List<java.io.File> {
        val dir = java.io.File(context.cacheDir, "parca10_in").apply { mkdirs() }
        val out = mutableListOf<java.io.File>()
        var targetW = 0
        var targetH = 0
        uris.forEachIndexed { idx, uri ->
            val rawBmp = runCatching {
                context.contentResolver.openInputStream(uri)?.use { android.graphics.BitmapFactory.decodeStream(it) }
            }.getOrNull() ?: return@forEachIndexed
            val w = rawBmp.width.coerceAtLeast(1)
            val h = rawBmp.height.coerceAtLeast(1)
            val scaled: android.graphics.Bitmap = if (normalizeToFirstSize && targetW > 0 && targetH > 0) {
                if (w != targetW || h != targetH) {
                    android.graphics.Bitmap.createScaledBitmap(rawBmp, targetW, targetH, true)
                } else rawBmp
            } else {
                val maxSide = maxOf(w, h)
                if (maxSide > maxDim) {
                    val ratio = maxDim.toFloat() / maxSide.toFloat()
                    val nw = (w * ratio).toInt().coerceAtLeast(1)
                    val nh = (h * ratio).toInt().coerceAtLeast(1)
                    android.graphics.Bitmap.createScaledBitmap(rawBmp, nw, nh, true)
                } else rawBmp
            }
            if (targetW == 0) {
                targetW = scaled.width
                targetH = scaled.height
            }
            val f = java.io.File(dir, "${prefix}_${System.currentTimeMillis()}_${idx}.jpg")
            f.outputStream().use { os -> scaled.compress(android.graphics.Bitmap.CompressFormat.JPEG, 94, os) }
            if (scaled !== rawBmp) scaled.recycle()
            rawBmp.recycle()
            if (f.exists() && f.length() > 0L) out.add(f)
        }
        return out
    }

    // ==================== v2.9.10 PARÇA 1: MESH WARP, FREE DISTORT, C2A, CAST SHADOW/LIGHT WRAP, TILT/IRIS ====================
    private fun buildMeshWarpJson(
        rect: List<Float>,
        cols: Int,
        rows: Int,
        points: List<Pair<Float, Float>>,
        interpolation: String
    ): String {
        // Convert user control grid (3x3 -> 2x2, 4x4 -> 3x3, 5x5 -> 4x4 cell-based patches)
        // Matches GPU drawBitmapMesh 1:1 with zero inner-point snap-back on apply.
        val patchC = (cols - 1).coerceAtLeast(1)
        val patchR = (rows - 1).coerceAtLeast(1)
        val bw = 3 * patchC + 1
        val bh = 3 * patchR + 1
        val bezPts = MutableList(bw * bh) { 0f to 0f }
        for (r in 0 until bh) {
            val cellR = (r / 3).coerceAtMost(patchR - 1)
            val tr = (r - cellR * 3) / 3f
            for (c in 0 until bw) {
                val cellC = (c / 3).coerceAtMost(patchC - 1)
                val tc = (c - cellC * 3) / 3f
                val p00 = points[cellR * cols + cellC]
                val p10 = points[cellR * cols + cellC + 1]
                val p01 = points[(cellR + 1) * cols + cellC]
                val p11 = points[(cellR + 1) * cols + cellC + 1]
                val topX = p00.first + (p10.first - p00.first) * tc
                val topY = p00.second + (p10.second - p00.second) * tc
                val botX = p01.first + (p11.first - p01.first) * tc
                val botY = p01.second + (p11.second - p01.second) * tc
                bezPts[r * bw + c] = (topX + (botX - topX) * tr) to (topY + (botY - topY) * tr)
            }
        }
        val us = org.json.JSONArray()
        for (i in 0..patchC) us.put(i.toDouble() / patchC.toDouble())
        val vs = org.json.JSONArray()
        for (i in 0..patchR) vs.put(i.toDouble() / patchR.toDouble())
        val ptsArr = org.json.JSONArray()
        bezPts.forEach { (x, y) -> ptsArr.put(org.json.JSONArray().put(x.toDouble()).put(y.toDouble())) }
        val rectArr = org.json.JSONArray()
        rect.forEach { rectArr.put(it.toDouble()) }
        val mesh = org.json.JSONObject().put("us", us).put("vs", vs).put("points", ptsArr)
        return org.json.JSONObject()
            .put("style", "custom")
            .put("rect", rectArr)
            .put("mesh", mesh)
            .put("interpolation", interpolation)
            .toString()
    }

    fun loadActiveLayerBoundsAsync(onResult: (FloatArray?) -> Unit) {
        paintExecutor.execute {
            val arr = runCatching {
                val b = engine.getActiveLayerBounds() ?: return@runCatching null
                floatArrayOf(b.x0.toFloat(), b.y0.toFloat(), b.x1.toFloat(), b.y1.toFloat())
            }.getOrNull()
            viewModelScope.launch(Dispatchers.Main) {
                onResult(arr)
            }
        }
    }

    fun refreshActiveLayerTransparencyAsync() {
        paintExecutor.execute {
            val hasAlpha = runCatching { engine.activeLayerHasTransparency() }.getOrDefault(true)
            _uiState.update { it.copy(activeLayerHasTransparency = hasAlpha) }
        }
    }

    // =========================================================================
    // v2.9.12 — Parça 2: Bölgesel Işık, Frekans Ayrıştırma, Desen Dolgu,
    // Kare Animasyon Zaman Çizelgesi & Offline GIF Dışa Aktarma
    // =========================================================================

    fun updateProxyLocalLightMaskPro(
        mode: String, x0: Float, y0: Float, x1: Float, y1: Float,
        feather: Float, invert: Boolean,
        exposure: Float, contrast: Float, warmth: Float, saturation: Float, clarity: Float
    ) {
        launchLatestProxy(24L) {
            runCatching {
                engine.updateProxyLocalLightMaskPro(
                    mode, x0, y0, x1, y1, feather, invert,
                    exposure, contrast, warmth, saturation, clarity
                )
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun applyLocalLightMaskPro(
        mode: String, x0: Float, y0: Float, x1: Float, y1: Float,
        feather: Float, invert: Boolean,
        exposure: Float, contrast: Float, warmth: Float, saturation: Float, clarity: Float,
        onSuccess: () -> Unit = {}
    ) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyLocalLightMaskPro(
                    mode, x0, y0, x1, y1, feather, invert,
                    exposure, contrast, warmth, saturation, clarity
                )
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Bölgesel ışık maskesi katmanı eklendi", 2000L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Bölgesel ışık hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyFrequencySeparationPro(radiusPx: Float, previewMode: String) {
        launchLatestProxy(28L) {
            runCatching {
                engine.updateProxyFrequencySeparationPro(radiusPx, previewMode)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun applyFrequencySeparationPro(radiusPx: Float, onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyFrequencySeparationPro(radiusPx)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Frekans Ayrıştırma (Düşük + Yüksek Frekans) katmanları oluşturuldu", 2400L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Frekans ayrıştırma hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun listPatternsAsync(onResult: (List<Pair<String, String>>) -> Unit) {
        paintExecutor.execute {
            val list = runCatching {
                val raw = engine.listPatternsJson().trim()
                val arr = if (raw.startsWith("[")) {
                    org.json.JSONArray(raw)
                } else {
                    org.json.JSONObject(raw).optJSONArray("patterns") ?: org.json.JSONArray()
                }
                val items = mutableListOf<Pair<String, String>>()
                for (i in 0 until arr.length()) {
                    val obj = arr.optJSONObject(i) ?: continue
                    val id = obj.optString("id").ifBlank { obj.optString("name") }
                    val name = obj.optString("name").ifBlank { id }
                    if (id.isNotBlank()) items.add(id to name)
                }
                items
            }.getOrDefault(emptyList())
            viewModelScope.launch(Dispatchers.Main) { onResult(list) }
        }
    }

    fun definePatternPro(name: String, onDone: (String?) -> Unit = {}) {
        paintExecutor.execute {
            runCatching {
                val raw = engine.definePatternPro(name)
                val obj = runCatching { org.json.JSONObject(raw) }.getOrNull()
                val newId = obj?.optString("pattern")?.takeIf { it.isNotBlank() }
                    ?: obj?.optString("id")?.takeIf { it.isNotBlank() }
                    ?: name
                showStatus("'$name' deseni kütüphaneye kaydedildi", 2000L)
                viewModelScope.launch(Dispatchers.Main) { onDone(newId) }
            }.onFailure { err ->
                showStatus("Desen tanımlama hatası: ${translateEngineErrorTr(err)}", 2800L)
                viewModelScope.launch(Dispatchers.Main) { onDone(null) }
            }
        }
    }

    fun deletePatternPro(patternId: String, onDone: () -> Unit = {}) {
        paintExecutor.execute {
            runCatching {
                engine.deletePatternPro(patternId)
                showStatus("Desen silindi", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Desen silinemedi: ${translateEngineErrorTr(err)}", 2600L)
            }
        }
    }

    fun updateProxyPatternFillPro(
        patternId: String, scalePct: Float, angleDeg: Float,
        phaseX: Float, phaseY: Float, opacity: Float
    ) {
        launchLatestProxy(24L) {
            runCatching {
                engine.updateProxyPatternFillPro(patternId, scalePct, angleDeg, phaseX, phaseY, opacity)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun applyPatternFillPro(
        patternId: String, scalePct: Float, angleDeg: Float,
        phaseX: Float, phaseY: Float, opacity: Float,
        onSuccess: () -> Unit = {}
    ) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyPatternFillPro(patternId, scalePct, angleDeg, phaseX, phaseY, opacity)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Desen dolgu katmanı eklendi", 2000L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Desen dolgu hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun timelineInfoAsync(onResult: (Boolean, Float, Int, Int) -> Unit) {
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

    private data class Quadruple(val a: Boolean, val b: Float, val c: Int, val d: Int)

    fun timelineCreateOrUpdatePro(duration: Int, fps: Float, exists: Boolean, onDone: () -> Unit = {}) {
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

    fun timelineSetFramePro(frame: Int, syncLayerVisibility: Boolean) {
        paintExecutor.execute {
            runCatching {
                val info = engine.timelineSetFramePro(frame.coerceAtLeast(0).toUInt(), syncLayerVisibility)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun timelineAddFrameLayerPro(duplicateCurrent: Boolean, onDone: (Int) -> Unit = {}) {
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

    fun timelineRestoreLayerVisibilitiesPro(visibleIds: List<ULong>, showAll: Boolean = false) {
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

    fun timelineDeletePro(onDone: () -> Unit = {}) {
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

    fun exportAnimatedGifToUri(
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

    // =========================================================================
    // v2.9.16 — 3. Parça: Artboard & Dilimleme, OpenType, Düğüm Düzenleyici,
    // Ofset Yol, Dairesel Çoğaltma & SVG Dışa Aktarma
    // =========================================================================

    fun artboardNewPro(name: String, width: Int, height: Int, bgMode: String) {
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

    fun artboardAddBesidePro(side: String, duplicate: Boolean) {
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

    fun artboardFromLayersPro(name: String) {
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

    fun exportArtboardsPdfToUri(context: Context, uri: Uri, includeBg: Boolean, includeName: Boolean) {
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

    fun sliceActionPro(action: String, rows: Int = 2, cols: Int = 2, onCount: (Int) -> Unit = {}) {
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

    fun refreshSliceCountAsync(onCount: (Int) -> Unit) {
        paintExecutor.execute {
            val cnt = runCatching {
                val raw = engine.sliceListJson().trim()
                if (raw.startsWith("[")) org.json.JSONArray(raw).length() else (org.json.JSONObject(raw).optJSONArray("slices")?.length() ?: 0)
            }.getOrDefault(0)
            viewModelScope.launch(Dispatchers.Main) { onCount(cnt) }
        }
    }

    fun typeOpenTypeTogglePro(feature: String, enabled: Boolean) {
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

    fun typeOrientationPro(vertical: Boolean) {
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

    fun typePathOrConvertPro(action: String, labelTr: String) {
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

    fun loadActiveVectorPathAsync(onResult: (String, List<com.kastamonushop.app.VectorKnotUi>) -> Unit) {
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

    fun vectorMoveAnchorPro(subpath: Int, knot: Int, dx: Float, dy: Float, onDone: () -> Unit = {}) {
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

    fun vectorMoveHandlePro(subpath: Int, knot: Int, handle: String, toX: Float, toY: Float, independent: Boolean = false, onDone: () -> Unit = {}) {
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

    fun vectorConvertPointPro(subpath: Int, knot: Int, onDone: () -> Unit = {}) {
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

    fun vectorAddAnchorPro(subpath: Int, knot: Int, onDone: () -> Unit = {}) {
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

    fun vectorDeleteAnchorPro(subpath: Int, knot: Int, onDone: () -> Unit = {}) {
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

    fun vectorPathSelectionPro(op: String) {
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

    fun applyOffsetPathPro(offsetPx: Float, onSuccess: () -> Unit = {}) {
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

    fun updateProxyRadialArrayPro(count: Int, radiusPx: Float, startAngleDeg: Float, rotateCopies: Boolean) {
        launchLatestProxy(0L) {
            runCatching {
                engine.updateProxyRadialArrayPro(count.coerceIn(2, 24).toUInt(), radiusPx, startAngleDeg, rotateCopies)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun applyRadialArrayPro(count: Int, radiusPx: Float, startAngleDeg: Float, rotateCopies: Boolean, onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyRadialArrayPro(count.coerceIn(2, 24).toUInt(), radiusPx, startAngleDeg, rotateCopies)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Dairesel çoğaltma ($count parça) uygulandı", 2000L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Dairesel çoğaltma hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun exportDocumentSvgToUri(context: Context, uri: Uri) {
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

    private fun translateEngineErrorTr(err: Throwable?): String {
        val raw = err?.message?.trim().orEmpty()
        if (raw.isEmpty()) return "İşlem tamamlanamadı. Çözüm: Katmanlar panelinden geçerli bir katman seçip tekrar deneyin."
        val lo = raw.lowercase()
        return when {
            "background" in lo && ("lock" in lo || "normal layer" in lo || "bottom" in lo || "transform" in lo) ->
                "Arka plan katmanı kilitli. Çözüm: Katmanlar panelinde kilidi açın veya yeni bir normal katman ekleyin."
            "locked" in lo || "lock" in lo ->
                "Aktif katman kilitli. Çözüm: Katmanlar panelinden ilgili katmanın kilidini açıp tekrar deneyin."
            "not a type" in lo || "no type layer" in lo || "text layer" in lo || ("type" in lo && "selected" in lo) ->
                "Aktif katman bir metin katmanı değil. Çözüm: Katmanlar'dan bir metin seçin veya Stüdyo › Metin aracıyla önce yazı ekleyin."
            "no work path" in lo || ("path" in lo && ("none" in lo || "empty" in lo || "no " in lo || "missing" in lo)) ->
                "Aktif vektör yolu bulunamadı. Çözüm: Çiz › Kalem aracıyla yol çizin veya Stüdyo › Şekil ile bir vektör şekil ekleyin."
            "not an artboard" in lo || "no artboard" in lo ->
                "Seçili bir Artboard (Tasarım Yüzeyi) yok. Çözüm: Önce '+ Yeni Artboard' düğmesine basarak bir tasarım yüzeyi oluşturun."
            "not a frame" in lo || "no frame" in lo ->
                "Aktif katman bir çerçeve değil. Çözüm: Önce 'Çerçeve Ekle' veya 'Fotoğraf Yerleştir' ile bir çerçeve oluşturun."
            "no active selection" in lo || ("selection" in lo && ("empty" in lo || "none" in lo || "required" in lo || "no " in lo)) ->
                "Aktif seçim alanı yok. Çözüm: Önce Seç sekmesinden (Kement, Sihirli Değnek veya Konu Seç) bir alan seçin."
            "same pixel dimensions" in lo || "dimension" in lo || "size mismatch" in lo ->
                "Seçilen fotoğrafların boyutları farklı. Çözüm: Aynı çözünürlükte çekilmiş fotoğrafları seçin."
            "at least 2" in lo || "two images" in lo || "need more" in lo ->
                "Bu işlem için en az 2 fotoğraf gerekir. Çözüm: Galeriden en az 2 görsel seçerek tekrar deneyin."
            "indexed" in lo || "bitmap" in lo || "color mode" in lo || "cmyk" in lo ->
                "Bu araç mevcut renk modunda çalışmıyor. Çözüm: Belgeyi standart RGB 8-bit renk moduna çevirin."
            "not a pattern fill" in lo ->
                "Aktif katman Desen Dolgu katmanı değil. Çözüm: Önce 'Katman Ekle' ile yeni bir Desen Dolgu katmanı oluşturun."
            "raster" in lo || "pixel layer" in lo || "not a raster" in lo ->
                "Bu araç yalnızca piksel katmanında çalışır. Çözüm: Katmanlar menüsünden katmanı rasterleştirin veya piksel katmanı seçin."
            "smart object" in lo ->
                "Bu işlem Akıllı Nesne katmanında doğrudan çalışmaz. Çözüm: Katmanı rasterleştirin veya normal bir piksel katmanı seçin."
            "empty" in lo && ("layer" in lo || "area" in lo) ->
                "Aktif katman veya seçili alan boş. Çözüm: İçeriği olan bir katman seçin ya da önce tuvale bir şey çizin."
            "no active document" in lo || "no document" in lo ->
                "Açık bir proje bulunamadı. Çözüm: Ana ekrandan yeni bir tuval açın veya galeriden fotoğraf yükleyin."
            "no active layer" in lo || "no layer" in lo ->
                "Aktif katman seçili değil. Çözüm: Üstteki Katmanlar düğmesinden düzenlemek istediğiniz katmana dokunun."
            "transparent" in lo || "alpha" in lo || "opaque" in lo ->
                "Aktif katmanda şeffaf alan yok. Çözüm: Önce Seç › Arka Planı Kaldır ile katmanın arka planını temizleyin."
            "no such slice" in lo || ("slice" in lo && ("none" in lo || "no " in lo)) ->
                "Bölünecek dilim bulunamadı. Çözüm: Önce 'Katmandan Dilim' ile bir dilim oluşturup tekrar deneyin."
            "memory" in lo || "budget" in lo || "too large" in lo ->
                "Görsel bu işlem için cihaz belleğini zorluyor. Çözüm: Ana sayfa › Ayarlar'dan Kalite Profilini 'Orta' veya 'Düşük' yapın."
            "font" in lo ->
                "Yazı tipi yüklenemedi. Çözüm: Geçerli bir .ttf veya .otf yazı tipi dosyası seçin."
            "mask" in lo && ("none" in lo || "no " in lo) ->
                "Aktif katmanda maske yok. Çözüm: Önce Katman Maskesi panelinden bir maske ekleyin."
            "svg" in lo ->
                "SVG için vektör katmanı bulunamadı. Çözüm: Önce Stüdyo › Şekil veya Çiz › Kalem ile en az bir vektör şekil/yol oluşturun."
            "gif" in lo ->
                "GIF oluşturulamadı. Çözüm: Zaman çizelgesinde en az 1 görünür kare olduğundan emin olup tekrar deneyin."
            else -> "$raw — Çözüm: Doğru katman türünün (piksel, metin veya vektör) seçili olduğundan emin olun."
        }
    }

    fun updateProxyMeshWarpPro(
        rect: List<Float>,
        cols: Int,
        rows: Int,
        points: List<Pair<Float, Float>>,
        interpolation: String
    ) {
        if (rect.size != 4 || points.size != cols * rows) return
        val jsonStr = buildMeshWarpJson(rect, cols, rows, points, interpolation)
        launchLatestProxy(24L) {
            runCatching {
                engine.updateProxyMeshWarpPro(jsonStr)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun applyMeshWarpPro(
        rect: List<Float>,
        cols: Int,
        rows: Int,
        points: List<Pair<Float, Float>>,
        interpolation: String,
        onSuccess: () -> Unit = {}
    ) {
        if (rect.size != 4 || points.size != cols * rows) return
        val jsonStr = buildMeshWarpJson(rect, cols, rows, points, interpolation)
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyMeshWarpPro(jsonStr)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
                showActionHud("Kafes bükme uygulandı")
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { e ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kafes bükme uygulanamadı: ${translateEngineErrorTr(e)}", 3000L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    private fun buildFreeDistortJson(rect: List<Float>, quad: List<Pair<Float, Float>>, interpolation: String): String {
        val rectArr = org.json.JSONArray().apply { rect.forEach { put(it.toDouble()) } }
        val quadArr = org.json.JSONArray().apply {
            quad.forEach { (x, y) -> put(org.json.JSONArray().put(x.toDouble()).put(y.toDouble())) }
        }
        return org.json.JSONObject()
            .put("rect", rectArr)
            .put("quad", quadArr)
            .put("interpolation", interpolation)
            .toString()
    }

    fun updateProxyFreeDistortPro(rect: List<Float>, quad: List<Pair<Float, Float>>, interpolation: String) {
        if (rect.size != 4 || quad.size != 4) return
        val jsonStr = buildFreeDistortJson(rect, quad, interpolation)
        launchLatestProxy(24L) {
            runCatching {
                engine.updateProxyFreeDistortPro(jsonStr)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun applyFreeDistortPro(
        rect: List<Float>,
        quad: List<Pair<Float, Float>>,
        interpolation: String,
        onSuccess: () -> Unit = {}
    ) {
        if (rect.size != 4 || quad.size != 4) return
        val jsonStr = buildFreeDistortJson(rect, quad, interpolation)
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyFreeDistortPro(jsonStr)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
                showActionHud("Serbest çarpıtma uygulandı")
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { e ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Serbest çarpıtma uygulanamadı (kilitli arka planı önce katmana çevirin): ${translateEngineErrorTr(e)}", 3200L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyColorToAlphaPro(colorHex: String, transThresh: Float, opacThresh: Float) {
        launchLatestProxy(24L) {
            runCatching {
                engine.updateProxyColorToAlphaPro(colorHex, transThresh, opacThresh)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun applyColorToAlphaPro(colorHex: String, transThresh: Float, opacThresh: Float, onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyColorToAlphaPro(colorHex, transThresh, opacThresh)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
                showActionHud("Renk şeffaflığa çevrildi")
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { e ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Renkten şeffaflığa uygulanamadı: ${translateEngineErrorTr(e)}", 3000L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyCastShadowPro(angleDeg: Float, lengthPct: Float, blurPx: Float, opacity: Float, offsetYPx: Float) {
        launchLatestProxy(26L) {
            runCatching {
                engine.updateProxyCastShadowPro(angleDeg, lengthPct, blurPx, opacity, offsetYPx)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun applyCastShadowPro(
        angleDeg: Float,
        lengthPct: Float,
        blurPx: Float,
        opacity: Float,
        offsetYPx: Float,
        onSuccess: () -> Unit = {}
    ) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyCastShadowPro(angleDeg, lengthPct, blurPx, opacity, offsetYPx)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
                showActionHud("Zemin gölgesi katmanı eklendi")
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { e ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Zemin gölgesi eklenemedi (önce arka planı kaldırılmış bir katman seçin): ${translateEngineErrorTr(e)}", 3200L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyLightWrapPro(radiusPx: Float, strength: Float) {
        launchLatestProxy(26L) {
            runCatching {
                engine.updateProxyLightWrapPro(radiusPx, strength)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun applyLightWrapPro(radiusPx: Float, strength: Float, onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyLightWrapPro(radiusPx, strength)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
                showActionHud("Işık sarma uygulandı")
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { e ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Işık sarma uygulanamadı: ${translateEngineErrorTr(e)}", 3000L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyTiltIrisPro(
        mode: String,
        cx: Float,
        cy: Float,
        radiusX: Float,
        radiusY: Float,
        angleDeg: Float,
        blurPx: Float,
        feather: Float
    ) {
        launchLatestProxy(28L) {
            runCatching {
                engine.updateProxyTiltIrisPro(mode, cx, cy, radiusX, radiusY, angleDeg, blurPx, feather)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun applyTiltIrisPro(
        mode: String,
        cx: Float,
        cy: Float,
        radiusX: Float,
        radiusY: Float,
        angleDeg: Float,
        blurPx: Float,
        feather: Float,
        onSuccess: () -> Unit = {}
    ) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyTiltIrisPro(mode, cx, cy, radiusX, radiusY, angleDeg, blurPx, feather)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
                showActionHud("Optik alan derinliği uygulandı")
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { e ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Alan derinliği uygulanamadı: ${translateEngineErrorTr(e)}", 3000L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun runPhotomergePro(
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

    fun runMergeToHdrPro(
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

    fun runCropAndStraightenPro(onSuccess: () -> Unit = {}) {
        _uiState.update { it.copy(isBusy = true, statusMessage = "Fotoğraflar taranıp düzeltiliyor...") }
        paintExecutor.execute {
            try {
            runCatching {
                val count = engine.cropAndStraightenPro()
                val info = engine.getDocumentInfo()
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(isBusy = false, docInfo = info, layers = layers) }
                showStatus("$count fotoğraf kırpılıp düzeltildi", 2600L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { e ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Ayrılacak fotoğraf bulunamadı. Beyaz veya tekdüze arka planlı taranmış bir görsel kullanın.", 3800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun applySymmetryPro(
        mode: String,
        centerX: Float,
        centerY: Float,
        rotationDeg: Float,
        segments: Int
    ) {
        paintExecutor.execute {
            runCatching {
                val active = engine.setSymmetryPro(mode, centerX, centerY, rotationDeg, segments.toUInt())
                _uiState.update { it.copy(symmetryMode = active) }
                NativeSurfaceBridge.nativeRenderFrame()
            }.onFailure { e ->
                showStatus("Simetri hatası: ${translateEngineErrorTr(e)}", 2200L)
            }
        }
    }

    fun applySymmetryFromPath(pathName: String, onDone: (Boolean) -> Unit = {}) {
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

    fun applyVanishingPointPro(
        corners: List<Pair<Float, Float>>,
        tearOffEnabled: Boolean,
        tearOffEdge: String,
        tearOffAngle: Float,
        tearOffDepth: Float,
        mode: String,
        pasteLayerId: ULong?,
        pastePlane: Int,
        pasteU: Float,
        pasteV: Float,
        pasteWidth: Float,
        cloneSource: Pair<Float, Float>?,
        cloneStrokes: List<List<Pair<Float, Float>>>,
        cloneSize: Float,
        cloneHardness: Float,
        cloneOpacity: Float,
        newLayer: Boolean,
        onSuccess: () -> Unit = {}
    ) {
        if (corners.size != 4) return
        val planesArr = org.json.JSONArray()
        val cornersArr = org.json.JSONArray()
        corners.forEach { (x, y) ->
            cornersArr.put(org.json.JSONArray().put(x.toDouble()).put(y.toDouble()))
        }
        planesArr.put(org.json.JSONObject().put("corners", cornersArr))
        if (tearOffEnabled) {
            planesArr.put(
                org.json.JSONObject()
                    .put("from", 0)
                    .put("edge", tearOffEdge)
                    .put("angle", tearOffAngle.toDouble())
                    .put("depth", tearOffDepth.toDouble())
            )
        }
        val body = org.json.JSONObject()
            .put("planes", planesArr)
            .put("newLayer", newLayer)
        if (mode == "paste" && pasteLayerId != null) {
            val pasteItem = org.json.JSONObject()
                .put("plane", pastePlane)
                .put("layer", pasteLayerId.toLong())
                .put("at", org.json.JSONArray().put(pasteU.toDouble()).put(pasteV.toDouble()))
                .put("width", pasteWidth.toDouble())
            body.put("paste", org.json.JSONArray().put(pasteItem))
        } else if (mode == "clone" && cloneSource != null && cloneStrokes.isNotEmpty()) {
            val clonesArr = org.json.JSONArray()
            cloneStrokes.filter { it.isNotEmpty() }.forEach { stroke ->
                val ptsArr = org.json.JSONArray()
                stroke.forEach { (x, y) ->
                    ptsArr.put(org.json.JSONArray().put(x.toDouble()).put(y.toDouble()))
                }
                clonesArr.put(
                    org.json.JSONObject()
                        .put("source", org.json.JSONArray().put(cloneSource.first.toDouble()).put(cloneSource.second.toDouble()))
                        .put("points", ptsArr)
                        .put("size", cloneSize.toDouble())
                        .put("hardness", cloneHardness.toDouble())
                        .put("opacity", cloneOpacity.toDouble())
                )
            }
            if (clonesArr.length() > 0) body.put("clone", clonesArr)
        }
        val paramsJson = body.toString()

        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.applyVanishingPointPro(paramsJson)
                    val layers = runCatching { engine.getLayers() }.getOrNull()
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers ?: it.layers, isBusy = false) }
                    showActionHud(if (mode == "paste") "3D Perspektife yapıştırıldı" else "3D Klonlama uygulandı")
                    viewModelScope.launch(Dispatchers.Main) { onSuccess() }
                }.onFailure { err ->
                    showStatus("3D Perspektif hatası: ${translateEngineErrorTr(err)}", 3400L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun extractDominantPalette(count: Int = 6, onResult: (List<String>) -> Unit) {
        viewModelScope.launch(Dispatchers.IO) {
            val cols = runCatching { runOnEngineBlocking { engine.extractDominantPalette(count.toUInt()) } }.getOrDefault(emptyList())
            withContext(Dispatchers.Main) { onResult(cols) }
        }
    }

    fun applyBezierPathPro(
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

    fun runMacroRecipe(recipe: MacroRecipe) {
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

    fun refreshAllLayerBounds() {
        paintExecutor.execute {
            val bounds = runCatching { engine.getAllLayerBounds() }.getOrDefault(emptyList())
            _uiState.update { it.copy(allLayerBounds = bounds) }
        }
    }

    fun hitTestAndSelectLayer(docX: Float, docY: Float, onResult: (LayerBoundsEntry?) -> Unit) {
        paintExecutor.execute {
            val hitId = runCatching { engine.hitTestLayerAt(docX, docY) }.getOrNull()
            if (hitId != null) {
                runCatching { engine.selectLayer(hitId) }
                val layers = runCatching { engine.getLayers() }.getOrNull()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrDefault(emptyList())
                _uiState.update {
                    it.copy(
                        layers = layers ?: it.layers,
                        allLayerBounds = bounds
                    )
                }
                val entry = bounds.firstOrNull { it.layerId == hitId }
                viewModelScope.launch(Dispatchers.Main) { onResult(entry) }
            } else {
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrDefault(emptyList())
                _uiState.update { it.copy(allLayerBounds = bounds) }
                viewModelScope.launch(Dispatchers.Main) { onResult(null) }
            }
        }
    }

    fun loadActiveLayerPreview(hideOriginal: Boolean = true) {
        paintExecutor.execute {
            runCatching {
                val bounds = engine.getActiveLayerBounds()
                val active = engine.getLayers().firstOrNull { it.isActive }
                var bmpImg: ImageBitmap? = null
                if (active != null) {
                    val thumb = runCatching { engine.getLayerBoundsPreview(active.id, 768u) }.getOrNull()
                    if (thumb != null) {
                        val w = thumb.width.toInt()
                        val h = thumb.height.toInt()
                        if (w > 0 && h > 0 && thumb.rgba.size >= w * h * 4) {
                            val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
                            bmp.copyPixelsFromBuffer(ByteBuffer.wrap(thumb.rgba))
                            bmpImg = bmp.asImageBitmap()
                        }
                    }
                    if (hideOriginal) {
                        // Hide stationary original layer while dragging its crisp floating copy (zero ghost duplicate!)
                        engine.setTransformHiddenLayer(active.id)
                        NativeSurfaceBridge.nativeRenderFrame()
                    }
                }
                if (bounds != null) {
                    _activeLayerPreview.value = bounds to bmpImg
                } else {
                    _activeLayerPreview.value = null
                }
            }
        }
    }

    fun clearActiveLayerPreview() {
        _activeLayerPreview.value = null
        paintExecutor.execute {
            runCatching {
                engine.setTransformHiddenLayer(null)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun transformActiveLayer(dx: Float, dy: Float, scalePct: Float, rotateDeg: Float, showBusyDialog: Boolean = false) {
        transformActiveLayerXY(dx, dy, scalePct, scalePct, rotateDeg, showBusyDialog)
    }

    fun transformActiveLayerXY(
        dx: Float,
        dy: Float,
        scaleXPct: Float,
        scaleYPct: Float,
        rotateDeg: Float,
        showBusyDialog: Boolean = false,
        onFinished: ((ULong?) -> Unit)? = null
    ) {
        if (showBusyDialog) _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.transformActiveLayerXy(dx, dy, scaleXPct, scaleYPct, rotateDeg)
                    val layers = engine.getLayers()
                    val newActiveId = layers.firstOrNull { it.isActive }?.id
                    _activeLayerPreview.value = null
                    NativeSurfaceBridge.nativeRenderFrame()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    _uiState.update {
                        it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false)
                    }
                    refreshLayerThumbnails(force = true)
                    showStatus("Katman taşındı / boyutlandırıldı", 1800L)
                    viewModelScope.launch(Dispatchers.Main) { onFinished?.invoke(newActiveId) }
                }.onFailure { err ->
                    _activeLayerPreview.value = null
                    if (showBusyDialog) _uiState.update { it.copy(isBusy = false) }
                    showStatus("Katman dönüştürme hatası: ${translateEngineErrorTr(err)}", 3800L)
                    viewModelScope.launch(Dispatchers.Main) { onFinished?.invoke(null) }
                }
            } finally {
                if (showBusyDialog) _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun toggleRuler() {
        val next = !_uiState.value.rulerEnabled
        _uiState.update { it.copy(rulerEnabled = next) }
        showStatus(
            if (next) "Cetvel açık — düz çizgi çek (0°/45°/90° otomatik hizalanır)"
            else "Cetvel kapatıldı — serbest çizim",
            2200L
        )
    }

    fun cycleSymmetry() {
        val order = listOf("off", "vertical", "horizontal", "dual")
        val curIdx = order.indexOf(_uiState.value.symmetryMode).coerceAtLeast(0)
        val nextMode = order[(curIdx + 1) % order.size]
        setSymmetry(nextMode)
    }

    fun setSymmetry(mode: String) {
        _uiState.update { it.copy(symmetryMode = mode) }
        paintExecutor.execute {
            runCatching {
                engine.setSymmetry(mode)
                val label = when (mode) {
                    "vertical" -> "Ayna: Dikey simetri açık"
                    "horizontal" -> "Ayna: Yatay simetri açık"
                    "dual" -> "Ayna: Dörtlü (Mandala) simetri açık"
                    else -> "Ayna simetrisi kapatıldı"
                }
                showStatus(label, 2000L)
            }.onFailure { err ->
                showStatus("Simetri hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
        }
    }

    fun sampleColorAt(docX: Float, docY: Float) {
        pendingSamplePt.set(docX to docY)
        if (sampleDrainScheduled.compareAndSet(false, true)) {
            paintExecutor.execute { drainPendingColorSamples() }
        }
    }

    private fun drainPendingColorSamples() {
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

    fun updateBrush(
        size: Float = _uiState.value.brushSize,
        hardness: Float = _uiState.value.brushHardness,
        opacity: Float = _uiState.value.brushOpacity,
        flow: Float = _uiState.value.brushFlow,
        colorHex: String = _uiState.value.colorHex
    ) {
        _uiState.update {
            it.copy(
                brushSize = size.coerceIn(1f, 500f),
                brushHardness = hardness.coerceIn(0f, 1f),
                brushOpacity = opacity.coerceIn(0.01f, 1f),
                brushFlow = flow.coerceIn(0.01f, 1f),
                colorHex = colorHex
            )
        }
        syncBrushToEngine()
    }

    private fun syncBrushToEngine() {
        val s = _uiState.value
        paintExecutor.execute {
            runCatching {
                engine.setBrush(s.brushSize, s.brushHardness, s.brushOpacity, s.brushFlow, s.colorHex)
            }
        }
    }

    private fun isLiveDabTool(tool: ActiveTool): Boolean =
        tool == ActiveTool.SMUDGE ||
            tool == ActiveTool.DODGE ||
            tool == ActiveTool.BURN ||
            tool == ActiveTool.SPONGE_SAT ||
            tool == ActiveTool.SPONGE_DESAT ||
            tool == ActiveTool.BLUR_BRUSH ||
            tool == ActiveTool.SHARPEN_BRUSH ||
            tool == ActiveTool.COLOR_REPLACE ||
            tool == ActiveTool.BG_ERASER

    private fun dabToolKey(tool: ActiveTool): String = when (tool) {
        ActiveTool.SMUDGE -> "smudge"
        ActiveTool.DODGE -> "dodge"
        ActiveTool.BURN -> "burn"
        ActiveTool.SPONGE_SAT -> "sponge_saturate"
        ActiveTool.SPONGE_DESAT -> "sponge_desaturate"
        ActiveTool.BLUR_BRUSH -> "blur_brush"
        ActiveTool.SHARPEN_BRUSH -> "sharpen_brush"
        else -> ""
    }

    fun beginLiveStroke(sample: StrokeSample) {
        val s = _uiState.value
        val isBrushOrEraser = s.activeTool == ActiveTool.BRUSH || s.activeTool == ActiveTool.PENCIL || s.activeTool == ActiveTool.ERASER
        val isMixer = s.activeTool == ActiveTool.MIXER_BRUSH
        val isColorReplace = s.activeTool == ActiveTool.COLOR_REPLACE
        val isDab = isLiveDabTool(s.activeTool)
        val isClone = s.activeTool == ActiveTool.CLONE_STAMP && !s.pickingCloneSource
        val isPaintEraser = s.activeTool == ActiveTool.PAINT_ERASER
        if (!isBrushOrEraser && !isMixer && !isDab && !isClone && !isPaintEraser) return

        if (isBrushOrEraser) {
            val activeLayer = s.layers.firstOrNull { it.isActive }
            if (activeLayer?.locked == true) {
                triggerPaintRecoveryHint("Aktif katman kilitli — üstüne yeni çizim katmanı ekleyebilirsin")
                showStatus("Aktif katman kilitli — üstüne çizim katmanı açabilir veya kilidi kaldırabilirsin", 3200L)
                return
            }
            if (activeLayer != null && (activeLayer.isText || activeLayer.isGroup || activeLayer.isSmartObject)) {
                triggerPaintRecoveryHint("Aktif katman raster değil (${activeLayer.name}) — üstüne çizim katmanı aç")
                showStatus("Bu katman türüne doğrudan çizilemez — üstüne yeni çizim katmanı aç", 3200L)
                return
            }
        }

        synchronized(pendingLock) { pendingSamples.clear() }
        lastDispatchedSample = sample
        paintExecutor.execute {
            runCatching {
                when {
                    isPaintEraser -> {
                        engine.beginLivePaintEraser(sample, s.brushSize, s.brushHardness, s.brushOpacity)
                    }
                    isClone -> {
                        val src = s.cloneSourceDoc ?: (sample.x to sample.y)
                        engine.beginLiveClone(sample, src.first, src.second, s.brushSize, s.brushHardness, s.brushOpacity)
                    }
                    isMixer -> {
                        engine.beginLiveMixer(
                            sample, s.brushSize, s.brushHardness,
                            s.mixerWet, s.mixerLoad, s.mixerMix, s.mixerFlow,
                            s.colorHex, s.mixerSampleAll
                        )
                    }
                    isColorReplace -> {
                        engine.beginLiveColorReplacement(
                            sample, s.brushSize, s.brushHardness,
                            s.colorHex, s.colorReplaceMode, s.colorReplaceTolerance
                        )
                    }
                    s.activeTool == ActiveTool.BG_ERASER -> {
                        engine.beginLiveBackgroundEraser(
                            sample, s.brushSize, s.brushHardness, s.bgEraserTolerance, s.bgEraserLimits, s.bgEraserProtectFg
                        )
                    }
                    isDab -> {
                        engine.beginLiveDab(dabToolKey(s.activeTool), sample, s.brushSize, s.brushHardness, s.retouchStrength)
                    }
                    s.activeTool == ActiveTool.PENCIL -> {
                        engine.beginLivePencil(sample, s.colorHex)
                    }
                    else -> {
                        engine.beginLiveStroke(sample, s.colorHex, s.activeTool == ActiveTool.ERASER)
                    }
                }
                NativeSurfaceBridge.nativeRenderFrame()
            }.onFailure { err ->
                val msg = translateEngineErrorTr(err)
                if (isPaintEraser && msg.contains("Düz JPG")) {
                    showStatus(msg, 3400L)
                } else {
                    showStatus("Araç hatası: $msg")
                }
            }
        }
    }

    fun pushLiveStroke(samples: List<StrokeSample>) {
        val tool = _uiState.value.activeTool
        val ok = tool == ActiveTool.BRUSH || tool == ActiveTool.PENCIL || tool == ActiveTool.ERASER || tool == ActiveTool.MIXER_BRUSH ||
            tool == ActiveTool.PAINT_ERASER || isLiveDabTool(tool) || (tool == ActiveTool.CLONE_STAMP && !_uiState.value.pickingCloneSource)
        if (!ok || samples.isEmpty()) return
        synchronized(pendingLock) {
            pendingSamples.addAll(samples)
        }
        if (drainScheduled.compareAndSet(false, true)) {
            paintExecutor.execute { drainPendingSamples() }
        }
    }

    private fun drainPendingSamples() {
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

    fun finishLiveStroke() {
        val tool = _uiState.value.activeTool
        val isDab = isLiveDabTool(tool)
        val isClone = tool == ActiveTool.CLONE_STAMP && !_uiState.value.pickingCloneSource
        val isMixer = tool == ActiveTool.MIXER_BRUSH
        val isPaintEraser = tool == ActiveTool.PAINT_ERASER
        if (tool != ActiveTool.BRUSH && tool != ActiveTool.PENCIL && tool != ActiveTool.ERASER && !isDab && !isClone && !isMixer && !isPaintEraser) return
        paintExecutor.execute {
            drainPendingSamples()
            runCatching {
                val info = when {
                    isPaintEraser -> engine.finishLivePaintEraser()
                    isClone -> engine.finishLiveClone()
                    isMixer -> engine.finishLiveMixer()
                    isDab -> engine.finishLiveDab()
                    else -> engine.finishLiveStroke()
                }
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
            }.onFailure { err ->
                showStatus("Kayıt hatası: ${translateEngineErrorTr(err)}")
            }
        }
    }

    fun commitRulerStroke(samples: List<StrokeSample>) {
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

    fun cancelLiveStroke() {
        synchronized(pendingLock) { pendingSamples.clear() }
        paintExecutor.execute {
            runCatching {
                engine.cancelLiveStroke()
                engine.cancelLiveDab()
                engine.cancelLiveClone()
                engine.cancelLivePaintEraser()
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    // One-shot CPU bake after 60 FPS GPU Mirror preview
    fun updateRetouchStrength(strength: Float) {
        _uiState.update { it.copy(retouchStrength = strength.coerceIn(5f, 100f)) }
    }

    fun addTextLayer(text: String, x: Float, y: Float, sizePx: Float, colorHex: String, align: String) {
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

    fun applyRetouchStroke(samples: List<StrokeSample>) {
        val s = _uiState.value
        val toolKey = when (s.activeTool) {
            ActiveTool.SPOT_HEAL -> "spot_heal"
            ActiveTool.SMUDGE -> "smudge"
            ActiveTool.DODGE -> "dodge"
            ActiveTool.BURN -> "burn"
            else -> return
        }
        if (samples.isEmpty()) return
        if (toolKey == "spot_heal" && !spotHealInFlight.compareAndSet(false, true)) {
            return
        }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = if (toolKey == "spot_heal") {
                        engine.applySpotHealingPro(samples, s.brushSize, s.brushHardness, s.spotHealType, s.spotHealSampleAll)
                    } else {
                        engine.applyRetouchPro(
                            toolKey, samples, s.brushSize, s.brushHardness, s.retouchStrength,
                            s.retouchRange, s.retouchProtectTones, s.smudgeFingerPainting,
                            s.sharpenProtectDetail, s.retouchSampleAll
                        )
                    }
                    val layers = engine.getLayers()
                    _uiState.update { it.copy(docInfo = info, layers = layers) }
                    NativeSurfaceBridge.nativeRenderFrame()
                }.onFailure { err ->
                    showStatus("Rötuş hatası: ${translateEngineErrorTr(err)}", 3500L)
                }
            } finally {
                if (toolKey == "spot_heal") {
                    spotHealInFlight.set(false)
                }
            }
        }
    }

    /** Quick-saves the current document as a full multi-layer `.pcraft` project + JPG preview in Home gallery. */
    fun quickSaveToGallery(context: Context, onSaved: () -> Unit) {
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

    fun applyPhotoMirror(mode: String, axisRatio: Float) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyPhotoMirror(mode, axisRatio)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeSetPreview(0, 0.5f, false, false)
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Ayna efekti uygulandı", 2000L)
            }.onFailure { err ->
                NativeSurfaceBridge.nativeSetPreview(0, 0.5f, false, false)
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Ayna hatası: ${translateEngineErrorTr(err)}", 3500L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    // One-shot CPU bake after 60 FPS GPU Rotate/Flip preview
    fun applyTransformBatch(quarterTurnsCw: Int, flipH: Boolean, flipV: Boolean, onSuccess: () -> Unit = {}) {
        val turns = ((quarterTurnsCw % 4) + 4) % 4
        if (turns == 0 && !flipH && !flipV) {
            NativeSurfaceBridge.nativeSetPreview(0, 0.5f, false, false)
            _uiState.update { it.copy(fitCameraSignal = it.fitCameraSignal + 1) }
            return
        }
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyCanvasTransformBatch(turns, flipH, flipV)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeSetPreview(0, 0.5f, false, false)
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        isBusy = false,
                        fitCameraSignal = it.fitCameraSignal + 1
                    )
                }
                showStatus("Dönüştürme uygulandı", 1800L)
                            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                NativeSurfaceBridge.nativeSetPreview(0, 0.5f, false, false)
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Döndürme hatası: ${translateEngineErrorTr(err)}", 3500L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun cropCanvas(x: Int, y: Int, width: Int, height: Int) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.cropCanvas(x, y, width, height)
                val layers = engine.getLayers()
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        isBusy = false,
                        fitCameraSignal = it.fitCameraSignal + 1
                    )
                }
                showStatus("Kırpıldı (${info.width}×${info.height})", 2200L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kırpma hatası: ${translateEngineErrorTr(err)}", 3500L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    // One-shot native adjustment bake after 60 FPS GPU preview
    fun applyAdjustmentOnce(kind: String, paramsJson: String, labelTr: String) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyAdjustmentOnce(kind, paramsJson)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeSetAdjustPreview(0f, 0f, 0f, 0f, 0f, 0f)
                NativeSurfaceBridge.nativeSetTonePreview(0f, 1f, 1f, 0f, 0f, 0f)
                NativeSurfaceBridge.nativeSetCurvePreview(0.0f, 0.25f, 0.50f, 0.75f, 1.0f, false)
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("$labelTr uygulandı", 2000L)
            }.onFailure { err ->
                NativeSurfaceBridge.nativeSetAdjustPreview(0f, 0f, 0f, 0f, 0f, 0f)
                NativeSurfaceBridge.nativeSetTonePreview(0f, 1f, 1f, 0f, 0f, 0f)
                NativeSurfaceBridge.nativeSetCurvePreview(0.0f, 0.25f, 0.50f, 0.75f, 1.0f, false)
                _uiState.update { it.copy(isBusy = false) }
                showStatus("$labelTr hatası: ${translateEngineErrorTr(err)}", 3500L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    // One-shot low-memory Blur bake after 60 FPS GPU preview
    fun applyBlurFast(radius: Float) {
        if (radius < 0.5f) {
            NativeSurfaceBridge.nativeSetAdjustPreview(0f, 0f, 0f, 0f, 0f, 0f)
            NativeSurfaceBridge.nativeRenderFrame()
            return
        }
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyBlurFast(radius)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeSetAdjustPreview(0f, 0f, 0f, 0f, 0f, 0f)
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Bulanıklaştırma uygulandı", 2000L)
            }.onFailure { err ->
                NativeSurfaceBridge.nativeSetAdjustPreview(0f, 0f, 0f, 0f, 0f, 0f)
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Bulanıklaştırma hatası: ${translateEngineErrorTr(err)}", 3500L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    // One-shot low-memory Sharpen bake after 60 FPS GPU preview
    fun applySharpenFast(amount: Float) {
        if (amount < 1f) {
            NativeSurfaceBridge.nativeSetAdjustPreview(0f, 0f, 0f, 0f, 0f, 0f)
            NativeSurfaceBridge.nativeRenderFrame()
            return
        }
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applySharpenFast(amount)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeSetAdjustPreview(0f, 0f, 0f, 0f, 0f, 0f)
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Keskinleştirme uygulandı", 2000L)
            }.onFailure { err ->
                NativeSurfaceBridge.nativeSetAdjustPreview(0f, 0f, 0f, 0f, 0f, 0f)
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Keskinleştirme hatası: ${translateEngineErrorTr(err)}", 3500L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    // Coalesced, undo-clean real-time live adjustment preview
    fun beginLiveAdjustment(kind: String, initialParamsJson: String) {
        pendingAdjParams.set(null)
        paintExecutor.execute {
            runCatching {
                val id = engine.beginLiveAdjustment(kind, initialParamsJson)
                liveAdjustmentLayerId = id
                NativeSurfaceBridge.nativeRenderFrame()
            }.onFailure { err ->
                showStatus("Önizleme hatası: ${translateEngineErrorTr(err)}")
            }
        }
    }

    fun updateLiveAdjustment(paramsJson: String) {
        pendingAdjParams.set(paramsJson)
        if (adjDrainScheduled.compareAndSet(false, true)) {
            paintExecutor.execute { drainPendingAdjustments() }
        }
    }

    private fun drainPendingAdjustments() {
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

    fun commitLiveAdjustment(labelTr: String) {
        paintExecutor.execute {
            drainPendingAdjustments()
            liveAdjustmentLayerId = null
            runCatching {
                engine.commitLiveAdjustment()
                val info = engine.getDocumentInfo()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("$labelTr uygulandı", 2000L)
            }
        }
    }

    fun cancelLiveAdjustment() {
        pendingAdjParams.set(null)
        paintExecutor.execute {
            liveAdjustmentLayerId = null
            runCatching {
                engine.cancelLiveAdjustment()
                val info = engine.getDocumentInfo()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    // Coalesced real-time live pixel filter preview
    fun beginLiveFilter() {
        pendingFilterUpdate.set(null)
        paintExecutor.execute {
            runCatching {
                engine.beginLiveFilter()
            }.onFailure { err ->
                showStatus("Filtre başlatılamadı: ${translateEngineErrorTr(err)}", 3500L)
            }
        }
    }

    fun updateLiveFilter(commandId: String, paramsJson: String) {
        pendingFilterUpdate.set(commandId to paramsJson)
        if (filterDrainScheduled.compareAndSet(false, true)) {
            paintExecutor.execute { drainPendingFilterUpdates() }
        }
    }

    private fun drainPendingFilterUpdates() {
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

    fun commitLiveFilter(labelTr: String) {
        paintExecutor.execute {
            drainPendingFilterUpdates()
            runCatching {
                engine.commitLiveFilter()
                val info = engine.getDocumentInfo()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("$labelTr uygulandı", 2000L)
            }.onFailure { err ->
                showStatus("$labelTr hatası: ${translateEngineErrorTr(err)}", 3500L)
            }
        }
    }

    fun cancelLiveFilter() {
        pendingFilterUpdate.set(null)
        paintExecutor.execute {
            runCatching {
                engine.cancelLiveFilter()
                val info = engine.getDocumentInfo()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun toggleBlackAndWhite() {
        val existingId = _uiState.value.bwLayerId
        paintExecutor.execute {
            runCatching {
                if (existingId != null) {
                    runCatching { engine.deleteLayerById(existingId) }
                    val info = engine.getDocumentInfo()
                    val layers = engine.getLayers()
                    _uiState.update { it.copy(docInfo = info, layers = layers, bwLayerId = null) }
                    NativeSurfaceBridge.nativeRenderFrame()
                    showStatus("Siyah-Beyaz kapatıldı", 1800L)
                } else {
                    val newId = engine.beginLiveAdjustment("blackWhite", "{}")
                    val info = engine.getDocumentInfo()
                    val layers = engine.getLayers()
                    _uiState.update { it.copy(docInfo = info, layers = layers, bwLayerId = newId) }
                    NativeSurfaceBridge.nativeRenderFrame()
                    showStatus("Siyah-Beyaz açıldı", 1800L)
                }
            }.onFailure { err ->
                showStatus("Siyah-Beyaz hatası: ${translateEngineErrorTr(err)}")
            }
        }
    }

    fun toggleInvert() {
        val existingId = _uiState.value.invertLayerId
        paintExecutor.execute {
            runCatching {
                if (existingId != null) {
                    runCatching { engine.deleteLayerById(existingId) }
                    val info = engine.getDocumentInfo()
                    val layers = engine.getLayers()
                    _uiState.update { it.copy(docInfo = info, layers = layers, invertLayerId = null) }
                    NativeSurfaceBridge.nativeRenderFrame()
                    showStatus("Negatif kapatıldı", 1800L)
                } else {
                    val newId = engine.beginLiveAdjustment("invert", "{}")
                    val info = engine.getDocumentInfo()
                    val layers = engine.getLayers()
                    _uiState.update { it.copy(docInfo = info, layers = layers, invertLayerId = newId) }
                    NativeSurfaceBridge.nativeRenderFrame()
                    showStatus("Negatif açıldı", 1800L)
                }
            }.onFailure { err ->
                showStatus("Negatif hatası: ${translateEngineErrorTr(err)}")
            }
        }
    }

    fun undo() {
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

    fun redo() {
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

    fun addLayer() {
        paintExecutor.execute {
            runCatching {
                val nextIndex = _uiState.value.layers.size + 1
                val layers = engine.addLayer("Katman $nextIndex")
                val info = engine.getDocumentInfo()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Katman $nextIndex eklendi", 2000L)
            }
        }
    }

    fun deleteActiveLayer() {
        paintExecutor.execute {
            runCatching {
                val layers = engine.deleteActiveLayer()
                val info = engine.getDocumentInfo()
                val ids = layers.map { it.id }.toSet()
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        bwLayerId = it.bwLayerId?.takeIf { id -> id in ids },
                        invertLayerId = it.invertLayerId?.takeIf { id -> id in ids }
                    )
                }
                NativeSurfaceBridge.nativeRenderFrame()
            }.onFailure { err ->
                showStatus("Katman silinemedi: ${translateEngineErrorTr(err)}")
            }
        }
    }

    fun toggleCompareOriginal() {
        val next = !_uiState.value.compareOriginal
        _uiState.update { it.copy(compareOriginal = next) }
        paintExecutor.execute {
            runCatching {
                engine.setCompareOriginal(next)
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (next) "Önce (Orijinal Fotoğraf)" else "Sonra (Düzenlenmiş)", 1400L)
            }
        }
    }

    fun moveLayerUp() {
        paintExecutor.execute {
            runCatching {
                val layers = engine.moveLayerUp()
                val info = engine.getDocumentInfo()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Katman yukarı taşındı", 1400L)
            }.onFailure { err -> showStatus("Yukarı taşınamadı: ${translateEngineErrorTr(err)}", 2400L) }
        }
    }

    fun moveLayerDown() {
        paintExecutor.execute {
            runCatching {
                val layers = engine.moveLayerDown()
                val info = engine.getDocumentInfo()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Katman aşağı taşındı", 1400L)
            }.onFailure { err -> showStatus("Aşağı taşınamadı: ${translateEngineErrorTr(err)}", 2400L) }
        }
    }

    fun duplicateActiveLayer() {
        paintExecutor.execute {
            runCatching {
                val layers = engine.duplicateActiveLayer()
                val info = engine.getDocumentInfo()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Katman çoğaltıldı", 1600L)
            }.onFailure { err -> showStatus("Çoğaltılamadı: ${translateEngineErrorTr(err)}", 2400L) }
        }
    }

    fun mergeLayerDown() {
        paintExecutor.execute {
            runCatching {
                val layers = engine.mergeLayerDown()
                val info = engine.getDocumentInfo()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Alt katmanla birleştirildi", 1600L)
            }.onFailure { err -> showStatus("Birleştirilemedi: ${translateEngineErrorTr(err)}", 2600L) }
        }
    }

    fun layerViaCopy() {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.layerViaCopy()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = null, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Seçim yeni katmana kopyalandı — artık bağımsız taşıyabilirsin", 2600L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Katmana kopyalanamadı: ${translateEngineErrorTr(err)}", 3000L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun featherSelection(radius: Float = 6f) {
        paintExecutor.execute {
            runCatching {
                val b = engine.featherSelection(radius)
                val infoSel = runCatching { engine.getDocumentInfo() }.getOrNull()
                _uiState.update { it.copy(docInfo = infoSel ?: it.docInfo, selectionBounds = b) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Seçim kenarı yumuşatıldı (${radius.toInt()}px)", 1600L)
            }.onFailure { err ->
                showStatus("Yumuşatma hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
        }
    }

    fun applyLayerEffect(kind: String, colorHex: String, size: Float, opacity: Float, distance: Float) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyLayerEffect(kind, colorHex, size, opacity, distance)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Katman efekti uygulandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Efekt hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun clearLayerEffects() {
        paintExecutor.execute {
            runCatching {
                val info = engine.clearLayerEffects()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Katman efektleri temizlendi", 1800L)
            }.onFailure { err ->
                showStatus("Efekt temizlenemedi: ${translateEngineErrorTr(err)}", 2600L)
            }
        }
    }

    /** Saves a crisp PNG straight into Android's Photos/Gallery (`Pictures/StonebridgeCraft`) with zero permission prompts (API 29+). */
    fun saveToDeviceGallery(context: Context) {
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

    fun setEffectTargetAllLayers(allLayers: Boolean) {
        lastEnqueuedProxyJob = null
        paintExecutor.execute {
            runCatching {
                engine.setEffectTargetAllLayers(allLayers)
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update {
                    it.copy(
                        effectTargetAllLayers = allLayers,
                        effectTargetChangeTick = it.effectTargetChangeTick + 1
                    )
                }
                showStatus(
                    if (allLayers) "Hedef: Tüm Katmanlar" else "Hedef: Sadece Seçili Katman",
                    1800L
                )
            }
        }
    }

    fun selectLayer(layerId: ULong) {
        lastEnqueuedProxyJob = null
        paintExecutor.execute {
            runCatching {
                engine.selectLayer(layerId)
                val info = engine.getDocumentInfo()
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        effectTargetChangeTick = it.effectTargetChangeTick + 1
                    )
                }
            }
        }
    }

    fun toggleLayerVisibility(layerId: ULong, visible: Boolean) {
        paintExecutor.execute {
            runCatching {
                engine.setLayerVisibility(layerId, visible)
                val layers = engine.getLayers()
                _uiState.update { it.copy(layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
            }.onFailure { err ->
                showStatus("Katman görünürlük hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun setLayerOpacity(layerId: ULong, opacity: Float) {
        _uiState.update { st ->
            st.copy(layers = st.layers.map { if (it.id == layerId) it.copy(opacity = opacity) else it })
        }
        pendingOpacityUpdate.set(layerId to opacity)
        if (opacityDrainScheduled.compareAndSet(false, true)) {
            paintExecutor.execute { drainPendingOpacityUpdates() }
        }
    }

    private fun drainPendingOpacityUpdates() {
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

    fun setLayerBlendMode(layerId: ULong, blendMode: String) {
        paintExecutor.execute {
            runCatching {
                engine.setLayerBlendMode(layerId, blendMode)
                val layers = engine.getLayers()
                _uiState.update { it.copy(layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
            }.onFailure { err ->
                showStatus("Karışım modu hatası: ${translateEngineErrorTr(err)}")
            }
        }
    }

    fun toggleLayerLocked(layerId: ULong, locked: Boolean) {
        paintExecutor.execute {
            runCatching {
                engine.setLayerLocked(layerId, locked)
                val layers = engine.getLayers()
                _uiState.update { it.copy(layers = layers) }
                showStatus(
                    if (locked) "Orijinal fotoğraf kilitlendi (koruma açık)"
                    else "Fotoğraf kilidi açıldı — artık düzenleyebilirsin",
                    2500L
                )
            }.onFailure { err ->
                showStatus("Katman kilit hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun newBlankCanvas(width: Int = 2048, height: Int = 2048, title: String = "StonebridgeCraft Canvas") {
        currentSavedPhotoId = null
        currentSavedDisplayName = title
        val w = width.coerceIn(128, 4096).toUInt()
        val h = height.coerceIn(128, 4096).toUInt()
        paintExecutor.execute {
            runCatching {
                val info = engine.newDocument(title, w, h)
                val layers = engine.getLayers()
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        bwLayerId = null,
                        invertLayerId = null,
                        symmetryMode = "off",
                        colorBlindnessMode = engine.getColorBlindnessProofPro(),
                            isolatedLayerIds = emptySet(),
                        rulerEnabled = false,
                        activeTool = ActiveTool.NONE,
                        fitCameraSignal = it.fitCameraSignal + 1
                    )
                }
            }
        }
    }

    fun openSavedPhoto(item: SavedPhotoItem) {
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

    private fun decodeHardwareSafeRgba(
        resolver: ContentResolver,
        uri: Uri,
        maxLongEdge: Int = 4096
    ): Triple<Int, Int, Pair<ByteArray, Boolean>>? {
        // 1. Read bounds only (0 pixel RAM allocated, ~2 ms)
        val boundsOpts = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        resolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, boundsOpts) }
        val origW = boundsOpts.outWidth
        val origH = boundsOpts.outHeight
        if (origW <= 0 || origH <= 0) return null

        // 2. Read EXIF orientation so portrait camera photos stay upright
        val exifOrientation = runCatching {
            resolver.openInputStream(uri)?.use {
                ExifInterface(it).getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)
            } ?: ExifInterface.ORIENTATION_NORMAL
        }.getOrDefault(ExifInterface.ORIENTATION_NORMAL)

        // 3. Safe OOM guard: subsample ONLY if photo exceeds 4096px (e.g. 48MP/64MP/108MP camera shots)
        var sample = 1
        var curMax = maxOf(origW, origH)
        while (curMax / sample > maxLongEdge) {
            sample *= 2
        }
        val wasDownscaled = sample > 1

        // 4. Hardware NEON SIMD decode (~90 ms for 12MP!)
        val decOpts = BitmapFactory.Options().apply {
            inSampleSize = sample
            inPreferredConfig = Bitmap.Config.ARGB_8888
            inPremultiplied = false
        }
        var bmp = resolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, decOpts) }
            ?: return null

        // If still slightly above maxLongEdge (e.g. 4200px), scale cleanly
        val decodedMax = maxOf(bmp.width, bmp.height)
        if (decodedMax > maxLongEdge) {
            val scale = maxLongEdge.toFloat() / decodedMax.toFloat()
            val nw = (bmp.width * scale).toInt().coerceAtLeast(1)
            val nh = (bmp.height * scale).toInt().coerceAtLeast(1)
            val scaled = Bitmap.createScaledBitmap(bmp, nw, nh, true)
            if (scaled != bmp) {
                bmp.recycle()
                bmp = scaled
            }
        }

        // Apply EXIF rotation/flip if needed
        val matrix = Matrix()
        when (exifOrientation) {
            ExifInterface.ORIENTATION_ROTATE_90 -> matrix.postRotate(90f)
            ExifInterface.ORIENTATION_ROTATE_180 -> matrix.postRotate(180f)
            ExifInterface.ORIENTATION_ROTATE_270 -> matrix.postRotate(270f)
            ExifInterface.ORIENTATION_FLIP_HORIZONTAL -> matrix.postScale(-1f, 1f)
            ExifInterface.ORIENTATION_FLIP_VERTICAL -> matrix.postScale(1f, -1f)
            ExifInterface.ORIENTATION_TRANSPOSE -> { matrix.postRotate(90f); matrix.postScale(-1f, 1f) }
            ExifInterface.ORIENTATION_TRANSVERSE -> { matrix.postRotate(270f); matrix.postScale(-1f, 1f) }
        }
        if (!matrix.isIdentity) {
            val rotated = Bitmap.createBitmap(bmp, 0, 0, bmp.width, bmp.height, matrix, true)
            if (rotated != bmp) {
                bmp.recycle()
                bmp = rotated
            }
        }

        val finalW = bmp.width
        val finalH = bmp.height
        val buf = ByteBuffer.allocate(finalW * finalH * 4)
        bmp.copyPixelsToBuffer(buf)
        bmp.recycle()
        return Triple(finalW, finalH, buf.array() to (wasDownscaled || decodedMax > maxLongEdge))
    }

    fun openDocumentFromUri(resolver: ContentResolver, uri: Uri, asLayer: Boolean = false) {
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

    fun exportDocumentToUri(context: Context, uri: Uri, formatExt: String) {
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

    fun clearStatus() {
        statusAutoHideJob?.cancel()
        _uiState.update { it.copy(statusMessage = null) }
    }

    private fun resolveDisplayName(resolver: ContentResolver, uri: Uri): String? {
        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) {
                val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (idx >= 0) return cursor.getString(idx)
            }
        }
        return uri.lastPathSegment
    }

    // ==================== v1.5.0: NON-DESTRUCTIVE LAYER PRO ====================

    fun addLayerMask(mode: String) {
        paintExecutor.execute {
            runCatching {
                val info = engine.addLayerMask(mode)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Katman maskesi eklendi", 1600L)
            }.onFailure { err -> showStatus("Maske eklenemedi: ${translateEngineErrorTr(err)}", 2600L) }
        }
    }

    fun toggleLayerMaskEnabled(layerId: ULong, enabled: Boolean) {
        paintExecutor.execute {
            runCatching {
                val info = engine.toggleLayerMaskEnabled(layerId, enabled)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (enabled) "Maske açıldı" else "Maske geçici kapatıldı", 1400L)
            }.onFailure { err -> showStatus("Maske değiştirilemedi: ${translateEngineErrorTr(err)}", 2400L) }
        }
    }

    fun invertActiveLayerMask() {
        paintExecutor.execute {
            runCatching {
                val info = engine.invertActiveLayerMask()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Maske ters çevrildi", 1500L)
            }.onFailure { err -> showStatus("Ters çevrilemedi: ${translateEngineErrorTr(err)}", 2400L) }
        }
    }

    fun deleteActiveLayerMask() {
        paintExecutor.execute {
            runCatching {
                val info = engine.deleteActiveLayerMask()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, maskPaintMode = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Katman maskesi silindi", 1600L)
            }.onFailure { err -> showStatus("Maske silinemedi: ${translateEngineErrorTr(err)}", 2400L) }
        }
    }

    fun applyActiveLayerMask() {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyActiveLayerMask()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, maskPaintMode = false, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Maske katmana uygulandı", 1600L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Maske uygulanamadı: ${translateEngineErrorTr(err)}", 4200L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun enterMaskPaintMode(hideWithBlack: Boolean = true) {
        paintExecutor.execute {
            runCatching {
                val cur = engine.getLayers().firstOrNull { it.isActive }
                if (cur != null && !cur.hasMask) {
                    engine.addLayerMask("revealAll")
                }
                engine.setMaskPaintMode(true)
                val info = engine.getDocumentInfo()
                val layers = engine.getLayers()
                val hex = if (hideWithBlack) "#000000" else "#FFFFFF"
                _uiState.update {
                    it.copy(
                        docInfo = info,
                        layers = layers,
                        maskPaintMode = true,
                        activeTool = ActiveTool.BRUSH,
                        colorHex = hex
                    )
                }
                syncBrushToEngine()
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (hideWithBlack) "Maske Modu: Siyah ile gizle" else "Maske Modu: Beyaz ile göster", 2000L)
            }.onFailure { err -> showStatus("Maske modu açılamadı: ${translateEngineErrorTr(err)}", 2600L) }
        }
    }

    fun exitMaskPaintMode() {
        paintExecutor.execute {
            runCatching {
                engine.setMaskPaintMode(false)
                _uiState.update { it.copy(maskPaintMode = false) }
            }
        }
    }

    fun toggleClippingMask() {
        paintExecutor.execute {
            runCatching {
                val info = engine.toggleClippingMask()
                val layers = engine.getLayers()
                val nowClipped = layers.firstOrNull { it.isActive }?.clipped == true
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (nowClipped) "Kırpma maskesi bağlandı (↳)" else "Kırpma maskesi bırakıldı", 1600L)
            }.onFailure { err -> showStatus("Kırpma maskesi: ${translateEngineErrorTr(err)}", 2600L) }
        }
    }

    fun groupActiveLayer() {
        paintExecutor.execute {
            runCatching {
                val grpNum = _uiState.value.layers.count { it.isGroup } + 1
                val info = engine.groupActiveLayer("Grup $grpNum")
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Katman gruba alındı", 1500L)
            }.onFailure { err -> showStatus("Gruplanamadı: ${translateEngineErrorTr(err)}", 2400L) }
        }
    }

    fun ungroupActiveLayer() {
        paintExecutor.execute {
            runCatching {
                val info = engine.ungroupActiveLayer()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Grup dağıtıldı", 1500L)
            }.onFailure { err -> showStatus("Grup dağıtılamadı: ${translateEngineErrorTr(err)}", 2400L) }
        }
    }

    fun updateProxyBlendIf(thisBlack: Int, thisWhite: Int, underBlack: Int, underWhite: Int, feather: Int) {
        enqueueProxyJob(ProxyJob.BlendIf(thisBlack, thisWhite, underBlack, underWhite, feather))
    }

    fun applyBlendIf(thisBlack: Int, thisWhite: Int, underBlack: Int, underWhite: Int, feather: Int) {
        paintExecutor.execute {
            runCatching {
                val info = engine.applyBlendIf(
                    thisBlack.coerceIn(0, 255).toUByte(),
                    thisWhite.coerceIn(0, 255).toUByte(),
                    underBlack.coerceIn(0, 255).toUByte(),
                    underWhite.coerceIn(0, 255).toUByte(),
                    feather.coerceIn(0, 80).toUByte()
                )
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Ton Karışımı (Blend If) uygulandı", 1800L)
            }.onFailure { err -> showStatus("Blend If hatası: ${translateEngineErrorTr(err)}", 2600L) }
        }
    }

    fun resetBlendIf() {
        paintExecutor.execute {
            runCatching {
                val info = engine.resetBlendIf()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Ton Karışımı sıfırlandı", 1500L)
            }
        }
    }

    // ==================== v1.6.0: LIGHTROOM RAW & COLOR PRO ====================

    fun updateProxyCameraRawJson(paramsJson: String) {
        enqueueProxyJob(ProxyJob.CameraRawJson(paramsJson))
    }

    fun applyCameraRawJson(paramsJson: String) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyCameraRawJson(paramsJson)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Kamera RAW Pro uygulandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kamera RAW hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun importXmpPreset(context: Context, uri: Uri, onLoaded: (uniffi.kastamonushop_ffi.CameraRawPresetValues) -> Unit) {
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

    fun updateProxyLensCorrection(
        distortion: Float,
        vignetteAmount: Float,
        redCyan: Float,
        blueYellow: Float,
        vertical: Float,
        horizontal: Float
    ) {
        // Quantize to integer steps matching UI display so sub-pixel slider jitter never floods Rust
        enqueueProxyJob(
            ProxyJob.LensCorrection(
                kotlin.math.round(distortion),
                kotlin.math.round(vignetteAmount),
                kotlin.math.round(redCyan),
                kotlin.math.round(blueYellow),
                kotlin.math.round(vertical),
                kotlin.math.round(horizontal)
            )
        )
    }

    fun applyLensCorrection(
        distortion: Float,
        vignetteAmount: Float,
        redCyan: Float,
        blueYellow: Float,
        vertical: Float,
        horizontal: Float
    , onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyLensCorrection(distortion, vignetteAmount, redCyan, blueYellow, vertical, horizontal)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Lens düzeltmesi uygulandı", 1800L)
                            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Lens düzeltme hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun importCubeLutFile(context: Context, uri: Uri, onLoaded: (String, String) -> Unit) {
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

    fun updateProxyColorLookup(fileName: String, lutText: String, opacityPct: Float) {
        val op = (kotlin.math.round(opacityPct) / 100f).coerceIn(0f, 1f)
        enqueueProxyJob(ProxyJob.ColorLookup(fileName, lutText, op))
    }

    fun applyColorLookup(fileName: String, lutText: String, opacityPct: Float) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyColorLookup(fileName, lutText, (opacityPct / 100f).coerceIn(0f, 1f))
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("3D LUT uygulandı: $fileName", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("3D LUT hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    // ==================== v1.7.0 PRO BRUSH & RETOUCH STUDIO ====================

    fun updateBrushDynamics(
        spacing: Float = _uiState.value.brushSpacing,
        scatter: Float = _uiState.value.brushScatter,
        sizeJitter: Float = _uiState.value.brushSizeJitter,
        angleJitter: Float = _uiState.value.brushAngleJitter,
        opacityJitter: Float = _uiState.value.brushOpacityJitter
    ) {
        _uiState.update {
            it.copy(
                brushSpacing = spacing,
                brushScatter = scatter,
                brushSizeJitter = sizeJitter,
                brushAngleJitter = angleJitter,
                brushOpacityJitter = opacityJitter
            )
        }
        paintExecutor.execute {
            runCatching {
                engine.setBrushDynamics(spacing, scatter, sizeJitter, angleJitter, opacityJitter)
            }
        }
    }

    fun loadBrushPresets() {
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.getBrushPresets() }.onSuccess { list ->
                _uiState.update { it.copy(brushPresets = list) }
            }
        }
    }

    fun importAbrFromUri(resolver: ContentResolver, uri: Uri) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
            _uiState.update { it.copy(isBusy = true) }
            runCatching {
                val name = uri.lastPathSegment?.substringAfterLast('/')?.ifBlank { null } ?: "FırçaPaketi.abr"
                val bytes = resolver.openInputStream(uri)?.use { it.readBytes() }
                    ?: error("ABR dosyası okunamadı")
                val list = runOnEngineBlocking { engine.importAbrBytes(name, bytes) }
                _uiState.update { it.copy(brushPresets = list, isBusy = false) }
                showStatus("${list.size} fırça yüklendi ($name)")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("ABR içe aktarma hatası: ${translateEngineErrorTr(err)}")
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun selectBrushPreset(name: String) {
        paintExecutor.execute {
            runCatching { engine.selectBrushPreset(name) }.onSuccess { summary ->
                _uiState.update {
                    it.copy(
                        activeBrushPresetName = summary.name,
                        brushHardness = summary.hardness.coerceIn(0f, 1f),
                        brushSpacing = summary.spacing.coerceIn(0.05f, 2f)
                    )
                }
                showStatus("Fırça seçildi: ${summary.name}")
            }.onFailure { err ->
                showStatus("Fırça seçilemedi: ${translateEngineErrorTr(err)}")
            }
        }
    }

    fun resetBrushToRound() {
        paintExecutor.execute {
            runCatching { engine.resetBrushToRound() }.onSuccess {
                _uiState.update {
                    it.copy(
                        activeBrushPresetName = null,
                        brushSpacing = 0.15f,
                        brushScatter = 0f,
                        brushSizeJitter = 0f,
                        brushAngleJitter = 0f,
                        brushOpacityJitter = 0f
                    )
                }
                showStatus("Yuvarlak fırçaya dönüldü")
            }
        }
    }

    fun updateMixerParams(
        wet: Float = _uiState.value.mixerWet,
        load: Float = _uiState.value.mixerLoad,
        mix: Float = _uiState.value.mixerMix,
        flow: Float = _uiState.value.mixerFlow,
        sampleAll: Boolean = _uiState.value.mixerSampleAll
    ) {
        _uiState.update {
            it.copy(
                mixerWet = wet,
                mixerLoad = load,
                mixerMix = mix,
                mixerFlow = flow,
                mixerSampleAll = sampleAll
            )
        }
    }

    fun updateColorReplaceParams(
        mode: String = _uiState.value.colorReplaceMode,
        tolerance: Float = _uiState.value.colorReplaceTolerance
    ) {
        _uiState.update {
            it.copy(
                colorReplaceMode = mode,
                colorReplaceTolerance = tolerance
            )
        }
    }

    fun updatePatchMode(mode: String) {
        _uiState.update { it.copy(patchMode = mode) }
    }

    fun updateRedEyeParams(
        pupilSize: Float = _uiState.value.redEyePupilSize,
        darken: Float = _uiState.value.redEyeDarken
    ) {
        _uiState.update {
            it.copy(
                redEyePupilSize = pupilSize,
                redEyeDarken = darken
            )
        }
    }

    fun applyPatchTool(dx: Int, dy: Int) {
        val s = _uiState.value
        if (s.selectionBounds == null) {
            showStatus("Önce Seçim aracıyla yamalanacak alanı seç, sonra Yama ile kaynak dokuya sürükle", 3400L)
            return
        }
        if (dx == 0 && dy == 0) return
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.applyPatchToolPro(dx, dy, s.patchMode, s.patchContentAware, s.patchStructure.toUInt(), s.patchColor.toUInt(), s.patchSampleAll)
                    val layers = engine.getLayers()
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                    showStatus("Yama uygulandı")
                }.onFailure { err ->
                    showStatus("Yama hatası: ${translateEngineErrorTr(err)}")
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun applyRedEye(docX: Float, docY: Float) {
        val s = _uiState.value
        paintExecutor.execute {
            runCatching {
                val info = engine.applyRedEye(docX, docY, s.redEyePupilSize, s.redEyeDarken)
                _uiState.update { it.copy(docInfo = info) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Kırmızı göz giderildi")
            }.onFailure { err ->
                showStatus("Kırmızı göz: ${translateEngineErrorTr(err)}")
            }
        }
    }


    // ==================== v1.7.3 MULTI-FX LAYER STYLE STUDIO ====================

    fun updateProxyLayerStyleStack(effectsJson: String) {
        enqueueProxyJob(ProxyJob.LayerStyleStack(effectsJson))
    }

    fun applyLayerStyleStack(effectsJson: String) {
        invalidateProxyQueue()
        paintExecutor.execute {
            try {
            _uiState.update { it.copy(isBusy = true) }
            runCatching {
                val info = engine.applyLayerStyleStack(effectsJson)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Katman stilleri uygulandı")
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Stil hatası: ${translateEngineErrorTr(err)}")
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }




    // ==================== v1.8.0 CONTENT-AWARE & OBJECT REMOVAL ====================

    fun updateRemoveToolSettings(closeLoops: Boolean? = null, sampleAllLayers: Boolean? = null, newLayer: Boolean? = null) {
        _uiState.update {
            it.copy(
                removeCloseLoops = closeLoops ?: it.removeCloseLoops,
                removeSampleAllLayers = sampleAllLayers ?: it.removeSampleAllLayers,
                removeNewLayer = newLayer ?: it.removeNewLayer
            )
        }
    }

    fun applyRemoveTool(samples: List<StrokeSample>) {
        if (samples.isEmpty()) return
        invalidateProxyQueue()
        val s = _uiState.value
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyRemoveTool(
                    samples, s.brushSize, s.removeCloseLoops, s.removeSampleAllLayers, s.removeNewLayer
                )
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Nesne kaldırıldı", 1600L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kaldırma hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyContentAwareFill(
        sampling: String,
        colorAdaptation: String,
        rotationAdaptation: String,
        scale: Boolean,
        mirror: Boolean,
        sampleAllLayers: Boolean,
        output: String
    ) {
        enqueueProxyJob(
            ProxyJob.ContentAwareFill(sampling, colorAdaptation, rotationAdaptation, scale, mirror, sampleAllLayers, output)
        )
    }

    fun applyContentAwareFill(
        sampling: String,
        colorAdaptation: String,
        rotationAdaptation: String,
        scale: Boolean,
        mirror: Boolean,
        sampleAllLayers: Boolean,
        output: String
    ) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyContentAwareFill(
                    sampling, colorAdaptation, rotationAdaptation, scale, mirror, sampleAllLayers, output
                )
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("İçerik duyarlı dolgu uygulandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("İçerik dolgu: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun applyContentAwareMove(
        dx: Float,
        dy: Float,
        mode: String,
        structure: Int,
        color: Int,
        scalePct: Float,
        rotateDeg: Float,
        sampleAllLayers: Boolean
    , onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyContentAwareMove(
                    dx, dy, mode,
                    structure.coerceIn(1, 7).toUByte(),
                    color.coerceIn(0, 10).toUByte(),
                    scalePct, scalePct, rotateDeg, sampleAllLayers
                )
                val layers = engine.getLayers()
                val bounds = runCatching { engine.getSelectionBounds() }.getOrNull()
                _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = bounds, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus(if (mode == "extend") "İçerik duyarlı çoğaltıldı" else "İçerik duyarlı taşındı", 1800L)
                            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Akıllı taşıma: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyContentAwareScale(scaleX: Float, scaleY: Float, amount: Float, protectSkinTones: Boolean) {
        enqueueProxyJob(
            ProxyJob.ContentAwareScale(
                kotlin.math.round(scaleX),
                kotlin.math.round(scaleY),
                kotlin.math.round(amount),
                protectSkinTones
            )
        )
    }

    fun applyContentAwareScale(scaleX: Float, scaleY: Float, amount: Float, protectSkinTones: Boolean) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyContentAwareScale(scaleX, scaleY, amount, protectSkinTones)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("İçerik duyarlı ölçekleme uygulandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Akıllı ölçekleme: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    // ==================== v1.8.2 ADVANCED SELECTION & QUICK MASK ====================

    fun applyLassoSelection(samples: List<StrokeSample>, magnetic: Boolean = false) {
        if (samples.size < 3) {
            showStatus("Kement için en az 3 nokta çizin", 1800L)
            return
        }
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = if (magnetic) {
                    engine.selectMagneticLasso(samples, 12f, 12f, "replace", 0f)
                } else {
                    engine.selectLasso(samples, "replace", 0f)
                }
                val bounds = runCatching { engine.getSelectionBounds() }.getOrNull()
                _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (magnetic) "Manyetik kement seçildi" else "Kement seçildi", 1500L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kement hatası: ${translateEngineErrorTr(err)}", 2400L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyImageResize(width: Int, height: Int, resample: String) {
        enqueueProxyJob(ProxyJob.ImageResize(width.coerceIn(16, 8192), height.coerceIn(16, 8192), resample))
    }

    fun updateProxyModifySelection(op: String, radius: Float) {
        enqueueProxyJob(ProxyJob.ModifySelection(op, kotlin.math.round(radius)))
    }

    fun updateProxyContentAwareMove(
        dx: Float,
        dy: Float,
        mode: String,
        structure: Int,
        color: Int,
        scalePct: Float,
        rotateDeg: Float,
        sampleAllLayers: Boolean
    ) {
        enqueueProxyJob(
            ProxyJob.ContentAwareMove(
                kotlin.math.round(dx),
                kotlin.math.round(dy),
                mode,
                structure.coerceIn(1, 7),
                color.coerceIn(0, 10),
                kotlin.math.round(scalePct),
                kotlin.math.round(rotateDeg),
                sampleAllLayers
            )
        )
    }

    fun updateProxySelectSky(threshold: Float, softness: Float, mode: String, sampleAllLayers: Boolean) {
        enqueueProxyJob(ProxyJob.SelectSky(kotlin.math.round(threshold), kotlin.math.round(softness), mode, sampleAllLayers))
    }

    fun applySelectSky(threshold: Float, softness: Float, mode: String, sampleAllLayers: Boolean, onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                engine.endProxyPreview()
                val info = engine.selectSky(threshold, softness, mode, sampleAllLayers)
                val bounds = runCatching { engine.getSelectionBounds() }.getOrNull()
                _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (bounds != null) "Gökyüzü seçildi" else "Gökyüzü bulunamadı", 1800L)
                            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Gökyüzü seç: ${translateEngineErrorTr(err)}", 2400L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyColorRange(preset: String, colorHex: String, fuzziness: Float, invert: Boolean, mode: String, sampleAllLayers: Boolean) {
        enqueueProxyJob(ProxyJob.ColorRange(preset, colorHex, kotlin.math.round(fuzziness), invert, mode, sampleAllLayers))
    }

    fun applyColorRange(preset: String, colorHex: String, fuzziness: Float, invert: Boolean, mode: String, sampleAllLayers: Boolean, onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                engine.endProxyPreview()
                val info = engine.selectColorRange(preset, colorHex, fuzziness, invert, mode, sampleAllLayers)
                val bounds = runCatching { engine.getSelectionBounds() }.getOrNull()
                _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (bounds != null) "Renk aralığı seçildi" else "Eşleşen renk bulunamadı", 1800L)
                            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Renk aralığı: ${translateEngineErrorTr(err)}", 2400L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyFocusArea(rangePct: Float, noisePct: Float, mode: String, sampleAllLayers: Boolean) {
        enqueueProxyJob(ProxyJob.FocusArea(kotlin.math.round(rangePct), kotlin.math.round(noisePct), mode, sampleAllLayers))
    }

    fun applyFocusArea(rangePct: Float, noisePct: Float, mode: String, sampleAllLayers: Boolean, onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                engine.endProxyPreview()
                val info = engine.selectFocusArea(rangePct, noisePct, mode, sampleAllLayers)
                val bounds = runCatching { engine.getSelectionBounds() }.getOrNull()
                _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (bounds != null) "Odak alanı seçildi" else "Odak alanı bulunamadı", 1800L)
                            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Odak alanı: ${translateEngineErrorTr(err)}", 2400L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun applyModifySelection(op: String, radius: Float, onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                engine.endProxyPreview()
                val info = engine.modifySelection(op, radius)
                val bounds = runCatching { engine.getSelectionBounds() }.getOrNull()
                _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                val lbl = when (op) {
                    "expand" -> "Seçim genişletildi"
                    "contract" -> "Seçim daraltıldı"
                    "border" -> "Kenarlık seçimi oluşturuldu"
                    "smooth" -> "Seçim pürüzsüzleştirildi"
                    else -> "Seçim yumuşatıldı"
                }
                showStatus(lbl, 1600L)
                            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Seçim değiştir: ${translateEngineErrorTr(err)}", 2400L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun applyGrowOrSimilarSelection(similar: Boolean, tolerance: Float, sampleAllLayers: Boolean = true, onSuccess: () -> Unit = {}) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.growOrSimilarSelection(similar, tolerance, sampleAllLayers)
                val bounds = runCatching { engine.getSelectionBounds() }.getOrNull()
                _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (similar) "Benzer renkler seçildi" else "Komşu benzer alan büyütüldü", 1600L)
                            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Seçim hatası: ${translateEngineErrorTr(err)}", 2400L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun toggleQuickMaskMode(on: Boolean? = null) {
        val target = on ?: !_uiState.value.quickMaskMode
        paintExecutor.execute {
            runCatching {
                val active = engine.toggleQuickMaskMode(target)
                val bounds = runCatching { engine.getSelectionBounds() }.getOrNull()
                _uiState.update {
                    it.copy(
                        quickMaskMode = active,
                        selectionBounds = bounds,
                        activeTool = if (active) ActiveTool.BRUSH else ActiveTool.NONE
                    )
                }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (active) "Hızlı Maske AÇIK — Siyah/Beyaz fırçayla maskeyi boya" else "Hızlı Maske seçime dönüştürüldü", 2200L)
            }.onFailure { err ->
                showStatus("Hızlı Maske: ${translateEngineErrorTr(err)}", 2400L)
            }
        }
    }

    // ==================== v1.8.3 PRO DRAW & RETOUCH TOOLS ====================

    fun setSymmetryMode(mode: String, rotationDeg: Float = 0f) {
        paintExecutor.execute {
            runCatching {
                val active = engine.setSymmetryMode(mode, rotationDeg)
                _uiState.update { it.copy(symmetryMode = active) }
                NativeSurfaceBridge.nativeRenderFrame()
                val lbl = when (active) {
                    "vertical" -> "Simetri: Dikey"
                    "horizontal" -> "Simetri: Yatay"
                    "dual" -> "Simetri: Çift Eksen"
                    "diagonal" -> "Simetri: Çapraz"
                    else -> "Simetri kapatıldı"
                }
                showStatus(lbl, 1500L)
            }.onFailure { err ->
                showStatus("Simetri hatası: ${translateEngineErrorTr(err)}", 2200L)
            }
        }
    }

    fun updateV183ToolSettings(
        magicTol: Float? = null,
        magicContiguous: Boolean? = null,
        magicSampleAll: Boolean? = null,
        bgTol: Float? = null,
        bgLimits: String? = null,
        bgProtectFg: Boolean? = null,
        adjKind: String? = null,
        adjSubtract: Boolean? = null,
        artStyle: String? = null,
        artArea: Float? = null,
        artTol: Float? = null,
        healingSampleAll: Boolean? = null
    ) {
        _uiState.update {
            it.copy(
                magicEraserTolerance = magicTol ?: it.magicEraserTolerance,
                magicEraserContiguous = magicContiguous ?: it.magicEraserContiguous,
                magicEraserSampleAll = magicSampleAll ?: it.magicEraserSampleAll,
                bgEraserTolerance = bgTol ?: it.bgEraserTolerance,
                bgEraserLimits = bgLimits ?: it.bgEraserLimits,
                bgEraserProtectFg = bgProtectFg ?: it.bgEraserProtectFg,
                adjBrushKind = adjKind ?: it.adjBrushKind,
                adjBrushSubtract = adjSubtract ?: it.adjBrushSubtract,
                artHistoryStyle = artStyle ?: it.artHistoryStyle,
                artHistoryArea = artArea ?: it.artHistoryArea,
                artHistoryTolerance = artTol ?: it.artHistoryTolerance,
                healingSampleAll = healingSampleAll ?: it.healingSampleAll
            )
        }
    }

    fun applyPencilStroke(samples: List<StrokeSample>) {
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

    fun applyMagicEraser(docX: Float, docY: Float) {
        val s = _uiState.value
        paintExecutor.execute {
            runCatching {
                val info = engine.applyMagicEraser(
                    docX, docY, s.magicEraserTolerance, s.magicEraserContiguous, s.magicEraserSampleAll, s.brushOpacity
                )
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus("Sihirli silgi uygulandı", 1400L)
            }.onFailure { err ->
                showStatus("Sihirli silgi: ${translateEngineErrorTr(err)}", 2400L)
            }
        }
    }

    fun applyBackgroundEraser(samples: List<StrokeSample>) {
        if (samples.isEmpty()) return
        val s = _uiState.value
        paintExecutor.execute {
            runCatching {
                val info = engine.applyBackgroundEraser(
                    samples, s.brushSize, s.brushHardness, s.bgEraserTolerance, s.bgEraserLimits, s.bgEraserProtectFg
                )
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
            }.onFailure { err ->
                showStatus("Arka plan silgisi: ${translateEngineErrorTr(err)}", 2400L)
            }
        }
    }

    fun applyAdjustmentBrush(samples: List<StrokeSample>) {
        if (samples.isEmpty()) return
        val s = _uiState.value
        paintExecutor.execute {
            runCatching {
                val info = engine.applyAdjustmentBrush(
                    samples, s.adjBrushKind, s.adjBrushSubtract, s.brushSize, s.brushHardness, s.brushOpacity
                )
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
                showStatus(if (s.adjBrushSubtract) "Ayar maskesinden silindi" else "Ayar fırçası uygulandı", 1400L)
            }.onFailure { err ->
                showStatus("Ayar fırçası: ${translateEngineErrorTr(err)}", 2400L)
            }
        }
    }

    fun applyHistoryBrush(samples: List<StrokeSample>) {
        if (samples.isEmpty()) return
        val s = _uiState.value
        paintExecutor.execute {
            runCatching {
                val info = engine.applyHistoryBrush(samples, s.brushSize, s.brushHardness, s.brushOpacity)
                _uiState.update { it.copy(docInfo = info) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
            }.onFailure { err ->
                showStatus("Geçmiş fırçası: ${translateEngineErrorTr(err)}", 2400L)
            }
        }
    }

    fun applyArtHistoryBrush(samples: List<StrokeSample>) {
        if (samples.isEmpty()) return
        val s = _uiState.value
        paintExecutor.execute {
            runCatching {
                val info = engine.applyArtHistoryBrush(
                    samples, s.brushSize, s.brushHardness, s.brushOpacity,
                    s.artHistoryStyle, s.artHistoryArea, s.artHistoryTolerance
                )
                _uiState.update { it.copy(docInfo = info) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
            }.onFailure { err ->
                showStatus("Sanat geçmişi: ${translateEngineErrorTr(err)}", 2400L)
            }
        }
    }

    fun startPickHealingSource() {
        _uiState.update { it.copy(activeTool = ActiveTool.HEALING_BRUSH, pickingCloneSource = true) }
        showStatus("Kaynak doku noktasına dokun", 2000L)
    }

    fun applyHealingBrush(samples: List<StrokeSample>) {
        if (samples.isEmpty()) return
        val s = _uiState.value
        val src = s.cloneSourceDoc
        if (src == null) {
            _uiState.update { it.copy(pickingCloneSource = true) }
            showStatus("Önce fotoğraf üzerinde kaynak doku noktasına dokun", 2200L)
            return
        }
        paintExecutor.execute {
            runCatching {
                val info = engine.applyHealingBrushPro(samples, s.brushSize, s.brushHardness, src.first, src.second, s.healingAligned, s.healingSampleLayer, s.healingMode)
                _uiState.update { it.copy(docInfo = info) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails()
            }.onFailure { err ->
                showStatus("Düzeltme fırçası: ${translateEngineErrorTr(err)}", 2400L)
            }
        }
    }

    // ==================== v2.4.0 PARÇA 3: LIQUIFY PRO, CLONE SOURCE 5-SLOT, RETOUCH PRO, CAF/CAS PRO ====================

    fun onLiquifyStartPro(tool: String, size: Float, pressure: Float, density: Float, rate: Float, docX: Float, docY: Float) {
        paintExecutor.execute {
            runCatching {
                engine.liquifyStrokeBeginPro(tool, size, pressure, density, rate, docX, docY)
                val hist = engine.getLiquifyHistoryState()
                _uiState.update { it.copy(liquifyCanUndo = hist.canUndo, liquifyCanRedo = hist.canRedo) }
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun setLiquifyPinEdges(pin: Boolean) {
        paintExecutor.execute {
            runCatching {
                engine.setLiquifyPinEdges(pin)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun liquifyMaskAction(action: String) {
        paintExecutor.execute {
            runCatching {
                val hist = engine.liquifyMaskAction(action)
                _uiState.update { it.copy(liquifyCanUndo = hist.canUndo, liquifyCanRedo = hist.canRedo) }
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun liquifyReconstructAll(amountPct: Float) {
        paintExecutor.execute {
            runCatching {
                val hist = engine.liquifyReconstructAll(amountPct)
                _uiState.update { it.copy(liquifyCanUndo = hist.canUndo, liquifyCanRedo = hist.canRedo) }
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun liquifyLassoMask(points: List<StrokeSample>, freeze: Boolean) {
        if (points.size < 3) return
        paintExecutor.execute {
            runCatching {
                val hist = engine.liquifyLassoMask(points, freeze)
                _uiState.update { it.copy(liquifyCanUndo = hist.canUndo, liquifyCanRedo = hist.canRedo) }
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun updateCloneSourcePro(
        slot: Int = _uiState.value.cloneSlot,
        scale: Float = _uiState.value.cloneScale,
        angle: Float = _uiState.value.cloneAngle,
        flipH: Boolean = _uiState.value.cloneFlipH,
        flipV: Boolean = _uiState.value.cloneFlipV,
        overlay: Boolean = _uiState.value.cloneOverlay,
        aligned: Boolean = _uiState.value.cloneAligned,
        sampleLayer: String = _uiState.value.cloneSampleLayer,
        blendMode: String = _uiState.value.cloneBlendMode
    ) {
        _uiState.update {
            it.copy(
                cloneSlot = slot.coerceIn(0, 4),
                cloneScale = scale.coerceIn(25f, 300f),
                cloneAngle = angle.coerceIn(-180f, 180f),
                cloneFlipH = flipH,
                cloneFlipV = flipV,
                cloneOverlay = overlay,
                cloneAligned = aligned,
                cloneSampleLayer = sampleLayer,
                cloneBlendMode = blendMode
            )
        }
        paintExecutor.execute {
            runCatching {
                engine.configureCloneSource(slot.toUInt(), scale, scale, angle, flipH, flipV, overlay, 50f)
            }
        }
    }

    fun resetCloneSourceTransform() {
        val slot = _uiState.value.cloneSlot
        _uiState.update { it.copy(cloneScale = 100f, cloneAngle = 0f, cloneFlipH = false, cloneFlipV = false) }
        paintExecutor.execute {
            runCatching { engine.resetCloneSourceTransform(slot.toUInt()) }
        }
    }

    fun updateHealingPro(aligned: Boolean = _uiState.value.healingAligned, sampleLayer: String = _uiState.value.healingSampleLayer, mode: String = _uiState.value.healingMode) {
        _uiState.update { it.copy(healingAligned = aligned, healingSampleLayer = sampleLayer, healingMode = mode, healingSampleAll = sampleLayer != "current") }
    }

    fun updateSpotHealPro(type: String = _uiState.value.spotHealType, sampleAll: Boolean = _uiState.value.spotHealSampleAll) {
        _uiState.update { it.copy(spotHealType = type, spotHealSampleAll = sampleAll) }
    }

    fun updatePatchPro(contentAware: Boolean = _uiState.value.patchContentAware, structure: Int = _uiState.value.patchStructure, color: Int = _uiState.value.patchColor, sampleAll: Boolean = _uiState.value.patchSampleAll) {
        _uiState.update { it.copy(patchContentAware = contentAware, patchStructure = structure.coerceIn(1, 7), patchColor = color.coerceIn(0, 10), patchSampleAll = sampleAll) }
    }

    fun updateRetouchPro(
        range: String = _uiState.value.retouchRange,
        protectTones: Boolean = _uiState.value.retouchProtectTones,
        fingerPainting: Boolean = _uiState.value.smudgeFingerPainting,
        protectDetail: Boolean = _uiState.value.sharpenProtectDetail,
        sampleAll: Boolean = _uiState.value.retouchSampleAll
    ) {
        _uiState.update {
            it.copy(
                retouchRange = range,
                retouchProtectTones = protectTones,
                smudgeFingerPainting = fingerPainting,
                sharpenProtectDetail = protectDetail,
                retouchSampleAll = sampleAll
            )
        }
    }

    fun updateProxyContentAwareFillPro(
        sampling: String, colorAdaptation: String, rotationAdaptation: String,
        scale: Boolean, mirror: Boolean, sampleAllLayers: Boolean,
        strokes: List<CafSamplingStrokeInput>
    ) {
        enqueueProxyJob(ProxyJob.ContentAwareFillPro(sampling, colorAdaptation, rotationAdaptation, scale, mirror, sampleAllLayers, strokes))
    }

    fun applyContentAwareFillPro(
        sampling: String, colorAdaptation: String, rotationAdaptation: String,
        scale: Boolean, mirror: Boolean, sampleAllLayers: Boolean, output: String,
        strokes: List<CafSamplingStrokeInput>
    , onSuccess: () -> Unit = {}) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyContentAwareFillPro(sampling, colorAdaptation, rotationAdaptation, scale, mirror, sampleAllLayers, output, strokes)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("İçeriğe Uygun Dolgu uygulandı", 2200L)
                            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Dolgu hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyContentAwareScalePro(
        scaleX: Float, scaleY: Float, amount: Float, protectSkinTones: Boolean,
        protectStrokes: List<CafSamplingStrokeInput>
    ) {
        enqueueProxyJob(ProxyJob.ContentAwareScalePro(scaleX, scaleY, amount, protectSkinTones, protectStrokes))
    }

    fun applyContentAwareScalePro(
        scaleX: Float, scaleY: Float, amount: Float, protectSkinTones: Boolean,
        protectStrokes: List<CafSamplingStrokeInput>
    , onSuccess: () -> Unit = {}) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyContentAwareScalePro(scaleX, scaleY, amount, protectSkinTones, protectStrokes)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("İçeriğe Uygun Ölçek uygulandı", 2200L)
                            viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Ölçekleme hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    // ==================== PARÇA 4: KATMAN, MASKE, DÖNÜŞTÜR/WARP & SEÇİM PRO ====================

    fun setLayerFillOpacity(layerId: ULong, fillOpacity: Float) {
        paintExecutor.execute {
            runCatching {
                val info = engine.setLayerFillOpacity(layerId, fillOpacity)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun setLayerLock(layerId: ULong, lockKey: String, locked: Boolean) {
        paintExecutor.execute {
            runCatching {
                val info = engine.setLayerLock(layerId, lockKey, locked)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                val label = when (lockKey) {
                    "transparency" -> if (locked) "Alfa Kilidi açıldı" else "Alfa Kilidi kapatıldı"
                    "pixels" -> if (locked) "Piksel Kilidi açıldı" else "Piksel Kilidi kapatıldı"
                    "position" -> if (locked) "Konum Kilidi açıldı" else "Konum Kilidi kapatıldı"
                    else -> if (locked) "Katman kilitlendi" else "Kilit kaldırıldı"
                }
                showStatus(label, 1600L)
            }.onFailure { err -> showStatus("Kilit hatası: ${translateEngineErrorTr(err)}", 2400L) }
        }
    }

    fun setLayerLabelColor(layerId: ULong, color: String) {
        paintExecutor.execute {
            runCatching {
                val info = engine.setLayerLabelColor(layerId, color)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
            }
        }
    }

    fun arrangeLayerExtreme(layerId: ULong, toFront: Boolean) {
        paintExecutor.execute {
            runCatching {
                val info = engine.arrangeLayerExtreme(layerId, toFront)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (toFront) "En üste taşındı" else "En alta taşındı", 1500L)
            }.onFailure { err -> showStatus("Sıralama hatası: ${translateEngineErrorTr(err)}", 2400L) }
        }
    }

    fun alignActiveLayer(edge: String, alignTo: String = "canvas") {
        paintExecutor.execute {
            runCatching {
                val info = engine.alignActiveLayer(edge, alignTo)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Katman hizalandı", 1400L)
            }.onFailure { err -> showStatus("Hizalama hatası: ${translateEngineErrorTr(err)}", 2400L) }
        }
    }

    fun mergeGroupLayer() {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.mergeGroupLayer()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Grup birleştirildi", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Grup birleştirilemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun flattenImage() {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.flattenImage()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, maskViewMode = "off", isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Tüm katmanlar düzleştirildi", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Düzleştirme hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun addSolidColorLayer(hexColor: String) {
        paintExecutor.execute {
            runCatching {
                val info = engine.addSolidColorLayer(hexColor)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Renk dolgu katmanı eklendi", 1600L)
            }.onFailure { err -> showStatus("Dolgu katmanı hatası: ${translateEngineErrorTr(err)}", 2400L) }
        }
    }

    fun toggleIsolateActiveLayer() {
        paintExecutor.execute {
            runCatching {
                val iso = engine.toggleIsolateActiveLayer()
                _uiState.update { it.copy(layersIsolated = iso) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (iso) "Katman izole edildi" else "İzolasyon kapatıldı", 1600L)
            }.onFailure { err -> showStatus("İzolasyon hatası: ${translateEngineErrorTr(err)}", 2400L) }
        }
    }

    fun smartObjectAction(action: String) {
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
                    "toggleFilters" -> "Akıllı filtreler değiştirildi"
                    else -> "Tamamlandı"
                }
                showStatus(msg, 1800L)
            }.onFailure { err -> showStatus("Akıllı Nesne: ${translateEngineErrorTr(err)}", 2600L) }
        }
    }

    fun layerMattingAction(action: String, amount: Float = 80f, radius: Float = 2f, onSuccess: () -> Unit = {}) {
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

    fun layerStyleProAction(action: String, value: Float = 100f, altitude: Float = 30f) {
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

    // --- Masks Pro ---

    fun updateProxyMaskProps(densityPct: Float, featherPx: Float) {
        enqueueProxyJob(ProxyJob.MaskProps(densityPct, featherPx))
    }

    fun applyLayerMaskProps(densityPct: Float, featherPx: Float, onDone: (() -> Unit)? = null) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyLayerMaskProps(densityPct, featherPx)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                showStatus("Maske ayarları uygulandı", 1600L)
                if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Maske hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun setMaskViewMode(mode: String) {
        paintExecutor.execute {
            runCatching {
                val active = engine.setMaskViewMode(mode)
                _uiState.update { it.copy(maskViewMode = active) }
                NativeSurfaceBridge.nativeRenderFrame()
                val msg = when (active) {
                    "overlay" -> "Kırmızı Rubylith maske kaplaması açık"
                    "gray" -> "Siyah-Beyaz maske görünümü açık"
                    else -> "Normal görünüm"
                }
                showStatus(msg, 1500L)
            }.onFailure { err -> showStatus("Maske görünümü: ${translateEngineErrorTr(err)}", 2200L) }
        }
    }

    fun maskAllObjects() {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.maskAllObjects()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Tüm nesneler maskelendi", 2000L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Nesne maskeleme: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun maskFromTransparency() {
        paintExecutor.execute {
            runCatching {
                val info = engine.maskFromTransparency()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Şeffaflıktan maske oluşturuldu", 1600L)
            }.onFailure { err -> showStatus("Maske hatası: ${translateEngineErrorTr(err)}", 2400L) }
        }
    }

    fun maskHideSelection() {
        paintExecutor.execute {
            runCatching {
                val info = engine.maskHideSelection()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Seçim maskeyle gizlendi", 1600L)
            }.onFailure { err -> showStatus("Maske hatası: ${translateEngineErrorTr(err)}", 2400L) }
        }
    }

    // --- Transform & Mesh Warp Pro ---

    fun updateProxyTransformPro(
        dx: Float, dy: Float, scaleXPct: Float, scaleYPct: Float, rotateDeg: Float,
        skewXDeg: Float, skewYDeg: Float, perspX: Float, perspY: Float,
        flipH: Boolean, flipV: Boolean, reference: String, interpolation: String
    ) {
        enqueueProxyJob(ProxyJob.TransformPro(
            dx, dy, scaleXPct, scaleYPct, rotateDeg, skewXDeg, skewYDeg,
            perspX, perspY, flipH, flipV, reference, interpolation
        ))
    }

    fun applyTransformPro(
        dx: Float, dy: Float, scaleXPct: Float, scaleYPct: Float, rotateDeg: Float,
        skewXDeg: Float, skewYDeg: Float, perspX: Float, perspY: Float,
        flipH: Boolean, flipV: Boolean, reference: String, interpolation: String,
        onSuccess: () -> Unit = {}
    ) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyTransformPro(
                    dx, dy, scaleXPct, scaleYPct, rotateDeg, skewXDeg, skewYDeg,
                    perspX, perspY, flipH, flipV, reference, interpolation
                )
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Dönüştürme uygulandı", 1600L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Dönüştürme hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyWarpPro(style: String, bend: Float, hDistort: Float, vDistort: Float, vertical: Boolean, interpolation: String) {
        enqueueProxyJob(ProxyJob.WarpPro(style, bend, hDistort, vDistort, vertical, interpolation))
    }

    fun applyWarpPro(style: String, bend: Float, hDistort: Float, vDistort: Float, vertical: Boolean, interpolation: String, onSuccess: () -> Unit = {}) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyWarpPro(style, bend, hDistort, vDistort, vertical, interpolation)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Bükme (Warp) uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Bükme hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    // --- Selection Pro ---

    fun updateProxyRefineEdge(
        radius: Float, smartRadius: Boolean, smooth: Float, feather: Float,
        contrast: Float, shiftEdge: Float, decontaminate: Boolean, decontaminateAmount: Float,
        output: String, viewMode: String = "overlay"
    ) {
        enqueueProxyJob(ProxyJob.RefineEdgePro(
            radius, smartRadius, smooth, feather, contrast, shiftEdge, decontaminate, decontaminateAmount, output, viewMode
        ))
    }

    fun applyRefineEdgePro(
        radius: Float, smartRadius: Boolean, smooth: Float, feather: Float,
        contrast: Float, shiftEdge: Float, decontaminate: Boolean, decontaminateAmount: Float, output: String,
        onSuccess: () -> Unit = {}
    ) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyRefineEdgePro(
                    radius, smartRadius, smooth, feather, contrast, shiftEdge, decontaminate, decontaminateAmount, output
                )
                val layers = engine.getLayers()
                val bounds = engine.getSelectionBounds()
                _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = bounds, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Kenar İnceltme uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kenar İnceltme hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun selectObjectAt(x: Float, y: Float, mode: String = "replace") {
        val hardEdge = _uiState.value.objectSelectHardEdge
        val sampleAll = _uiState.value.objectSelectSampleAll
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.selectObjectAt(x, y, mode, sampleAll, hardEdge)
                val bounds = engine.getSelectionBounds()
                _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (bounds != null) "Nesne seçildi" else "Nesne bulunamadı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Nesne seçimi: ${translateEngineErrorTr(err)}", 2400L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun selectObjectRect(x: Float, y: Float, w: Float, h: Float, mode: String = "replace") {
        val hardEdge = _uiState.value.objectSelectHardEdge
        val sampleAll = _uiState.value.objectSelectSampleAll
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.selectObjectRect(x, y, w, h, mode, sampleAll, hardEdge)
                val bounds = engine.getSelectionBounds()
                _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus(if (bounds != null) "Nesne seçildi" else "Nesne bulunamadı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Nesne seçimi: ${translateEngineErrorTr(err)}", 2400L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun selectAllCanvas() {
        paintExecutor.execute {
            runCatching {
                val info = engine.selectAllCanvas()
                val bounds = engine.getSelectionBounds()
                _uiState.update { it.copy(docInfo = info, selectionBounds = bounds) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Tüm tuval seçildi", 1400L)
            }.onFailure { err -> showStatus("Seçim hatası: ${translateEngineErrorTr(err)}", 2200L) }
        }
    }

    fun updateProxyTransformSelection(
        dx: Float, dy: Float, scaleXPct: Float, scaleYPct: Float, rotateDeg: Float,
        skewXDeg: Float, skewYDeg: Float, perspX: Float, perspY: Float,
        flipH: Boolean, flipV: Boolean, reference: String
    ) {
        enqueueProxyJob(ProxyJob.TransformSelection(
            dx, dy, scaleXPct, scaleYPct, rotateDeg, skewXDeg, skewYDeg,
            perspX, perspY, flipH, flipV, reference
        ))
    }

    fun applyTransformSelection(
        dx: Float, dy: Float, scaleXPct: Float, scaleYPct: Float, rotateDeg: Float,
        skewXDeg: Float, skewYDeg: Float, perspX: Float, perspY: Float,
        flipH: Boolean, flipV: Boolean, reference: String,
        onSuccess: () -> Unit = {}
    ) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyTransformSelection(
                    dx, dy, scaleXPct, scaleYPct, rotateDeg, skewXDeg, skewYDeg,
                    perspX, perspY, flipH, flipV, reference
                )
                val bounds = engine.getSelectionBounds()
                _uiState.update { it.copy(docInfo = info, selectionBounds = bounds, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                showStatus("Seçim çerçevesi dönüştürüldü", 1600L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Seçim dönüştürme hatası: ${translateEngineErrorTr(err)}", 2400L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }


    // ==================== v2.6.0 PARÇA 5 PRO METHODS ====================

    fun cropCanvasWithAngle(
        x: Int,
        y: Int,
        width: Int,
        height: Int,
        angleDeg: Float,
        onSuccess: () -> Unit = {}
    ) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.cropCanvasWithAngle(x, y, width, height, angleDeg)
                val layers = engine.getLayers()
                val bounds = engine.getSelectionBounds()
                _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = bounds, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Kırpıldı (${info.width}×${info.height})", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kırpma hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun canvasSizePro(
        width: Int,
        height: Int,
        anchor: String,
        extension: String,
        colorHex: String,
        onSuccess: () -> Unit = {}
    ) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.canvasSizePro(width.coerceIn(16, 16384).toUInt(), height.coerceIn(16, 16384).toUInt(), anchor, extension, colorHex)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Tuval boyutu: ${info.width}×${info.height}", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Tuval boyutu hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun trimCanvas(basedOn: String = "transparent", onSuccess: () -> Unit = {}) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.trimCanvas(basedOn)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Boşluklar kırpıldı (${info.width}×${info.height})", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kırpma (Trim) hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun revealAllCanvas(onSuccess: () -> Unit = {}) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.revealAllCanvas()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Tüm taşan alanlar açıldı (${info.width}×${info.height})", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Tümünü göster hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun rotateCanvasArbitrary(angleDeg: Float, onSuccess: () -> Unit = {}) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.rotateCanvasArbitrary(angleDeg)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Tuval ${angleDeg.toInt()}° döndürüldü", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Döndürme hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyGradientPro(
        fromX: Float, fromY: Float, toX: Float, toY: Float,
        style: String, stopsHex: List<String>, reverse: Boolean,
        dither: Boolean, opacity: Float
    ) {
        enqueueProxyJob(ProxyJob.GradientPro(fromX, fromY, toX, toY, style, stopsHex, reverse, dither, opacity))
    }

    fun applyGradientPro(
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

    fun applyStrokePro(
        widthPx: Float, colorHex: String, location: String,
        opacityPct: Float, blendMode: String,
        onSuccess: () -> Unit = {}
    ) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyStrokePro(widthPx, colorHex, location, opacityPct, blendMode)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Kontur (${widthPx.toInt()} px) uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kontur hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun applyFadeLastEdit(opacityPct: Float, blendMode: String, onSuccess: () -> Unit = {}) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyFadeLastEdit(opacityPct, blendMode)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Son işlem yumuşatıldı (%${opacityPct.toInt()})", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Fade uygulanamadı: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    @Volatile
    private var cachedArtGalleryCatalog: Map<String, com.kastamonushop.app.ArtGalleryFilterMeta>? = null

    fun getArtFilterGalleryCatalog(
        onLoaded: (Map<String, com.kastamonushop.app.ArtGalleryFilterMeta>) -> Unit
    ) {
        cachedArtGalleryCatalog?.let { onLoaded(it); return }
        paintExecutor.execute {
            val parsed = runCatching {
                com.kastamonushop.app.parseArtFilterGalleryCatalogJson(
                    engine.getArtFilterGalleryCatalogJson()
                )
            }.getOrDefault(emptyMap())
            if (parsed.isNotEmpty()) cachedArtGalleryCatalog = parsed
            viewModelScope.launch(Dispatchers.Main) { onLoaded(parsed) }
        }
    }

    fun updateProxyFilterPro(cmdId: String, paramsJson: String) {
        enqueueProxyJob(ProxyJob.FilterPro(cmdId, paramsJson))
    }

    fun applyFilterPro(
        cmdId: String,
        paramsJson: String,
        labelTr: String = "Filtre",
        onSuccess: () -> Unit = {}
    ) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.applyFilterPro(cmdId, paramsJson)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("$labelTr uygulandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("$labelTr hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun refreshHistoryPanel() {
        paintExecutor.execute {
            runCatching {
                val data = engine.getHistoryPanelData()
                _uiState.update { it.copy(historyData = data) }
            }
        }
    }

    fun selectHistoryState(stateIndex: UInt) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.selectHistoryState(stateIndex)
                val layers = engine.getLayers()
                val bounds = engine.getSelectionBounds()
                val hData = engine.getHistoryPanelData()
                _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = bounds, historyData = hData, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Geçmiş adımı hatası: ${translateEngineErrorTr(err)}", 2400L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun createHistorySnapshot(name: String = "") {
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

    fun selectHistorySnapshot(snapshotId: ULong) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.selectHistorySnapshot(snapshotId)
                val layers = engine.getLayers()
                val bounds = engine.getSelectionBounds()
                val hData = engine.getHistoryPanelData()
                _uiState.update { it.copy(docInfo = info, layers = layers, selectionBounds = bounds, historyData = hData, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Anlık görüntüye dönüldü", 1600L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Anlık görüntü hatası: ${translateEngineErrorTr(err)}", 2400L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun deleteHistorySnapshot(snapshotId: ULong) {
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

    fun estimateExportSizeBytes(formatExt: String, quality: Int, scalePct: Int, onResult: (Long) -> Unit) {
        paintExecutor.execute {
            val bytes = runCatching {
                engine.estimateExportSizeBytes(formatExt, quality.coerceIn(10, 100).toUByte(), scalePct.coerceIn(10, 100).toUInt()).toLong()
            }.getOrDefault(-1L)
            viewModelScope.launch(Dispatchers.Main) { onResult(bytes) }
        }
    }

    fun exportDocumentProToUri(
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

    // ==================== v2.6.1 LIVE PROXIES ====================

    fun updateProxyRotateArbitrary(angleDeg: Float) {
        enqueueProxyJob(ProxyJob.RotateArbitrary(angleDeg))
    }

    fun updateProxyCanvasSize(width: Int, height: Int, anchor: String, extension: String, colorHex: String) {
        enqueueProxyJob(ProxyJob.CanvasSize(width, height, anchor, extension, colorHex))
    }

    fun updateProxyStrokePro(widthPx: Float, colorHex: String, location: String, opacityPct: Float, blendMode: String) {
        enqueueProxyJob(ProxyJob.StrokePro(widthPx, colorHex, location, opacityPct, blendMode))
    }

    fun updateProxyFadeLastEdit(opacityPct: Float, blendMode: String) {
        enqueueProxyJob(ProxyJob.FadeLastEdit(opacityPct, blendMode))
    }

    // ==================== v2.7.0 PARÇA 6 PRO METHODS ====================

    fun combineShapeLayersPro(op: String, layerIds: List<ULong>, onSuccess: () -> Unit = {}) {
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

    fun updateProxyAdjustmentLayerPro(kind: String, paramsJson: String) {
        enqueueProxyJob(ProxyJob.AdjustmentLayerPro(kind, paramsJson))
    }

    fun createAdjustmentLayerPro(kind: String, paramsJson: String, labelTr: String = "Ayar", onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.createAdjustmentLayerPro(kind, paramsJson)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("$labelTr ayar katmanı eklendi", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Ayar katmanı hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyFrameLayerPro(x: Int, y: Int, width: Int, height: Int, shape: String) {
        enqueueProxyJob(ProxyJob.FrameLayerPro(x, y, width, height, shape))
    }

    fun createFrameLayerPro(x: Int, y: Int, width: Int, height: Int, shape: String, name: String = "", onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.createFrameLayerPro(x, y, width, height, shape, name)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Çerçeve katmanı eklendi", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Çerçeve hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun placeImageUriIntoFramePro(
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

    fun convertActiveLayerToFrame(name: String = "", onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.convertActiveLayerToFrame(name)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Katman çerçeveye dönüştürüldü", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Çerçeveye dönüştürme hatası: ${translateEngineErrorTr(err)}", 2800L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun fitActiveFrameContent(mode: String, onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.fitActiveFrameContent(mode)
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Çerçeve sığdırıldı", 1600L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Çerçeve sığdırma hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun updateProxyVectorMaskShapePro(shape: String, cxNorm: Float, cyNorm: Float, wNorm: Float, hNorm: Float, invert: Boolean) {
        enqueueProxyJob(ProxyJob.VectorMaskPro(shape, cxNorm, cyNorm, wNorm, hNorm, invert))
    }

    fun applyVectorMaskShapePro(shape: String, cxNorm: Float, cyNorm: Float, wNorm: Float, hNorm: Float, invert: Boolean, onSuccess: () -> Unit = {}) {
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

    fun deleteVectorMaskPro(onSuccess: () -> Unit = {}) {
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

    fun rasterizeVectorMaskPro(onSuccess: () -> Unit = {}) {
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

    fun distributeLayersPro(mode: String, layerIds: List<ULong> = emptyList()) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.distributeLayersPro(mode, layerIds)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("Katmanlar eşit dağıtıldı", 1600L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Dağıtma hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    // ==================== v2.8.0 PARÇA 7 SMART OBJECT & SMART FILTER METHODS ====================

    // ==================== v2.9.22 PARÇA 1: MULTI-SELECT, COPY/PASTE STYLE, LAYER EXPORT ====================

    fun alignLayersMultiPro(edge: String, layerIds: List<ULong>) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.alignLayersMultiPro(edge, layerIds)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                showStatus("Seçili katmanlar hizalandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Hizalama hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun groupLayersMultiPro(layerIds: List<ULong>, name: String = "Grup", onSuccess: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.groupLayersMultiPro(layerIds, name)
                val layers = engine.getLayers()
                NativeSurfaceBridge.nativeRenderFrame()
                val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                refreshLayerThumbnails(force = false)
                showStatus("${layerIds.size} katman gruplandı", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onSuccess() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Gruplama hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun copyActiveLayerStyle(layerId: ULong? = null) {
        paintExecutor.execute {
            runCatching {
                val targetId = layerId ?: _uiState.value.layers.firstOrNull { it.isActive }?.id ?: 0uL
                val srcName = _uiState.value.layers.firstOrNull { it.id == targetId }?.name ?: "Katman"
                engine.getLayerEffectsJson(targetId)
                _uiState.update { it.copy(hasCopiedStyle = true) }
                showStatus("'$srcName' stili kopyalandı — başka katmana yapıştırabilirsin", 2400L)
            }.onFailure { err ->
                showStatus("Stil kopyalanamadı: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun pasteLayerStyleToActive(layerId: ULong? = null, onSuccess: () -> Unit = {}) {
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

    fun exportLayerToUri(context: Context, uri: Uri, layerId: ULong, formatExt: String = "png") {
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

    // ==================== v2.9.24 PARÇA 2: SWATCHES, DOCUMENT PRESETS, .GRD / .PAT ====================

    fun listSwatchesAsync(onResult: (List<Pair<String, List<Pair<String, String>>>>) -> Unit) {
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

    fun addColorsToSwatchGroupPro(group: String, colors: List<String>, onDone: () -> Unit = {}) {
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

    fun importSwatchesFromUri(context: Context, uri: Uri, formatHint: String = "", onDone: () -> Unit = {}) {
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

    fun exportSwatchesToUri(context: Context, uri: Uri, formatExt: String = "aco", group: String = "") {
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

    fun listDocumentPresetsAsync(onResult: (List<Triple<String, Int, Int>>) -> Unit) {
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

    fun saveDocumentPresetPro(name: String, width: Int, height: Int, ppi: Float = 72f, onDone: () -> Unit = {}) {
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

    fun deleteDocumentPresetPro(name: String, onDone: () -> Unit = {}) {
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

    fun listGradientPresetsAsync(onResult: (List<Pair<String, List<String>>>) -> Unit) {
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

    fun importGradientGrdFromUri(context: Context, uri: Uri, onDone: () -> Unit = {}) {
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

    fun importPatternPatFromUri(context: Context, uri: Uri, onDone: () -> Unit = {}) {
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

    fun exportPatternPatToUri(context: Context, uri: Uri) {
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

    // ==================== v2.9.26 PARÇA 3: ACTIONS (.atn), FACE PORTRAIT AI, COLOR SAMPLERS ====================

    fun actionsListAsync(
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

    fun actionsGetStepsAsync(actionName: String, onResult: (List<Triple<Int, String, Boolean>>) -> Unit) {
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

    fun actionsRecordStartPro(name: String, setName: String, allowTools: Boolean, onDone: (String) -> Unit = {}) {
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

    fun actionsRecordStopPro(onDone: () -> Unit = {}) {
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

    fun actionsPlayPro(actionName: String, fromStep: Int = 0, singleHistoryState: Boolean = true, onDone: () -> Unit = {}) {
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

    fun actionsToggleStepPro(actionName: String, stepIndex: Int, onDone: () -> Unit = {}) {
        paintExecutor.execute {
            runCatching {
                engine.actionsToggleStep(actionName, stepIndex.toUInt())
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Adım durumu değiştirilemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun actionsDeletePro(actionName: String, stepIndex: Int = -1, onDone: () -> Unit = {}) {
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

    fun actionsRenamePro(actionName: String, newName: String, onDone: () -> Unit = {}) {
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

    fun actionsDuplicatePro(actionName: String, onDone: () -> Unit = {}) {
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

    fun actionsNewSetPro(setName: String, onDone: () -> Unit = {}) {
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

    fun actionsImportAtnFromUri(context: Context, uri: Uri, onDone: () -> Unit = {}) {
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

    fun actionsExportAtnToUri(context: Context, uri: Uri, setName: String = "") {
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

    fun detectFacesAsync(
        minScore: Float = 0.5f,
        sampleAllLayers: Boolean = true,
        onResult: (List<com.kastamonushop.app.DetectedFaceUi>) -> Unit
    ) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            val out = mutableListOf<com.kastamonushop.app.DetectedFaceUi>()
            try {
                runCatching {
                    val root = org.json.JSONObject(engine.detectFacesJson(minScore, sampleAllLayers))
                    val arr = root.optJSONArray("faces")
                    if (arr != null) {
                        for (i in 0 until arr.length()) {
                            val f = arr.optJSONObject(i) ?: continue
                            val score = f.optDouble("score", 0.0).toFloat()
                            val r = f.optJSONArray("rect") ?: continue
                            val lm = f.optJSONObject("landmarks") ?: continue
                            fun pt(key: String): Pair<Float, Float> {
                                val a = lm.optJSONArray(key)
                                return if (a != null && a.length() >= 2) {
                                    a.optDouble(0, 0.0).toFloat() to a.optDouble(1, 0.0).toFloat()
                                } else 0f to 0f
                            }
                            out.add(
                                com.kastamonushop.app.DetectedFaceUi(
                                    score = score,
                                    x = r.optDouble(0, 0.0).toFloat(),
                                    y = r.optDouble(1, 0.0).toFloat(),
                                    w = r.optDouble(2, 0.0).toFloat(),
                                    h = r.optDouble(3, 0.0).toFloat(),
                                    rightEye = pt("rightEye"),
                                    leftEye = pt("leftEye"),
                                    nose = pt("nose"),
                                    mouthRight = pt("mouthRight"),
                                    mouthLeft = pt("mouthLeft")
                                )
                            )
                        }
                    }
                    showStatus(
                        if (out.isEmpty()) "Yüz bulunamadı — güven eşiğini %30'a düşürüp tekrar dene"
                        else "${out.size} yüz algılandı (5 anatomik nokta hazır)",
                        2600L
                    )
                }.onFailure { err ->
                    showStatus("Yüz algılama hatası: ${translateEngineErrorTr(err)}", 4200L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
            viewModelScope.launch(Dispatchers.Main) { onResult(out) }
        }
    }

    fun applyFacePortraitPro(
        face: com.kastamonushop.app.DetectedFaceUi,
        skinSmooth: Float,
        eyeBright: Float,
        teethWhiten: Float,
        faceLight: Float,
        onDone: () -> Unit = {}
    ) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                invalidateProxyQueue()
                runCatching {
                    val rect = listOf(face.x, face.y, face.w, face.h)
                    val lm = listOf(
                        face.rightEye.first, face.rightEye.second,
                        face.leftEye.first, face.leftEye.second,
                        face.nose.first, face.nose.second,
                        face.mouthRight.first, face.mouthRight.second,
                        face.mouthLeft.first, face.mouthLeft.second
                    )
                    val info = engine.applyFacePortraitPro(rect, lm, skinSmooth, eyeBright, teethWhiten, faceLight)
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
                    showStatus("Yüz portre rötuşu katman olarak uygulandı (tek Geri Al)", 2600L)
                    viewModelScope.launch(Dispatchers.Main) { onDone() }
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Portre rötuş hatası: ${translateEngineErrorTr(err)}", 4200L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    private fun parseColorSamplersListJson(raw: String): List<com.kastamonushop.app.ColorSamplerPinUi> {
        val out = mutableListOf<com.kastamonushop.app.ColorSamplerPinUi>()
        val root = org.json.JSONObject(raw)
        val arr = root.optJSONArray("samplers") ?: return out
        for (i in 0 until arr.length()) {
            val s = arr.optJSONObject(i) ?: continue
            val pos = s.optJSONArray("position") ?: continue
            val rgbArr = s.optJSONArray("rgb")
            val rgbObj = if (rgbArr == null) s.optJSONObject("rgb") else null
            val r = (rgbArr?.optInt(0, 0) ?: rgbObj?.optInt("r", 0) ?: 0).coerceIn(0, 255)
            val g = (rgbArr?.optInt(1, 0) ?: rgbObj?.optInt("g", 0) ?: 0).coerceIn(0, 255)
            val b = (rgbArr?.optInt(2, 0) ?: rgbObj?.optInt("b", 0) ?: 0).coerceIn(0, 255)
            val cmykArr = s.optJSONArray("cmyk")
            val cmykObj = if (cmykArr == null) s.optJSONObject("cmyk") else null
            val cVal = (cmykArr?.optInt(0, 0) ?: cmykObj?.optInt("c", 0) ?: 0).coerceIn(0, 100)
            val mVal = (cmykArr?.optInt(1, 0) ?: cmykObj?.optInt("m", 0) ?: 0).coerceIn(0, 100)
            val yVal = (cmykArr?.optInt(2, 0) ?: cmykObj?.optInt("y", 0) ?: 0).coerceIn(0, 100)
            val kVal = (cmykArr?.optInt(3, 0) ?: cmykObj?.optInt("k", 0) ?: 0).coerceIn(0, 100)
            val hex = String.format("#%02X%02X%02X", r, g, b)
            out.add(
                com.kastamonushop.app.ColorSamplerPinUi(
                    index = s.optInt("index", i),
                    number = s.optInt("number", i + 1),
                    x = pos.optDouble(0, 0.0).toFloat(),
                    y = pos.optDouble(1, 0.0).toFloat(),
                    r = r,
                    g = g,
                    b = b,
                    hex = hex,
                    c = cVal,
                    m = mVal,
                    yk = yVal,
                    k = kVal
                )
            )
        }
        return out
    }

    fun colorSamplersListAsync(sampleSize: Int, onResult: (List<com.kastamonushop.app.ColorSamplerPinUi>) -> Unit) {
        paintExecutor.execute {
            val out = mutableListOf<com.kastamonushop.app.ColorSamplerPinUi>()
            runCatching {
                out.addAll(parseColorSamplersListJson(engine.colorSamplersListJson(sampleSize.toUInt())))
            }.onFailure { err ->
                showStatus("Renk pinleri okunamadı: ${translateEngineErrorTr(err)}", 4200L)
            }
            viewModelScope.launch(Dispatchers.Main) { onResult(out) }
        }
    }

    fun colorSamplersAddPro(x: Float, y: Float, sampleSize: Int, onResult: (List<com.kastamonushop.app.ColorSamplerPinUi>) -> Unit) {
        paintExecutor.execute {
            runCatching {
                engine.colorSamplersAddJson(x, y, sampleSize.toUInt())
                val list = parseColorSamplersListJson(engine.colorSamplersListJson(sampleSize.toUInt()))
                showStatus("Renk pini #${list.size} eklendi", 1600L)
                viewModelScope.launch(Dispatchers.Main) { onResult(list) }
            }.onFailure { err ->
                showStatus("Renk pini eklenemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun colorSamplersMovePro(index: Int, x: Float, y: Float, sampleSize: Int, silent: Boolean = false, onResult: (List<com.kastamonushop.app.ColorSamplerPinUi>) -> Unit) {
        paintExecutor.execute {
            runCatching {
                engine.colorSamplersMoveJson(index.toUInt(), x, y, sampleSize.toUInt())
                val list = parseColorSamplersListJson(engine.colorSamplersListJson(sampleSize.toUInt()))
                if (!silent) showStatus("Pin #${index + 1} taşındı", 1600L)
                viewModelScope.launch(Dispatchers.Main) { onResult(list) }
            }.onFailure { err ->
                showStatus("Renk pini taşınamadı: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun colorSamplersDeletePro(index: Int, sampleSize: Int, onResult: (List<com.kastamonushop.app.ColorSamplerPinUi>) -> Unit) {
        paintExecutor.execute {
            runCatching {
                engine.colorSamplersDeleteJson(index.toUInt())
                val list = parseColorSamplersListJson(engine.colorSamplersListJson(sampleSize.toUInt()))
                showStatus("Pin silindi", 1600L)
                viewModelScope.launch(Dispatchers.Main) { onResult(list) }
            }.onFailure { err ->
                showStatus("Pin silinemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun colorSamplersClearPro(onResult: (List<com.kastamonushop.app.ColorSamplerPinUi>) -> Unit) {
        paintExecutor.execute {
            runCatching {
                engine.colorSamplersClearJson()
                showStatus("Tüm renk pinleri temizlendi", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onResult(emptyList()) }
            }.onFailure { err ->
                showStatus("Pinler temizlenemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    // ==================== v2.9.28 PARÇA 4: .ABR BRUSH, PATTERN STAMP, DUAL COLOR FILL, STAMP VISIBLE, B&W AUTO, BUILTIN LUT, LAST FILTER ====================

    fun importBrushAbrFromUri(context: Context, uri: Uri, onDone: () -> Unit = {}) {
        viewModelScope.launch(Dispatchers.IO) {
            try {
            _uiState.update { it.copy(isBusy = true) }
            runCatching {
                val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                    ?: error(".abr fırça dosyası okunamadı")
                val raw = runOnEngineBlocking { engine.importBrushAbrBytes(bytes, "Özel .abr Fırçalar", true) }
                val count = runCatching { org.json.JSONObject(raw).optInt("count", 1) }.getOrDefault(1)
                _uiState.update { it.copy(isBusy = false) }
                showStatus(".abr fırça paketi yüklendi ($count fırça — ilki seçildi)", 2800L)
                withContext(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus(".abr yükleme hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun listBrushPresetsAsync(onResult: (List<Triple<String, Boolean, String>>) -> Unit) {
        paintExecutor.execute {
            val out = mutableListOf<Triple<String, Boolean, String>>()
            runCatching {
                val root = org.json.JSONObject(engine.listBrushPresetsJson())
                val arr = root.optJSONArray("presets")
                if (arr != null) {
                    for (i in 0 until arr.length()) {
                        val obj = arr.optJSONObject(i) ?: continue
                        val nm = obj.optString("name", "").trim()
                        val builtin = obj.optBoolean("builtin", true)
                        val tip = obj.optString("tip", "round")
                        if (nm.isNotBlank()) out.add(Triple(nm, builtin, tip))
                    }
                }
            }.onFailure { err ->
                showStatus("Fırça listesi okunamadı: ${translateEngineErrorTr(err)}", 4200L)
            }
            val ordered = out.filter { !it.second } + out.filter { it.second }
            viewModelScope.launch(Dispatchers.Main) { onResult(ordered) }
        }
    }

    private fun syncBrushUiFromJson(
        obj: org.json.JSONObject,
        presetName: String? = null,
        clearPreset: Boolean = false,
        switchToBrush: Boolean = false
    ) {
        val brushObj = obj.optJSONObject("brush") ?: obj
        _uiState.update { cur ->
            val sz = if (brushObj.has("size")) brushObj.optDouble("size", cur.brushSize.toDouble()).toFloat().coerceIn(1f, 1000f) else cur.brushSize
            val hd = if (brushObj.has("hardness")) brushObj.optDouble("hardness", cur.brushHardness.toDouble()).toFloat().coerceIn(0f, 1f) else cur.brushHardness
            val op = if (brushObj.has("opacity")) {
                val r = brushObj.optDouble("opacity", cur.brushOpacity.toDouble()).toFloat()
                (if (r > 1.0f) r / 100f else r).coerceIn(0.01f, 1f)
            } else cur.brushOpacity
            val fl = if (brushObj.has("flow")) {
                val r = brushObj.optDouble("flow", cur.brushFlow.toDouble()).toFloat()
                (if (r > 1.0f) r / 100f else r).coerceIn(0.01f, 1f)
            } else cur.brushFlow
            val sp = if (brushObj.has("spacing")) brushObj.optDouble("spacing", cur.brushSpacing.toDouble()).toFloat().coerceIn(0.05f, 2.0f) else cur.brushSpacing

            val scatObj = brushObj.optJSONObject("scattering")
            val sc = when {
                scatObj?.optBoolean("enabled", true) == false -> 0f
                scatObj?.optJSONObject("scatter")?.has("jitter") == true ->
                    scatObj.optJSONObject("scatter")!!.optDouble("jitter", cur.brushScatter.toDouble()).toFloat().coerceIn(0f, 5f)
                scatObj?.has("scatter") == true ->
                    scatObj.optDouble("scatter", cur.brushScatter.toDouble()).toFloat().coerceIn(0f, 5f)
                else -> cur.brushScatter
            }
            val shapeObj = brushObj.optJSONObject("shapeDynamics")
            val szJit = if (shapeObj?.optBoolean("enabled", true) == false) 0f else shapeObj?.optJSONObject("size")?.let {
                if (it.has("jitter")) it.optDouble("jitter", cur.brushSizeJitter.toDouble()).toFloat().coerceIn(0f, 1f) else null
            } ?: cur.brushSizeJitter
            val angJit = if (shapeObj?.optBoolean("enabled", true) == false) 0f else shapeObj?.optJSONObject("angle")?.let {
                if (it.has("jitter")) it.optDouble("jitter", cur.brushAngleJitter.toDouble()).toFloat().coerceIn(0f, 1f) else null
            } ?: cur.brushAngleJitter
            val transferObj = brushObj.optJSONObject("transfer")
            val opJit = if (transferObj?.optBoolean("enabled", true) == false) 0f else transferObj?.optJSONObject("opacity")?.let {
                if (it.has("jitter")) it.optDouble("jitter", cur.brushOpacityJitter.toDouble()).toFloat().coerceIn(0f, 1f) else null
            } ?: cur.brushOpacityJitter

            val nextTool = if (switchToBrush && cur.activeTool != ActiveTool.BRUSH && cur.activeTool != ActiveTool.ERASER) {
                ActiveTool.BRUSH
            } else cur.activeTool

            val nextPreset = when {
                clearPreset -> null
                presetName != null -> presetName
                else -> cur.activeBrushPresetName
            }

            cur.copy(
                brushSize = sz,
                brushHardness = hd,
                brushOpacity = op,
                brushFlow = fl,
                brushSpacing = sp,
                brushScatter = sc,
                brushSizeJitter = szJit,
                brushAngleJitter = angJit,
                brushOpacityJitter = opJit,
                activeTool = nextTool,
                activeBrushPresetName = nextPreset
            )
        }
    }

    fun selectBrushPresetPro(name: String, onSynced: ((org.json.JSONObject) -> Unit)? = null) {
        if (name.isBlank()) return
        paintExecutor.execute {
            runCatching {
                val raw = engine.selectBrushPresetPro(name)
                val obj = runCatching { org.json.JSONObject(raw) }.getOrNull()
                    ?: runCatching { org.json.JSONObject(engine.getBrushSettingsJson()) }.getOrNull()
                    ?: org.json.JSONObject()
                syncBrushUiFromJson(obj, presetName = name, switchToBrush = true)
                showStatus("Fırça seçildi: '$name'", 1800L)
                if (onSynced != null) {
                    viewModelScope.launch(Dispatchers.Main) { onSynced(obj) }
                }
            }.onFailure { err ->
                showStatus("Fırça seçilemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun importBrushImageFromUri(context: Context, uri: Uri, onDone: () -> Unit = {}) {
        viewModelScope.launch(Dispatchers.IO) {
            _uiState.update { it.copy(isBusy = true) }
            runCatching {
                val decoded = context.contentResolver.openInputStream(uri)?.use {
                    android.graphics.BitmapFactory.decodeStream(it)
                } ?: error("Fırça görseli açılamadı")
                val maxSide = 1024
                val scaled = if (decoded.width > maxSide || decoded.height > maxSide) {
                    val scale = maxSide.toFloat() / maxOf(decoded.width, decoded.height).toFloat()
                    val nw = (decoded.width * scale).toInt().coerceAtLeast(1)
                    val nh = (decoded.height * scale).toInt().coerceAtLeast(1)
                    val sBmp = android.graphics.Bitmap.createScaledBitmap(decoded, nw, nh, true)
                    if (sBmp !== decoded) decoded.recycle()
                    sBmp
                } else {
                    decoded
                }
                val bytes = try {
                    java.io.ByteArrayOutputStream().use { bos ->
                        scaled.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, bos)
                        bos.toByteArray()
                    }
                } finally {
                    scaled.recycle()
                }
                val fut = java.util.concurrent.CompletableFuture<Pair<String, String?>>()
                paintExecutor.execute {
                    try {
                        val importedRaw = engine.importBrushImageBytes(bytes, "custom_brush.png", "Görsel Fırça")
                        val brushRaw = runCatching { engine.getBrushSettingsJson() }.getOrNull()
                        fut.complete(importedRaw to brushRaw)
                    } catch (t: Throwable) {
                        fut.completeExceptionally(t)
                    }
                }
                val (raw, brushRaw) = try { fut.get() } catch (e: java.util.concurrent.ExecutionException) { throw (e.cause ?: e) }
                val nm = runCatching { org.json.JSONObject(raw).optString("name", "Görsel Fırça") }.getOrDefault("Görsel Fırça")
                if (!brushRaw.isNullOrBlank()) {
                    runCatching { org.json.JSONObject(brushRaw) }.getOrNull()?.let { obj ->
                        syncBrushUiFromJson(obj, presetName = nm, switchToBrush = true)
                    }
                }
                _uiState.update { it.copy(isBusy = false, activeBrushPresetName = nm) }
                showStatus("Görselden fırça ucu oluşturuldu: '$nm'", 2600L)
                withContext(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Görsel fırça hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun setBrushTexturePatternPro(patternId: String, scale: Float, enabled: Boolean, silent: Boolean = false) {
        paintExecutor.execute {
            runCatching {
                engine.setBrushTexturePatternPro(patternId, scale, enabled)
                if (!silent) showStatus(if (enabled) "Fırça doku deseni aktif (%${scale.toInt()})" else "Fırça doku deseni kapatıldı", 2000L)
            }.onFailure { err ->
                showStatus("Fırça dokusu ayarlanamadı: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun rotateBrushTipPro(degrees: Float) {
        paintExecutor.execute {
            runCatching {
                engine.rotateBrushTipPro(degrees)
                showStatus("Fırça ucu ${if (degrees >= 0) "+" else ""}${degrees.toInt()}° döndürüldü", 1600L)
            }.onFailure { err ->
                showStatus("Fırça döndürülemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun applyPatternStampStroke(
        samples: List<StrokeSample>,
        patternId: String,
        scale: Float,
        angle: Float,
        aligned: Boolean,
        impressionist: Boolean
    ) {
        if (samples.isEmpty()) return
        val cur = _uiState.value
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                invalidateProxyQueue()
                runCatching {
                    val info = engine.applyPatternStampStroke(
                        samples,
                        patternId,
                        scale,
                        angle,
                        aligned,
                        impressionist,
                        cur.brushSize,
                        cur.brushHardness,
                        cur.brushOpacity,
                        "normal"
                    )
                    val layers = engine.getLayers()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                    refreshLayerThumbnails(force = false)
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Desen damgası hatası: ${translateEngineErrorTr(err)}", 4200L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun swapDualColorsPro() {
        paintExecutor.execute {
            runCatching {
                engine.setDualColorsPro(_uiState.value.colorHex, _uiState.value.bgColorHex)
                val root = org.json.JSONObject(engine.swapDualColorsPro())
                val fg = root.optString("foreground", _uiState.value.colorHex)
                val bg = root.optString("background", _uiState.value.bgColorHex)
                _uiState.update { it.copy(colorHex = fg, bgColorHex = bg) }
                showStatus("Ön / Arka renk değiştirildi ($fg / $bg)", 1800L)
            }.onFailure { err ->
                showStatus("Renk değiştirilemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun defaultDualColorsPro() {
        paintExecutor.execute {
            runCatching {
                val root = org.json.JSONObject(engine.defaultDualColorsPro())
                val fg = root.optString("foreground", "#000000")
                val bg = root.optString("background", "#FFFFFF")
                _uiState.update { it.copy(colorHex = fg, bgColorHex = bg) }
                showStatus("Varsayılan renkler: Siyah / Beyaz", 1800L)
            }.onFailure { err ->
                showStatus("Varsayılan renk hatası: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun quickFillPro(mode: String) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                invalidateProxyQueue()
                runCatching {
                    engine.setDualColorsPro(_uiState.value.colorHex, _uiState.value.bgColorHex)
                    val info = engine.quickFillPro(mode)
                    val layers = engine.getLayers()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                    refreshLayerThumbnails(force = false)
                    val lbl = when (mode) {
                        "fg" -> "Ön plan rengiyle dolduruldu"
                        "bg" -> "Arka plan rengiyle dolduruldu"
                        "fg_preserve" -> "Ön planla (şeffaflık korumalı) dolduruldu"
                        "bg_preserve" -> "Arka planla (şeffaflık korumalı) dolduruldu"
                        else -> "Geçmişten dolduruldu"
                    }
                    showStatus(lbl, 2200L)
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Hızlı doldurma hatası: ${translateEngineErrorTr(err)}", 4200L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun stampVisiblePro() {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                invalidateProxyQueue()
                runCatching {
                    val info = engine.stampVisiblePro()
                    val layers = engine.getLayers()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                    refreshLayerThumbnails(force = false)
                    showStatus("Görünür katmanlar yeni katmana damgalandı (Stamp Visible)", 2400L)
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Görünürleri damgalama hatası: ${translateEngineErrorTr(err)}", 4200L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun stampDownPro() {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                invalidateProxyQueue()
                runCatching {
                    val info = engine.stampDownPro()
                    val layers = engine.getLayers()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                    refreshLayerThumbnails(force = false)
                    showStatus("Aktif katman alta damgalandı (Stamp Down)", 2200L)
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Alta damgalama hatası: ${translateEngineErrorTr(err)}", 4200L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun blackWhiteAutoAsync(onResult: (List<Float>) -> Unit) {
        paintExecutor.execute {
            runCatching {
                val root = org.json.JSONObject(engine.blackWhiteAutoJson())
                val vals = listOf(
                    root.optDouble("reds", 40.0).toFloat(),
                    root.optDouble("yellows", 60.0).toFloat(),
                    root.optDouble("greens", 40.0).toFloat(),
                    root.optDouble("cyans", 60.0).toFloat(),
                    root.optDouble("blues", 20.0).toFloat(),
                    root.optDouble("magentas", 80.0).toFloat()
                )
                showStatus("Otomatik Siyah-Beyaz karışımı hesaplandı", 2000L)
                viewModelScope.launch(Dispatchers.Main) { onResult(vals) }
            }.onFailure { err ->
                showStatus("Otomatik S&B hesaplanamadı: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun listBuiltinColorLookupsAsync(onResult: (List<Pair<String, String>>) -> Unit) {
        paintExecutor.execute {
            val out = mutableListOf<Pair<String, String>>()
            runCatching {
                val arr = org.json.JSONArray(engine.listBuiltinColorLookupsJson())
                for (i in 0 until arr.length()) {
                    val obj = arr.optJSONObject(i) ?: continue
                    val id = obj.optString("id", "")
                    val lbl = obj.optString("label", id)
                    if (id.isNotBlank()) out.add(id to lbl)
                }
            }.onFailure { err ->
                showStatus("Yerleşik LUT listesi yüklenemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
            viewModelScope.launch(Dispatchers.Main) { onResult(out) }
        }
    }

    fun updateProxyBuiltinColorLookup(lookId: String, opacity: Float) {
        if (lookId.isBlank()) return
        paintExecutor.execute {
            runCatching {
                engine.updateProxyBuiltinColorLookup(lookId, opacity)
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    fun applyBuiltinColorLookupPro(lookId: String, opacity: Float, onDone: () -> Unit = {}) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                invalidateProxyQueue()
                runCatching {
                    val info = engine.applyBuiltinColorLookupPro(lookId, opacity)
                    val layers = engine.getLayers()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                    refreshLayerThumbnails(force = false)
                    showStatus("Yerleşik LUT uygulandı: $lookId", 2200L)
                    viewModelScope.launch(Dispatchers.Main) { onDone() }
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Yerleşik LUT hatası: ${translateEngineErrorTr(err)}", 4200L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun repeatLastFilterPro() {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                invalidateProxyQueue()
                runCatching {
                    val info = engine.repeatLastFilterPro()
                    val layers = engine.getLayers()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                    refreshLayerThumbnails(force = false)
                    showStatus("Son filtre tekrar uygulandı", 2200L)
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Son filtre tekrarlanamadı: ${translateEngineErrorTr(err)}", 4200L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    // ==================== v2.9.31 PARÇA 5: CUSTOM SHAPES, STYLE & CONTOUR LIBRARY, SMART/SPLIT WARP, GRADIENT/PATTERN/SWATCH FULL ====================

    fun listShapePresetsAsync(onResult: (List<Pair<String, List<String>>>) -> Unit) {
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

    fun placeShapePresetPro(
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
        onDone: () -> Unit = {}
    ) {
        invalidateProxyQueue()
        dismissCompareOriginal()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.placeShapePresetPro(presetName, groupName, x0, y0, x1, y1, fillHex, strokeHex, strokeWidth, keepAspect)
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

    fun saveShapePresetPro(name: String, groupName: String = "", onDone: () -> Unit = {}) {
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

    fun resetShapePresetsPro(onDone: () -> Unit = {}) {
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

    fun listStylePresetsAsync(onResult: (List<Pair<String, List<String>>>) -> Unit) {
        paintExecutor.execute {
            val out = mutableListOf<Pair<String, List<String>>>()
            runCatching {
                val root = org.json.JSONObject(engine.listStylePresetsJson())
                val gArr = root.optJSONArray("groups")
                if (gArr != null) {
                    for (i in 0 until gArr.length()) {
                        val gObj = gArr.optJSONObject(i) ?: continue
                        val gName = gObj.optString("name", "Stiller")
                        val pArr = gObj.optJSONArray("presets")
                        val names = mutableListOf<String>()
                        if (pArr != null) {
                            for (j in 0 until pArr.length()) {
                                val nm = pArr.optJSONObject(j)?.optString("name", "")?.trim().orEmpty()
                                if (nm.isNotBlank()) names.add(nm)
                            }
                        }
                        if (names.isNotEmpty()) out.add(gName to names)
                    }
                }
            }.onFailure { err ->
                showStatus("Stil kütüphanesi okunamadı: ${translateEngineErrorTr(err)}", 4200L)
            }
            viewModelScope.launch(Dispatchers.Main) { onResult(out) }
        }
    }

    fun applyEngineStylePresetPro(presetName: String, groupName: String = "", additive: Boolean = false, onDone: () -> Unit = {}) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                invalidateProxyQueue()
                runCatching {
                    val info = engine.applyStylePresetPro(presetName, groupName, additive)
                    val layers = engine.getLayers()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                    refreshLayerThumbnails(force = false)
                    showStatus("Motor stili uygulandı: '$presetName'", 2000L)
                    viewModelScope.launch(Dispatchers.Main) { onDone() }
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Stil uygulanamadı: ${translateEngineErrorTr(err)}", 4200L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun saveEngineStylePresetPro(name: String, groupName: String = "", onDone: () -> Unit = {}) {
        paintExecutor.execute {
            runCatching {
                engine.saveStylePresetPro(name, groupName)
                showStatus("Aktif katman stili kaydedildi: '$name'", 2200L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Stil kaydedilemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun resetEngineStylePresetsPro(onDone: () -> Unit = {}) {
        paintExecutor.execute {
            runCatching {
                engine.resetStylePresetsPro()
                showStatus("Stil kütüphanesi varsayılanlara sıfırlandı", 2000L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Stiller sıfırlanamadı: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun listStyleContoursAsync(onResult: (List<String>) -> Unit) {
        paintExecutor.execute {
            val out = mutableListOf<String>()
            runCatching {
                val root = org.json.JSONObject(engine.listStyleContoursJson())
                val arr = root.optJSONArray("contours")
                if (arr != null) {
                    for (i in 0 until arr.length()) {
                        val nm = arr.optJSONObject(i)?.optString("name", "")?.trim().orEmpty()
                        if (nm.isNotBlank()) out.add(nm)
                    }
                }
            }.onFailure { err ->
                showStatus("Kontur listesi okunamadı: ${translateEngineErrorTr(err)}", 4200L)
            }
            viewModelScope.launch(Dispatchers.Main) { onResult(out) }
        }
    }

    fun newStyleContourPro(name: String, curveKind: String, onDone: () -> Unit = {}) {
        paintExecutor.execute {
            runCatching {
                engine.newStyleContourPro(name, curveKind)
                showStatus("Özel kontur eklendi: '$name'", 2000L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Kontur eklenemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun deleteStyleContourPro(name: String, onDone: () -> Unit = {}) {
        paintExecutor.execute {
            runCatching {
                engine.deleteStyleContourPro(name)
                showStatus("Kontur silindi: '$name'", 1800L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Kontur silinemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun applySmartWarpPro(style: String, bend: Float, hDist: Float, vDist: Float, vertical: Boolean, interp: String = "bicubic") {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                invalidateProxyQueue()
                runCatching {
                    val info = engine.applySmartWarpPro(style, bend, hDist, vDist, vertical, interp)
                    val layers = engine.getLayers()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                    refreshLayerThumbnails(force = false)
                    showStatus("Tahribatsız Akıllı Nesne bükmesi uygulandı", 2400L)
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Akıllı bükme hatası (önce katmanı Akıllı Nesneye çevir): ${translateEngineErrorTr(err)}", 4200L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun setWarpGridSizePro(size: Int) {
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

    fun splitWarpGridPro(mode: String) {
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

    fun saveGradientPresetPro(name: String, stopsHex: List<String>, onDone: () -> Unit = {}) {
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

    fun applyGradientFillLayerPro(stopsHex: List<String>, style: String, angleDeg: Float, scalePct: Float = 100f, reverse: Boolean = false, onDone: () -> Unit = {}) {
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

    fun resetGradientPresetsPro(onDone: () -> Unit = {}) {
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

    fun renamePatternPro(patternId: String, newName: String, onDone: () -> Unit = {}) {
        if (patternId.isBlank() || newName.isBlank()) return
        paintExecutor.execute {
            runCatching {
                engine.renamePatternPro(patternId, newName.trim())
                showStatus("Desen yeniden adlandırıldı: '${newName.trim()}'", 2000L)
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Desen yeniden adlandırılamadı: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun deleteSwatchPro(swatchName: String, groupName: String, onDone: () -> Unit = {}) {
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

    fun renameSwatchGroupPro(groupName: String, newName: String, onDone: () -> Unit = {}) {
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

    fun resetSwatchesPro(onDone: () -> Unit = {}) {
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

    fun refreshActiveSmartFilters() {
        paintExecutor.execute {
            runCatching {
                val list = engine.getActiveSmartFilters()
                _uiState.update { it.copy(activeSmartFilters = list) }
            }
        }
    }

    fun newSmartObjectViaCopy() {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
            runCatching {
                val info = engine.newSmartObjectViaCopy()
                val layers = engine.getLayers()
                val sfs = engine.getActiveSmartFilters()
                _uiState.update { it.copy(docInfo = info, layers = layers, activeSmartFilters = sfs, isBusy = false) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Bağımsız Akıllı Nesne kopyalandı", 1800L)
            }.onFailure { err ->
                _uiState.update { it.copy(isBusy = false) }
                showStatus("Kopyalama hatası: ${translateEngineErrorTr(err)}", 2600L)
            }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun replaceSmartObjectContentsFromUri(context: Context, uri: Uri) {
        viewModelScope.launch(Dispatchers.IO) {
            _uiState.update { it.copy(isBusy = true) }
            try {
                runCatching {
                    val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                        ?: error("Görsel okunamadı")
                    val mime = context.contentResolver.getType(uri).orEmpty().lowercase()
                    val ext = when {
                        mime.contains("jpeg") || mime.contains("jpg") -> "jpg"
                        mime.contains("webp") -> "webp"
                        else -> "png"
                    }
                    val (info, layers, sfs) = runOnEngineBlocking {
                        val i = engine.replaceSmartObjectContentsBytes(bytes, ext)
                        val l = engine.getLayers()
                        val sf = engine.getActiveSmartFilters()
                        NativeSurfaceBridge.nativeRenderFrame()
                        Triple(i, l, sf)
                    }
                    _uiState.update { it.copy(docInfo = info, layers = layers, activeSmartFilters = sfs, isBusy = false) }
                    refreshLayerThumbnails(force = false)
                    showStatus("Akıllı Nesne içeriği değiştirildi", 1800L)
                }.onFailure { err ->
                    showStatus("İçerik değiştirme hatası: ${translateEngineErrorTr(err)}", 2800L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun setSmartFilterVisible(index: UInt, visible: Boolean) {
        paintExecutor.execute {
            runCatching {
                val info = engine.setSmartFilterVisible(index, visible)
                val layers = engine.getLayers()
                val sfs = engine.getActiveSmartFilters()
                _uiState.update { it.copy(docInfo = info, layers = layers, activeSmartFilters = sfs) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
            }.onFailure { err ->
                showStatus("Akıllı filtre hatası: ${translateEngineErrorTr(err)}", 2400L)
            }
        }
    }

    fun deleteSmartFilter(index: UInt) {
        paintExecutor.execute {
            runCatching {
                val info = engine.deleteSmartFilter(index)
                val layers = engine.getLayers()
                val sfs = engine.getActiveSmartFilters()
                _uiState.update { it.copy(docInfo = info, layers = layers, activeSmartFilters = sfs) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Akıllı filtre silindi", 1400L)
            }.onFailure { err ->
                showStatus("Silme hatası: ${translateEngineErrorTr(err)}", 2400L)
            }
        }
    }

    fun moveSmartFilter(fromIndex: UInt, toIndex: UInt) {
        paintExecutor.execute {
            runCatching {
                val info = engine.moveSmartFilter(fromIndex, toIndex)
                val sfs = engine.getActiveSmartFilters()
                _uiState.update { it.copy(docInfo = info, activeSmartFilters = sfs) }
                NativeSurfaceBridge.nativeRenderFrame()
            }.onFailure { err ->
                showStatus("Sıralama hatası: ${translateEngineErrorTr(err)}", 2400L)
            }
        }
    }

    fun clearSmartFilters() {
        paintExecutor.execute {
            runCatching {
                val info = engine.clearSmartFilters()
                val layers = engine.getLayers()
                _uiState.update { it.copy(docInfo = info, layers = layers, activeSmartFilters = emptyList()) }
                NativeSurfaceBridge.nativeRenderFrame()
                refreshLayerThumbnails(force = false)
                showStatus("Tüm akıllı filtreler temizlendi", 1600L)
            }.onFailure { err ->
                showStatus("Temizleme hatası: ${translateEngineErrorTr(err)}", 2400L)
            }
        }
    }

    // =========================================================================
    // v2.9.34 — PARÇA 6: Çoklu Belge Sekmeleri, Dışa Aktarma Şablonları,
    // Son Tuval Boyutları, Gelişmiş Geçmiş/Anlık Görüntü & İptal Edilebilir İşler
    // =========================================================================

    private fun parseOpenDocumentsLocked(): List<OpenDocumentTab> {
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

    fun refreshOpenDocuments() {
        paintExecutor.execute {
            val docs = parseOpenDocumentsLocked()
            _uiState.update { it.copy(openDocuments = docs) }
        }
    }

    fun switchDocumentTabPro(index: Int) {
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
                    refreshLayerThumbnails(force = true)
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

    fun closeDocumentTabPro(index: Int) {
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
                    refreshLayerThumbnails(force = true)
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

    fun newDocumentTabPro(name: String, width: Int, height: Int, bgMode: String = "white") {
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
                    refreshLayerThumbnails(force = true)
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

    fun listExportPresetsAsync(onResult: (List<ExportPresetItem>) -> Unit) {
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

    fun saveExportPresetPro(name: String, format: String, quality: Int, scalePct: Int, onDone: () -> Unit = {}) {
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

    fun renameExportPresetPro(name: String, newName: String, onDone: () -> Unit = {}) {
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

    fun deleteExportPresetPro(name: String, onDone: () -> Unit = {}) {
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

    fun listRecentCanvasSizesAsync(onResult: (List<RecentCanvasSize>) -> Unit) {
        paintExecutor.execute {
            val list = runCatching {
                val raw = engine.listRecentCanvasSizesJson()
                val arr = org.json.JSONObject(raw).optJSONArray("recent") ?: return@runCatching emptyList()
                buildList {
                    for (i in 0 until arr.length()) {
                        val o = arr.optJSONObject(i) ?: continue
                        val w = o.optInt("width", 0)
                        val h = o.optInt("height", 0)
                        if (w >= 16 && h >= 16) {
                            add(
                                RecentCanvasSize(
                                    width = w,
                                    height = h,
                                    dpi = o.optDouble("resolution", 72.0).toInt().coerceAtLeast(36),
                                    bgMode = o.optString("background", "white")
                                )
                            )
                        }
                    }
                }
            }.onFailure { err ->
                showStatus("Son tuval boyutları yüklenemedi: ${translateEngineErrorTr(err)}", 4200L)
            }.getOrDefault(emptyList())
            viewModelScope.launch(Dispatchers.Main) { onResult(list) }
        }
    }

    fun recordRecentCanvasSizePro(width: Int, height: Int, dpi: Float = 72f, bgMode: String = "white") {
        paintExecutor.execute {
            runCatching {
                engine.recordRecentCanvasSizePro(width.toUInt(), height.toUInt(), dpi, bgMode)
            }.onFailure { err ->
                showStatus("Son tuval boyutu kaydedilemedi: ${translateEngineErrorTr(err)}", 4200L)
            }
        }
    }

    fun renameDocumentPresetPro(name: String, newName: String, onDone: () -> Unit = {}) {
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

    fun renameHistorySnapshotPro(snapshotId: ULong, newName: String) {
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

    fun deleteHistoryStatePro(stateIndex: Int? = null) {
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

    fun newDocumentFromHistoryPro(stateIndex: Int? = null, name: String = "", onDone: () -> Unit = {}) {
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
                    refreshLayerThumbnails(force = true)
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

    fun clearHistoryStatesPro() {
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

    fun cancelActiveJobsPro() {
        val wasBusy = _uiState.value.isBusy || pendingProxyJob.get() != null
        invalidateProxyQueue()
        // Lock-free instant cancel — NEVER queues behind paintExecutor or waits for engine mutex!
        runCatching { engine.requestCancelPro() }
        _uiState.update { it.copy(isBusy = false) }
        viewModelScope.launch(Dispatchers.Default) {
            val raw = runCatching { engine.cancelActiveJobsPro(null) }.getOrNull()
            val cancelledCount = runCatching {
                raw?.let { org.json.JSONObject(it).optInt("cancelled", 0) } ?: 0
            }.getOrDefault(0)
            if (wasBusy || cancelledCount > 0) {
                showActionHud("İşlem iptal edildi")
            }
        }
    }

    // =========================================================================
    // v2.9.36 — PARÇA 7: Font Favorileri, Yüzen Seçim (Float/Drop) & Motor Araç Şablonları
    // =========================================================================

    fun listFavoriteFontsAsync(onResult: (Set<String>) -> Unit) {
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

    fun toggleFavoriteFontPro(family: String, onUpdated: (Set<String>) -> Unit = {}) {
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

    fun floatSelectionPro(copy: Boolean, dx: Int = 24, dy: Int = 24) {
        invalidateProxyQueue()
        dismissCompareOriginal()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.floatSelectionPro(copy, dx, dy)
                    val layers = engine.getLayers()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    val selBounds = runCatching { engine.getSelectionBounds() }.getOrNull()
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update {
                        it.copy(
                            docInfo = info,
                            layers = layers,
                            allLayerBounds = bounds,
                            selectionBounds = selBounds,
                            isBusy = false
                        )
                    }
                    refreshLayerThumbnails(force = false)
                    showActionHud(if (copy) "Seçim kopyalanıp yüzdürüldü" else "Seçim yüzdürüldü")
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Seçim yüzdürülemedi: ${translateEngineErrorTr(err)}", 3800L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun dropFloatingSelectionPro() {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.dropFloatingSelectionPro()
                    val layers = engine.getLayers()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    val selBounds = runCatching { engine.getSelectionBounds() }.getOrNull()
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update {
                        it.copy(
                            docInfo = info,
                            layers = layers,
                            allLayerBounds = bounds,
                            selectionBounds = selBounds,
                            isBusy = false
                        )
                    }
                    refreshLayerThumbnails(force = false)
                    showActionHud("Yüzen seçim sabitlendi")
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Yüzen seçim sabitlenemedi: ${translateEngineErrorTr(err)}", 3800L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun listCloneSourcesAsync(onResult: (List<CloneSourceSlotInfo>) -> Unit) {
        paintExecutor.execute {
            val list = runCatching {
                val raw = engine.listCloneSourcesJson()
                val root = org.json.JSONObject(raw)
                val activeIdx = root.optInt("active", _uiState.value.cloneSlot)
                val arr = root.optJSONArray("sources") ?: return@runCatching emptyList()
                buildList {
                    for (i in 0 until arr.length()) {
                        val o = arr.optJSONObject(i) ?: continue
                        val scArr = o.optJSONArray("scale")
                        val scX = scArr?.optDouble(0, 100.0)?.toInt() ?: o.optDouble("width", 100.0).toInt()
                        val rot = o.optDouble("rotation", 0.0).toInt()
                        val hasOff = !o.isNull("offset") || scX != 100 || rot != 0 || o.optBoolean("flipH", false) || o.optBoolean("flipV", false)
                        add(
                            CloneSourceSlotInfo(
                                index = i,
                                hasOffset = hasOff,
                                scaleX = scX.coerceIn(10, 400),
                                rotationDeg = rot.coerceIn(-180, 180),
                                isActive = i == activeIdx
                            )
                        )
                    }
                }
            }.onFailure { err ->
                showStatus("Klon kaynakları okunamadı: ${translateEngineErrorTr(err)}", 3600L)
            }.getOrDefault(emptyList())
            viewModelScope.launch(Dispatchers.Main) { onResult(list) }
        }
    }

    fun listToolPresetsAsync(toolFilter: String = "", onResult: (List<ToolPresetItem>) -> Unit) {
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

    fun selectToolPresetPro(presetName: String, onSynced: ((org.json.JSONObject) -> Unit)? = null) {
        paintExecutor.execute {
            runCatching {
                val raw = engine.selectToolPresetPro(presetName)
                val obj = org.json.JSONObject(raw)
                val toolStr = obj.optString("tool", "").lowercase()
                val mappedTool = when (toolStr) {
                    "brush" -> ActiveTool.BRUSH
                    "eraser" -> ActiveTool.ERASER
                    "pencil" -> ActiveTool.PENCIL
                    "mixerbrush", "mixer_brush" -> ActiveTool.MIXER_BRUSH
                    else -> null
                }
                val brushRaw = runCatching { engine.getBrushSettingsJson() }.getOrNull()
                val brushObj = if (!brushRaw.isNullOrBlank()) {
                    runCatching { org.json.JSONObject(brushRaw) }.getOrNull()
                } else {
                    obj.optJSONObject("options")?.optJSONObject("brush")
                }
                if (brushObj != null) {
                    syncBrushUiFromJson(brushObj)
                }
                if (mappedTool != null) {
                    _uiState.update { it.copy(activeTool = mappedTool) }
                }
                showActionHud("Araç şablonu: $presetName")
                if (onSynced != null && brushObj != null) {
                    viewModelScope.launch(Dispatchers.Main) { onSynced(brushObj) }
                }
            }.onFailure { err ->
                showStatus("Araç şablonu uygulanamadı: ${translateEngineErrorTr(err)}", 3800L)
            }
        }
    }

    fun saveToolPresetPro(name: String, tool: String = "brush", onDone: () -> Unit = {}) {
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

    fun renameToolPresetPro(name: String, newName: String, onDone: () -> Unit = {}) {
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

    fun deleteToolPresetPro(name: String, onDone: () -> Unit = {}) {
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

    fun resetToolPresetsPro(onDone: () -> Unit = {}) {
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

    // =========================================================================
    // v2.9.38 — PARÇA 8: Belge Notları, Değişkenler & Gelişmiş Kanallar / Trap
    // =========================================================================

    fun listNotesAsync(onResult: (List<NoteItem>) -> Unit) {
        paintExecutor.execute {
            val list = runCatching {
                val raw = engine.listNotesJson()
                val arr = org.json.JSONObject(raw).optJSONArray("notes") ?: return@runCatching emptyList()
                buildList {
                    for (i in 0 until arr.length()) {
                        val o = arr.optJSONObject(i) ?: continue
                        add(NoteItem(o.optInt("index", i), o.optString("text", ""), o.optString("author", "")))
                    }
                }
            }.onFailure { err ->
                showStatus("Notlar yüklenemedi: ${translateEngineErrorTr(err)}", 3600L)
            }.getOrDefault(emptyList())
            viewModelScope.launch(Dispatchers.Main) { onResult(list) }
        }
    }

    fun addNotePro(x: Float, y: Float, text: String, author: String, colorHex: String, onDone: () -> Unit = {}) {
        paintExecutor.execute {
            runCatching {
                engine.addNotePro(x, y, text, author, colorHex)
                NativeSurfaceBridge.nativeRenderFrame()
                showActionHud("Belge notu eklendi")
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Not eklenemedi: ${translateEngineErrorTr(err)}", 3600L)
            }
        }
    }

    fun updateNotePro(index: Int, text: String, author: String, colorHex: String, onDone: () -> Unit = {}) {
        paintExecutor.execute {
            runCatching {
                engine.updateNotePro(index.toUInt(), text, author, colorHex)
                NativeSurfaceBridge.nativeRenderFrame()
                showActionHud("Not güncellendi")
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Not güncellenemedi: ${translateEngineErrorTr(err)}", 3600L)
            }
        }
    }

    fun deleteNotePro(index: Int?, onDone: () -> Unit = {}) {
        paintExecutor.execute {
            runCatching {
                engine.deleteNotePro(index?.toUInt())
                NativeSurfaceBridge.nativeRenderFrame()
                showActionHud(if (index == null) "Tüm notlar temizlendi" else "Not silindi")
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Not silinemedi: ${translateEngineErrorTr(err)}", 3600L)
            }
        }
    }

    fun listVariablesAsync(onResult: (List<VariableDefItem>, List<String>) -> Unit) {
        paintExecutor.execute {
            var defs = emptyList<VariableDefItem>()
            var sets = emptyList<String>()
            runCatching {
                val root = org.json.JSONObject(engine.listVariablesJson())
                val dArr = root.optJSONArray("defs")
                if (dArr != null) {
                    defs = buildList {
                        for (i in 0 until dArr.length()) {
                            val o = dArr.optJSONObject(i) ?: continue
                            add(VariableDefItem(o.optString("name", ""), o.optString("type", "textReplacement")))
                        }
                    }
                }
                val sArr = root.optJSONArray("dataSets")
                if (sArr != null) {
                    sets = buildList {
                        for (i in 0 until sArr.length()) {
                            val o = sArr.optJSONObject(i) ?: continue
                            val nm = o.optString("name", "")
                            if (nm.isNotEmpty()) add(nm)
                        }
                    }
                }
            }.onFailure { err ->
                showStatus("Değişkenler yüklenemedi: ${translateEngineErrorTr(err)}", 3600L)
            }
            viewModelScope.launch(Dispatchers.Main) { onResult(defs, sets) }
        }
    }

    fun defineVariablePro(varName: String, layerId: ULong, varType: String, onDone: () -> Unit = {}) {
        paintExecutor.execute {
            runCatching {
                engine.defineVariablePro(varName, layerId, varType)
                showActionHud("Değişken tanımlandı: $varName")
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Değişken tanımlanamadı: ${translateEngineErrorTr(err)}", 3600L)
            }
        }
    }

    fun saveVariableDatasetPro(datasetName: String, varName: String, kind: String, value: String, onDone: () -> Unit = {}) {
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

    fun applyVariableDatasetPro(datasetName: String) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.applyVariableDatasetPro(datasetName)
                    val layers = engine.getLayers()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                    refreshLayerThumbnails(force = false)
                    showActionHud("Veri kümesi uygulandı: $datasetName")
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Veri kümesi uygulanamadı: ${translateEngineErrorTr(err)}", 3600L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun listChannelsAsync(onResult: (List<ChannelItem>) -> Unit) {
        paintExecutor.execute {
            val list = runCatching {
                val root = org.json.JSONObject(engine.listChannelsJson())
                buildList {
                    val comps = root.optJSONArray("colors") ?: root.optJSONArray("components") ?: root.optJSONArray("channels")
                    if (comps != null) {
                        for (i in 0 until comps.length()) {
                            val o = comps.optJSONObject(i) ?: continue
                            val nm = o.optString("name", "")
                            if (nm.isBlank()) continue
                            val rawKind = o.optString("kind", "")
                            val kind = if (rawKind.isBlank()) "Renk Kanalı" else rawKind
                            val del = kind.equals("alpha", true) || kind.equals("spot", true) || o.optBoolean("alpha", false)
                            add(ChannelItem(nm, kind, o.optBoolean("visible", true), del))
                        }
                    }
                    val alphas = root.optJSONArray("alpha") ?: root.optJSONArray("extra")
                    if (alphas != null) {
                        for (i in 0 until alphas.length()) {
                            val o = alphas.optJSONObject(i) ?: continue
                            val nm = o.optString("name", "")
                            if (nm.isBlank()) continue
                            val isSpot = !o.isNull("spot")
                            val k = if (isSpot) "Spot Kanal" else "Alfa Kanalı"
                            add(ChannelItem(nm, k, o.optBoolean("visible", false), true))
                        }
                    }
                }
            }.onFailure { err ->
                showStatus("Kanallar yüklenemedi: ${translateEngineErrorTr(err)}", 3600L)
            }.getOrDefault(emptyList())
            viewModelScope.launch(Dispatchers.Main) { onResult(list) }
        }
    }

    fun newAlphaChannelPro(name: String, fromSelection: Boolean, onDone: () -> Unit = {}) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.newAlphaChannelPro(name, fromSelection)
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, isBusy = false) }
                    showActionHud("Alfa kanalı oluşturuldu")
                    viewModelScope.launch(Dispatchers.Main) { onDone() }
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Alfa kanalı oluşturulamadı: ${translateEngineErrorTr(err)}", 3600L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun newSpotChannelPro(name: String, colorHex: String, solidity: Float, onDone: () -> Unit = {}) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.newSpotChannelPro(name, colorHex, solidity)
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, isBusy = false) }
                    showActionHud("Spot kanal oluşturuldu")
                    viewModelScope.launch(Dispatchers.Main) { onDone() }
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Spot kanal oluşturulamadı: ${translateEngineErrorTr(err)}", 3600L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun deleteChannelPro(name: String, onDone: () -> Unit = {}) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.deleteChannelPro(name)
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, isBusy = false) }
                    showActionHud("Kanal silindi: $name")
                    viewModelScope.launch(Dispatchers.Main) { onDone() }
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Kanal silinemedi: ${translateEngineErrorTr(err)}", 3600L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun toggleChannelVisiblePro(name: String, onDone: () -> Unit = {}) {
        paintExecutor.execute {
            runCatching {
                val info = engine.toggleChannelVisiblePro(name)
                NativeSurfaceBridge.nativeRenderFrame()
                _uiState.update { it.copy(docInfo = info) }
                viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Kanal görünürlüğü değiştirilemedi: ${translateEngineErrorTr(err)}", 3600L)
            }
        }
    }

    fun saveSelectionAsChannelPro(name: String, onDone: () -> Unit = {}) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.saveSelectionAsChannelPro(name)
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, isBusy = false) }
                    showActionHud("Seçim kanala kaydedildi")
                    viewModelScope.launch(Dispatchers.Main) { onDone() }
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Seçim kaydedilemedi: ${translateEngineErrorTr(err)}", 3600L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun loadChannelAsSelectionPro(name: String, invert: Boolean) {
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.loadChannelAsSelectionPro(name, invert)
                    val selBounds = runCatching { engine.getSelectionBounds() }.getOrNull()
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, selectionBounds = selBounds, isBusy = false) }
                    showActionHud("Kanal seçim olarak yüklendi: $name")
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Kanal yüklenemedi: ${translateEngineErrorTr(err)}", 3600L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun splitChannelsPro(onDone: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.splitChannelsPro()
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
                    refreshLayerThumbnails(force = true)
                    showActionHud("Kanallar ayrı sekmelere bölündü")
                    viewModelScope.launch(Dispatchers.Main) { onDone() }
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Kanallar bölünemedi: ${translateEngineErrorTr(err)}", 3800L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun convertMultichannelPro(onDone: () -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.convertMultichannelPro()
                    val layers = engine.getLayers()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                    refreshLayerThumbnails(force = true)
                    showActionHud("Çoklu Kanal (Multichannel) moduna geçildi")
                    viewModelScope.launch(Dispatchers.Main) { onDone() }
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Çoklu Kanal dönüşümü başarısız: ${translateEngineErrorTr(err)}", 3800L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun dismissPaintRecoveryHint() {
        _uiState.update { it.copy(paintRecoveryHint = null) }
    }

    fun triggerPaintRecoveryHint(reason: String) {
        _uiState.update { it.copy(paintRecoveryHint = reason) }
    }

    fun applyPaintEraserStroke(samples: List<StrokeSample>) {
        if (samples.isEmpty()) return
        invalidateProxyQueue()
        val s = _uiState.value
        _uiState.update { it.copy(isBusy = true, paintRecoveryHint = null) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.applyPaintEraserStroke(samples, s.brushSize, s.brushHardness, s.brushOpacity)
                    val layers = engine.getLayers()
                    val bounds = runCatching { engine.getAllLayerBounds() }.getOrElse { _uiState.value.allLayerBounds }
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers, allLayerBounds = bounds, isBusy = false) }
                    refreshLayerThumbnails(force = false)
                }.onFailure { err ->
                    val msg = translateEngineErrorTr(err)
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            paintRecoveryHint = if (msg.contains("kilitli", true) || msg.contains("raster", true)) msg else it.paintRecoveryHint
                        )
                    }
                    showStatus("Boya silgisi uygulanamadı: $msg", 3600L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun applyTrapPro(widthPx: Int) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.applyTrapPro(widthPx.coerceIn(1, 20).toUInt())
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, isBusy = false) }
                    showActionHud("CMYK Trap uygulandı (${widthPx}px)")
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Trap uygulanamadı (CMYK modu gerekli): ${translateEngineErrorTr(err)}", 4200L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    // ==================== v2.9.41 MOBILE PACK 1: RESELECT, LUMINOSITY, LAYER VIA CUT, COPY MERGED, DEFINE BRUSH ====================

    fun reselectPro() {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val b = engine.reselectPro()
                    val info = runCatching { engine.getDocumentInfo() }.getOrNull()
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info ?: it.docInfo, selectionBounds = b, isBusy = false) }
                    showActionHud("Son seçim geri getirildi")
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Geri getirilecek önceki seçim bulunamadı: ${translateEngineErrorTr(err)}", 3000L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun loadLuminositySelectionPro() {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val b = engine.loadLuminositySelectionPro()
                    val info = runCatching { engine.getDocumentInfo() }.getOrNull()
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info ?: it.docInfo, selectionBounds = b, isBusy = false) }
                    showActionHud("Işıklılık (parlak alanlar) seçildi")
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Işıklılık seçimi alınamadı: ${translateEngineErrorTr(err)}", 3200L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun layerViaCutPro() {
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
                            selectionBounds = null,
                            isBusy = false
                        )
                    }
                    refreshLayerThumbnails(force = true)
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

    // =========================================================================
    // v2.9.79 Seç & Maskele Uzmanlaştırma Parça 2 — Vektör Maske, Yol/Şekil, Maske Zinciri/Aktarım
    // =========================================================================

    fun vectorMaskActionPro(action: String, onDone: (() -> Unit)? = null) {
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

    fun editVectorMaskPropsPro(densityPct: Float, featherPx: Float) {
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

    fun getVectorMaskInfoAsync(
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

    fun selectionToWorkPathPro(tolerancePx: Float = 2f) {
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

    fun selectionToShapeLayerPro(tolerancePx: Float = 2f) {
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

    fun toggleLayerMaskLinkedPro() {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.toggleLayerMaskLinkedPro()
                    val layers = engine.getLayers()
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                    showActionHud("Maske zinciri değiştirildi")
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Maske zincir hatası: ${translateEngineErrorTr(err)}", 3400L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    fun moveLayerMaskToPro(targetLayerId: ULong, copy: Boolean) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val info = engine.moveLayerMaskToPro(targetLayerId, copy)
                    val layers = engine.getLayers()
                    NativeSurfaceBridge.nativeRenderFrame()
                    _uiState.update { it.copy(docInfo = info, layers = layers, isBusy = false) }
                    refreshLayerThumbnails(force = true)
                    showActionHud(if (copy) "Maske hedef katmana kopyalandı" else "Maske hedef katmana taşındı")
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Maske aktarım hatası: ${translateEngineErrorTr(err)}", 3400L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    // =========================================================================
    // v2.9.81 Çiz & Rötuş Uzmanlaştırma Parça 1 (Motor — 0 isBusy, 0 nativeRenderFrame)
    // =========================================================================

    fun mixerBrushLoadColorPro(colorHex: String? = null) {
        paintExecutor.execute {
            runCatching {
                engine.mixerBrushLoadColorPro(colorHex)
                showActionHud("Karıştırıcı fırçaya boya yüklendi")
            }.onFailure { err ->
                showStatus("Karıştırıcı boya yükleme hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
        }
    }

    fun mixerBrushLoadFromCanvasPro(x: Float, y: Float, sampleAllLayers: Boolean = true) {
        paintExecutor.execute {
            runCatching {
                engine.mixerBrushLoadFromCanvasPro(x, y, sampleAllLayers)
                showActionHud("Tuvalden boya alındı")
            }.onFailure { err ->
                showStatus("Tuvalden boya alma hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
        }
    }

    fun mixerBrushCleanPro() {
        paintExecutor.execute {
            runCatching {
                engine.mixerBrushCleanPro()
                showActionHud("Karıştırıcı fırça temizlendi")
            }.onFailure { err ->
                showStatus("Fırça temizleme hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
        }
    }

    fun mixerBrushSampleStrokePro(samples: List<StrokeSample>, size: Float, sampleAllLayers: Boolean = true) {
        if (samples.isEmpty()) return
        paintExecutor.execute {
            runCatching {
                engine.mixerBrushSampleStrokePro(samples, size, sampleAllLayers)
                showActionHud("Fırça dokusu tuvalden örneklendi")
            }.onFailure { err ->
                showStatus("Karıştırıcı örnekleme hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
        }
    }

    fun mixerBrushTogglePro(setting: String, on: Boolean? = null, onResult: ((Boolean) -> Unit)? = null) {
        paintExecutor.execute {
            runCatching {
                val nextVal = engine.mixerBrushTogglePro(setting, on)
                if (onResult != null) {
                    viewModelScope.launch(Dispatchers.Main) { onResult(nextVal) }
                }
            }.onFailure { err ->
                showStatus("Karıştırıcı ayar hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
        }
    }

    fun saveBrushPresetPro(
        name: String,
        captureSize: Boolean = true,
        toolSettings: Boolean = true,
        captureColor: Boolean = false,
        onDone: (() -> Unit)? = null
    ) {
        paintExecutor.execute {
            runCatching {
                engine.saveBrushPresetPro(name, captureSize, toolSettings, captureColor)
                showActionHud("Fırça önayarı kaydedildi: $name")
                if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Fırça kaydetme hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
        }
    }

    fun updateBrushPresetPro(name: String? = null, onDone: (() -> Unit)? = null) {
        paintExecutor.execute {
            runCatching {
                engine.updateBrushPresetPro(name)
                showActionHud("Fırça önayarı güncellendi")
                if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Fırça güncelleme hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
        }
    }

    fun renameBrushPresetPro(name: String, newName: String, onDone: (() -> Unit)? = null) {
        paintExecutor.execute {
            runCatching {
                engine.renameBrushPresetPro(name, newName)
                showActionHud("Fırça yeniden adlandırıldı: $newName")
                if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Fırça adlandırma hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
        }
    }

    fun deleteBrushPresetPro(name: String, onDone: (() -> Unit)? = null) {
        paintExecutor.execute {
            runCatching {
                engine.deleteBrushPresetPro(name)
                showActionHud("Fırça önayarı silindi")
                if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Fırça silme hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
        }
    }

    fun moveBrushPresetPro(
        name: String,
        targetGroup: String? = null,
        beforeName: String? = null,
        onDone: (() -> Unit)? = null
    ) {
        paintExecutor.execute {
            runCatching {
                engine.moveBrushPresetPro(name, targetGroup, beforeName)
                showActionHud("Fırça taşındı")
                if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Fırça taşıma hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
        }
    }

    fun brushPresetGroupActionPro(
        action: String,
        group: String,
        newNameOrTarget: String? = null,
        onDone: (() -> Unit)? = null
    ) {
        paintExecutor.execute {
            runCatching {
                engine.brushPresetGroupActionPro(action, group, newNameOrTarget)
                showActionHud("Fırça grubu güncellendi")
                if (onDone != null) viewModelScope.launch(Dispatchers.Main) { onDone() }
            }.onFailure { err ->
                showStatus("Fırça grubu hatası: ${translateEngineErrorTr(err)}", 3200L)
            }
        }
    }

    fun getBrushSettingsJsonAsync(onResult: (String) -> Unit) {
        paintExecutor.execute {
            runCatching {
                val json = engine.getBrushSettingsJson()
                viewModelScope.launch(Dispatchers.Main) { onResult(json) }
            }.onFailure { err ->
                showStatus("Fırça okuma hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
        }
    }

    fun resetBrushSettingsPro(onResult: ((String) -> Unit)? = null) {
        paintExecutor.execute {
            runCatching {
                val json = engine.resetBrushSettingsPro()
                runCatching { org.json.JSONObject(json) }.getOrNull()?.let { obj ->
                    syncBrushUiFromJson(obj, clearPreset = true)
                }
                showActionHud("Fırça varsayılana sıfırlandı")
                if (onResult != null) viewModelScope.launch(Dispatchers.Main) { onResult(json) }
            }.onFailure { err ->
                showStatus("Fırça sıfırlama hatası: ${translateEngineErrorTr(err)}", 3000L)
            }
        }
    }

    // =========================================================================
    // v2.9.82 Çiz & Rötuş Uzmanlaştırma Parça 2 (Motor %100):
    // paint.gradient, gradient.fill.get/set/stop, pattern.export
    // =========================================================================

    fun paintGradientPro(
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

    fun getGradientFillJsonAsync(onResult: (String?) -> Unit) {
        paintExecutor.execute {
            val res = runCatching { engine.getGradientFillJson() }.getOrNull()
            viewModelScope.launch(Dispatchers.Main) { onResult(res) }
        }
    }

    fun setGradientFillPro(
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

    fun editGradientFillStopPro(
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

    fun exportPatternsPatPro(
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

    fun copyMergedToNewLayerPro() {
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
                            selectionBounds = null,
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

    private var stampBrushSeq = 0

    fun nextUniqueStampBrushName(base: String = "İmza Damga"): String {
        stampBrushSeq += 1
        val ts = java.text.SimpleDateFormat("HHmmss", java.util.Locale.US).format(java.util.Date())
        return "$base $ts-$stampBrushSeq"
    }

    fun defineBrushFromSelectionPro(name: String, onDefined: (String) -> Unit = {}) {
        invalidateProxyQueue()
        _uiState.update { it.copy(isBusy = true) }
        paintExecutor.execute {
            try {
                runCatching {
                    val savedName = engine.defineBrushFromSelectionPro(name)
                    val brushRaw = runCatching { engine.getBrushSettingsJson() }.getOrNull()
                    if (!brushRaw.isNullOrBlank()) {
                        runCatching { org.json.JSONObject(brushRaw) }.getOrNull()?.let { obj ->
                            syncBrushUiFromJson(obj, presetName = savedName, switchToBrush = true)
                        }
                    }
                    _uiState.update {
                        it.copy(
                            activeBrushPresetName = savedName,
                            isBusy = false
                        )
                    }
                    showActionHud("Fırça/damga oluşturuldu: $savedName")
                    viewModelScope.launch(Dispatchers.Main) { onDefined(savedName) }
                }.onFailure { err ->
                    _uiState.update { it.copy(isBusy = false) }
                    showStatus("Seçimden fırça oluşturulamadı: ${translateEngineErrorTr(err)}", 3400L)
                }
            } finally {
                _uiState.update { it.copy(isBusy = false) }
            }
        }
    }

    // ==================== v2.9.43 MOBILE PACK 2: COLOR BLINDNESS PROOF & SAVED PATHS ====================

    fun setColorBlindnessProofPro(mode: String) {
        paintExecutor.execute {
            runCatching {
                val active = engine.setColorBlindnessProofPro(mode)
                _uiState.update { it.copy(colorBlindnessMode = active) }
                NativeSurfaceBridge.nativeRenderFrame()
                val msg = when (active) {
                    "protanopia" -> "Renk körlüğü önizleme: Protanopi (Kırmızı-Yeşil)"
                    "deuteranopia" -> "Renk körlüğü önizleme: Döteranopi (Yeşil)"
                    else -> "Renk körlüğü önizleme kapatıldı"
                }
                showActionHud(msg)
            }.onFailure { err ->
                showStatus("Renk körlüğü önizleme ayarlanamadı: ${translateEngineErrorTr(err)}", 3200L)
            }
        }
    }

    fun listSavedPathsAsync(onResult: (List<String>) -> Unit) {
        paintExecutor.execute {
            val paths = runCatching { engine.listSavedPathsPro() }.getOrDefault(emptyList())
            viewModelScope.launch(Dispatchers.Main) { onResult(paths) }
        }
    }

    // ==================== v2.9.45 MOBILE PACK 3: DUPLICATE DOC, ISOLATE LAYER, RAM PURGE ====================

    fun duplicateDocumentPro(name: String = "", mergedOnly: Boolean = false) {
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
                    refreshLayerThumbnails(force = true)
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

    fun toggleIsolateActiveLayerPro() {
        paintExecutor.execute {
            runCatching {
                val ids = engine.toggleIsolateActiveLayerPro().toSet()
                _uiState.update { it.copy(isolatedLayerIds = ids) }
                showActionHud(if (ids.isEmpty()) "Tüm katmanlar gösteriliyor" else "Aktif katman izole edildi (${ids.size})")
            }.onFailure { err ->
                showStatus("Katman izole edilemedi: ${translateEngineErrorTr(err)}", 3000L)
            }
        }
    }

    fun updateBrushProEngineDynamics(
        smoothing: Float,
        pulledString: Boolean,
        roundness: Float,
        wetEdges: Boolean,
        noise: Boolean,
        hueJitter: Float,
        satJitter: Float,
        brightJitter: Float,
        dualEnabled: Boolean,
        dualSize: Float,
        dualScatter: Float
    ) {
        paintExecutor.execute {
            runCatching {
                engine.setBrushProEngineDynamics(
                    smoothing = smoothing.coerceIn(0f, 1f),
                    pulledString = pulledString,
                    roundness = roundness.coerceIn(0.05f, 1f),
                    wetEdges = wetEdges,
                    noise = noise,
                    hueJitter = hueJitter.coerceIn(0f, 1f),
                    saturationJitter = satJitter.coerceIn(0f, 1f),
                    brightnessJitter = brightJitter.coerceIn(0f, 1f),
                    dualBrushEnabled = dualEnabled,
                    dualBrushSize = dualSize.coerceIn(2f, 200f),
                    dualBrushScatter = dualScatter.coerceIn(0f, 5f)
                )
            }.onFailure { err ->
                showStatus("Fırça motoru güncellenemedi: ${translateEngineErrorTr(err)}", 2800L)
            }
        }
    }

    fun purgeHistoryRamPro() {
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
}
