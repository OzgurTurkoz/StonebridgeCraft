package com.kastamonushop.app

import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Redo
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.addLayer
import com.kastamonushop.app.viewmodel.applySymmetryPro
import com.kastamonushop.app.viewmodel.closeDocumentTabPro
import com.kastamonushop.app.viewmodel.deselect
import com.kastamonushop.app.viewmodel.clearSelection
import com.kastamonushop.app.viewmodel.getEngineProgressPermille
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import com.kastamonushop.app.viewmodel.dismissPaintRecoveryHint
import com.kastamonushop.app.viewmodel.dropFloatingSelectionPro
import com.kastamonushop.app.viewmodel.enterMaskPaintMode
import com.kastamonushop.app.viewmodel.exitMaskPaintMode
import com.kastamonushop.app.viewmodel.floatSelectionPro
import com.kastamonushop.app.viewmodel.liquifyRedo
import com.kastamonushop.app.viewmodel.liquifyUndo
import com.kastamonushop.app.viewmodel.newDocumentTabPro
import com.kastamonushop.app.viewmodel.redo
import com.kastamonushop.app.viewmodel.refreshHistogram
import com.kastamonushop.app.viewmodel.refreshOpenDocuments
import com.kastamonushop.app.viewmodel.repeatLastFilterPro
import com.kastamonushop.app.viewmodel.resetProxyPreview
import com.kastamonushop.app.viewmodel.saveProjectDraft
import com.kastamonushop.app.viewmodel.saveToDeviceGallery
import com.kastamonushop.app.viewmodel.selectInverse
import com.kastamonushop.app.viewmodel.setColorBlindnessProofPro
import com.kastamonushop.app.viewmodel.setCompareOriginalHold
import com.kastamonushop.app.viewmodel.smartObjectAction
import com.kastamonushop.app.viewmodel.switchDocumentTabPro
import com.kastamonushop.app.viewmodel.toggleLayerVisibility
import com.kastamonushop.app.viewmodel.toggleQuickMaskMode
import com.kastamonushop.app.viewmodel.undo
import com.kastamonushop.app.viewmodel.updateBrush
import com.kastamonushop.app.viewmodel.updateProxyAdjustment
import com.kastamonushop.app.viewmodel.updateProxyPuppetWarp
import com.kastamonushop.app.viewmodel.actionsRecordStopPro
import kotlin.math.min
import kotlin.math.roundToInt
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.ui.unit.Dp

