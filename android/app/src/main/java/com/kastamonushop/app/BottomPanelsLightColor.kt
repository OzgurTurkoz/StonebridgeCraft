package com.kastamonushop.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.applyAdjustmentOnce
import com.kastamonushop.app.viewmodel.applyAutoEnhance
import com.kastamonushop.app.viewmodel.applyBlurFast
import com.kastamonushop.app.viewmodel.applyBuiltinColorLookupPro
import com.kastamonushop.app.viewmodel.applyCameraRawJson
import com.kastamonushop.app.viewmodel.applyCinemaLook
import com.kastamonushop.app.viewmodel.applyColorLookup
import com.kastamonushop.app.viewmodel.applyDirectColorLookup
import com.kastamonushop.app.viewmodel.applyGalleryFilter
import com.kastamonushop.app.viewmodel.applyHslMixer
import com.kastamonushop.app.viewmodel.applyLensCorrection
import com.kastamonushop.app.viewmodel.applyLightDistort
import com.kastamonushop.app.viewmodel.applyMotionBlur
import com.kastamonushop.app.viewmodel.applyRadialBlur
import com.kastamonushop.app.viewmodel.applySharpenFast
import com.kastamonushop.app.viewmodel.clearHistogram
import com.kastamonushop.app.viewmodel.refreshHistogram
import com.kastamonushop.app.viewmodel.resetProxyPreview
import com.kastamonushop.app.viewmodel.updateProxyAdjustment
import com.kastamonushop.app.viewmodel.updateProxyBlur
import com.kastamonushop.app.viewmodel.updateProxyBuiltinColorLookup
import com.kastamonushop.app.viewmodel.updateProxyCameraRawJson
import com.kastamonushop.app.viewmodel.updateProxyCinemaLook
import com.kastamonushop.app.viewmodel.updateProxyColorLookup
import com.kastamonushop.app.viewmodel.updateProxyGalleryFilter
import com.kastamonushop.app.viewmodel.updateProxyHslMixer
import com.kastamonushop.app.viewmodel.updateProxyLensCorrection
import com.kastamonushop.app.viewmodel.updateProxyLightDistort
import com.kastamonushop.app.viewmodel.updateProxyMotionBlur
import com.kastamonushop.app.viewmodel.updateProxyRadialBlur
import com.kastamonushop.app.viewmodel.updateProxySharpen
import com.kastamonushop.app.viewmodel.computeAutoLevels
import com.kastamonushop.app.viewmodel.listBuiltinColorLookupsAsync
import com.kastamonushop.app.viewmodel.loadActiveLayerBoundsAsync
import kotlin.math.roundToInt

