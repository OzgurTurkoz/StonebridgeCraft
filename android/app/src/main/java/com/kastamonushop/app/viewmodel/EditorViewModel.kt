package com.kastamonushop.app.viewmodel

import android.graphics.Bitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.lifecycle.viewModelScope
import com.kastamonushop.app.bridge.NativeSurfaceBridge
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.kastamonushop_ffi.CafSamplingStrokeInput
import uniffi.kastamonushop_ffi.StrokeSample
import uniffi.kastamonushop_ffi.PuppetPinPoint
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.text.font.FontFamily
import uniffi.kastamonushop_ffi.SelectionBounds
import androidx.lifecycle.ViewModel
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import uniffi.kastamonushop_ffi.GalleryFilterMeta
import uniffi.kastamonushop_ffi.KastamonuEngine
import uniffi.kastamonushop_ffi.createKastamonuEngine
import uniffi.kastamonushop_ffi.engineVersionInfo
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

@RequiresOptIn(
    level = RequiresOptIn.Level.ERROR,
    message = "EditorViewModel dahili durumu/kuyrugu UI katmanindan dogrudan cagrilamaz; yalnizca viewmodel/ aksiyon dosyalarina ozeldir."
)
@Retention(AnnotationRetention.BINARY)
internal annotation class InternalEditorVmApi

@OptIn(InternalEditorVmApi::class)
class EditorViewModel : ViewModel() {

    @InternalEditorVmApi internal val engine: KastamonuEngine = createKastamonuEngine()

    private var statusAutoHideJob: Job? = null

    @InternalEditorVmApi internal val paintExecutor = Executors.newSingleThreadExecutor()
    @InternalEditorVmApi internal val auxExecutor = Executors.newSingleThreadExecutor()
    @InternalEditorVmApi internal val layerBoundsDirty = AtomicBoolean(true)

    @InternalEditorVmApi internal var lastLiveRenderMs = 0L

    @InternalEditorVmApi internal val pendingLock = Any()

    @InternalEditorVmApi internal val pendingSamples = ArrayList<StrokeSample>(64)

    @InternalEditorVmApi @Volatile
    internal var lastDispatchedSample: StrokeSample? = null

    @InternalEditorVmApi internal val drainScheduled = AtomicBoolean(false)

    // Coalesced live adjustment preview state
    @InternalEditorVmApi @Volatile
    internal var liveAdjustmentLayerId: ULong? = null

    @InternalEditorVmApi internal val pendingAdjParams = AtomicReference<String?>(null)

    @InternalEditorVmApi internal val adjDrainScheduled = AtomicBoolean(false)

    // Coalesced live pixel filter preview state
    @InternalEditorVmApi internal val pendingFilterUpdate = AtomicReference<Pair<String, String>?>(null)

    @InternalEditorVmApi internal val filterDrainScheduled = AtomicBoolean(false)

    // Coalesced layer opacity slider state
    @InternalEditorVmApi internal val pendingOpacityUpdate = AtomicReference<Pair<ULong, Float>?>(null)

    @InternalEditorVmApi internal val opacityDrainScheduled = AtomicBoolean(false)

    // Coalesced eyedropper sample state
    @InternalEditorVmApi internal val pendingSamplePt = AtomicReference<Pair<Float, Float>?>(null)

    @InternalEditorVmApi internal val sampleDrainScheduled = AtomicBoolean(false)

    // Prevents rapid Spot Healing swipes from piling up on paintExecutor
    @InternalEditorVmApi internal val spotHealInFlight = AtomicBoolean(false)
    @InternalEditorVmApi internal val directTransformInFlight = AtomicBoolean(false)

    @InternalEditorVmApi internal val _aiBgState = MutableStateFlow(AiBgRemoveUiState())
    val aiBgState: StateFlow<AiBgRemoveUiState> = _aiBgState.asStateFlow()
    @InternalEditorVmApi internal var aiBgJob: Job? = null
    @InternalEditorVmApi internal var aiSelectJob: Job? = null
    @InternalEditorVmApi internal var aiBgRawMask: com.kastamonushop.app.ai.AiRawMask? = null
    @InternalEditorVmApi internal var aiSubjectMaskCache: Pair<String, com.kastamonushop.app.ai.AiRawMask>? = null

