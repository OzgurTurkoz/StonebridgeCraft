package com.kastamonushop.app

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.RotateLeft
import androidx.compose.material.icons.automirrored.filled.RotateRight
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.applyBlendIf
import com.kastamonushop.app.viewmodel.applyLayerStyleStack
import com.kastamonushop.app.viewmodel.applyPhotoMirror
import com.kastamonushop.app.viewmodel.applyPuppetWarp
import com.kastamonushop.app.viewmodel.applyTransformBatch
import com.kastamonushop.app.viewmodel.clearLayerEffects
import com.kastamonushop.app.viewmodel.copyActiveLayerStyle
import com.kastamonushop.app.viewmodel.cropCanvasWithAngle
import com.kastamonushop.app.viewmodel.fetchPuppetMeshSegments
import com.kastamonushop.app.viewmodel.perspectiveCrop
import com.kastamonushop.app.viewmodel.resetBlendIf
import com.kastamonushop.app.viewmodel.resetProxyPreview
import com.kastamonushop.app.viewmodel.resizeImage
import com.kastamonushop.app.viewmodel.updateProxyBlendIf
import com.kastamonushop.app.viewmodel.updateProxyImageResize
import com.kastamonushop.app.viewmodel.updateProxyLayerStyleStack
import com.kastamonushop.app.viewmodel.updateProxyPuppetWarp
import com.kastamonushop.app.viewmodel.updateProxyRotateArbitrary
import com.kastamonushop.app.viewmodel.pasteLayerStyleToActive
import com.kastamonushop.app.viewmodel.resetEngineStylePresetsPro
import uniffi.kastamonushop_ffi.PuppetPinPoint
import kotlin.math.abs
import kotlin.math.roundToInt