@Composable
internal fun BottomPanelsLightColor(
    panel: BottomPanel,
    ctx: BottomPanelHostContext
) {
    with(ctx) {
        when (panel) {
                BottomPanel.CAMERA_LIGHT_LIVE -> CameraRawProPanel(
                    s = s,
                    onPreview = { vm.updateProxyCameraRawJson(buildCameraRawProJson(s)) },
                    onImportXmp = ctx.actions.onImportXmp,
                    onReset = {
                        resetCameraRawProState(s)
                        vm.resetProxyPreview()
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { ctx.actions.onClearAdjustGpuPreviewOnly(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = {
                        vm.applyCameraRawJson(buildCameraRawProJson(s))
                        resetCameraRawProState(s)
                        vm.beginProxyPreview()
                    }
                )
                BottomPanel.LIGHT_LIVE -> LightLivePanel(
                    brightness = s.brightnessVal,
                    contrast = s.contrastVal,
                    onBrightness = {
                        s.brightnessVal = it
                        vm.updateProxyAdjustment("brightnessContrast", """{"brightness":${s.brightnessVal.roundToInt()},"contrast":${s.contrastVal.roundToInt()}}""")
                    },
                    onContrast = {
                        s.contrastVal = it
                        vm.updateProxyAdjustment("brightnessContrast", """{"brightness":${s.brightnessVal.roundToInt()},"contrast":${s.contrastVal.roundToInt()}}""")
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { ctx.actions.onClearAdjustGpuPreviewOnly(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = {
                        if (s.brightnessVal.roundToInt() != 0 || s.contrastVal.roundToInt() != 0) {
                            vm.applyAdjustmentOnce("brightnessContrast", """{"brightness":${s.brightnessVal.roundToInt()},"contrast":${s.contrastVal.roundToInt()}}""", "Işık & Kontrast")
                            s.brightnessVal = 0f; s.contrastVal = 0f
                        }
                    }
                )

                BottomPanel.COLOR_LIVE -> ColorLivePanel(
                    saturation = s.saturationVal,
                    hue = s.hueVal,
                    onSaturation = {
                        s.saturationVal = it
                        vm.updateProxyAdjustment("hueSaturation", """{"hue":${s.hueVal.roundToInt()},"saturation":${s.saturationVal.roundToInt()},"lightness":0}""")
                    },
                    onHue = {
                        s.hueVal = it
                        vm.updateProxyAdjustment("hueSaturation", """{"hue":${s.hueVal.roundToInt()},"saturation":${s.saturationVal.roundToInt()},"lightness":0}""")
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { ctx.actions.onClearAdjustGpuPreviewOnly(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = {
                        if (s.saturationVal.roundToInt() != 0 || s.hueVal.roundToInt() != 0) {
                            vm.applyAdjustmentOnce("hueSaturation", """{"hue":${s.hueVal.roundToInt()},"saturation":${s.saturationVal.roundToInt()},"lightness":0}""", "Renk & Canlılık")
                            s.saturationVal = 0f; s.hueVal = 0f
                        }
                    }
                )

                BottomPanel.LEVELS_LIVE -> LevelsProPanel(
                    s = s,
                    histogram = state.histogram,
                    onPreview = {
                        vm.updateProxyAdjustment("levels", s.buildLevelsProJson())
                        vm.refreshHistogram()
                    },
                    onAuto = {
                        vm.computeAutoLevels { auto ->
                            when (s.levelsChannelIdx) {
                                1 -> s.levelsRed = s.levelsRed.copy(inBlack = auto.redBlack, inWhite = auto.redWhite)
                                2 -> s.levelsGreen = s.levelsGreen.copy(inBlack = auto.greenBlack, inWhite = auto.greenWhite)
                                3 -> s.levelsBlue = s.levelsBlue.copy(inBlack = auto.blueBlack, inWhite = auto.blueWhite)
                                else -> s.levelsRgb = s.levelsRgb.copy(inBlack = auto.rgbBlack, inWhite = auto.rgbWhite)
                            }
                            vm.updateProxyAdjustment("levels", s.buildLevelsProJson())
                            vm.refreshHistogram(force = true)
                        }
                    },
                    onReset = {
                        s.resetLevelsPro()
                        vm.resetProxyPreview()
                        vm.refreshHistogram(force = true)
                    },
                    onClose = {
                        s.requestCloseActivePanelAction?.invoke() ?: run {
                            vm.clearHistogram()
                            ctx.actions.onClearAdjustGpuPreviewOnly()
                            s.activePanel = BottomPanel.DOCK
                            s.activeWorkspaceV2 = s.lastWorkspaceV2
                        }
                    },
                    onApply = {
                        vm.applyAdjustmentOnce("levels", s.buildLevelsProJson(), "Seviyeler")
                        s.resetLevelsPro()
                        vm.beginProxyPreview()
                        vm.refreshHistogram(force = true)
                    }
                )

                BottomPanel.COLOR_BAL_LIVE -> {
                    fun buildCbJson(): String =
                        "{\"shadows\":[${s.cbShadowCR.roundToInt()},${s.cbShadowMG.roundToInt()},${s.cbShadowYB.roundToInt()}],\"midtones\":[${s.cbCyanRedVal.roundToInt()},${s.cbMagentaGreenVal.roundToInt()},${s.cbYellowBlueVal.roundToInt()}],\"highlights\":[${s.cbHighCR.roundToInt()},${s.cbHighMG.roundToInt()},${s.cbHighYB.roundToInt()}],\"preserveLuminosity\":${s.cbPreserveLuminosity}}"
                    val curCR = when (s.cbToneIdx) { 0 -> s.cbShadowCR; 2 -> s.cbHighCR; else -> s.cbCyanRedVal }
                    val curMG = when (s.cbToneIdx) { 0 -> s.cbShadowMG; 2 -> s.cbHighMG; else -> s.cbMagentaGreenVal }
                    val curYB = when (s.cbToneIdx) { 0 -> s.cbShadowYB; 2 -> s.cbHighYB; else -> s.cbYellowBlueVal }
                    Column(
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(5.dp)
                    ) {
                        BottomEditorHeader(
                            title = "Renk Dengesi Pro",
                            subtitle = "Gölgeler, Orta Tonlar ve Aydınlıklar",
                            applyLabel = "Uygula",
                            onClose = {
                                s.requestCloseActivePanelAction?.invoke() ?: run {
                                    ctx.actions.onClearAdjustGpuPreviewOnly()
                                    vm.endProxyPreview()
                                    s.activePanel = BottomPanel.DOCK
                                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                                }
                            },
                            onApply = {
                                vm.applyAdjustmentOnce("colorBalance", buildCbJson(), "Renk dengesi")
                                s.resetColorBalancePro()
                                vm.beginProxyPreview()
                            }
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            listOf("Gölgeler", "Orta Tonlar", "Aydınlıklar").forEachIndexed { idx, lbl ->
                                ProPill(
                                    selected = s.cbToneIdx == idx,
                                    onClick = { s.cbToneIdx = idx },
                                    label = { Text(lbl, fontSize = 11.sp) }
                                )
                            }
                            ProPill(
                                selected = s.cbPreserveLuminosity,
                                onClick = {
                                    s.cbPreserveLuminosity = !s.cbPreserveLuminosity
                                    vm.updateProxyAdjustment("colorBalance", buildCbJson())
                                },
                                label = { Text(if (s.cbPreserveLuminosity) "Parlaklık Koru ✓" else "Parlaklık Koru", fontSize = 10.5.sp) }
                            )
                            ProPill(
                                selected = false,
                                onClick = {
                                    s.resetColorBalancePro()
                                    vm.resetProxyPreview()
                                },
                                label = { Text("Sıfırla", fontSize = 10.5.sp, color = Color(0xFFFF8A8A)) }
                            )
                        }
                        CompactSliderRow("Cyan / Kırmızı", "${curCR.roundToInt()}", curCR, -100f..100f, defaultValue = 0f) {
                            when (s.cbToneIdx) { 0 -> s.cbShadowCR = it; 2 -> s.cbHighCR = it; else -> s.cbCyanRedVal = it }
                            vm.updateProxyAdjustment("colorBalance", buildCbJson())
                        }
                        CompactSliderRow("Magenta / Yeşil", "${curMG.roundToInt()}", curMG, -100f..100f, defaultValue = 0f) {
                            when (s.cbToneIdx) { 0 -> s.cbShadowMG = it; 2 -> s.cbHighMG = it; else -> s.cbMagentaGreenVal = it }
                            vm.updateProxyAdjustment("colorBalance", buildCbJson())
                        }
                        CompactSliderRow("Sarı / Mavi", "${curYB.roundToInt()}", curYB, -100f..100f, defaultValue = 0f) {
                            when (s.cbToneIdx) { 0 -> s.cbShadowYB = it; 2 -> s.cbHighYB = it; else -> s.cbYellowBlueVal = it }
                            vm.updateProxyAdjustment("colorBalance", buildCbJson())
                        }
                    }
                }

                BottomPanel.CURVES_LIVE -> {
                    val density = LocalDensity.current
                    val topInsetPx = with(density) { 68.dp.toPx() }
                    val bottomInsetPx = if (s.measuredBottomBarPx > 10f) {
                        s.measuredBottomBarPx + with(density) { 42.dp.toPx() }
                    } else {
                        with(density) { 150.dp.toPx() }
                    }
                    fun exitCurveFocus(targetPanel: BottomPanel = BottomPanel.CURVES_LIVE) {
                        if (s.curveFocusActiveLayer || s.curveFocusBounds != null) {
                            s.curveFocusActiveLayer = false
                            s.curveFocusBounds = null
                            ctx.actions.onFitToSafeArea(s.pendingQuarterTurns, targetPanel)
                        }
                    }
                    LaunchedEffect(state.effectTargetAllLayers) {
                        if (state.effectTargetAllLayers && (s.curveFocusActiveLayer || s.curveFocusBounds != null)) {
                            exitCurveFocus(BottomPanel.CURVES_LIVE)
                        }
                    }
                    val activeLayer = state.layers.firstOrNull { it.isActive }
                    val activeNodes = s.activeCurveNodes()
                    val canDeleteNode = s.curveSelectedNodeIdx in 1 until (activeNodes.size - 1) && activeNodes.size > 2
                    Column(
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        BottomEditorHeader(
                            title = "Eğriler Pro (Curves)",
                            subtitle = when (s.curveEyedropperMode) {
                                1 -> "Siyah nokta için fotoğrafta en koyu alana dokun"
                                2 -> "Gri denge için fotoğrafta nötr alana dokun"
                                3 -> "Beyaz nokta için fotoğrafta en parlak alana dokun"
                                else -> "Noktaları sürükle veya boşluğa dokunarak yeni nokta ekle"
                            },
                            applyLabel = "Uygula",
                            onClose = {
                                val hadFocus = s.curveFocusActiveLayer || s.curveFocusBounds != null
                                s.curveFocusActiveLayer = false
                                s.curveFocusBounds = null
                                s.requestCloseActivePanelAction?.invoke() ?: run {
                                    s.curveOverlayExpanded = false
                                    s.curveEyedropperMode = 0
                                    vm.clearHistogram()
                                    ctx.actions.onClearAdjustGpuPreviewOnly()
                                    vm.endProxyPreview()
                                    s.activePanel = BottomPanel.DOCK
                                    s.activeWorkspaceV2 = s.lastWorkspaceV2
                                }
                                if (hadFocus) ctx.actions.onFitToSafeArea(s.pendingQuarterTurns, BottomPanel.DOCK)
                            },
                            onApply = {
                                val hadFocus = s.curveFocusActiveLayer || s.curveFocusBounds != null
                                s.curveEyedropperMode = 0
                                vm.applyAdjustmentOnce("curves", s.buildCurvesProJson(), "Eğriler")
                                s.resetAllCurves()
                                if (hadFocus) ctx.actions.onFitToSafeArea(s.pendingQuarterTurns, BottomPanel.CURVES_LIVE)
                                s.curveUndoStack = emptyList()
                                s.curveRedoStack = emptyList()
                                s.curveOverlayExpanded = true
                                vm.beginProxyPreview()
                                vm.refreshHistogram(force = true)
                            }
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            listOf("RGB", "Kırmızı", "Yeşil", "Mavi").forEachIndexed { idx, lbl ->
                                ProPill(
                                    selected = s.curveChannelIdx == idx,
                                    onClick = {
                                        // Bug #1 fix: NEVER call beginProxyPreview() here — switching channels preserves all channels!
                                        s.curveChannelIdx = idx
                                        s.curveSelectedNodeIdx = -1
                                    },
                                    label = { Text(lbl, fontSize = 11.5.sp) },
                                    modifier = Modifier.weight(1f)
                                )
                            }
                        }
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            if (!state.effectTargetAllLayers && activeLayer != null) {
                                ProPill(
                                    selected = s.curveFocusActiveLayer,
                                    minHeight = 44.dp,
                                    onClick = {
                                        if (s.curveFocusActiveLayer) {
                                            exitCurveFocus(BottomPanel.CURVES_LIVE)
                                        } else {
                                            val applyBounds: (FloatArray?) -> Unit = { arr ->
                                                if (arr != null && arr.size == 4 && (arr[2] - arr[0]) >= 8f && (arr[3] - arr[1]) >= 8f) {
                                                    s.curveFocusBounds = floatArrayOf(arr[0], arr[1], arr[2], arr[3])
                                                    s.curveFocusActiveLayer = true
                                                    s.canvasViewRef?.fitToDocRect(arr[0], arr[1], arr[2], arr[3], topInsetPx, bottomInsetPx)
                                                    s.cameraTick++
                                                } else {
                                                    vm.showActionHud("Seçili katmanda odaklanacak içerik yok")
                                                }
                                            }
                                            val cached = state.allLayerBounds.firstOrNull { it.layerId == activeLayer.id }
                                            if (cached != null) {
                                                applyBounds(floatArrayOf(cached.x0.toFloat(), cached.y0.toFloat(), cached.x1.toFloat(), cached.y1.toFloat()))
                                            } else {
                                                vm.loadActiveLayerBoundsAsync(applyBounds)
                                            }
                                        }
                                    },
                                    label = {
                                        Text(
                                            if (s.curveFocusActiveLayer) "Detaylı Eğriler ✓" else "Detaylı Eğriler",
                                            fontSize = 11.sp
                                        )
                                    }
                                )
                            }
                            if (canDeleteNode) {
                                ProPill(selected = false, onClick = {
                                    s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                                    s.curveRedoStack = emptyList()
                                    val updated = activeNodes.toMutableList().apply { removeAt(s.curveSelectedNodeIdx) }
                                    s.setActiveCurveNodes(updated)
                                    s.curveSelectedNodeIdx = -1
                                    if (s.isCurvesIdentity()) vm.resetProxyPreview() else vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                                    vm.refreshHistogram()
                                }, label = { Text("Nokta Sil", fontSize = 11.sp, color = Color(0xFFFF8A8A)) })
                            }
                            listOf(1 to "Siyah Damla", 2 to "Gri Damla", 3 to "Beyaz Damla").forEach { (mode, lbl) ->
                                ProPill(
                                    selected = s.curveEyedropperMode == mode,
                                    onClick = { s.curveEyedropperMode = if (s.curveEyedropperMode == mode) 0 else mode },
                                    label = { Text(lbl, fontSize = 10.5.sp) }
                                )
                            }
                            ProPill(selected = false, onClick = {
                                s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                                s.curveRedoStack = emptyList()
                                s.curveRgbNodes = listOf(0f to 0f, 0.25f to 0.18f, 0.50f to 0.50f, 0.75f to 0.82f, 1f to 1f)
                                s.curveChannelIdx = 0
                                vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                                vm.refreshHistogram()
                            }, label = { Text("S-Kontrast", fontSize = 11.sp) })
                            ProPill(selected = false, onClick = {
                                s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                                s.curveRedoStack = emptyList()
                                s.curveRgbNodes = listOf(0f to 0.08f, 0.25f to 0.28f, 0.50f to 0.52f, 0.75f to 0.78f, 1f to 0.94f)
                                s.curveChannelIdx = 0
                                vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                                vm.refreshHistogram()
                            }, label = { Text("Mat Film", fontSize = 11.sp) })
                            ProPill(selected = false, onClick = {
                                s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                                s.curveRedoStack = emptyList()
                                s.curveRgbNodes = listOf(0f to 0f, 0.25f to 0.34f, 0.50f to 0.62f, 0.75f to 0.85f, 1f to 1f)
                                s.curveChannelIdx = 0
                                vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                                vm.refreshHistogram()
                            }, label = { Text("Aydınlık", fontSize = 11.sp) })
                            ProPill(selected = false, onClick = {
                                // Bug #9 fix: Reset active channel to straight diagonal WITHOUT hiding curveOverlayExpanded!
                                s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                                s.curveRedoStack = emptyList()
                                s.resetActiveCurveChannel()
                                s.curveOverlayExpanded = true
                                if (s.isCurvesIdentity()) vm.resetProxyPreview() else vm.updateProxyAdjustment("curves", s.buildCurvesProJson())
                                vm.refreshHistogram(force = true)
                            }, label = { Text("Kanal Sıfırla", fontSize = 11.sp, color = Color(0xFFFFB74D)) })
                            ProPill(selected = false, onClick = {
                                // Bug #9 fix: Reset ALL channels to straight diagonal WITHOUT hiding curveOverlayExpanded!
                                s.curveUndoStack = (s.curveUndoStack + s.snapshotCurve()).takeLast(state.historyLimit.coerceAtLeast(25))
                                s.curveRedoStack = emptyList()
                                val hadFocus = s.curveFocusActiveLayer || s.curveFocusBounds != null
                                s.resetAllCurves()
                                if (hadFocus) ctx.actions.onFitToSafeArea(s.pendingQuarterTurns, BottomPanel.CURVES_LIVE)
                                s.curveOverlayExpanded = true
                                vm.resetProxyPreview()
                                vm.refreshHistogram(force = true)
                            }, label = { Text("Tümü Sıfırla", fontSize = 11.sp, color = Color(0xFFFF8A8A)) })
                        }
                    }
                }

                BottomPanel.BLUR_EDIT -> BlurEditPanel(
                    radius = s.blurRadiusVal,
                    onRadius = { s.blurRadiusVal = it; vm.updateProxyBlur(it) },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { ctx.actions.onClearAdjustGpuPreviewOnly(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = {
                        if (s.blurRadiusVal > 0.2f) {
                            vm.applyBlurFast(s.blurRadiusVal)
                            s.blurRadiusVal = 0f
                            vm.beginProxyPreview()
                        }
                    }
                )

                BottomPanel.SHARPEN_EDIT -> SharpenEditPanel(
                    amount = s.sharpenAmountVal,
                    onAmount = { s.sharpenAmountVal = it; vm.updateProxySharpen(it) },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { ctx.actions.onClearAdjustGpuPreviewOnly(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = {
                        if (s.sharpenAmountVal > 0.2f) {
                            vm.applySharpenFast(s.sharpenAmountVal)
                            s.sharpenAmountVal = 0f
                            vm.beginProxyPreview()
                        }
                    }
                )
                BottomPanel.HSL_MIXER_LIVE -> HslMixerPanel(
                    bandIdx = s.hslBandIdx, onBand = { s.hslBandIdx = it },
                    hues = s.hslHue, sats = s.hslSat, lums = s.hslLum,
                    tatActive = s.hslTatActive, onTatToggle = { s.hslTatActive = !s.hslTatActive },
                    tatParamIdx = s.hslTatParamIdx, onTatParam = { s.hslTatParamIdx = it },
                    onResetBand = {
                        val i = s.hslBandIdx.coerceIn(0, 7)
                        s.hslHue = s.hslHue.toMutableList().apply { this[i] = 0f }
                        s.hslSat = s.hslSat.toMutableList().apply { this[i] = 0f }
                        s.hslLum = s.hslLum.toMutableList().apply { this[i] = 0f }
                        vm.updateProxyHslMixer(s.hslHue, s.hslSat, s.hslLum)
                    },
                    onResetAll = {
                        s.resetHslPro()
                        vm.resetProxyPreview()
                    },
                    onUpdate = { h, sat, l ->
                        s.hslHue = h; s.hslSat = sat; s.hslLum = l
                        vm.updateProxyHslMixer(h, sat, l)
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { s.hslTatActive = false; vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = {
                        vm.applyHslMixer(s.hslHue, s.hslSat, s.hslLum)
                        val keepTat = s.hslTatActive
                        s.resetHslPro()
                        s.hslTatActive = keepTat
                        vm.beginProxyPreview()
                    }
                )
                BottomPanel.POSTER_THRESH_LIVE -> PosterThreshPanel(
                    isPoster = s.posterMode,
                    isTouched = s.posterTouched,
                    onMode = { isP ->
                        s.posterMode = isP
                        if (s.posterTouched) {
                            if (isP) vm.updateProxyAdjustment("posterize", """{"levels":${s.posterLevels.roundToInt()}}""")
                            else vm.updateProxyAdjustment("threshold", """{"level":${s.threshLevel.roundToInt()}}""")
                        }
                    },
                    posterLevels = s.posterLevels,
                    onPosterLevels = {
                        val prevInt = s.posterLevels.roundToInt()
                        val nextInt = it.roundToInt()
                        val wasTouched = s.posterTouched
                        s.posterTouched = true
                        s.posterLevels = it
                        if (!wasTouched || nextInt != prevInt) {
                            vm.updateProxyAdjustment("posterize", """{"levels":$nextInt}""")
                        }
                    },
                    threshLevel = s.threshLevel,
                    onThreshLevel = {
                        val prevInt = s.threshLevel.roundToInt()
                        val nextInt = it.roundToInt()
                        val wasTouched = s.posterTouched
                        s.posterTouched = true
                        s.threshLevel = it
                        if (!wasTouched || nextInt != prevInt) {
                            vm.updateProxyAdjustment("threshold", """{"level":$nextInt}""")
                        }
                    },
                    onReset = {
                        s.posterTouched = false
                        s.posterLevels = 8f
                        s.threshLevel = 128f
                        vm.resetProxyPreview()
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = {
                        if (s.posterTouched) {
                            if (s.posterMode) vm.applyAdjustmentOnce("posterize", """{"levels":${s.posterLevels.roundToInt()}}""", "Posterize")
                            else vm.applyAdjustmentOnce("threshold", """{"level":${s.threshLevel.roundToInt()}}""", "Eşik")
                            s.posterTouched = false
                            vm.beginProxyPreview()
                        }
                    }
                )
                BottomPanel.AUTO_ENHANCE_MENU -> AutoEnhancePanel(
                    onClose = { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 },
                    onPick = { mode, lbl -> vm.applyAutoEnhance(mode, lbl); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = null }
                )
                BottomPanel.CINEMA_LOOK_EDIT -> CinemaLookPanel(
                    thumbs = cinemaThumbs,
                    preset = s.cinemaPreset, onPreset = { s.cinemaPreset = it },
                    intensity = s.cinemaIntensity, onIntensity = { s.cinemaIntensity = it },
                    vignette = s.cinemaVignette, onVignette = { s.cinemaVignette = it },
                    grain = s.cinemaGrain, onGrain = { s.cinemaGrain = it },
                    onPreview = { vm.updateProxyCinemaLook(s.cinemaPreset, s.cinemaIntensity, s.cinemaVignette, s.cinemaGrain) },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = {
                        vm.applyCinemaLook(s.cinemaPreset, s.cinemaIntensity, s.cinemaVignette, s.cinemaGrain)
                        vm.beginProxyPreview()
                    }
                )
                BottomPanel.FILTER_GALLERY_EDIT -> FilterGalleryPanel(
                    thumbs = galleryThumbs,
                    kind = s.galleryKind,
                    onKind = { k ->
                        s.galleryKind = k
                        vm.updateProxyGalleryFilter(k, s.galleryAmount, s.galleryDetail)
                    },
                    amount = s.galleryAmount,
                    onAmount = { a ->
                        s.galleryAmount = a
                        if (s.galleryKind != "none") vm.updateProxyGalleryFilter(s.galleryKind, a, s.galleryDetail)
                    },
                    detail = s.galleryDetail,
                    onDetail = { d ->
                        s.galleryDetail = d
                        if (s.galleryKind != "none") vm.updateProxyGalleryFilter(s.galleryKind, s.galleryAmount, d)
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = { lbl ->
                        if (s.galleryKind != "none") {
                            vm.applyGalleryFilter(s.galleryKind, s.galleryAmount, s.galleryDetail, lbl)
                            s.galleryKind = "none"
                            vm.beginProxyPreview()
                        }
                    }
                )
                BottomPanel.LIGHT_DISTORT_EDIT -> LightDistortPanel(
                    thumbs = lightDistortThumbs,
                    kind = s.ldKind,
                    onKind = { k ->
                        s.ldKind = k
                        when (k) {
                            "lensFlare" -> { s.ldAmount = 55f; s.ldX = 35f; s.ldY = 30f; s.ldVariant = "moviePrime" }
                            "lensBlur" -> { s.ldAmount = 40f; s.ldDetail = 40f; s.ldVariant = "hexagon" }
                            "wave" -> { s.ldAmount = 40f; s.ldDetail = 55f; s.ldVariant = "sine" }
                            "spherize" -> { s.ldAmount = 55f; s.ldVariant = "normal" }
                            "twirl" -> { s.ldAmount = 90f; s.ldVariant = "" }
                        }
                        if (k == "none") vm.resetProxyPreview()
                        else vm.updateProxyLightDistort(k, s.ldAmount, s.ldDetail, s.ldX, s.ldY, s.ldVariant)
                    },
                    amount = s.ldAmount,
                    onAmount = { v ->
                        s.ldAmount = v
                        if (s.ldKind != "none") vm.updateProxyLightDistort(s.ldKind, v, s.ldDetail, s.ldX, s.ldY, s.ldVariant)
                    },
                    detail = s.ldDetail,
                    onDetail = { v ->
                        s.ldDetail = v
                        if (s.ldKind != "none") vm.updateProxyLightDistort(s.ldKind, s.ldAmount, v, s.ldX, s.ldY, s.ldVariant)
                    },
                    posX = s.ldX,
                    onPosX = { v ->
                        s.ldX = v
                        if (s.ldKind == "lensFlare") vm.updateProxyLightDistort(s.ldKind, s.ldAmount, s.ldDetail, v, s.ldY, s.ldVariant)
                    },
                    posY = s.ldY,
                    onPosY = { v ->
                        s.ldY = v
                        if (s.ldKind == "lensFlare") vm.updateProxyLightDistort(s.ldKind, s.ldAmount, s.ldDetail, s.ldX, v, s.ldVariant)
                    },
                    variant = s.ldVariant,
                    onVariant = { v ->
                        s.ldVariant = v
                        if (s.ldKind != "none") vm.updateProxyLightDistort(s.ldKind, s.ldAmount, s.ldDetail, s.ldX, s.ldY, v)
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = { lbl ->
                        if (s.ldKind != "none") {
                            vm.applyLightDistort(s.ldKind, s.ldAmount, s.ldDetail, s.ldX, s.ldY, s.ldVariant, lbl)
                            s.ldKind = "none"
                            vm.beginProxyPreview()
                        }
                    }
                )
                BottomPanel.MOTION_BLUR_EDIT -> MotionBlurPanel(
                    angle = s.motionBlurAngle, onAngle = { s.motionBlurAngle = it },
                    distance = s.motionBlurDistance, onDistance = { s.motionBlurDistance = it },
                    onPreview = { vm.updateProxyMotionBlur(s.motionBlurAngle, s.motionBlurDistance) },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = {
                        if (s.motionBlurDistance >= 1f) {
                            vm.applyMotionBlur(s.motionBlurAngle, s.motionBlurDistance)
                            s.motionBlurDistance = 0f
                            vm.beginProxyPreview()
                        }
                    }
                )
                BottomPanel.RADIAL_BLUR_EDIT -> RadialBlurPanel(
                    amount = s.radialBlurAmount, onAmount = { s.radialBlurAmount = it },
                    method = s.radialBlurMethod, onMethod = { s.radialBlurMethod = it },
                    onPreview = { vm.updateProxyRadialBlur(s.radialBlurAmount, s.radialBlurMethod) },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = {
                        if (s.radialBlurAmount >= 1f) {
                            vm.applyRadialBlur(s.radialBlurAmount, s.radialBlurMethod)
                            s.radialBlurAmount = 0f
                            vm.beginProxyPreview()
                        }
                    }
                )
                BottomPanel.LENS_CORRECTION_EDIT -> LensCorrectionPanel(
                    s = s,
                    onPreview = { vm.updateProxyLensCorrection(s.lensDistortion, s.lensVignette, s.lensRedCyan, s.lensBlueYellow, s.lensVertical, s.lensHorizontal) },
                    onReset = {
                        s.lensDistortion = 0f; s.lensVignette = 0f; s.lensRedCyan = 0f
                        s.lensBlueYellow = 0f; s.lensVertical = 0f; s.lensHorizontal = 0f
                        vm.resetProxyPreview()
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = {
                        vm.applyLensCorrection(s.lensDistortion, s.lensVignette, s.lensRedCyan, s.lensBlueYellow, s.lensVertical, s.lensHorizontal) {
                            s.singleFingerPanMode = false
                            s.activePanel = BottomPanel.DOCK
                            s.activeWorkspaceV2 = null
                        }
                    }
                )
                BottomPanel.LUT_IMPORT_EDIT -> {
                    var builtinLooks by remember { mutableStateOf<List<Pair<String, String>>>(emptyList()) }
                    var selectedBuiltinLookId by remember { mutableStateOf("") }
                    LaunchedEffect(Unit) {
                        vm.listBuiltinColorLookupsAsync { builtinLooks = it }
                    }
                    CubeLutPanel(
                        fileName = if (selectedBuiltinLookId.isNotBlank()) {
                            builtinLooks.firstOrNull { it.first == selectedBuiltinLookId }?.second ?: selectedBuiltinLookId
                        } else s.lutFileName,
                        opacityPct = s.lutOpacity,
                        builtinLooks = builtinLooks,
                        selectedBuiltinLookId = selectedBuiltinLookId,
                        onSelectBuiltinLook = { lookId ->
                            selectedBuiltinLookId = lookId
                            vm.updateProxyBuiltinColorLookup(lookId, (s.lutOpacity / 100f).coerceIn(0f, 1f))
                        },
                        applyDirect = s.lutApplyDirect,
                        onApplyDirectChange = { s.lutApplyDirect = it },
                        onExportCube = { ctx.actions.onExportLutCube() },
                        onPickFile = {
                            selectedBuiltinLookId = ""
                            ctx.actions.onImportLut()
                        },
                        onOpacity = {
                            s.lutOpacity = it
                            if (selectedBuiltinLookId.isNotBlank()) {
                                vm.updateProxyBuiltinColorLookup(selectedBuiltinLookId, (it / 100f).coerceIn(0f, 1f))
                            } else if (s.lutText.isNotBlank()) {
                                vm.updateProxyColorLookup(s.lutFileName, s.lutText, it)
                            }
                        },
                        onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                        onApply = {
                            if (s.lutApplyDirect) {
                                if (selectedBuiltinLookId.isNotBlank()) {
                                    vm.applyDirectColorLookup(selectedBuiltinLookId, "", "", opacityPct = s.lutOpacity) {
                                        selectedBuiltinLookId = ""
                                        vm.beginProxyPreview()
                                    }
                                } else if (s.lutText.isNotBlank()) {
                                    vm.applyDirectColorLookup("", s.lutFileName, s.lutText, opacityPct = s.lutOpacity) {
                                        vm.beginProxyPreview()
                                    }
                                }
                            } else if (selectedBuiltinLookId.isNotBlank()) {
                                vm.applyBuiltinColorLookupPro(selectedBuiltinLookId, (s.lutOpacity / 100f).coerceIn(0f, 1f)) {
                                    selectedBuiltinLookId = ""
                                    vm.beginProxyPreview()
                                }
                            } else if (s.lutText.isNotBlank()) {
                                vm.applyColorLookup(s.lutFileName, s.lutText, s.lutOpacity)
                                vm.beginProxyPreview()
                            }
                        }
                    )
                }
                BottomPanel.SHADOWS_HIGHLIGHTS_EDIT -> ShadowsHighlightsProPanel(
                    vm = vm,
                    s = s,
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } }
                )
                BottomPanel.REPLACE_COLOR_EDIT -> ReplaceColorProPanel(
                    vm = vm,
                    state = state,
                    s = s,
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } }
                )
                BottomPanel.MATCH_COLOR_EDIT -> MatchColorProPanel(
                    vm = vm,
                    state = state,
                    s = s,
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } }
                )
                BottomPanel.SMART_BLUR_EDIT -> SmartBlurProPanel(
                    vm = vm,
                    s = s,
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } }
                )
                BottomPanel.MORPH_MIN_MAX_EDIT -> MorphMinMaxProPanel(
                    vm = vm,
                    s = s,
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } }
                )
                BottomPanel.CUSTOM_KERNEL_EDIT -> CustomKernelProPanel(
                    vm = vm,
                    s = s,
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } }
                )
                BottomPanel.DISPLACE_EDIT -> DisplaceProPanel(
                    vm = vm,
                    state = state,
                    s = s,
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } }
                )
                BottomPanel.ADAPTIVE_WIDE_ANGLE_EDIT -> AdaptiveWideAngleProPanel(
                    vm = vm,
                    state = state,
                    s = s,
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } }
                )
                BottomPanel.MEZZOTINT_VIDEO_EDIT -> MezzotintVideoProPanel(
                    vm = vm,
                    s = s,
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } }
                )
                BottomPanel.QUICK_EFFECTS_EDIT -> QuickEffectsProPanel(
                    vm = vm,
                    s = s,
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } }
                )
                BottomPanel.FILTER_GALLERY_PRO_EDIT -> FilterGalleryProPanel(
                    vm = vm,
                    s = s,
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } }
                )
            else -> Unit
        }
    }
}