    // Coalesced 60 FPS Exact Proxy Preview queue (100% WYSIWYG parity for all adjustments & filters)
    @InternalEditorVmApi internal sealed class ProxyJob {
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
            val sides: UInt,
            val rotationDeg: Float = 0f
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
            val keepAspect: Boolean,
            val rotationDeg: Float = 0f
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
        data class PuppetWarp(val pins: List<PuppetPinPoint>, val mode: String, val density: String, val expansion: Float, val includeMesh: Boolean = false) : ProxyJob()
        data class MeshWarp(val rect: List<Float>, val cols: Int, val rows: Int, val points: List<Float>, val interpolation: String = "bilinear") : ProxyJob()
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

    @InternalEditorVmApi internal data class StampedProxyJob(val gen: Long, val job: ProxyJob)

    @InternalEditorVmApi internal val proxyGeneration = java.util.concurrent.atomic.AtomicLong(0L)

    private val pendingProxyJob = AtomicReference<StampedProxyJob?>(null)

    @InternalEditorVmApi @Volatile
    internal var lastEnqueuedProxyJob: ProxyJob? = null

    @InternalEditorVmApi @Volatile internal var lastReplayProxyJob: ProxyJob? = null
    @InternalEditorVmApi @Volatile internal var lastLambdaProxyBlock: (() -> Unit)? = null
    private val proxyDrainScheduled = AtomicBoolean(false)

    @InternalEditorVmApi @Volatile
    internal var lastWandTapDoc: Pair<Float, Float>? = null

    @InternalEditorVmApi internal val pendingWandTol = AtomicReference<Float?>(null)

    @InternalEditorVmApi internal val wandTolDrainScheduled = AtomicBoolean(false)

    @InternalEditorVmApi internal val _activeLayerPreview = MutableStateFlow<Pair<SelectionBounds, ImageBitmap?>?>(null)

    val activeLayerPreview: StateFlow<Pair<SelectionBounds, ImageBitmap?>?> = _activeLayerPreview.asStateFlow()

    @InternalEditorVmApi internal val _liveTextPreviewBitmap = MutableStateFlow<ImageBitmap?>(null)
    @InternalEditorVmApi internal val _puppetMeshSegments = MutableStateFlow<List<Float>>(emptyList())
    val puppetMeshSegments: StateFlow<List<Float>> = _puppetMeshSegments.asStateFlow()

    val liveTextPreviewBitmap: StateFlow<ImageBitmap?> = _liveTextPreviewBitmap.asStateFlow()

    @InternalEditorVmApi @Volatile
    internal var currentSavedPhotoId: String? = null

    @InternalEditorVmApi @Volatile
    internal var currentSavedDisplayName: String? = null

    private val _layerThumbnails = MutableStateFlow<Map<ULong, ImageBitmap>>(emptyMap())

    val layerThumbnails: StateFlow<Map<ULong, ImageBitmap>> = _layerThumbnails.asStateFlow()

    @InternalEditorVmApi internal val _loupeBitmap = MutableStateFlow<ImageBitmap?>(null)

    val loupeBitmap: StateFlow<ImageBitmap?> = _loupeBitmap.asStateFlow()

    @InternalEditorVmApi internal val _cinemaThumbs = MutableStateFlow<List<ImageBitmap>>(emptyList())

    val cinemaThumbs: StateFlow<List<ImageBitmap>> = _cinemaThumbs.asStateFlow()

    @InternalEditorVmApi internal val _galleryThumbs = MutableStateFlow<List<ImageBitmap>>(emptyList())

    val galleryThumbs: StateFlow<List<ImageBitmap>> = _galleryThumbs.asStateFlow()

    @InternalEditorVmApi internal val _lightDistortThumbs = MutableStateFlow<List<ImageBitmap>>(emptyList())

    val lightDistortThumbs: StateFlow<List<ImageBitmap>> = _lightDistortThumbs.asStateFlow()

    @InternalEditorVmApi internal val _quickEffectThumbs = MutableStateFlow<Map<String, ImageBitmap>>(emptyMap())

