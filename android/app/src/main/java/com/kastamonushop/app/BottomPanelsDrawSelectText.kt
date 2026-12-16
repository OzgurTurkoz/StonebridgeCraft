package com.kastamonushop.app

import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.addOrEditTextLayerPro
import com.kastamonushop.app.viewmodel.applyColorRange
import com.kastamonushop.app.viewmodel.applyContentAwareFillPro
import com.kastamonushop.app.viewmodel.applyContentAwareMove
import com.kastamonushop.app.viewmodel.applyContentAwareScalePro
import com.kastamonushop.app.viewmodel.applyFocusArea
import com.kastamonushop.app.viewmodel.applyGrowOrSimilarSelection
import com.kastamonushop.app.viewmodel.applyModifySelection
import com.kastamonushop.app.viewmodel.applySelectSky
import com.kastamonushop.app.viewmodel.beginLiquify
import com.kastamonushop.app.viewmodel.cancelLiquify
import com.kastamonushop.app.viewmodel.commitAndRasterizeTextPro
import com.kastamonushop.app.viewmodel.commitLiquify
import com.kastamonushop.app.viewmodel.createShapeLayer
import com.kastamonushop.app.viewmodel.createTextSelectionMask
import com.kastamonushop.app.viewmodel.liquifyMaskAction
import com.kastamonushop.app.viewmodel.liquifyReconstructAll
import com.kastamonushop.app.viewmodel.placeShapePresetPro
import com.kastamonushop.app.viewmodel.resetLiquify
import com.kastamonushop.app.viewmodel.resetProxyPreview
import com.kastamonushop.app.viewmodel.setLiquifyPinEdges
import com.kastamonushop.app.viewmodel.updateProxyColorRange
import com.kastamonushop.app.viewmodel.updateProxyContentAwareFillPro
import com.kastamonushop.app.viewmodel.updateProxyContentAwareMove
import com.kastamonushop.app.viewmodel.updateProxyContentAwareScalePro
import com.kastamonushop.app.viewmodel.updateProxyFocusArea
import com.kastamonushop.app.viewmodel.updateProxyModifySelection
import com.kastamonushop.app.viewmodel.updateProxyRefineEdge
import com.kastamonushop.app.viewmodel.updateProxySelectSky
import com.kastamonushop.app.viewmodel.updateProxyShape
import com.kastamonushop.app.viewmodel.updateProxyShapePreset
import kotlin.math.abs
import kotlin.math.min
import kotlin.math.roundToInt