@Composable
internal fun BottomPanelsTransformCrop(
    panel: BottomPanel,
    ctx: BottomPanelHostContext
) {
    with(ctx) {
        when (panel) {
                BottomPanel.CROP_MENU -> {
                    val hasPendingTransform = s.pendingQuarterTurns != 0 || s.pendingFlipH || s.pendingFlipV
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        IconButton(
                            onClick = {
                                s.requestCloseActivePanelAction?.invoke() ?: run {
                                    if (hasPendingTransform) ctx.actions.onClearGpuPreview()
                                    s.activePanel = BottomPanel.DOCK
                                }
                            },
                            modifier = Modifier.size(44.dp)
                        ) {
                            Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Geri", tint = Color.White, modifier = Modifier.size(20.dp))
                        }
                        Row(
                            modifier = Modifier
                                .weight(1f)
                                .horizontalScroll(ctx.actions.cropScrollState),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            SlimToolChip(Icons.Default.Crop, "Oran Kırp", false, onClick = {
                                    if (hasPendingTransform) ctx.actions.onClearGpuPreview()
                                    s.cropScale = 0.90f
                                    s.cropFreeMode = false
                                    s.cropScale = 0.90f
                                    val dw0 = state.docInfo?.width?.toInt() ?: 2048
                                    val dh0 = state.docInfo?.height?.toInt() ?: 2048
                                    val r0 = computeCropRect(dw0, dh0, s.selectedCropPreset.ratio, 0.90f)
                                    s.cropNormL = (r0[0].toFloat() / dw0).coerceIn(0f, 1f)
                                    s.cropNormT = (r0[1].toFloat() / dh0).coerceIn(0f, 1f)
                                    s.cropNormR = ((r0[0] + r0[2]).toFloat() / dw0).coerceIn(0f, 1f)
                                    s.cropNormB = ((r0[1] + r0[3]).toFloat() / dh0).coerceIn(0f, 1f)
                                    s.activePanel = BottomPanel.CROP_RATIO_EDIT
                                }
                            )
                            SlimToolChip(Icons.Default.Transform, "Perspektif", false, onClick = {
                                    if (hasPendingTransform) ctx.actions.onClearGpuPreview()
                                    s.pTl = Offset(0.12f, 0.12f)
                                    s.pTr = Offset(0.88f, 0.12f)
                                    s.pBr = Offset(0.88f, 0.88f)
                                    s.pBl = Offset(0.12f, 0.88f)
                                    s.activePanel = BottomPanel.PERSPECTIVE_CROP_EDIT
                                }
                            )
                            SlimToolChip(Icons.Default.PhotoSizeSelectLarge, "Boyut", false, onClick = {
                                    if (hasPendingTransform) ctx.actions.onClearGpuPreview()
                                    val dw0 = state.docInfo?.width?.toInt() ?: 1080
                                    val dh0 = state.docInfo?.height?.toInt() ?: 1080
                                    s.resizeWidthText = dw0.toString()
                                    s.resizeHeightText = dh0.toString()
                                    s.resizeLockAspect = true
                                    s.resizeResample = "lanczos"
                                    vm.beginProxyPreview()
                                    s.activePanel = BottomPanel.IMAGE_RESIZE_EDIT
                                }
                            )
                            SlimToolChip(Icons.Default.AspectRatio, "Akıllı Ölçek", false, onClick = {
                                    if (hasPendingTransform) ctx.actions.onClearGpuPreview()
                                    s.casScaleX = 100f; s.casScaleY = 100f; s.casAmount = 100f; s.casProtectSkinTones = true
                                    vm.beginProxyPreview()
                                    s.activePanel = BottomPanel.CONTENT_AWARE_SCALE_EDIT
                                }
                            )
                            SlimToolChip(Icons.AutoMirrored.Filled.RotateLeft, "90° Sol", false, onClick = {
                                    s.pendingQuarterTurns = (s.pendingQuarterTurns + 3) % 4
                                    ctx.actions.onPushGpuTransformPreview(s.pendingQuarterTurns, s.pendingFlipH, s.pendingFlipV)
                                }
                            )
                            SlimToolChip(Icons.AutoMirrored.Filled.RotateRight, "90° Sağ", false, onClick = {
                                    s.pendingQuarterTurns = (s.pendingQuarterTurns + 1) % 4
                                    ctx.actions.onPushGpuTransformPreview(s.pendingQuarterTurns, s.pendingFlipH, s.pendingFlipV)
                                }
                            )
                            SlimToolChip(Icons.Default.Flip, "Yatay", s.pendingFlipH, onClick = {
                                    s.pendingFlipH = !s.pendingFlipH
                                    ctx.actions.onPushGpuTransformPreview(s.pendingQuarterTurns, s.pendingFlipH, s.pendingFlipV)
                                }
                            )
                            SlimToolChip(Icons.Default.SwapVert, "Dikey", s.pendingFlipV, onClick = {
                                    s.pendingFlipV = !s.pendingFlipV
                                    ctx.actions.onPushGpuTransformPreview(s.pendingQuarterTurns, s.pendingFlipH, s.pendingFlipV)
                                }
                            )
                        }
                        if (hasPendingTransform) {
                            Button(
                                onClick = {
                                    val t = s.pendingQuarterTurns
                                    val fh = s.pendingFlipH
                                    val fv = s.pendingFlipV
                                    s.pendingQuarterTurns = 0
                                    s.pendingFlipH = false
                                    s.pendingFlipV = false
                                    vm.applyTransformBatch(t, fh, fv) {
                                        s.singleFingerPanMode = false
                                        s.activePanel = BottomPanel.DOCK
                                    }
                                },
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                                modifier = Modifier.height(34.dp)
                            ) {
                                Text("Uygula", fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                            }
                        }
                    }
                }

                BottomPanel.CROP_RATIO_EDIT -> {
                    val docW = state.docInfo?.width?.toInt() ?: 2048
                    val docH = state.docInfo?.height?.toInt() ?: 2048
                    val cropX = (s.cropNormL * docW).roundToInt().coerceIn(0, (docW - 4).coerceAtLeast(0))
                    val cropY = (s.cropNormT * docH).roundToInt().coerceIn(0, (docH - 4).coerceAtLeast(0))
                    val cropW = ((s.cropNormR - s.cropNormL) * docW).roundToInt().coerceIn(4, (docW - cropX).coerceAtLeast(4))
                    val cropH = ((s.cropNormB - s.cropNormT) * docH).roundToInt().coerceIn(4, (docH - cropY).coerceAtLeast(4))
                    val syncFromPreset = { ratio: Float?, sc: Float ->
                        val r = computeCropRect(docW, docH, ratio, sc)
                        s.cropNormL = (r[0].toFloat() / docW).coerceIn(0f, 1f)
                        s.cropNormT = (r[1].toFloat() / docH).coerceIn(0f, 1f)
                        s.cropNormR = ((r[0] + r[2]).toFloat() / docW).coerceIn(0f, 1f)
                        s.cropNormB = ((r[1] + r[3]).toFloat() / docH).coerceIn(0f, 1f)
                    }
                    Column(
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        BottomEditorHeader(
                            title = "Kırp (${cropW}×${cropH})",
                            subtitle = if (kotlin.math.abs(s.cropAngleDeg) > 0.1f) "Ufuk: ${"%.1f".format(s.cropAngleDeg)}° • 4 köşeden ayarla" else "4 köşeden boyutlandır veya içinden tutup taşı",
                            applyLabel = "Uygula",
                            onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { s.cropAngleDeg = 0f; vm.endProxyPreview(); s.singleFingerPanMode = false; s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                            onApply = {
                                val angle = s.cropAngleDeg
                                vm.cropCanvasWithAngle(cropX, cropY, cropW, cropH, angle) {
                                    s.cropAngleDeg = 0f
                                    s.activePanel = BottomPanel.DOCK
                                    s.activeWorkspaceV2 = null
                                }
                            }
                        )
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .horizontalScroll(ctx.actions.effectScrollState),
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            ProPill(
                                selected = s.cropFreeMode,
                                onClick = { s.cropFreeMode = true },
                                label = { Text("Serbest", fontSize = 11.sp) }
                            )
                            CROP_PRESETS.forEach { preset ->
                                ProPill(
                                    selected = !s.cropFreeMode && preset == s.selectedCropPreset,
                                    onClick = {
                                        s.cropFreeMode = false
                                        s.selectedCropPreset = preset
                                        syncFromPreset(preset.ratio, s.cropScale)
                                    },
                                    label = { Text(preset.label, fontSize = 11.sp) }
                                )
                            }
                        }
                        CompactSliderRow("Alan", "%${(s.cropScale * 100).roundToInt()}", s.cropScale, 0.40f..1.0f, defaultValue = 1.0f, onChange = {
                            s.cropScale = it
                            syncFromPreset(if (s.cropFreeMode) null else s.selectedCropPreset.ratio, it)
                        })
                        CompactSliderRow("Düzleştir", "${"%.1f".format(s.cropAngleDeg)}°", s.cropAngleDeg, -45f..45f, defaultValue = 0f, onChange = {
                            s.cropAngleDeg = it
                            vm.updateProxyRotateArbitrary(it)
                        })
                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            listOf("thirds" to "Üçler", "golden" to "Altın Oran", "diagonal" to "Diyagonal", "none" to "Izgara Yok").forEach { (id, lbl) ->
                                ProPill(
                                    selected = s.cropGridMode == id,
                                    onClick = { s.cropGridMode = id },
                                    label = { Text(lbl, fontSize = 10.sp) }
                                )
                            }
                        }
                    }
                }

                BottomPanel.PERSPECTIVE_CROP_EDIT -> {
                    val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
                    val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
                    Column(
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        BottomEditorHeader(
                            title = "Perspektif Kırpma",
                            subtitle = "4 mavi köşeyi belge/nesne köşelerine sürükle, Uygula de",
                            applyLabel = "Uygula",
                            onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                            onApply = {
                                vm.perspectiveCrop(
                                    s.pTl.x * docW, s.pTl.y * docH,
                                    s.pTr.x * docW, s.pTr.y * docH,
                                    s.pBr.x * docW, s.pBr.y * docH,
                                    s.pBl.x * docW, s.pBl.y * docH
                                )
                                s.activePanel = BottomPanel.DOCK
                                s.activeWorkspaceV2 = null
                            }
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                "Eğik belge, tablo veya bina cephesini düzleştirir.",
                                color = Color(0xFFB4B9CB),
                                fontSize = 11.sp
                            )
                            TextButton(onClick = {
                                s.pTl = Offset(0.12f, 0.12f)
                                s.pTr = Offset(0.88f, 0.12f)
                                s.pBr = Offset(0.88f, 0.88f)
                                s.pBl = Offset(0.12f, 0.88f)
                            }) {
                                Text("Sıfırla", fontSize = 11.sp)
                            }
                        }
                    }
                }

                BottomPanel.PUPPET_WARP_EDIT -> {
                    fun refreshPuppet(pins: List<PuppetPinPoint> = s.puppetPins, mode: String = s.puppetMode, dens: String = s.puppetDensity, exp: Float = s.puppetExpansion, showM: Boolean = s.puppetShowMesh) {
                        if (pins.isEmpty() && !showM) {
                            vm.resetProxyPreview()
                        } else {
                            vm.updateProxyPuppetWarp(pins, mode, dens, exp, includeMesh = showM)
                        }
                    }
                    PuppetWarpPanel(
                        pinCount = s.puppetPins.size,
                        selectedPin = s.puppetPins.getOrNull(s.puppetSelectedIdx),
                        mode = s.puppetMode,
                        density = s.puppetDensity,
                        expansion = s.puppetExpansion,
                        showMesh = s.puppetShowMesh,
                        onMode = { m ->
                            s.puppetMode = m
                            refreshPuppet(mode = m)
                        },
                        onDensity = { d ->
                            s.puppetDensity = d
                            refreshPuppet(dens = d)
                        },
                        onExpansion = { ex ->
                            s.puppetExpansion = ex
                            refreshPuppet(exp = ex)
                        },
                        onToggleMesh = {
                            val nextM = !s.puppetShowMesh
                            s.puppetShowMesh = nextM
                            if (nextM) vm.fetchPuppetMeshSegments(s.puppetPins, s.puppetMode, s.puppetDensity, s.puppetExpansion)
                        },
                        onRotateSelected = { deg ->
                            val idx = s.puppetSelectedIdx
                            if (idx in s.puppetPins.indices) {
                                val old = s.puppetPins[idx]
                                val updated = s.puppetPins.toMutableList()
                                updated[idx] = PuppetPinPoint(old.srcX, old.srcY, old.dstX, old.dstY, deg, old.depth)
                                s.puppetPins = updated
                                refreshPuppet(pins = updated)
                            }
                        },
                        onDepthDelta = { delta ->
                            val idx = s.puppetSelectedIdx
                            if (idx in s.puppetPins.indices) {
                                s.puppetUndoStack = s.puppetUndoStack + listOf(s.puppetPins)
                                s.puppetRedoStack = emptyList()
                                val old = s.puppetPins[idx]
                                val updated = s.puppetPins.toMutableList()
                                updated[idx] = PuppetPinPoint(old.srcX, old.srcY, old.dstX, old.dstY, old.rotateDeg, (old.depth + delta).coerceIn(-10, 10))
                                s.puppetPins = updated
                                refreshPuppet(pins = updated)
                            }
                        },
                        onNudgeSelected = { ndx, ndy ->
                            val idx = s.puppetSelectedIdx
                            if (idx in s.puppetPins.indices) {
                                s.puppetUndoStack = s.puppetUndoStack + listOf(s.puppetPins)
                                s.puppetRedoStack = emptyList()
                                val old = s.puppetPins[idx]
                                val updated = s.puppetPins.toMutableList()
                                updated[idx] = PuppetPinPoint(old.srcX, old.srcY, old.dstX + ndx, old.dstY + ndy, old.rotateDeg, old.depth)
                                s.puppetPins = updated
                                refreshPuppet(pins = updated)
                            }
                        },
                        onDeleteSelected = {
                            if (s.puppetSelectedIdx in s.puppetPins.indices) {
                                s.puppetUndoStack = s.puppetUndoStack + listOf(s.puppetPins)
                                s.puppetRedoStack = emptyList()
                                val next = s.puppetPins.toMutableList().apply { removeAt(s.puppetSelectedIdx) }
                                s.puppetPins = next
                                s.puppetSelectedIdx = next.lastIndex
                                refreshPuppet(pins = next)
                            }
                        },
                        onReset = {
                            if (s.puppetPins.isNotEmpty()) {
                                s.puppetUndoStack = s.puppetUndoStack + listOf(s.puppetPins)
                                s.puppetRedoStack = emptyList()
                            }
                            s.puppetPins = emptyList()
                            s.puppetSelectedIdx = -1
                            if (s.puppetShowMesh) {
                                vm.updateProxyPuppetWarp(emptyList(), s.puppetMode, s.puppetDensity, s.puppetExpansion, includeMesh = true)
                            } else {
                                vm.resetProxyPreview()
                            }
                        },
                        onClose = {
                            s.requestCloseActivePanelAction?.invoke() ?: run {
                                s.puppetPins = emptyList()
                                s.puppetSelectedIdx = -1
                                s.puppetShowMesh = false
                                vm.endProxyPreview()
                                s.activePanel = BottomPanel.DOCK
                            }
                        },
                        onApply = {
                            if (s.puppetPins.isNotEmpty()) {
                                vm.applyPuppetWarp(
                                    s.puppetPins,
                                    s.puppetMode,
                                    s.puppetDensity,
                                    s.puppetExpansion
                                ) {
                                    s.puppetPins = emptyList()
                                    s.puppetSelectedIdx = -1
                                    s.puppetShowMesh = false
                                    s.puppetUndoStack = emptyList()
                                    s.puppetRedoStack = emptyList()
                                    s.activePanel = BottomPanel.DOCK
                                    s.activeWorkspaceV2 = null
                                }
                            }
                        }
                    )
                }

                BottomPanel.IMAGE_RESIZE_EDIT -> ImageResizePanel(
                    origW = state.docInfo?.width?.toInt() ?: 1080,
                    origH = state.docInfo?.height?.toInt() ?: 1080,
                    widthText = s.resizeWidthText,
                    heightText = s.resizeHeightText,
                    lockAspect = s.resizeLockAspect,
                    resample = s.resizeResample,
                    onWidthText = { txt ->
                        val clean = txt.filter { it.isDigit() }.take(4)
                        s.resizeWidthText = clean
                        if (s.resizeLockAspect) {
                            val ow = (state.docInfo?.width?.toInt() ?: 1080).coerceAtLeast(1)
                            val oh = (state.docInfo?.height?.toInt() ?: 1080).coerceAtLeast(1)
                            val nw = clean.toIntOrNull()
                            if (nw != null && nw > 0) {
                                s.resizeHeightText = ((nw.toFloat() * oh / ow).roundToInt().coerceIn(16, 8192)).toString()
                            }
                        }
                        val cw = s.resizeWidthText.toIntOrNull()
                        val ch = s.resizeHeightText.toIntOrNull()
                        if (cw != null && ch != null && cw >= 16 && ch >= 16) {
                            vm.updateProxyImageResize(cw.coerceIn(16, 8192), ch.coerceIn(16, 8192), s.resizeResample)
                        }
                    },
                    onHeightText = { txt ->
                        val clean = txt.filter { it.isDigit() }.take(4)
                        s.resizeHeightText = clean
                        if (s.resizeLockAspect) {
                            val ow = (state.docInfo?.width?.toInt() ?: 1080).coerceAtLeast(1)
                            val oh = (state.docInfo?.height?.toInt() ?: 1080).coerceAtLeast(1)
                            val nh = clean.toIntOrNull()
                            if (nh != null && nh > 0) {
                                s.resizeWidthText = ((nh.toFloat() * ow / oh).roundToInt().coerceIn(16, 8192)).toString()
                            }
                        }
                        val cw = s.resizeWidthText.toIntOrNull()
                        val ch = s.resizeHeightText.toIntOrNull()
                        if (cw != null && ch != null && cw >= 16 && ch >= 16) {
                            vm.updateProxyImageResize(cw.coerceIn(16, 8192), ch.coerceIn(16, 8192), s.resizeResample)
                        }
                    },
                    onToggleLock = { s.resizeLockAspect = !s.resizeLockAspect },
                    onPreset = { pw, ph ->
                        val cw = pw.coerceIn(16, 8192)
                        val ch = ph.coerceIn(16, 8192)
                        s.resizeWidthText = cw.toString()
                        s.resizeHeightText = ch.toString()
                        vm.updateProxyImageResize(cw, ch, s.resizeResample)
                    },
                    onResample = {
                        s.resizeResample = it
                        val cw = s.resizeWidthText.toIntOrNull() ?: (state.docInfo?.width?.toInt() ?: 1080)
                        val ch = s.resizeHeightText.toIntOrNull() ?: (state.docInfo?.height?.toInt() ?: 1080)
                        vm.updateProxyImageResize(cw, ch, it)
                    },
                    onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                    onApply = {
                        val tw = s.resizeWidthText.toIntOrNull()?.coerceIn(16, 8192) ?: (state.docInfo?.width?.toInt() ?: 1080)
                        val th = s.resizeHeightText.toIntOrNull()?.coerceIn(16, 8192) ?: (state.docInfo?.height?.toInt() ?: 1080)
                        vm.resizeImage(tw, th, s.resizeResample)
                        s.activePanel = BottomPanel.DOCK
                        s.activeWorkspaceV2 = null
                    }
                )
                BottomPanel.MIRROR_EDIT -> {
                    val isEnine = s.selectedMirrorMode.isVerticalAxis
                    Column(
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        BottomEditorHeader(
                            title = "Ayna Efekti",
                            subtitle = "Fotoğraf üzerinde parmağınla çizgiyi sürükle",
                            applyLabel = "Uygula",
                            onClose = {
                                s.requestCloseActivePanelAction?.invoke() ?: run {
                                    ctx.actions.onClearGpuPreview()
                                    s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2
                                }
                            },
                            onApply = {
                                val modeId = s.selectedMirrorMode.id
                                val ratio = s.mirrorAxisRatio
                                vm.applyPhotoMirror(modeId, ratio) {
                                    s.panelHasUnsavedEdits = false
                                }
                            }
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            ProPill(
                                selected = isEnine,
                                onClick = {
                                    s.selectedMirrorMode = MIRROR_MODES[0]
                                    s.panelHasUnsavedEdits = true
                                    ctx.actions.onPushMirrorProxyPreview(s.selectedMirrorMode, s.mirrorAxisRatio)
                                },
                                label = { Text("Ayna (Enine)", fontSize = 11.sp) }
                            )
                            ProPill(
                                selected = !isEnine,
                                onClick = {
                                    s.selectedMirrorMode = MIRROR_MODES[2]
                                    s.panelHasUnsavedEdits = true
                                    ctx.actions.onPushMirrorProxyPreview(s.selectedMirrorMode, s.mirrorAxisRatio)
                                },
                                label = { Text("Ayna (Boyuna)", fontSize = 11.sp) }
                            )
                            Spacer(modifier = Modifier.weight(1f))
                            // Flip mirrored side (Sol->Sağ <-> Sağ->Sol, Üst->Alt <-> Alt->Üst)
                            OutlinedButton(
                                onClick = {
                                    s.selectedMirrorMode = when (s.selectedMirrorMode.id) {
                                        "enine_auto" -> MIRROR_MODES[1]
                                        "enine_flip" -> MIRROR_MODES[0]
                                        "boyuna_auto" -> MIRROR_MODES[3]
                                        else -> MIRROR_MODES[2]
                                    }
                                    s.panelHasUnsavedEdits = true
                                    ctx.actions.onPushMirrorProxyPreview(s.selectedMirrorMode, s.mirrorAxisRatio)
                                },
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 2.dp),
                                modifier = Modifier.height(32.dp)
                            ) {
                                Icon(Icons.Default.SwapHoriz, contentDescription = "Yön Çevir", modifier = Modifier.size(16.dp))
                                Spacer(modifier = Modifier.width(4.dp))
                                Text("Ters", fontSize = 11.sp)
                            }
                        }
                        CompactSliderRow(
                            label = "Pozisyon",
                            valueText = "%${(s.mirrorAxisRatio * 100).roundToInt()}",
                            value = s.mirrorAxisRatio,
                            range = 0.05f..0.95f,
                            defaultValue = 0.50f
                        ) {
                            s.mirrorAxisRatio = it
                            s.panelHasUnsavedEdits = true
                            ctx.actions.onPushMirrorProxyPreview(s.selectedMirrorMode, it)
                        }
                    }
                }

                BottomPanel.LAYER_FX_EDIT -> {
                    val fxSlots = remember { createDefaultMultiFxSlots() }
                    MultiFxLayerStyleStudioPanel(
                        slots = fxSlots,
                        hasCopiedStyle = state.hasCopiedStyle,
                        onCopyStyle = { vm.copyActiveLayerStyle() },
                        onPasteStyle = {
                            vm.endProxyPreview()
                            vm.pasteLayerStyleToActive {
                                s.activePanel = BottomPanel.DOCK
                            }
                        },
                        onResetStylePresets = {
                            vm.resetEngineStylePresetsPro()
                        },
                        engineStyleStrip = {
                            val satinSlot = fxSlots.firstOrNull { it.kind == "satin" }
                            EngineStyleAndContourStrip(
                                vm = vm,
                                activeContour = satinSlot?.contourName ?: "Linear",
                                onSelectContour = { cn ->
                                    satinSlot?.let {
                                        it.contourName = cn
                                        it.enabled = true
                                        vm.updateProxyLayerStyleStack(buildMultiFxStackJson(fxSlots))
                                    }
                                },
                                onApplied = {
                                    vm.endProxyPreview()
                                    s.activePanel = BottomPanel.DOCK
                                }
                            )
                        },
                        onPreviewStack = { json -> vm.updateProxyLayerStyleStack(json) },
                        onClearAll = {
                            vm.clearLayerEffects()
                            vm.endProxyPreview()
                            s.activePanel = BottomPanel.DOCK
                        },
                        onClose = {
                            s.requestCloseActivePanelAction?.invoke() ?: run {
                                vm.endProxyPreview()
                                s.activePanel = BottomPanel.DOCK
                            }
                        },
                        onApply = { json ->
                            vm.applyLayerStyleStack(json)
                            vm.beginProxyPreview()
                        }
                    )
                }

                BottomPanel.BLEND_IF_EDIT -> {
                    val activeName = state.layers.firstOrNull { it.isActive }?.name ?: "Katman"
                    fun pushBi() {
                        vm.updateProxyBlendIf(
                            s.blendIfThisBlack.roundToInt(),
                            s.blendIfThisWhite.roundToInt(),
                            s.blendIfUnderBlack.roundToInt(),
                            s.blendIfUnderWhite.roundToInt(),
                            s.blendIfFeather.roundToInt()
                        )
                    }
                    BlendIfPanel(
                        layerName = activeName,
                        thisBlack = s.blendIfThisBlack, onThisBlack = { s.blendIfThisBlack = it; pushBi() },
                        thisWhite = s.blendIfThisWhite, onThisWhite = { s.blendIfThisWhite = it; pushBi() },
                        underBlack = s.blendIfUnderBlack, onUnderBlack = { s.blendIfUnderBlack = it; pushBi() },
                        underWhite = s.blendIfUnderWhite, onUnderWhite = { s.blendIfUnderWhite = it; pushBi() },
                        feather = s.blendIfFeather, onFeather = { s.blendIfFeather = it; pushBi() },
                        onReset = {
                            s.blendIfThisBlack = 0f; s.blendIfThisWhite = 255f
                            s.blendIfUnderBlack = 0f; s.blendIfUnderWhite = 255f; s.blendIfFeather = 20f
                            vm.resetBlendIf()
                        },
                        onClose = { s.requestCloseActivePanelAction?.invoke() ?: run { vm.endProxyPreview(); s.activePanel = BottomPanel.DOCK; s.activeWorkspaceV2 = s.lastWorkspaceV2 } },
                        onApply = {
                            vm.applyBlendIf(
                                s.blendIfThisBlack.roundToInt(),
                                s.blendIfThisWhite.roundToInt(),
                                s.blendIfUnderBlack.roundToInt(),
                                s.blendIfUnderWhite.roundToInt(),
                                s.blendIfFeather.roundToInt()
                            )
                            vm.beginProxyPreview()
                        }
                    )
                }
            else -> Unit
        }
    }
}
