package com.kastamonushop.app.viewmodel

import com.kastamonushop.app.data.QualityProfile
import com.kastamonushop.app.data.SavedPhotoItem
import uniffi.kastamonushop_ffi.DocumentInfo
import uniffi.kastamonushop_ffi.HistogramData
import uniffi.kastamonushop_ffi.LayerSummary
import uniffi.kastamonushop_ffi.LayerBoundsEntry
import uniffi.kastamonushop_ffi.SelectionBounds
import uniffi.kastamonushop_ffi.AbrBrushSummary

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
    SELECT_AI_ERASER,
    BUCKET,
    SHAPE_DRAW,
    SPLINE_CURVE,
    GRADIENT_DRAW,
    LASSO_FILL,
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
    val busyProgress: Float? = null,
    val busyLabel: String = "İşleniyor...",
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