@Composable
internal fun BottomPanelsDrawSelectText(
    panel: BottomPanel,
    ctx: BottomPanelHostContext
) {
    with(ctx) {
        when (panel) {
                BottomPanel.DRAW_MENU -> DrawRetouchProStudioPanel(
                    vm = vm,
                    state = state,
                    s = s,
                    initialTab = 0,
                    onOpenColorWheel = {
                        s.showToolPopover = false
                        s.showQuickColorWheel = true
                    },
                    onOpenBrushPro = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        s.activePanel = BottomPanel.BRUSH_DYNAMICS_PRO_EDIT
                    },
                    onOpenSymmetryPro = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        s.activePanel = BottomPanel.SYMMETRY_PRO_EDIT
                    },
                    onOpenPenPath = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.PEN_PATH_PRO_EDIT
                    },
                    onOpenVectorNodes = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.VECTOR_NODE_PRO_EDIT
                    },
                    onOpenLiquify = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.LIQUIFY_EDIT
                    },
                    onOpenFacePortrait = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.FACE_PORTRAIT_PRO_EDIT
                    },
                    onOpenContentAwareFill = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.CONTENT_AWARE_FILL_EDIT
                    },
                    onOpenContentAwareMove = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.CONTENT_AWARE_MOVE_EDIT
                    },
                    onOpenPuppetWarp = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.PUPPET_WARP_EDIT
                    },
                    onOpenGradientEdit = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.GRADIENT_EDIT
                    },
                    onOpenPatternPro = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.PATTERN_FILL_PRO_EDIT
                    },
                    onClose = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = null
                        s.returnToolAfterSubPanel = null
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.DOCK
                    }
                )

                BottomPanel.RETOUCH_MENU -> DrawRetouchProStudioPanel(
                    vm = vm,
                    state = state,
                    s = s,
                    initialTab = 1,
                    onOpenColorWheel = {
                        s.showToolPopover = false
                        s.showQuickColorWheel = true
                    },
                    onOpenBrushPro = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        s.activePanel = BottomPanel.BRUSH_DYNAMICS_PRO_EDIT
                    },
                    onOpenSymmetryPro = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        s.activePanel = BottomPanel.SYMMETRY_PRO_EDIT
                    },
                    onOpenPenPath = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.PEN_PATH_PRO_EDIT
                    },
                    onOpenVectorNodes = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.VECTOR_NODE_PRO_EDIT
                    },
                    onOpenLiquify = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.LIQUIFY_EDIT
                    },
                    onOpenFacePortrait = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.FACE_PORTRAIT_PRO_EDIT
                    },
                    onOpenContentAwareFill = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.CONTENT_AWARE_FILL_EDIT
                    },
                    onOpenContentAwareMove = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.CONTENT_AWARE_MOVE_EDIT
                    },
                    onOpenPuppetWarp = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.PUPPET_WARP_EDIT
                    },
                    onOpenGradientEdit = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.GRADIENT_EDIT
                    },
                    onOpenPatternPro = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = s.activePanel
                        s.returnToolAfterSubPanel = state.activeTool
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.PATTERN_FILL_PRO_EDIT
                    },
                    onClose = {
                        s.showToolPopover = false
                        s.returnPanelAfterSubPanel = null
                        s.returnToolAfterSubPanel = null
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.DOCK
                    }
                )

                BottomPanel.SELECT_MENU -> SelectProStudioPanel(
                    vm = vm,
                    state = state,
                    s = s,
                    onOpenRemoveBg = {
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.REMOVE_BG_PRO_EDIT
                    },
                    onOpenSelectSky = {
                        vm.setTool(ActiveTool.NONE)
                        vm.beginProxyPreview()
                        vm.updateProxySelectSky(s.skyThreshold, s.skySoftness, s.skyMode, s.skySampleAll)
                        s.activePanel = BottomPanel.SELECT_SKY_EDIT
                    },
                    onOpenColorRange = {
                        vm.setTool(ActiveTool.NONE)
                        vm.beginProxyPreview()
                        vm.updateProxyColorRange(s.crPreset, s.crColorHex, s.crFuzziness, s.crInvert, s.crMode, s.crSampleAll)
                        s.activePanel = BottomPanel.SELECT_COLOR_RANGE_EDIT
                    },
                    onOpenFocusArea = {
                        vm.setTool(ActiveTool.NONE)
                        vm.beginProxyPreview()
                        vm.updateProxyFocusArea(s.focusRange, s.focusNoise, s.focusMode, s.focusSampleAll)
                        s.activePanel = BottomPanel.SELECT_FOCUS_AREA_EDIT
                    },
                    onOpenSelectModify = {
                        vm.setTool(ActiveTool.NONE)
                        vm.beginProxyPreview()
                        vm.updateProxyModifySelection(s.selModifyOp, s.selModifyRadius)
                        s.activePanel = BottomPanel.SELECT_MODIFY_EDIT
                    },
                    onOpenRefineEdge = {
                        vm.setTool(ActiveTool.NONE)
                        s.resetRefineEdgePro()
                        vm.beginProxyPreview()
                        vm.updateProxyRefineEdge(
                            s.reRadius, s.reSmartRadius, s.reSmooth, s.reFeather,
                            s.reContrast, s.reShiftEdge, s.reDecontaminate, s.reDecontamAmount, s.reOutput
                        )
                        s.activePanel = BottomPanel.REFINE_EDGE_EDIT
                    },
                    onOpenTransformSelection = {
                        vm.setTool(ActiveTool.NONE)
                        s.resetTransformSelectionPro()
                        vm.beginProxyPreview()
                        s.activePanel = BottomPanel.TRANSFORM_SELECTION_EDIT
                    },
                    onOpenVectorMask = {
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.VECTOR_MASK_PRO_EDIT
                    },
                    onOpenColorToAlpha = {
                        vm.setTool(ActiveTool.NONE)
                        s.c2aPickingColor = false
                        s.activePanel = BottomPanel.COLOR_TO_ALPHA_PRO_EDIT
                    },
                    onOpenAiBgRemove = {
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.AI_BG_REMOVE_EDIT
                    },
                    onOpenContentAwareFill = {
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.CONTENT_AWARE_FILL_EDIT
                    },
                    onOpenContentAwareMove = {
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.CONTENT_AWARE_MOVE_EDIT
                    },
                    onOpenLayerMatting = {
                        vm.setTool(ActiveTool.NONE)
                        s.activePanel = BottomPanel.LAYER_MATTING_EDIT
                    },
                    onClose = {
                        s.requestCloseActivePanelAction?.invoke() ?: run {
                            vm.setTool(ActiveTool.NONE)
                            s.activePanel = BottomPanel.DOCK
                            s.activeWorkspaceV2 = null
                        }
                    }
                )
                BottomPanel.TEXT_EDIT -> {
                    val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
                    val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
                    TextProStudioPanel(
                        vm = vm,
                        s = s,
                        docW = docW,
                        studioFonts = studioFonts,
                        onImportFont = { ctx.actions.onImportFont() },
                        onCreateSelection = {
                            vm.createTextSelectionMask(
                                text = s.textDraft,
                                x = docW * s.textNormX,
                                y = docH * s.textNormY,
                                sizePx = s.textSizePx,
                                align = s.textAlign,
                                fontFamily = s.textFontFamily,
                                bold = s.textBold,
                                italic = s.textItalic,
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
                                onSuccess = {
                                    val activeId = vm.uiState.value.layers.firstOrNull { it.isActive }?.id
                                    if (activeId != null) s.textEditLayerId = activeId
                                    vm.showActionHud("Metin uygulandı")
                                }
                            )
                        },
                        onRasterize = {
                            val finalTxt = s.textDraft
                            val extras = s.toTextProExtras()
                            vm.commitAndRasterizeTextPro(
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
                                extras = extras,
                                onSuccess = {
                                    s.activePanel = BottomPanel.DOCK
                                    s.activeWorkspaceV2 = null
                                }
                            )
                        },
                        onClose = {
                            s.requestCloseActivePanelAction?.invoke() ?: run {
                                s.resetTextProDefaults(docW)
                                vm.endProxyPreview()
                                s.activePanel = BottomPanel.DOCK
                                s.activeWorkspaceV2 = s.lastWorkspaceV2
                            }
                        },
                        onSwitchToNew = {
                            s.textEditLayerId = null
                            s.textStyleRuns = emptyList()
                            s.textSelectionStart = 0
                            s.textSelectionEnd = 0
                            s.textActiveOpenTypeFeatures = emptySet()
                            s.textActiveNumeralStyle = "default"
                            s.textNormY = if (s.textNormY + 0.06f <= 0.84f) s.textNormY + 0.06f else 0.22f
                            s.markTextStateCommitted()
                            s.textProxyRefreshTick++
                            vm.showActionHud("Yeni metin modu — yazıp Uygula'ya bas")
                        },
                        onApply = {
                            val wasEditingExisting = s.textEditLayerId != null
                            s.textSnapX = false; s.textSnapY = false
                            val finalTxt = s.textDraft
                            val extras = s.toTextProExtras()
                            vm.addOrEditTextLayerPro(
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
                                extras = extras,
                                onSuccess = {
                                    val activeId = vm.uiState.value.layers.firstOrNull { it.isActive }?.id
                                    if (activeId != null) s.textEditLayerId = activeId
                                    s.markTextStateCommitted()
                                    s.textProxyRefreshTick++
                                    vm.showActionHud(
                                        if (wasEditingExisting) "Metin güncellendi"
                                        else "Yeni metin katmanı eklendi — düzenlemeye devam edebilirsin"
                                    )
                                }
                            )
                        }
                    )
                }

                BottomPanel.GRADIENT_EDIT -> {
                    GradientProPanel(
                        vm = vm,
                        state = state,
                        s = s,
                        onImportGrd = ctx.actions.onImportGrd,
                        onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                        onCommitted = { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = null }
                    )
                }
                BottomPanel.SHAPE_EDIT -> {
                    val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
                    val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
                    ShapeEditPanel(
                        vm = vm,
                        kind = s.shapeKind, onKind = { s.shapeKind = it },
                        fillHex = s.shapeFillHex, onFillHex = { s.shapeFillHex = it },
                        strokeWidth = s.shapeStrokeWidth, onStrokeWidth = { s.shapeStrokeWidth = it },
                        cornerRadius = s.shapeCornerRadius, onCornerRadius = { s.shapeCornerRadius = it },
                        sides = s.shapeSides, onSides = { s.shapeSides = it },
                        customPreset = s.customShapePreset,
                        onCustomPreset = { preset, grp ->
                            s.customShapePreset = preset
                            s.customShapeGroup = grp
                        },
                        customKeepAspect = s.customShapeKeepAspect,
                        onCustomKeepAspect = { s.customShapeKeepAspect = it },
                        showFine = s.showShapeFineTune, onToggleFine = { s.showShapeFineTune = !s.showShapeFineTune },
                        isSquare1to1 = run {
                            val wPx = kotlin.math.abs(s.shapeX1Norm - s.shapeX0Norm) * docW
                            val hPx = kotlin.math.abs(s.shapeY1Norm - s.shapeY0Norm) * docH
                            val mx = kotlin.math.max(wPx, hPx)
                            mx > 4f && kotlin.math.abs(wPx - hPx) / mx < 0.005f
                        },
                        onMakeSquare1to1 = {
                            val cxPx = (s.shapeX0Norm + s.shapeX1Norm) * 0.5f * docW
                            val cyPx = (s.shapeY0Norm + s.shapeY1Norm) * 0.5f * docH
                            val wPx = kotlin.math.abs(s.shapeX1Norm - s.shapeX0Norm) * docW
                            val hPx = kotlin.math.abs(s.shapeY1Norm - s.shapeY0Norm) * docH
                            val side = ((wPx + hPx) * 0.5f).coerceIn(16f, kotlin.math.min(docW, docH))
                            val half = side * 0.5f
                            val clCx = cxPx.coerceIn(half, (docW - half).coerceAtLeast(half))
                            val clCy = cyPx.coerceIn(half, (docH - half).coerceAtLeast(half))
                            s.shapeX0Norm = ((clCx - half) / docW).coerceIn(0f, 1f)
                            s.shapeX1Norm = ((clCx + half) / docW).coerceIn(0f, 1f)
                            s.shapeY0Norm = ((clCy - half) / docH).coerceIn(0f, 1f)
                            s.shapeY1Norm = ((clCy + half) / docH).coerceIn(0f, 1f)
                        },
                        onPreview = {
                            if (s.shapeKind == "custom") {
                                if (s.customShapePreset.isNotBlank()) {
                                    vm.updateProxyShapePreset(
                                        s.customShapePreset, s.customShapeGroup,
                                        docW * s.shapeX0Norm, docH * s.shapeY0Norm,
                                        docW * s.shapeX1Norm, docH * s.shapeY1Norm,
                                        s.shapeFillHex, s.shapeStrokeHex, s.shapeStrokeWidth, keepAspect = false,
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
                        },
                        onClose = { s.shapeRotDeg = 0f; s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                        onApply = {
                            if (s.shapeKind == "custom") {
                                if (s.customShapePreset.isNotBlank()) {
                                    vm.placeShapePresetPro(
                                        presetName = s.customShapePreset,
                                        groupName = s.customShapeGroup,
                                        x0 = docW * s.shapeX0Norm, y0 = docH * s.shapeY0Norm,
                                        x1 = docW * s.shapeX1Norm, y1 = docH * s.shapeY1Norm,
                                        fillHex = s.shapeFillHex,
                                        strokeHex = s.shapeStrokeHex,
                                        strokeWidth = s.shapeStrokeWidth,
                                        keepAspect = false,
                                        rotationDeg = s.shapeRotDeg
                                    )
                                }
                            } else {
                                vm.createShapeLayer(
                                    s.shapeKind,
                                    docW * s.shapeX0Norm, docH * s.shapeY0Norm,
                                    docW * s.shapeX1Norm, docH * s.shapeY1Norm,
                                    s.shapeFillHex, s.shapeStrokeHex, s.shapeStrokeWidth, s.shapeCornerRadius, s.shapeSides,
                                    rotationDeg = s.shapeRotDeg
                                )
                            }
                            s.shapeRotDeg = 0f
                            s.activePanel = BottomPanel.DOCK
                            s.activeWorkspaceV2 = null
                        }
                    )
                }
                BottomPanel.LIQUIFY_EDIT -> LiquifyEditPanel(
                    tool = s.liquifyTool, onTool = { s.liquifyTool = it; s.liquifyLassoPoints = emptyList() },
                    size = s.liquifySize, onSize = { s.liquifySize = it },
                    pressure = s.liquifyPressure, onPressure = { s.liquifyPressure = it },
                    density = s.liquifyDensity, onDensity = { s.liquifyDensity = it },
                    rate = s.liquifyRate, onRate = { s.liquifyRate = it },
                    pinEdges = s.liquifyPinEdges, onPinEdges = { s.liquifyPinEdges = it; vm.setLiquifyPinEdges(it) },
                    reconstructPct = s.liquifyReconstructPct, onReconstructAll = { s.liquifyReconstructPct = it; vm.liquifyReconstructAll(it) },
                    onMaskAction = { vm.liquifyMaskAction(it) },
                    onReset = { s.liquifyReconstructPct = 0f; s.liquifyLassoPoints = emptyList(); vm.resetLiquify() },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.cancelLiquify(); s.liquifyCursorScreen = null; s.liquifyLassoPoints = emptyList(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = {
                        s.liquifyCursorScreen = null
                        s.liquifyLassoPoints = emptyList()
                        s.liquifyReconstructPct = 0f
                        vm.commitLiquify()
                        vm.beginLiquify()
                    }
                )
                BottomPanel.CONTENT_AWARE_FILL_EDIT -> ContentAwareFillPanel(
                    s = s,
                    onPreview = {
                        vm.updateProxyContentAwareFillPro(
                            s.cafSampling, s.cafColorAdaptation, s.cafRotationAdaptation,
                            s.cafScale, s.cafMirror, s.cafSampleAllLayers, s.cafStrokes
                        )
                    },
                    onReset = {
                        s.cafSampling = "auto"; s.cafColorAdaptation = "default"
                        s.cafRotationAdaptation = "none"; s.cafScale = false
                        s.cafMirror = false; s.cafSampleAllLayers = false; s.cafOutput = "current"
                        s.cafBrushActive = false; s.cafStrokes = emptyList(); s.cafActiveScreenStroke = emptyList()
                        vm.resetProxyPreview()
                    },
                    onClose = {
                        s.requestCloseActivePanelAction?.invoke() ?: run {
                            s.cafBrushActive = false; s.cafStrokes = emptyList(); s.cafActiveScreenStroke = emptyList()
                            vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
                        }
                    },
                    onApply = {
                        val strokes = s.cafStrokes
                        s.cafBrushActive = false; s.cafStrokes = emptyList(); s.cafActiveScreenStroke = emptyList()
                        vm.applyContentAwareFillPro(
                            s.cafSampling, s.cafColorAdaptation, s.cafRotationAdaptation,
                            s.cafScale, s.cafMirror, s.cafSampleAllLayers, s.cafOutput, strokes
                        )
                        s.activePanel = BottomPanel.DOCK
                        s.activeWorkspaceV2 = null
                    }
                )
                BottomPanel.CONTENT_AWARE_MOVE_EDIT -> ContentAwareMovePanel(
                    s = s,
                    onPreview = {
                        vm.updateProxyContentAwareMove(
                            s.camMoveDx, s.camMoveDy, s.camMoveMode,
                            s.camMoveStructure.roundToInt(), s.camMoveColor.roundToInt(),
                            s.camMoveScale, s.camMoveRotate, s.camMoveSampleAll
                        )
                    },
                    onReset = {
                        s.camMoveDx = 0f; s.camMoveDy = 0f; s.camMoveMode = "move"
                        s.camMoveStructure = 4f; s.camMoveColor = 0f
                        s.camMoveScale = 100f; s.camMoveRotate = 0f; s.camMoveSampleAll = false
                        vm.resetProxyPreview()
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = {
                        vm.applyContentAwareMove(
                            s.camMoveDx, s.camMoveDy, s.camMoveMode,
                            s.camMoveStructure.roundToInt(), s.camMoveColor.roundToInt(),
                            s.camMoveScale, s.camMoveRotate, s.camMoveSampleAll
                        )
                        s.activePanel = BottomPanel.DOCK
                        s.activeWorkspaceV2 = null
                    }
                )
                BottomPanel.CONTENT_AWARE_SCALE_EDIT -> ContentAwareScalePanel(
                    s = s,
                    onPreview = {
                        vm.updateProxyContentAwareScalePro(s.casScaleX, s.casScaleY, s.casAmount, s.casProtectSkinTones, s.casProtectStrokes)
                    },
                    onReset = {
                        s.casScaleX = 100f; s.casScaleY = 100f; s.casAmount = 100f; s.casProtectSkinTones = true
                        s.casBrushActive = false; s.casProtectStrokes = emptyList(); s.casActiveScreenStroke = emptyList()
                        vm.resetProxyPreview()
                    },
                    onClose = {
                        s.requestCloseActivePanelAction?.invoke() ?: run {
                            s.casBrushActive = false; s.casProtectStrokes = emptyList(); s.casActiveScreenStroke = emptyList()
                            vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
                        }
                    },
                    onApply = {
                        val strokes = s.casProtectStrokes
                        s.casBrushActive = false; s.casProtectStrokes = emptyList(); s.casActiveScreenStroke = emptyList()
                        vm.applyContentAwareScalePro(s.casScaleX, s.casScaleY, s.casAmount, s.casProtectSkinTones, strokes)
                        s.activePanel = BottomPanel.DOCK
                        s.activeWorkspaceV2 = null
                    }
                )
                BottomPanel.SELECT_COLOR_RANGE_EDIT -> ColorRangePanel(
                    s = s,
                    onPreview = { vm.updateProxyColorRange(s.crPreset, s.crColorHex, s.crFuzziness, s.crInvert, s.crMode, s.crSampleAll) },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.SELECT_MENU; s.activeWorkspaceV2 = null } },
                    onApply = {
                        vm.applyColorRange(s.crPreset, s.crColorHex, s.crFuzziness, s.crInvert, s.crMode, s.crSampleAll)
                        s.activePanel = BottomPanel.SELECT_MENU; s.activeWorkspaceV2 = null
                    }
                )
                BottomPanel.SELECT_SKY_EDIT -> SelectSkyPanel(
                    s = s,
                    onPreview = { vm.updateProxySelectSky(s.skyThreshold, s.skySoftness, s.skyMode, s.skySampleAll) },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.SELECT_MENU; s.activeWorkspaceV2 = null } },
                    onApply = {
                        vm.applySelectSky(s.skyThreshold, s.skySoftness, s.skyMode, s.skySampleAll)
                        s.activePanel = BottomPanel.SELECT_MENU; s.activeWorkspaceV2 = null
                    }
                )
                BottomPanel.SELECT_FOCUS_AREA_EDIT -> FocusAreaPanel(
                    s = s,
                    onPreview = { vm.updateProxyFocusArea(s.focusRange, s.focusNoise, s.focusMode, s.focusSampleAll) },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.SELECT_MENU; s.activeWorkspaceV2 = null } },
                    onApply = {
                        vm.applyFocusArea(s.focusRange, s.focusNoise, s.focusMode, s.focusSampleAll)
                        s.activePanel = BottomPanel.SELECT_MENU; s.activeWorkspaceV2 = null
                    }
                )
                BottomPanel.SELECT_MODIFY_EDIT -> SelectModifyPanel(
                    s = s,
                    onPreview = {
                        vm.updateProxyModifySelection(s.selModifyOp, s.selModifyRadius)
                    },
                    onApplyModify = {
                        vm.applyModifySelection(s.selModifyOp, s.selModifyRadius)
                        s.activePanel = BottomPanel.SELECT_MENU; s.activeWorkspaceV2 = null
                    },
                    onGrow = {
                        vm.endProxyPreview()
                        vm.applyGrowOrSimilarSelection(similar = false, tolerance = s.selGrowTolerance)
                        s.activePanel = BottomPanel.SELECT_MENU; s.activeWorkspaceV2 = null
                    },
                    onSimilar = {
                        vm.endProxyPreview()
                        vm.applyGrowOrSimilarSelection(similar = true, tolerance = s.selGrowTolerance)
                        s.activePanel = BottomPanel.SELECT_MENU; s.activeWorkspaceV2 = null
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.SELECT_MENU; s.activeWorkspaceV2 = null } }
                )
            else -> Unit
        }
    }
}