    @InternalEditorVmApi internal var quickEffectThumbsJob: Job? = null

    val quickEffectThumbs: StateFlow<Map<String, ImageBitmap>> = _quickEffectThumbs.asStateFlow()

    @InternalEditorVmApi internal val _filterGalleryCatalog = MutableStateFlow<List<GalleryFilterMeta>>(emptyList())

    val filterGalleryCatalog: StateFlow<List<GalleryFilterMeta>> = _filterGalleryCatalog.asStateFlow()

    @InternalEditorVmApi internal val _filterGalleryThumbs = MutableStateFlow<Map<String, ImageBitmap>>(emptyMap())

    @InternalEditorVmApi internal var filterGalleryThumbsJob: Job? = null
    @InternalEditorVmApi internal var prewarmProxyJob: Job? = null
    @Volatile @InternalEditorVmApi internal var proxyBusyJob: Job? = null

    val filterGalleryThumbs: StateFlow<Map<String, ImageBitmap>> = _filterGalleryThumbs.asStateFlow()

    @InternalEditorVmApi internal val _filterGalleryThumbsLoading = MutableStateFlow(false)

    val filterGalleryThumbsLoading: StateFlow<Boolean> = _filterGalleryThumbsLoading.asStateFlow()

    data class StudioFontOption(
        val family: String,
        val displayName: String,
        val category: String,
        val composeFont: FontFamily
    )

    @InternalEditorVmApi internal val _studioFonts = MutableStateFlow<List<StudioFontOption>>(emptyList())

    val studioFonts: StateFlow<List<StudioFontOption>> = _studioFonts.asStateFlow()

    @InternalEditorVmApi @Volatile
    internal var fontsInitialized = false

    @InternalEditorVmApi internal val pendingLoupeReq = AtomicReference<Triple<Float, Float, Float>?>(null)

    @InternalEditorVmApi internal val loupeDrainScheduled = AtomicBoolean(false)

    @InternalEditorVmApi internal val _uiState = MutableStateFlow(
        EditorUiState(engineVersion = engineVersionInfo())
    )

    val uiState: StateFlow<EditorUiState> = _uiState.asStateFlow()

    init {
        refreshState()
        syncBrushToEngine()
    }

    private val thumbRefreshScheduled = java.util.concurrent.atomic.AtomicBoolean(false)

    @Volatile
    private var layersDrawerOpen: Boolean = false

    // Coalesced 60 FPS Liquify live drag state
    @InternalEditorVmApi internal val pendingLiquifyPt = AtomicReference<Pair<Float, Float>?>(null)

    @InternalEditorVmApi internal val liquifyDrainScheduled = AtomicBoolean(false)

    @InternalEditorVmApi internal val histogramRefreshPending = java.util.concurrent.atomic.AtomicBoolean(false)

    // --- Independent Active Layer Move / Scale / Rotate ---
    private var latestProxyJob: kotlinx.coroutines.Job? = null

    @InternalEditorVmApi internal val filterThumbCache = object : LinkedHashMap<String, ImageBitmap>(48, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, ImageBitmap>?): Boolean = size > 48
    }

    @InternalEditorVmApi internal val filterThumbRevision = java.util.concurrent.atomic.AtomicLong(0L)

    @InternalEditorVmApi internal fun invalidateFilterThumbCache() {
        filterThumbRevision.incrementAndGet()
        synchronized(filterThumbCache) {
            filterThumbCache.clear()
        }
        quickEffectThumbsJob?.cancel()
        _quickEffectThumbs.value = emptyMap()
        filterGalleryThumbsJob?.cancel()
        _filterGalleryThumbs.value = emptyMap()
        _filterGalleryThumbsLoading.value = false
    }

    private val pendingLambdaProxy = AtomicReference<Pair<Long, () -> Unit>?>(null)

    private val lambdaProxyDrainScheduled = AtomicBoolean(false)

    private var actionHudJob: kotlinx.coroutines.Job? = null

    @InternalEditorVmApi internal data class Tuple4<A, B, C, D>(val first: A, val second: B, val third: C, val fourth: D)

