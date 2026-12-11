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
import androidx.compose.runtime.Stable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.unit.dp
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel

@Stable
internal class BottomPanelHostActions(
    val context: Context,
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
    val onPickVpPasteImage: () -> Unit = {},
    val onPickPanoPhotos: () -> Unit = {},
    val onPickHdrPhotos: () -> Unit = {},
    val onExportGifRequest: () -> Unit = {},
    val onExportArtboardsPdf: () -> Unit = {},
    val onExportSvg: () -> Unit = {},
    val onPickFrameImage: () -> Unit = {},
    val onImportSwatches: () -> Unit = {},
    val onExportSwatches: () -> Unit = {},
    val onImportGrd: () -> Unit = {},
    val onImportPat: () -> Unit = {},
    val onExportPat: () -> Unit = {},
    val onImportAtn: () -> Unit = {},
    val onExportAtn: (String) -> Unit = {},
    val onImportAbrPro: () -> Unit = {},
    val onImportBrushImage: () -> Unit = {}
)

@Stable
internal class BottomPanelHostContext(
    val vm: EditorViewModel,
    val state: EditorUiState,
    val s: StudioSessionState,
    val activeColor: Color,
    val studioFonts: List<EditorViewModel.StudioFontOption>,
    val cinemaThumbs: List<ImageBitmap>,
    val galleryThumbs: List<ImageBitmap>,
    val lightDistortThumbs: List<ImageBitmap>,
    val actions: BottomPanelHostActions
) {
    val context: Context get() = actions.context
    val dockScrollState: ScrollState get() = actions.dockScrollState
    val drawScrollState: ScrollState get() = actions.drawScrollState
    val selectScrollState: ScrollState get() = actions.selectScrollState
    val adjustScrollState: ScrollState get() = actions.adjustScrollState
    val cropScrollState: ScrollState get() = actions.cropScrollState
    val effectScrollState: ScrollState get() = actions.effectScrollState
    val onImportFont get() = actions.onImportFont
    val onImportXmp get() = actions.onImportXmp
    val onImportLut get() = actions.onImportLut
    val onImportAbr get() = actions.onImportAbr
    val onPushCurveGpu get() = actions.onPushCurveGpu
    val onPushMirrorProxyPreview get() = actions.onPushMirrorProxyPreview
    val onFitToSafeArea get() = actions.onFitToSafeArea
    val onClearGpuPreview get() = actions.onClearGpuPreview
    val onClearAdjustGpuPreviewOnly get() = actions.onClearAdjustGpuPreviewOnly
    val onPushGpuTransformPreview get() = actions.onPushGpuTransformPreview
    val onPickVpPasteImage get() = actions.onPickVpPasteImage
    val onPickPanoPhotos get() = actions.onPickPanoPhotos
    val onPickHdrPhotos get() = actions.onPickHdrPhotos
    val onExportGifRequest get() = actions.onExportGifRequest
    val onExportArtboardsPdf get() = actions.onExportArtboardsPdf
    val onExportSvg get() = actions.onExportSvg
    val onPickFrameImage get() = actions.onPickFrameImage
    val onImportSwatches get() = actions.onImportSwatches
    val onExportSwatches get() = actions.onExportSwatches
    val onImportGrd get() = actions.onImportGrd
    val onImportPat get() = actions.onImportPat
    val onExportPat get() = actions.onExportPat
    val onImportAtn get() = actions.onImportAtn
    val onExportAtn get() = actions.onExportAtn
    val onImportAbrPro get() = actions.onImportAbrPro
    val onImportBrushImage get() = actions.onImportBrushImage
}

