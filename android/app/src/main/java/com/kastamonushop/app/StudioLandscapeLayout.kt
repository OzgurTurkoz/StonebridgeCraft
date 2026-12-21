package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.displayCutoutPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ChevronLeft
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel

internal data class StudioLayoutInfo(
    val isLandscape: Boolean,
    val leftRailWidthDp: Dp = 64.dp,
    val sidePanelWidthDp: Dp = 336.dp,
    val workspaceSheetWidthDp: Dp = 360.dp
)

@Composable
internal fun rememberStudioLayoutInfo(): StudioLayoutInfo {
    val config = LocalConfiguration.current
    val isLandscape = config.screenWidthDp > config.screenHeightDp && config.screenWidthDp >= 560
    val sidePanelWidthDp = minOf(336.dp, (config.screenWidthDp * 0.42f).dp)
    val workspaceSheetWidthDp = minOf(360.dp, (config.screenWidthDp * 0.44f).dp)
    return StudioLayoutInfo(
        isLandscape = isLandscape,
        leftRailWidthDp = 64.dp,
        sidePanelWidthDp = sidePanelWidthDp,
        workspaceSheetWidthDp = workspaceSheetWidthDp
    )
}

@Composable
internal fun StudioVerticalDockRailV2(
    activeWorkspace: StudioWorkspace?,
    onSelectWorkspace: (StudioWorkspace) -> Unit,
    onOpenSearch: () -> Unit,
    modifier: Modifier = Modifier
) {
    val haptic = LocalHapticFeedback.current
    Column(
        modifier = modifier
            .fillMaxHeight()
            .width(64.dp)
            .padding(horizontal = 4.dp, vertical = 6.dp),
        verticalArrangement = Arrangement.SpaceEvenly,
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        StudioWorkspace.entries.forEach { ws ->
            val selected = activeWorkspace == ws
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(if (selected) Color(0x1EFFFFFF) else Color.Transparent)
                    .clickable {
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        onSelectWorkspace(ws)
                    }
                    .padding(vertical = 8.dp, horizontal = 2.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center
            ) {
                Icon(
                    imageVector = ws.icon,
                    contentDescription = ws.fullTitle,
                    tint = if (selected) StudioV2Colors.Amber else StudioV2Colors.TextPrimary,
                    modifier = Modifier.size(19.dp)
                )
                Spacer(modifier = Modifier.height(2.dp))
                Text(
                    text = ws.shortTitle,
                    color = if (selected) StudioV2Colors.Amber else StudioV2Colors.TextMuted,
                    fontSize = 10.sp,
                    fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(14.dp))
                .background(StudioV2Colors.AmberSoft)
                .border(1.dp, StudioV2Colors.AmberBorder, RoundedCornerShape(14.dp))
                .clickable {
                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    onOpenSearch()
                }
                .padding(vertical = 8.dp, horizontal = 2.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center
        ) {
            Icon(
                imageVector = Icons.Default.Search,
                contentDescription = "Araç Ara",
                tint = StudioV2Colors.Amber,
                modifier = Modifier.size(19.dp)
            )
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = "Ara",
                color = StudioV2Colors.Amber,
                fontSize = 10.sp,
                fontWeight = FontWeight.Bold,
                maxLines = 1
            )
        }
    }
}

@Composable
internal fun LandscapePanelCollapseTab(
    collapsed: Boolean,
    onToggle: () -> Unit,
    modifier: Modifier = Modifier
) {
    val shape = RoundedCornerShape(topStart = 12.dp, bottomStart = 12.dp)
    Surface(
        onClick = onToggle,
        modifier = modifier
            .width(24.dp)
            .height(64.dp),
        shape = shape,
        color = StudioV2Colors.GlassBar,
        border = BorderStroke(1.dp, StudioV2Colors.GlassBorder),
        tonalElevation = 8.dp
    ) {
        Box(contentAlignment = Alignment.Center) {
            Icon(
                imageVector = if (collapsed) Icons.Default.ChevronLeft else Icons.Default.ChevronRight,
                contentDescription = if (collapsed) "Paneli Göster" else "Paneli Gizle",
                tint = StudioV2Colors.TextPrimary,
                modifier = Modifier.size(18.dp)
            )
        }
    }
}

@Composable
internal fun BoxScope.StudioLandscapeChromeHost(
    layout: StudioLayoutInfo,
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    studioFonts: List<EditorViewModel.StudioFontOption>,
    cinemaThumbs: List<ImageBitmap>,
    galleryThumbs: List<ImageBitmap>,
    lightDistortThumbs: List<ImageBitmap>,
    actions: BottomPanelHostActions
) {
    val density = LocalDensity.current
    if (s.activePanel == BottomPanel.DOCK) {
        Surface(
            modifier = Modifier
                .align(Alignment.CenterStart)
                .displayCutoutPadding()
                .navigationBarsPadding()
                .statusBarsPadding()
                .padding(start = 8.dp, top = 8.dp, bottom = 8.dp)
                .fillMaxHeight()
                .onGloballyPositioned { coords ->
                    val w = coords.size.width.toFloat() + with(density) { 12.dp.toPx() }
                    if (kotlin.math.abs(w - s.measuredLeftRailPx) > 4f) {
                        s.measuredLeftRailPx = w
                    }
                },
            shape = RoundedCornerShape(20.dp),
            color = StudioV2Colors.GlassBar,
            border = BorderStroke(1.dp, StudioV2Colors.GlassBorder),
            tonalElevation = 10.dp
        ) {
            StudioVerticalDockRailV2(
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
    } else {
        Row(
            modifier = Modifier
                .align(Alignment.CenterEnd)
                .displayCutoutPadding()
                .navigationBarsPadding()
                .statusBarsPadding()
                .padding(end = 8.dp, top = 8.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            LandscapePanelCollapseTab(
                collapsed = s.landscapePanelCollapsed,
                onToggle = {
                    s.landscapePanelCollapsed = !s.landscapePanelCollapsed
                    if (s.landscapePanelCollapsed) {
                        s.measuredRightPanelPx = 0f
                    }
                }
            )
            if (!s.landscapePanelCollapsed) {
                Surface(
                    modifier = Modifier
                        .width(layout.sidePanelWidthDp)
                        .fillMaxHeight()
                        .onGloballyPositioned { coords ->
                            val w = coords.size.width.toFloat() + with(density) { 12.dp.toPx() }
                            if (kotlin.math.abs(w - s.measuredRightPanelPx) > 4f) {
                                s.measuredRightPanelPx = w
                            }
                        },
                    shape = RoundedCornerShape(22.dp),
                    color = StudioV2Colors.GlassBar,
                    border = BorderStroke(1.dp, StudioV2Colors.GlassBorder),
                    tonalElevation = 10.dp
                ) {
                    StudioBottomPanelHost(
                        vm = vm,
                        state = state,
                        s = s,
                        studioFonts = studioFonts,
                        cinemaThumbs = cinemaThumbs,
                        galleryThumbs = galleryThumbs,
                        lightDistortThumbs = lightDistortThumbs,
                        actions = actions,
                        isLandscape = true
                    )
                }
            }
        }
    }
}