    @InternalEditorVmApi internal data class Quadruple(val a: Boolean, val b: Float, val c: Int, val d: Int)

    @InternalEditorVmApi internal var stampBrushSeq = 0

    @InternalEditorVmApi internal fun invalidateProxyQueue(): Long {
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

    @InternalEditorVmApi internal fun enqueueProxyJob(job: ProxyJob) {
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

    @InternalEditorVmApi internal fun executeAux(task: () -> Unit): Boolean =
        if (auxExecutor.isShutdown) false else try { auxExecutor.execute(task); true } catch (_: java.util.concurrent.RejectedExecutionException) { false }

    override fun onCleared() {
        super.onCleared()
        prewarmProxyJob?.cancel(); prewarmProxyJob = null
        proxyBusyJob?.cancel(); proxyBusyJob = null
        auxExecutor.shutdownNow()
        clearAiSessionCaches()
        com.kastamonushop.app.ai.AiRuntime.releaseSessions()
        paintExecutor.shutdown()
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

    fun setLayersDrawerOpen(open: Boolean) {
        layersDrawerOpen = open
        if (open) refreshLayerThumbnails(force = false, invalidateFilterThumbs = false)
    }

    fun refreshLayerThumbnails(
        force: Boolean = false,
        invalidateFilterThumbs: Boolean = true
    ) {
        if (invalidateFilterThumbs) {
            layerBoundsDirty.set(true)
            invalidateFilterThumbCache()
            schedulePrewarmProxyCache()
        }
        if (!force && !layersDrawerOpen) return
        if (!thumbRefreshScheduled.compareAndSet(false, true)) return
        val queued = executeAux {
            try {
                runCatching {
                    val layers = engine.getLayers()
                    val out = LinkedHashMap<ULong, ImageBitmap>(layers.size)
                    for (layer in layers) {
                        val thumb = runCatching { engine.getLayerThumbnail(layer.id, 88u) }
                            .onFailure { android.util.Log.w("EditorViewModel", "getLayerThumbnail failed", it) }.getOrNull() ?: continue
                        val w = thumb.width.toInt()
                        val h = thumb.height.toInt()
                        if (w > 0 && h > 0 && thumb.rgba.size >= w * h * 4) {
                            out[layer.id] = rgbaStraightToPremulBitmap(w, h, thumb.rgba).asImageBitmap()
                        }
                    }
                    _layerThumbnails.value = out
                }.onFailure { android.util.Log.w("EditorViewModel", "refreshLayerThumbnails failed", it) }
            } finally { thumbRefreshScheduled.set(false) }
        }
        if (!queued) thumbRefreshScheduled.set(false)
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

    @InternalEditorVmApi internal fun drainPendingWandTolerance() {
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

    fun beginProxyPreview(onPrewarmEngine: (() -> Unit)? = null) {
        runProxyBeginWithShield { gen ->
            engine.beginProxyPreview()
            if (gen == proxyGeneration.get()) onPrewarmEngine?.invoke()
        }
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
                        job.fillHex, job.strokeHex, job.strokeWidth, job.cornerRadius, job.sides, job.rotationDeg
                    )
                    is ProxyJob.ShapePreset -> engine.updateProxyShapePreset(
                        job.presetName, job.groupName, job.x0, job.y0, job.x1, job.y1,
                        job.fillHex, job.strokeHex, job.strokeWidth, job.keepAspect, job.rotationDeg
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
                    is ProxyJob.PuppetWarp -> {
                        val segs = engine.updateProxyPuppetWarpWithMesh(job.pins, job.mode, job.density, job.expansion, job.includeMesh)
                        if (job.includeMesh) _puppetMeshSegments.value = segs
                    }
                    is ProxyJob.MeshWarp -> engine.updateProxyMeshWarpFast(job.rect, job.cols.toUInt(), job.rows.toUInt(), job.points, job.interpolation)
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
            }.onFailure { err ->
                android.util.Log.w("EditorViewModel", "Proxy job failed: ${job::class.simpleName}", err)
            }
        }
    }

    fun endProxyPreview() {
        invalidateProxyQueue()
        proxyBusyJob?.cancel(); proxyBusyJob = null
        histogramRefreshPending.set(false)
        _liveTextPreviewBitmap.value = null
        _puppetMeshSegments.value = emptyList()
        _uiState.update {
            if (it.busyLabel == "Önizleme hazırlanıyor...") it.copy(liveTextBoundsDoc = null, isBusy = false, busyProgress = null, busyLabel = "İşleniyor...")
            else it.copy(liveTextBoundsDoc = null)
        }
        paintExecutor.execute {
            runCatching {
                engine.endProxyPreview()
                NativeSurfaceBridge.nativeRenderFrame()
            }
        }
    }

    private fun drainPendingLambdaProxy() {
        try {
            while (true) {
                val item = pendingLambdaProxy.getAndSet(null) ?: break
                if (item.first != proxyGeneration.get()) continue
                try {
                    item.second.invoke()
                } catch (t: Throwable) {
                    android.util.Log.w("EditorViewModel", "Proxy preview failed", t)
                }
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
    @InternalEditorVmApi internal fun launchLatestProxy(
        @Suppress("UNUSED_PARAMETER") conflateMs: Long = 0L,
        markDirty: Boolean = true,
        block: () -> Unit
    ) {
        if (markDirty) {
            _uiState.update { it.copy(proxyEditTick = it.proxyEditTick + 1L) }
        }
        lastLambdaProxyBlock = block
        lastReplayProxyJob = null
        val gen = proxyGeneration.get()
        pendingLambdaProxy.set(gen to block)
        if (lambdaProxyDrainScheduled.compareAndSet(false, true)) {
            paintExecutor.execute { drainPendingLambdaProxy() }
        }
    }

    fun showActionHud(msg: String, durationMs: Long = 1350L) {
        actionHudJob?.cancel()
        _uiState.update { it.copy(actionHudMessage = msg) }
        actionHudJob = viewModelScope.launch {
            kotlinx.coroutines.delay(durationMs)
            _uiState.update { it.copy(actionHudMessage = null) }
        }
    }

    @InternalEditorVmApi internal fun <T> runOnEngineBlocking(block: () -> T): T {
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

    @InternalEditorVmApi internal fun translateEngineErrorTr(err: Throwable?): String {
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
            "no layer below" in lo ->
                "Altta birleştirilecek katman yok. Çözüm: Üstteki bir katmanı seçip tekrar deneyin."
            "adjustment_requires_pixel_base_below" in lo ->
                "Ayarlama katmanlarını birleştirmek için altlarında bir görüntü katmanı gerekir."
            "cannot_merge_pixel_into_adjustment" in lo ->
                "Bu katman doğrudan ayarlama katmanıyla birleştirilemez. Önce alttaki ayarlama katmanını görüntüye birleştirin."
            "auto_align_needs_two_pixel_layers" in lo ->
                "Otomatik hizalama ve harmanlama için en az 2 görünür piksel katmanı gerekir."
            "degenerate_perspective_quad" in lo ->
                "Perspektif dörtgeni geçersiz (köşeler birbirini kesemez). Köşeleri açıp tekrar deneyin."
            "no active layer" in lo || "no layer" in lo ->
                "Aktif katman seçili değil. Çözüm: Üstteki Katmanlar düğmesinden düzenlemek istediğiniz katmana dokunun."
            "transparent" in lo || "alpha" in lo || "opaque" in lo ->
                "Aktif katmanda şeffaf alan yok. Çözüm: Önce Seç › AI Arka Plan Sil ile katmanın arka planını temizleyin."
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

    fun clearStatus() {
        statusAutoHideJob?.cancel()
        _uiState.update { it.copy(statusMessage = null) }
    }

    fun cancelActiveJobsPro() {
        val wasBusy = _uiState.value.isBusy || pendingProxyJob.get() != null
        invalidateProxyQueue()
        proxyBusyJob?.cancel(); proxyBusyJob = null
        cancelPrewarmProxyJob()
        // Lock-free instant cancel — NEVER queues behind paintExecutor or waits for engine mutex!
        runCatching { engine.requestCancelPro() }
        _uiState.update { it.copy(isBusy = false, busyProgress = null, busyLabel = "İşleniyor...") }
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

}
