package com.kastamonushop.app

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyEqualize
import com.kastamonushop.app.viewmodel.quickSaveToGallery
import com.kastamonushop.app.viewmodel.updateBrush
import androidx.compose.foundation.layout.BoxScope

@Composable
internal fun BoxScope.StudioDialogsAndSheets(
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onGoHome: () -> Unit,
    onDismissLivePanelIfActive: () -> Unit,
    onClearGpuPreview: () -> Unit,
    onPushMirrorProxyPreview: (MirrorModeOption, Float) -> Unit,
    onPerformCloseActivePanel: () -> Unit,
    onExportDoc: (String) -> Unit,
    onLaunchLutCubeSave: (String) -> Unit = {}
) {
    val context = LocalContext.current
        // Exit Save Confirmation Dialog ("Bu fotoğrafı kaydetmek istiyor musun?")
        if (s.showExitSaveDialog) {
            AlertDialog(
                onDismissRequest = { s.showExitSaveDialog = false },
                containerColor = Color(0xFF232530),
                titleContentColor = Color.White,
                textContentColor = Color(0xFFD8DCE8),
                title = { Text("Fotoğrafı Kaydet", fontWeight = FontWeight.SemiBold) },
                text = { Text("Bu fotoğrafı kaydetmek istiyor musun? Evet dersen Kaydedilen Fotoğraflar bölümüne eklenir.") },
                confirmButton = {
                    Button(
                        onClick = {
                            s.showExitSaveDialog = false
                            onDismissLivePanelIfActive()
                            onClearGpuPreview()
                            vm.quickSaveToGallery(context) {
                                onGoHome()
                            }
                        }
                    ) {
                        Text("Evet")
                    }
                },
                dismissButton = {
                    OutlinedButton(
                        onClick = {
                            s.showExitSaveDialog = false
                            onDismissLivePanelIfActive()
                            onClearGpuPreview()
                            onGoHome()
                        }
                    ) {
                        Text("Hayır", color = Color.White)
                    }
                }
            )
        }
        if (s.showHistoryDrawer) {
            VisualHistoryDrawer(
                vm = vm,
                state = state,
                onOpenFade = {
                    s.activeWorkspaceV2 = null
                    s.activePanel = BottomPanel.FADE_PRO_EDIT
                },
                onDismiss = { s.showHistoryDrawer = false }
            )
        }
        if (s.showExportProDialog) {
            ExportProDialog(
                vm = vm,
                state = state,
                s = s,
                onDismiss = { s.showExportProDialog = false },
                onLaunchSavePicker = { ext ->
                    s.pendingExportFromPro = true
                    s.pendingExportFormat = ext
                    onExportDoc(buildUniqueExportFilename(ext))
                }
            )
        }
        // v1.7.2 DIRECT 1-TAP PRO HSV COLOR WHEEL DIALOG
        if (s.showQuickColorWheel) {
            ProColorWheelDialog(
                initialHex = state.colorHex,
                initialOpacity = state.brushOpacity,
                showOpacity = true,
                onPickEyedropper = { vm.setTool(ActiveTool.EYEDROPPER) },
                onDismiss = { s.showQuickColorWheel = false },
                onConfirm = { pickedHex, pickedOpacity ->
                    vm.updateBrush(colorHex = pickedHex, opacity = pickedOpacity)
                    s.showQuickColorWheel = false
                }
            )
        }

        // Studio v2.0 Frosted-Glass Workspace Sheet (opens cleanly above fixed 4+1 dock)
        val openWs = s.activeWorkspaceV2
        if (openWs != null && (s.activePanel == BottomPanel.DOCK || s.activePanel == BottomPanel.DRAW_MENU || s.activePanel == BottomPanel.RETOUCH_MENU || s.activePanel == BottomPanel.SELECT_MENU)) {
            val layout = rememberStudioLayoutInfo()
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(if (layout.isLandscape) Color.Transparent else Color(0x55000000))
                    .clickable(
                        interactionSource = remember { androidx.compose.foundation.interaction.MutableInteractionSource() },
                        indication = null
                    ) { s.activeWorkspaceV2 = null }
            )
            StudioWorkspaceSheetV2(
                workspace = openWs,
                pinnedIds = s.pinnedToolIdsV2,
                gridState = s.workspaceGridStates[openWs] ?: androidx.compose.foundation.lazy.grid.rememberLazyGridState(),
                initialGroup = "Tümü",
                onTogglePin = { id ->
                    s.pinnedToolIdsV2 = if (id in s.pinnedToolIdsV2) s.pinnedToolIdsV2 - id else s.pinnedToolIdsV2 + id
                },
                onSelectTool = { spec ->
                    s.lastWorkspaceV2 = spec.workspace
                    s.activeWorkspaceV2 = null
                    val ctx = StudioLaunchContext(
                        vm = vm,
                        state = state,
                        s = s,
                        context = context,
                        onPushMirrorProxyPreview = { mode, ratio -> onPushMirrorProxyPreview(mode, ratio) },
                        onClearGpuPreview = { onClearGpuPreview() }
                    )
                    spec.onLaunch(ctx)
                },
                onDismiss = { s.activeWorkspaceV2 = null },
                modifier = if (layout.isLandscape) {
                    Modifier
                        .align(Alignment.CenterEnd)
                        .displayCutoutPadding()
                        .navigationBarsPadding()
                        .statusBarsPadding()
                        .padding(end = 8.dp, top = 8.dp, bottom = 8.dp)
                        .width(layout.workspaceSheetWidthDp)
                        .fillMaxHeight()
                } else {
                    Modifier
                        .align(Alignment.BottomCenter)
                        .navigationBarsPadding()
                        .padding(bottom = 84.dp, start = 8.dp, end = 8.dp)
                },
                isLandscape = layout.isLandscape
            )
        }
        // v2.9.39: Unsaved edits panel exit confirmation dialog
        s.pendingExitPanelConfirm?.let { panel ->
            AlertDialog(
                onDismissRequest = { s.pendingExitPanelConfirm = null },
                containerColor = StudioDesignTokens.Surface1,
                title = {
                    Text(
                        "${panelDisplayNameTr(panel)} özelliğinden çıkmak istiyor musunuz?",
                        color = Color.White,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Bold
                    )
                },
                text = {
                    Text("Uygulanmamış değişiklikleriniz kaybolacak.", color = StudioDesignTokens.TextSecondary, fontSize = 13.sp)
                },
                dismissButton = {
                    TextButton(onClick = { s.pendingExitPanelConfirm = null }) { Text("Devam Et") }
                },
                confirmButton = {
                    Button(onClick = {
                        s.pendingExitPanelConfirm = null
                        onPerformCloseActivePanel()
                    }) { Text("Çık") }
                }
            )
        }

        // v2.9.39: Single reusable confirmation dialog for irreversible actions
        s.confirmDestructiveAction?.let { (message, action) ->
            AlertDialog(
                onDismissRequest = { s.confirmDestructiveAction = null },
                containerColor = StudioDesignTokens.Surface1,
                title = { Text("Onay", color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold) },
                text = { Text(message, color = StudioDesignTokens.TextSecondary, fontSize = 13.sp) },
                dismissButton = {
                    TextButton(onClick = { s.confirmDestructiveAction = null }) { Text("İptal") }
                },
                confirmButton = {
                    Button(onClick = {
                        s.confirmDestructiveAction = null
                        action()
                    }) { Text("Onayla") }
                }
            )
        }

        if (s.showExportLutDialog) {
            ExportLutCubeDialog(
                vm = vm,
                state = state,
                s = s,
                onDismiss = { s.showExportLutDialog = false },
                onLaunchSavePicker = onLaunchLutCubeSave
            )
        }

        if (s.showEqualizeSelectionDialog) {
            AlertDialog(
                onDismissRequest = { s.showEqualizeSelectionDialog = false },
                containerColor = StudioDesignTokens.Surface1,
                title = { Text("Histogram Eşitle (Equalize)", color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold) },
                text = { Text("Aktif seçim tespit edildi. Histogram eşitleme nasıl uygulansın?", color = StudioDesignTokens.TextSecondary, fontSize = 13.sp) },
                dismissButton = {
                    TextButton(onClick = {
                        s.showEqualizeSelectionDialog = false
                        vm.applyEqualize(false)
                    }) { Text("Seçime Göre Tüm Görsel") }
                },
                confirmButton = {
                    Button(onClick = {
                        s.showEqualizeSelectionDialog = false
                        vm.applyEqualize(true)
                    }) { Text("Yalnızca Seçili Alan") }
                }
            )
        }
}
