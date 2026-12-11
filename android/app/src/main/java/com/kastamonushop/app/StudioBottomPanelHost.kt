package com.kastamonushop.app

import androidx.compose.animation.togetherWith
import android.content.Context
import android.graphics.Color as AndroidColor
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.unit.dp
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel

internal class BottomPanelHostContext(
    val vm: EditorViewModel,
    val state: EditorUiState,
    val s: StudioSessionState,
    val context: Context,
    val activeColor: Color,
    val studioFonts: List<EditorViewModel.StudioFontOption>,
    val cinemaThumbs: List<ImageBitmap>,
    val galleryThumbs: List<ImageBitmap>,
    val lightDistortThumbs: List<ImageBitmap>,
    val dockScrollState: ScrollState,
    val drawScrollState: ScrollState,
    val selectScrollState: ScrollState,
    val adjustScrollState: ScrollState,
    val cropScrollState: ScrollState,
    val effectScrollState: ScrollState,
    val onImportFont: () -> Unit,
    val onImportXmp: () -> Unit,
    val onImportLut: () -> Unit,
    val onImportAbr: () -> Unit,
    val onPushCurveGpu: (Float, Float, Float, Float, Float) -> Unit,
    val onPushMirrorProxyPreview: (MirrorModeOption, Float) -> Unit,
    val onFitToSafeArea: (Int, BottomPanel) -> Unit,
    val onClearGpuPreview: () -> Unit,
    val onClearAdjustGpuPreviewOnly: () -> Unit,
    val onPushGpuTransformPreview: (Int, Boolean, Boolean) -> Unit,
    val onPickVpPasteImage: () -> Unit,
    val onPickPanoPhotos: () -> Unit,
    val onPickHdrPhotos: () -> Unit,
    val onExportGifRequest: () -> Unit,
    val onExportArtboardsPdf: () -> Unit,
    val onExportSvg: () -> Unit,
    val onPickFrameImage: () -> Unit,
    val onImportSwatches: () -> Unit,
    val onExportSwatches: () -> Unit,
    val onImportGrd: () -> Unit,
    val onImportPat: () -> Unit,
    val onExportPat: () -> Unit,
    val onImportAtn: () -> Unit,
    val onExportAtn: (String) -> Unit,
    val onImportAbrPro: () -> Unit,
    val onImportBrushImage: () -> Unit
)