@Composable
internal fun BoxScope.StudioTopBarAndHud(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    focusMode: Boolean,
    onFocusModeChange: (Boolean) -> Unit,
    cameraLocked: Boolean,
    onCameraLockedChange: (Boolean) -> Unit,
    topHudOffset: Dp,
    topDrawerOffset: Dp,
    onDismissLivePanelIfActive: () -> Unit,
    onFitToSafeArea: (Int, BottomPanel) -> Unit,
    onExportDoc: (String) -> Unit,
    onPickGalleryImage: () -> Unit,
    onOpenDocument: () -> Unit,
    hasDirectSelection: Boolean
) {
    val context = LocalContext.current
    val density = LocalDensity.current
    val layout = rememberStudioLayoutInfo()
        // Clean loading indicator while decoding/baking heavy 12MP images (v4.0.6: live % + progress bar)
        if (state.isBusy) {
            var engineProgress by remember { mutableStateOf<Float?>(null) }
            LaunchedEffect(state.isBusy) {
                while (true) {
                    val pm = withContext(Dispatchers.Default) { vm.getEngineProgressPermille() }
                    engineProgress = if (pm > 0) (pm / 1000f).coerceIn(0f, 1f) else null
                    delay(80L)
                }
            }
            val effectiveProgress = state.busyProgress ?: engineProgress
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color(0x66111217))
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null
                    ) {},
                contentAlignment = Alignment.Center
            ) {
                Surface(
                    shape = RoundedCornerShape(18.dp),
                    color = Color(0xEE1E2028),
                    tonalElevation = 10.dp
                ) {
                    Column(
                        modifier = Modifier
                            .widthIn(min = 220.dp, max = 280.dp)
                            .padding(horizontal = 18.dp, vertical = 14.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(18.dp),
                                strokeWidth = 2.5.dp,
                                color = MaterialTheme.colorScheme.primary
                            )
                            Text(
                                text = state.busyLabel.ifBlank { "İşleniyor..." },
                                color = Color.White,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Medium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f)
                            )
                            if (effectiveProgress != null) {
                                Text(
                                    text = "${(effectiveProgress * 100f).toInt()}%",
                                    color = MaterialTheme.colorScheme.primary,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Bold
                                )
                            }
                            TextButton(
                                onClick = { vm.cancelActiveJobsPro() },
                                modifier = Modifier.heightIn(min = 44.dp),
                                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)
                            ) {
                                Text("İptal", color = Color(0xFFFF8A8A), fontSize = 12.sp, fontWeight = FontWeight.Bold)
                            }
                        }
                        if (effectiveProgress != null) {
                            LinearProgressIndicator(
                                progress = { effectiveProgress },
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(4.dp)
                                    .clip(RoundedCornerShape(2.dp)),
                                color = MaterialTheme.colorScheme.primary,
                                trackColor = Color(0x33FFFFFF)
                            )
                        } else {
                            LinearProgressIndicator(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(4.dp)
                                    .clip(RoundedCornerShape(2.dp)),
                                color = MaterialTheme.colorScheme.primary,
                                trackColor = Color(0x33FFFFFF)
                            )
                        }
                    }
                }
            }
        }
        // v4.2.2: Compact Icon Selection Pill — auto-hidden during active drawing/loupe or modal overlays
        val showSelectionPill = state.selectionBounds != null &&
            s.loupeScreenPos == null &&
            !focusMode &&
            !s.showLayers &&
            !s.showHistoryDrawer &&
            !s.showOpenMenu &&
            !s.showExportProDialog &&
            s.activeWorkspaceV2 == null
        if (showSelectionPill) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .then(if (layout.isLandscape) Modifier.displayCutoutPadding() else Modifier)
                    .statusBarsPadding()
                    .padding(
                        top = if (layout.isLandscape) (if (state.openDocuments.size > 1) 96.dp else 52.dp) else topHudOffset + 4.dp,
                        start = if (layout.isLandscape) 8.dp else 12.dp,
                        end = if (layout.isLandscape) 8.dp else 12.dp
                    ),
                contentAlignment = Alignment.TopCenter
            ) {
                StudioSelectionActionPill(
                    onDeselect = { vm.deselect() },
                    onClearSelection = { vm.clearSelection() },
                    onInvertSelection = { vm.selectInverse() },
                    onFloatMove = { vm.floatSelectionPro(copy = false) },
                    onFloatCopy = { vm.floatSelectionPro(copy = true) },
                    onDropFloating = { vm.dropFloatingSelectionPro() }
                )
            }
        }

        LaunchedEffect(state.docInfo?.name, state.layers.size) {
            vm.refreshOpenDocuments()
        }

        // v2.9.34 Parça 6: Multi-Document Tab Strip (visible automatically when 2+ documents are open)
        if (state.openDocuments.size > 1) {
            Surface(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .then(if (layout.isLandscape) Modifier.displayCutoutPadding() else Modifier)
                    .statusBarsPadding()
                    .padding(
                        top = if (layout.isLandscape) 48.dp else 64.dp,
                        start = 8.dp,
                        end = 8.dp
                    )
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
                                                onDismissLivePanelIfActive()
                                                vm.switchDocumentTabPro(tab.index)
                                            }
                                        }
                                        .padding(vertical = 8.dp)
                                )
                                IconButton(
                                    onClick = {
                                        if (tab.dirty) {
                                            s.confirmDestructiveAction = "${tab.name} sekmesinde kaydedilmemiş değişiklikler var. Kapatılsın mı?" to {
                                                onDismissLivePanelIfActive()
                                                vm.closeDocumentTabPro(tab.index)
                                            }
                                        } else {
                                            onDismissLivePanelIfActive()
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
                            onDismissLivePanelIfActive()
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
                .then(if (layout.isLandscape) Modifier.displayCutoutPadding() else Modifier)
                .statusBarsPadding()
                .padding(
                    start = 8.dp,
                    end = 8.dp,
                    top = if (layout.isLandscape) 2.dp else 6.dp,
                    bottom = if (layout.isLandscape) 2.dp else 6.dp
                )
                .then(if (layout.isLandscape) Modifier.wrapContentWidth() else Modifier.fillMaxWidth()),
            shape = RoundedCornerShape(if (layout.isLandscape) 14.dp else 18.dp),
            color = StudioV2Colors.GlassBar,
            border = androidx.compose.foundation.BorderStroke(1.dp, StudioV2Colors.GlassBorder),
            tonalElevation = 6.dp
        ) {
            Row(
                modifier = Modifier
                    .then(if (layout.isLandscape) Modifier.wrapContentWidth() else Modifier.fillMaxWidth())
                    .padding(horizontal = if (layout.isLandscape) 6.dp else 4.dp, vertical = if (layout.isLandscape) 0.dp else 4.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = if (layout.isLandscape) Arrangement.spacedBy(2.dp) else Arrangement.SpaceEvenly
            ) {
                TopBarButton(
                    icon = Icons.AutoMirrored.Filled.Undo,
                    label = "Geri",
                    compact = layout.isLandscape,
                    enabled = when (s.activePanel) {
                        BottomPanel.LIQUIFY_EDIT -> state.liquifyCanUndo
                        BottomPanel.PUPPET_WARP_EDIT -> s.puppetUndoStack.isNotEmpty()
                        BottomPanel.CURVES_LIVE -> s.curveUndoStack.isNotEmpty()
                        BottomPanel.TEXT_EDIT -> s.textUndoStack.isNotEmpty()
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
                            BottomPanel.TEXT_EDIT -> {
                                if (s.textUndoStack.isNotEmpty()) {
                                    val prev = s.textUndoStack.last()
                                    s.textRedoStack = (s.textRedoStack + s.snapshotTextEdit()).takeLast(30)
                                    s.textUndoStack = s.textUndoStack.dropLast(1)
                                    s.restoreTextEdit(prev)
                                    vm.showActionHud("Metin geri alındı")
                                }
                            }
                            else -> {
                                if (s.activePanel == BottomPanel.MIRROR_EDIT || s.activePanel == BottomPanel.CROP_MENU) {
                                    onDismissLivePanelIfActive()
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
                    compact = layout.isLandscape,
                    enabled = when (s.activePanel) {
                        BottomPanel.LIQUIFY_EDIT -> state.liquifyCanRedo
                        BottomPanel.PUPPET_WARP_EDIT -> s.puppetRedoStack.isNotEmpty()
                        BottomPanel.CURVES_LIVE -> s.curveRedoStack.isNotEmpty()
                        BottomPanel.TEXT_EDIT -> s.textRedoStack.isNotEmpty()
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
                            BottomPanel.TEXT_EDIT -> {
                                if (s.textRedoStack.isNotEmpty()) {
                                    val next = s.textRedoStack.last()
                                    s.textUndoStack = (s.textUndoStack + s.snapshotTextEdit()).takeLast(30)
                                    s.textRedoStack = s.textRedoStack.dropLast(1)
                                    s.restoreTextEdit(next)
                                    vm.showActionHud("Metin ileri alındı")
                                }
                            }
                            else -> {
                                if (s.activePanel == BottomPanel.MIRROR_EDIT || s.activePanel == BottomPanel.CROP_MENU) {
                                    onDismissLivePanelIfActive()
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
                    compact = layout.isLandscape,
                    onClick = { s.showLayers = !s.showLayers }
                )

                Box {
                    TopBarButton(
                        icon = Icons.Default.Save,
                        label = "Kaydet",
                        compact = layout.isLandscape,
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
                                    onExportDoc(buildUniqueExportFilename(ext))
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
                        compact = layout.isLandscape,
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
                                        onFitToSafeArea(s.pendingQuarterTurns, s.activePanel)
                                    }
                                )
                                MoreTile(
                                    icon = Icons.Default.Fullscreen,
                                    label = "Odak",
                                    onClick = {
                                        s.showOpenMenu = false
                                        onFocusModeChange(true)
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
                                        onPickGalleryImage()
                                    }
                                )
                                MoreTile(
                                    icon = Icons.Default.AddPhotoAlternate,
                                    label = "Katman",
                                    onClick = {
                                        s.showOpenMenu = false
                                        s.openAsLayer = true
                                        onPickGalleryImage()
                                    }
                                )
                                MoreTile(
                                    icon = Icons.Default.FolderOpen,
                                    label = "Proje Aç",
                                    onClick = {
                                        s.showOpenMenu = false
                                        s.openAsLayer = false
                                        onOpenDocument()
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
                                MoreTile(
                                    icon = Icons.Default.Home,
                                    label = "Ana Ekran",
                                    onClick = {
                                        s.showOpenMenu = false
                                        s.showExitSaveDialog = true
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
                                        onDismissLivePanelIfActive()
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
        if (state.paintRecoveryHint == null) state.statusMessage?.let { msg ->
            val isErrorMsg = "Çözüm:" in msg || "hatası" in msg.lowercase()
            Surface(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .then(if (layout.isLandscape) Modifier.displayCutoutPadding() else Modifier)
                    .navigationBarsPadding()
                    .padding(
                        start = if (layout.isLandscape) 12.dp else 16.dp,
                        end = if (layout.isLandscape) 12.dp else 16.dp,
                        bottom = if (layout.isLandscape) 12.dp else if (s.measuredBottomBarPx > 10f) with(density) { s.measuredBottomBarPx.toDp() + 54.dp } else if (s.activePanel == BottomPanel.DOCK) 142.dp else 244.dp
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
                modifier = if (layout.isLandscape) {
                    Modifier
                        .align(Alignment.CenterStart)
                        .displayCutoutPadding()
                        .padding(start = 8.dp, bottom = 0.dp)
                } else {
                    Modifier
                        .align(Alignment.CenterStart)
                        .padding(
                            start = 6.dp,
                            bottom = if (s.measuredBottomBarPx > 10f) with(density) { (s.measuredBottomBarPx * 0.5f).toDp() } else 90.dp
                        )
                }
            )
        }
        // v4.0.4 Split Bottom HUD: Zoom/Lock (bottom-left) + Hold-to-Compare (bottom-right)
        val hudBottomDp = if (s.measuredBottomBarPx > 10f) {
            with(density) { s.measuredBottomBarPx.toDp() + 6.dp }
        } else if (s.activePanel == BottomPanel.DOCK) {
            94.dp
        } else {
            196.dp
        }
        val showBottomHud = !focusMode && !s.showLayers && !s.showHistoryDrawer && !s.showOpenMenu && !s.showExportProDialog && s.activeWorkspaceV2 == null
        if (showBottomHud) {
            val zPct = remember(s.cameraTick, state.docInfo) {
                ((s.canvasViewRef?.getCurrentZoom() ?: 1f) * 100f).roundToInt().coerceIn(5, 2400)
            }
            val rotDeg = remember(s.cameraTick) {
                s.canvasViewRef?.getCurrentRotationDeg() ?: 0
            }
            StudioZoomLockPill(
                zoomPercent = zPct,
                rotationDeg = rotDeg,
                cameraLocked = cameraLocked,
                onResetView = { onFitToSafeArea(s.pendingQuarterTurns, s.activePanel) },
                onToggleCameraLock = {
                    val nextLocked = !cameraLocked
                    onCameraLockedChange(nextLocked)
                    vm.showActionHud(if (nextLocked) "Zoom & Döndürme Kilitlendi" else "Kamera Kilidi Açıldı")
                },
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .then(if (layout.isLandscape) Modifier.displayCutoutPadding() else Modifier)
                    .navigationBarsPadding()
                    .padding(
                        start = if (layout.isLandscape) 10.dp else 12.dp,
                        bottom = if (layout.isLandscape) 10.dp else hudBottomDp
                    )
            )
            if (!hasDirectSelection && s.activePanel != BottomPanel.SYMMETRY_PRO_EDIT) {
                StudioComparePill(
                    compareActive = state.compareOriginal,
                    onCompareHold = { hold ->
                        if (s.activePanel != BottomPanel.SYMMETRY_PRO_EDIT) {
                            vm.setCompareOriginalHold(hold)
                        }
                    },
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .then(if (layout.isLandscape) Modifier.displayCutoutPadding() else Modifier)
                        .navigationBarsPadding()
                        .padding(
                            end = if (layout.isLandscape) 10.dp else 12.dp,
                            bottom = if (layout.isLandscape) 10.dp else hudBottomDp
                        )
                )
            }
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
                    .then(if (layout.isLandscape) Modifier.displayCutoutPadding() else Modifier)
                    .statusBarsPadding()
                    .padding(
                        top = (if (layout.isLandscape) (if (state.openDocuments.size > 1) 102.dp else 54.dp) else topHudOffset) + if (state.selectionBounds != null && s.loupeScreenPos == null) 54.dp else 6.dp,
                        start = if (layout.isLandscape) 8.dp else 12.dp,
                        end = if (layout.isLandscape) 8.dp else 12.dp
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
                        modifier = Modifier.heightIn(min = 44.dp),
                        shape = RoundedCornerShape(22.dp),
                        color = Color(0xDD1E3A8A),
                        border = androidx.compose.foundation.BorderStroke(1.dp, Color(0xAA60A5FA))
                    ) {
                        Row(
                            modifier = Modifier.heightIn(min = 44.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Box(
                                modifier = Modifier
                                    .heightIn(min = 44.dp)
                                    .clickable {
                                        val cycle = listOf("vertical", "horizontal", "dual", "radial")
                                        val idx = cycle.indexOf(s.symMode)
                                        val nextMode = cycle[(idx + 1) % cycle.size]
                                        val docW = (state.docInfo?.width ?: 2048u).toFloat()
                                        val docH = (state.docInfo?.height ?: 2048u).toFloat()
                                        s.symMode = nextMode
                                        s.symPathLabel = null
                                        s.symShowGuide = true
                                        vm.applySymmetryPro(
                                            mode = nextMode,
                                            centerX = s.symCenterXNorm * docW,
                                            centerY = s.symCenterYNorm * docH,
                                            rotationDeg = s.symRotationDeg,
                                            segments = s.symSegments
                                        )
                                        val nextLabel = when (nextMode) {
                                            "vertical" -> "Simetri: Dikey"
                                            "horizontal" -> "Simetri: Yatay"
                                            "dual" -> "Simetri: 4'lü (Çift Eksen)"
                                            else -> "Simetri: Radyal (${s.symSegments})"
                                        }
                                        vm.showActionHud(nextLabel)
                                    }
                                    .padding(start = 14.dp, end = 10.dp),
                                contentAlignment = Alignment.Center
                            ) {
                                Text(
                                    text = "Simetri: $symLabel",
                                    color = Color.White,
                                    fontSize = 11.5.sp,
                                    fontWeight = FontWeight.Medium
                                )
                            }
                            Box(
                                modifier = Modifier
                                    .width(1.dp)
                                    .height(20.dp)
                                    .background(Color(0x5593C5FD))
                            )
                            Box(
                                modifier = Modifier
                                    .size(44.dp)
                                    .clickable { s.activePanel = BottomPanel.SYMMETRY_PRO_EDIT },
                                contentAlignment = Alignment.Center
                            ) {
                                Icon(
                                    imageVector = StudioIcons.TuneSliders,
                                    contentDescription = "Simetri Ayarları",
                                    tint = Color(0xFFDBEAFE),
                                    modifier = Modifier.size(16.dp)
                                )
                            }
                            Box(
                                modifier = Modifier
                                    .width(1.dp)
                                    .height(20.dp)
                                    .background(Color(0x5593C5FD))
                            )
                            Box(
                                modifier = Modifier
                                    .size(44.dp)
                                    .clickable {
                                        s.symMode = "off"
                                        s.symPathLabel = null
                                        vm.applySymmetryPro("off", 0f, 0f, 0f, s.symSegments)
                                        vm.showActionHud("Simetri kapatıldı")
                                    },
                                contentAlignment = Alignment.Center
                            ) {
                                Icon(
                                    imageVector = StudioIcons.CloseThin,
                                    contentDescription = "Simetriyi Kapat",
                                    tint = Color(0xFFBFDBFE),
                                    modifier = Modifier.size(15.dp)
                                )
                            }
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
                    val activeLayer = remember(state.layers) { state.layers.firstOrNull { it.isActive } }
                    val canRasterize = activeLayer != null && !activeLayer.locked && (activeLayer.isSmartObject || activeLayer.isText)
                    val isEraserTool = state.activeTool == ActiveTool.ERASER || state.activeTool == ActiveTool.PAINT_ERASER
                    Surface(
                        shape = RoundedCornerShape(16.dp),
                        color = Color(0xF01C2130),
                        border = androidx.compose.foundation.BorderStroke(1.dp, Color(0xFF4F9CFF)),
                        tonalElevation = 8.dp
                    ) {
                        Column(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                Text(
                                    hintMsg,
                                    color = Color.White,
                                    fontSize = 11.5.sp,
                                    modifier = Modifier.weight(1f, fill = false),
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis
                                )
                                IconButton(onClick = { vm.dismissPaintRecoveryHint() }, modifier = Modifier.size(44.dp)) {
                                    Icon(Icons.Default.Close, contentDescription = "Kapat", tint = Color(0xFFB4BCD0), modifier = Modifier.size(16.dp))
                                }
                            }
                            Row(
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                if (canRasterize) {
                                    Button(
                                        onClick = {
                                            vm.smartObjectAction("rasterizeLayer")
                                            vm.dismissPaintRecoveryHint()
                                        },
                                        modifier = Modifier.heightIn(min = 44.dp),
                                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                                    ) {
                                        Text("Piksele Çevir", fontSize = 11.sp, maxLines = 1)
                                    }
                                }
                                if (canRasterize && isEraserTool) {
                                    OutlinedButton(
                                        onClick = {
                                            vm.enterMaskPaintMode(hideWithBlack = true)
                                            vm.dismissPaintRecoveryHint()
                                        },
                                        modifier = Modifier.heightIn(min = 44.dp),
                                        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                                    ) {
                                        Text("Maske ile Sil", fontSize = 11.sp, maxLines = 1, color = Color.White)
                                    }
                                }
                                if (!isEraserTool || activeLayer?.locked == true || activeLayer?.isGroup == true) {
                                    if (canRasterize) {
                                        OutlinedButton(
                                            onClick = {
                                                vm.addLayer()
                                                vm.dismissPaintRecoveryHint()
                                            },
                                            modifier = Modifier.heightIn(min = 44.dp),
                                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                                        ) {
                                            Text("Yeni Katman", fontSize = 11.sp, maxLines = 1, color = Color.White)
                                        }
                                    } else {
                                        Button(
                                            onClick = {
                                                vm.addLayer()
                                                vm.dismissPaintRecoveryHint()
                                            },
                                            modifier = Modifier.heightIn(min = 44.dp),
                                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                                        ) {
                                            Text("Üstüne Katman Aç", fontSize = 11.sp, maxLines = 1)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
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
                onExitFocus = { onFocusModeChange(false) },
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .statusBarsPadding()
                    .padding(top = 12.dp, end = 12.dp)
            )
        }
}