@Composable
internal fun StudioBottomPanelHost(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    studioFonts: List<EditorViewModel.StudioFontOption>,
    cinemaThumbs: List<ImageBitmap>,
    galleryThumbs: List<ImageBitmap>,
    lightDistortThumbs: List<ImageBitmap>,
    actions: BottomPanelHostActions
) {
    val activeColor = remember(state.colorHex) {
        runCatching { Color(AndroidColor.parseColor(state.colorHex)) }
            .getOrDefault(Color.Red)
    }
    val ctx = remember(
        vm,
        state,
        s,
        activeColor,
        studioFonts,
        cinemaThumbs,
        galleryThumbs,
        lightDistortThumbs,
        actions
    ) {
        BottomPanelHostContext(
            vm = vm,
            state = state,
            s = s,
            activeColor = activeColor,
            studioFonts = studioFonts,
            cinemaThumbs = cinemaThumbs,
            galleryThumbs = galleryThumbs,
            lightDistortThumbs = lightDistortThumbs,
            actions = actions
        )
    }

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
            when (panel) {
                BottomPanel.CAMERA_LIGHT_LIVE,
                BottomPanel.LIGHT_LIVE,
                BottomPanel.COLOR_LIVE,
                BottomPanel.LEVELS_LIVE,
                BottomPanel.COLOR_BAL_LIVE,
                BottomPanel.CURVES_LIVE,
                BottomPanel.HSL_MIXER_LIVE,
                BottomPanel.POSTER_THRESH_LIVE,
                BottomPanel.AUTO_ENHANCE_MENU,
                BottomPanel.CINEMA_LOOK_EDIT,
                BottomPanel.FILTER_GALLERY_EDIT,
                BottomPanel.LIGHT_DISTORT_EDIT,
                BottomPanel.BLUR_EDIT,
                BottomPanel.SHARPEN_EDIT,
                BottomPanel.MOTION_BLUR_EDIT,
                BottomPanel.RADIAL_BLUR_EDIT,
                BottomPanel.LENS_CORRECTION_EDIT,
                BottomPanel.LUT_IMPORT_EDIT -> BottomPanelsLightColor(panel, ctx)

                BottomPanel.CROP_MENU,
                BottomPanel.CROP_RATIO_EDIT,
                BottomPanel.PERSPECTIVE_CROP_EDIT,
                BottomPanel.IMAGE_RESIZE_EDIT,
                BottomPanel.MIRROR_EDIT,
                BottomPanel.LAYER_FX_EDIT,
                BottomPanel.BLEND_IF_EDIT,
                BottomPanel.PUPPET_WARP_EDIT -> BottomPanelsTransformCrop(panel, ctx)

                BottomPanel.DRAW_MENU,
                BottomPanel.RETOUCH_MENU,
                BottomPanel.SELECT_MENU,
                BottomPanel.TEXT_EDIT,
                BottomPanel.GRADIENT_EDIT,
                BottomPanel.SHAPE_EDIT,
                BottomPanel.LIQUIFY_EDIT,
                BottomPanel.CONTENT_AWARE_FILL_EDIT,
                BottomPanel.CONTENT_AWARE_MOVE_EDIT,
                BottomPanel.CONTENT_AWARE_SCALE_EDIT,
                BottomPanel.SELECT_COLOR_RANGE_EDIT,
                BottomPanel.SELECT_SKY_EDIT,
                BottomPanel.SELECT_FOCUS_AREA_EDIT,
                BottomPanel.SELECT_MODIFY_EDIT -> BottomPanelsDrawSelectText(panel, ctx)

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
                    onClearAdjustGpuPreviewOnly = actions.onClearAdjustGpuPreviewOnly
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
                    onPickFrameImage = actions.onPickFrameImage
                )
                BottomPanel.REMOVE_BG_PRO_EDIT,
                BottomPanel.VANISHING_POINT_EDIT -> Parca9ExtendedPanelHost(
                    panel = panel,
                    vm = vm,
                    state = state,
                    s = s,
                    onPickVpPasteImage = actions.onPickVpPasteImage
                )
                BottomPanel.PHOTOMERGE_PRO_EDIT,
                BottomPanel.HDR_PRO_EDIT,
                BottomPanel.CROP_STRAIGHTEN_PRO_EDIT,
                BottomPanel.SYMMETRY_PRO_EDIT -> Parca10ExtendedPanelHost(
                    panel = panel,
                    vm = vm,
                    state = state,
                    s = s,
                    onPickPanoPhotos = actions.onPickPanoPhotos,
                    onPickHdrPhotos = actions.onPickHdrPhotos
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
                    onExportGifRequest = actions.onExportGifRequest,
                    onImportPat = actions.onImportPat,
                    onExportPat = actions.onExportPat
                )
                BottomPanel.ARTBOARD_SLICE_PRO_EDIT,
                BottomPanel.OPENTYPE_PRO_EDIT,
                BottomPanel.VECTOR_NODE_PRO_EDIT,
                BottomPanel.LOGO_GEOMETRY_PRO_EDIT -> Parca13ExtendedPanelHost(
                    panel = panel,
                    vm = vm,
                    state = state,
                    s = s,
                    onExportArtboardsPdf = actions.onExportArtboardsPdf,
                    onExportSvg = actions.onExportSvg
                )
                BottomPanel.PALETTE_STUDIO_PRO_EDIT,
                BottomPanel.BRUSH_DYNAMICS_PRO_EDIT,
                BottomPanel.PEN_PATH_PRO_EDIT,
                BottomPanel.ACTIONS_GRID_PRO_EDIT -> Parca8ExtendedPanelHost(
                    panel = panel,
                    vm = vm,
                    state = state,
                    s = s,
                    onImportSwatches = actions.onImportSwatches,
                    onExportSwatches = actions.onExportSwatches,
                    onImportAbr = actions.onImportAbrPro,
                    onImportBrushImage = actions.onImportBrushImage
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
                    onImportAtn = actions.onImportAtn,
                    onExportAtn = actions.onExportAtn,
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