@Composable
internal fun StudioBottomPanelHost(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    context: Context,
    studioFonts: List<EditorViewModel.StudioFontOption>,
    cinemaThumbs: List<ImageBitmap>,
    galleryThumbs: List<ImageBitmap>,
    lightDistortThumbs: List<ImageBitmap>,
    dockScrollState: ScrollState,
    drawScrollState: ScrollState,
    selectScrollState: ScrollState,
    adjustScrollState: ScrollState,
    cropScrollState: ScrollState,
    effectScrollState: ScrollState,
    onImportFont: () -> Unit,
    onImportXmp: () -> Unit,
    onImportLut: () -> Unit,
    onImportAbr: () -> Unit,
    onPushCurveGpu: (Float, Float, Float, Float, Float) -> Unit,
    onPushMirrorProxyPreview: (MirrorModeOption, Float) -> Unit,
    onFitToSafeArea: (Int, BottomPanel) -> Unit,
    onClearGpuPreview: () -> Unit,
    onClearAdjustGpuPreviewOnly: () -> Unit,
    onPushGpuTransformPreview: (Int, Boolean, Boolean) -> Unit,
    onPickVpPasteImage: () -> Unit = {},
    onPickPanoPhotos: () -> Unit = {},
    onPickHdrPhotos: () -> Unit = {},
    onExportGifRequest: () -> Unit = {},
    onExportArtboardsPdf: () -> Unit = {},
    onExportSvg: () -> Unit = {},
    onPickFrameImage: () -> Unit = {},
    onImportSwatches: () -> Unit = {},
    onExportSwatches: () -> Unit = {},
    onImportGrd: () -> Unit = {},
    onImportPat: () -> Unit = {},
    onExportPat: () -> Unit = {},
    onImportAtn: () -> Unit = {},
    onExportAtn: (String) -> Unit = {},
    onImportAbrPro: () -> Unit = {},
    onImportBrushImage: () -> Unit = {}
) {
    val activeColor = remember(state.colorHex) {
        runCatching { Color(AndroidColor.parseColor(state.colorHex)) }
            .getOrDefault(Color.Red)
    }
    val ctx = BottomPanelHostContext(
        vm = vm,
        state = state,
        s = s,
        context = context,
        activeColor = activeColor,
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
        onImportFont = onImportFont,
        onImportXmp = onImportXmp,
        onImportLut = onImportLut,
        onImportAbr = onImportAbr,
        onPushCurveGpu = onPushCurveGpu,
        onPushMirrorProxyPreview = onPushMirrorProxyPreview,
        onFitToSafeArea = onFitToSafeArea,
        onClearGpuPreview = onClearGpuPreview,
        onClearAdjustGpuPreviewOnly = onClearAdjustGpuPreviewOnly,
        onPushGpuTransformPreview = onPushGpuTransformPreview,
        onPickVpPasteImage = onPickVpPasteImage,
        onPickPanoPhotos = onPickPanoPhotos,
        onPickHdrPhotos = onPickHdrPhotos,
        onExportGifRequest = onExportGifRequest,
        onExportArtboardsPdf = onExportArtboardsPdf,
        onExportSvg = onExportSvg,
        onPickFrameImage = onPickFrameImage,
        onImportSwatches = onImportSwatches,
        onExportSwatches = onExportSwatches,
        onImportGrd = onImportGrd,
        onImportPat = onImportPat,
        onExportPat = onExportPat,
        onImportAtn = onImportAtn,
        onExportAtn = onExportAtn,
        onImportAbrPro = onImportAbrPro,
        onImportBrushImage = onImportBrushImage
    )

    androidx.compose.animation.AnimatedContent(
        targetState = s.activePanel,
        transitionSpec = {
            (androidx.compose.animation.fadeIn(androidx.compose.animation.core.tween(140)) +
                androidx.compose.animation.slideInVertically(androidx.compose.animation.core.tween(160)) { it / 6 })
                .togetherWith(
                    androidx.compose.animation.fadeOut(androidx.compose.animation.core.tween(90))
                )
        },
        label = "bottom_panel_transition"
    ) { panel ->
        Box(
            modifier = if (panel == BottomPanel.DOCK) {
                Modifier.fillMaxWidth()
            } else {
                Modifier
                    .fillMaxWidth()
                    .heightIn(max = 280.dp)
                    .verticalScroll(rememberScrollState())
            }
        ) {
            if (!BottomPanelsLightColor(panel, ctx) &&
                !BottomPanelsTransformCrop(panel, ctx) &&
                !BottomPanelsDrawSelectText(panel, ctx)
            ) {
                when (panel) {
                BottomPanel.DOCK -> {
                    StudioFixedDockV2(
                        activeWorkspace = s.activeWorkspaceV2,
                        onSelectWorkspace = { ws ->
                            s.showLayers = false
                            when (ws) {
                                StudioWorkspace.SELECT -> {
                                    s.activeWorkspaceV2 = null
                                    s.lastWorkspaceV2 = null
                                    s.activePanel = BottomPanel.SELECT_MENU
                                }
                                StudioWorkspace.DRAW -> {
                                    s.activeWorkspaceV2 = null
                                    s.lastWorkspaceV2 = null
                                    s.showToolPopover = false
                                    s.activePanel = BottomPanel.DRAW_MENU
                                    if (state.activeTool == ActiveTool.NONE) {
                                        vm.setTool(ActiveTool.BRUSH)
                                    }
                                }
                                else -> {
                                    s.activeWorkspaceV2 = if (s.activeWorkspaceV2 == ws) null else ws
                                }
                            }
                        },
                        onOpenSearch = {
                            s.showLayers = false
                            s.activeWorkspaceV2 = null
                            s.showSearchPaletteV2 = true
                        }
                    )
                }

                BottomPanel.LAYER_TRANSFORM,
                BottomPanel.LAYER_MASK_EDIT,
                BottomPanel.BW_PRO_EDIT,
                BottomPanel.PHOTO_FILTER_EDIT,
                BottomPanel.SELECTIVE_COLOR_EDIT,
                BottomPanel.CHANNEL_MIXER_EDIT,
                BottomPanel.GRADIENT_MAP_EDIT,
                BottomPanel.WARP_PRO_EDIT,
                BottomPanel.REFINE_EDGE_EDIT,
                BottomPanel.TRANSFORM_SELECTION_EDIT,
                BottomPanel.LAYER_MATTING_EDIT -> Parca4ExtendedPanelHost(
                    panel = panel,
                    vm = vm,
                    state = state,
                    s = s,
                    onClearAdjustGpuPreviewOnly = onClearAdjustGpuPreviewOnly
                )
                BottomPanel.CANVAS_SIZE_EDIT,
                BottomPanel.STROKE_PRO_EDIT,
                BottomPanel.FADE_PRO_EDIT,
                BottomPanel.FILTER_STUDIO_PRO_EDIT -> Parca5ExtendedPanelHost(
                    panel = panel,
                    vm = vm,
                    state = state,
                    s = s
                )
                BottomPanel.SHAPE_BOOLEAN_EDIT,
                BottomPanel.ADJ_LAYER_PRO_EDIT,
                BottomPanel.FRAME_PRO_EDIT,
                BottomPanel.VECTOR_MASK_PRO_EDIT -> Parca6ExtendedPanelHost(
                    panel = panel,
                    vm = vm,
                    state = state,
                    s = s,
                    onPickFrameImage = onPickFrameImage
                )
                BottomPanel.REMOVE_BG_PRO_EDIT,
                BottomPanel.VANISHING_POINT_EDIT -> Parca9ExtendedPanelHost(
                    panel = panel,
                    vm = vm,
                    state = state,
                    s = s,
                    onPickVpPasteImage = onPickVpPasteImage
                )
                BottomPanel.PHOTOMERGE_PRO_EDIT,
                BottomPanel.HDR_PRO_EDIT,
                BottomPanel.CROP_STRAIGHTEN_PRO_EDIT,
                BottomPanel.SYMMETRY_PRO_EDIT -> Parca10ExtendedPanelHost(
                    panel = panel,
                    vm = vm,
                    state = state,
                    s = s,
                    onPickPanoPhotos = onPickPanoPhotos,
                    onPickHdrPhotos = onPickHdrPhotos
                )
                BottomPanel.MESH_WARP_PRO_EDIT,
                BottomPanel.FREE_DISTORT_PRO_EDIT,
                BottomPanel.COLOR_TO_ALPHA_PRO_EDIT,
                BottomPanel.CAST_SHADOW_WRAP_PRO_EDIT,
                BottomPanel.TILT_IRIS_PRO_EDIT -> Parca11ExtendedPanelHost(
                    panel = panel,
                    vm = vm,
                    state = state,
                    s = s
                )
                BottomPanel.LOCAL_LIGHT_MASK_PRO_EDIT,
                BottomPanel.FREQ_SEP_PRO_EDIT,
                BottomPanel.PATTERN_FILL_PRO_EDIT,
                BottomPanel.TIMELINE_ANIM_PRO_EDIT -> Parca12ExtendedPanelHost(
                    panel = panel,
                    vm = vm,
                    state = state,
                    s = s,
                    onExportGifRequest = onExportGifRequest,
                    onImportPat = onImportPat,
                    onExportPat = onExportPat
                )
                BottomPanel.ARTBOARD_SLICE_PRO_EDIT,
                BottomPanel.OPENTYPE_PRO_EDIT,
                BottomPanel.VECTOR_NODE_PRO_EDIT,
                BottomPanel.LOGO_GEOMETRY_PRO_EDIT -> Parca13ExtendedPanelHost(
                    panel = panel,
                    vm = vm,
                    state = state,
                    s = s,
                    onExportArtboardsPdf = onExportArtboardsPdf,
                    onExportSvg = onExportSvg
                )
                BottomPanel.PALETTE_STUDIO_PRO_EDIT,
                BottomPanel.BRUSH_DYNAMICS_PRO_EDIT,
                BottomPanel.PEN_PATH_PRO_EDIT,
                BottomPanel.ACTIONS_GRID_PRO_EDIT -> Parca8ExtendedPanelHost(
                    panel = panel,
                    vm = vm,
                    state = state,
                    s = s,
                    onImportSwatches = onImportSwatches,
                    onExportSwatches = onExportSwatches,
                    onImportAbr = onImportAbrPro,
                    onImportBrushImage = onImportBrushImage
                )
                BottomPanel.RENDER_STUDIO_PRO_EDIT,
                BottomPanel.ART_GALLERY_PRO_EDIT -> Parca7ExtendedPanelHost(
                    panel = panel,
                    vm = vm,
                    s = s
                )
                BottomPanel.ACTIONS_RECORDER_PRO_EDIT -> ActionsRecorderProPanel(
                    vm = vm,
                    s = s,
                    onImportAtn = onImportAtn,
                    onExportAtn = onExportAtn,
                    onClose = { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 }
                )
                BottomPanel.FACE_PORTRAIT_PRO_EDIT -> FacePortraitProPanel(
                    vm = vm,
                    s = s,
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } }
                )
                BottomPanel.COLOR_SAMPLERS_PRO_EDIT -> ColorSamplersProPanel(
                    vm = vm,
                    s = s,
                    onClose = { s.movingColorSamplerIdx = -1; s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 }
                )
                BottomPanel.NOTES_VARS_CHANNELS_PRO_EDIT -> Parca8NotesVarsChannelsPanel(
                    vm = vm,
                    state = state,
                    initialTab = s.parca8Tab,
                    onTabChange = { s.parca8Tab = it },
                    onClose = { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 }
                )
                else -> Unit
                }
            }
        }
    }
}
