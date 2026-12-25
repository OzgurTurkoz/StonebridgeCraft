package com.kastamonushop.app

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.viewmodel.compose.viewModel
import com.kastamonushop.app.data.ProjectDraftItem
import com.kastamonushop.app.data.ProjectDraftStore
import com.kastamonushop.app.data.QualityProfile
import com.kastamonushop.app.data.SavedPhotoItem
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.RecentCanvasSize
import com.kastamonushop.app.viewmodel.deleteDocumentPresetPro
import com.kastamonushop.app.viewmodel.deleteSavedPhoto
import com.kastamonushop.app.viewmodel.initQualityProfile
import com.kastamonushop.app.viewmodel.listDocumentPresetsAsync
import com.kastamonushop.app.viewmodel.listRecentCanvasSizesAsync
import com.kastamonushop.app.viewmodel.loadSavedGallery
import com.kastamonushop.app.viewmodel.newBlankCanvas
import com.kastamonushop.app.viewmodel.openDocumentFromUri
import com.kastamonushop.app.viewmodel.openPcraftFile
import com.kastamonushop.app.viewmodel.openSavedPhoto
import com.kastamonushop.app.viewmodel.recordRecentCanvasSizePro
import com.kastamonushop.app.viewmodel.renameDocumentPresetPro
import com.kastamonushop.app.viewmodel.saveDocumentPresetPro
import com.kastamonushop.app.viewmodel.setHistoryLimit
import com.kastamonushop.app.viewmodel.setQualityProfile
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

internal val StudioDarkScheme = darkColorScheme(
    primary = StudioDesignTokens.Accent,
    secondary = StudioDesignTokens.Success,
    background = StudioDesignTokens.Surface0,
    surface = StudioDesignTokens.Surface1,
    surfaceVariant = StudioDesignTokens.Surface2,
    onBackground = StudioDesignTokens.TextPrimary,
    onSurface = StudioDesignTokens.TextPrimary,
    onSurfaceVariant = StudioDesignTokens.TextSecondary
)

@Composable
fun StonebridgeAppRoot(vm: EditorViewModel = viewModel()) {
    val context = LocalContext.current
    val state by vm.uiState.collectAsState()
    var isHomeScreen by remember { mutableStateOf(true) }
    var projectDrafts by remember { mutableStateOf<List<ProjectDraftItem>>(emptyList()) }
    var hasAutosave by remember { mutableStateOf(false) }
    var customDocPresets by remember { mutableStateOf<List<Triple<String, Int, Int>>>(emptyList()) }
    var recentCanvasSizes by remember { mutableStateOf<List<RecentCanvasSize>>(emptyList()) }

    LaunchedEffect(Unit) {
        vm.initQualityProfile(context)
        vm.loadSavedGallery(context)
    }

    LaunchedEffect(isHomeScreen) {
        if (isHomeScreen) {
            vm.loadSavedGallery(context)
            vm.listDocumentPresetsAsync { customDocPresets = it }
            vm.listRecentCanvasSizesAsync { recentCanvasSizes = it }
            projectDrafts = withContext(Dispatchers.IO) { ProjectDraftStore.listProjects(context) }
            hasAutosave = withContext(Dispatchers.IO) { ProjectDraftStore.hasAutosave(context) }
        }
    }

    val homePhotoLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.StartActivityForResult()
    ) { res ->
        val uri = if (res.resultCode == Activity.RESULT_OK) res.data?.data else null
        if (uri != null) {
            vm.openDocumentFromUri(context.contentResolver, uri, asLayer = false)
            isHomeScreen = false
        }
    }

    if (isHomeScreen) {
        StonebridgeHomeScreen(
            savedPhotos = state.savedPhotos,
            projectDrafts = projectDrafts,
            hasAutosave = hasAutosave,
            qualityProfile = state.qualityProfile,
            historyLimit = state.historyLimit,
            onSelectQuality = { profile -> vm.setQualityProfile(context, profile) },
            onSelectHistoryLimit = { steps -> vm.setHistoryLimit(context, steps) },
            onPickPhoto = {
                homePhotoLauncher.launch(buildDirectGalleryPickIntent(context))
            },
            customDocPresets = customDocPresets,
            recentCanvasSizes = recentCanvasSizes,
            onSaveCustomPreset = { name, w, h ->
                vm.saveDocumentPresetPro(name, w, h, 300f) {
                    vm.listDocumentPresetsAsync { customDocPresets = it }
                }
            },
            onRenameCustomPreset = { oldName, newName ->
                vm.renameDocumentPresetPro(oldName, newName) {
                    vm.listDocumentPresetsAsync { customDocPresets = it }
                }
            },
            onDeleteCustomPreset = { name ->
                vm.deleteDocumentPresetPro(name) {
                    vm.listDocumentPresetsAsync { customDocPresets = it }
                }
            },
            onCreateCanvas = { w, h, title ->
                vm.recordRecentCanvasSizePro(w, h)
                vm.newBlankCanvas(w, h, title)
                isHomeScreen = false
            },
            onResumeAutosave = {
                vm.openPcraftFile(ProjectDraftStore.autosaveFile(context))
                isHomeScreen = false
            },
            onDismissAutosave = {
                ProjectDraftStore.clearAutosave(context)
                hasAutosave = false
            },
            onOpenProjectDraft = { item ->
                vm.openPcraftFile(item.file)
                isHomeScreen = false
            },
            onDeleteProjectDraft = { item ->
                ProjectDraftStore.deleteProject(item)
                projectDrafts = ProjectDraftStore.listProjects(context)
            },
            onOpenSavedPhoto = { item ->
                vm.openSavedPhoto(item)
                isHomeScreen = false
            },
            onDeleteSavedPhoto = { item ->
                vm.deleteSavedPhoto(context, item.id)
            }
        )
    } else {
        StonebridgeStudioScreen(
            vm = vm,
            onGoHome = { isHomeScreen = true }
        )
    }
}

@Composable
private fun StonebridgeHomeScreen(
    savedPhotos: List<SavedPhotoItem>,
    projectDrafts: List<ProjectDraftItem>,
    hasAutosave: Boolean,
    qualityProfile: QualityProfile,
    historyLimit: Int,
    onSelectQuality: (QualityProfile) -> Unit,
    onSelectHistoryLimit: (Int) -> Unit,
    onPickPhoto: () -> Unit,
    customDocPresets: List<Triple<String, Int, Int>> = emptyList(),
    recentCanvasSizes: List<RecentCanvasSize> = emptyList(),
    onSaveCustomPreset: (String, Int, Int) -> Unit = { _, _, _ -> },
    onRenameCustomPreset: (String, String) -> Unit = { _, _ -> },
    onDeleteCustomPreset: (String) -> Unit = {},
    onCreateCanvas: (Int, Int, String) -> Unit,
    onResumeAutosave: () -> Unit,
    onDismissAutosave: () -> Unit,
    onOpenProjectDraft: (ProjectDraftItem) -> Unit,
    onDeleteProjectDraft: (ProjectDraftItem) -> Unit,
    onOpenSavedPhoto: (SavedPhotoItem) -> Unit,
    onDeleteSavedPhoto: (SavedPhotoItem) -> Unit
) {
    val homeCtx = LocalContext.current
    val haptic = LocalHapticFeedback.current
    val fonts = rememberStudioFontFamilies()
    val versionLabel = remember(homeCtx) {
        runCatching {
            val pi = homeCtx.packageManager.getPackageInfo(homeCtx.packageName, 0)
            "v${pi.versionName ?: "4.4.0"}"
        }.getOrDefault("v4.4.0")
    }

    var showSettingsDialog by remember { mutableStateOf(false) }
    var showNewCanvasDialog by remember { mutableStateOf(false) }
    var activeTab by remember { mutableIntStateOf(if (projectDrafts.isNotEmpty()) 0 else 1) }
    var crashReport by remember {
        mutableStateOf(KastamonuApp.startupError ?: CrashGuard.readLastCrash(homeCtx))
    }

    val brandWordmark = remember {
        buildAnnotatedString {
            withStyle(SpanStyle(color = StudioDesignTokens.TextPrimary)) {
                append("Stonebridge")
            }
            withStyle(SpanStyle(color = StudioDesignTokens.Accent, fontStyle = FontStyle.Italic)) {
                append("Craft")
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(StudioDesignTokens.Surface0)
            .statusBarsPadding()
            .navigationBarsPadding()
            .imePadding()
            .padding(horizontal = 18.dp, vertical = 12.dp)
    ) {
        // Editorial Header: Serif Wordmark + Circular Glass Settings Trigger
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(
                text = brandWordmark,
                fontFamily = fonts.displaySerif,
                fontSize = 26.sp,
                lineHeight = 30.sp,
                letterSpacing = (-0.3).sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .studioPressScale { showSettingsDialog = true },
                contentAlignment = Alignment.Center
            ) {
                Surface(
                    modifier = Modifier.size(42.dp),
                    shape = CircleShape,
                    color = StudioDesignTokens.Surface1,
                    border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder)
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            imageVector = StudioIcons.TuneSliders,
                            contentDescription = "Ayarlar",
                            tint = StudioDesignTokens.TextPrimary,
                            modifier = Modifier.size(19.dp)
                        )
                    }
                }
            }
        }

        // Crash report banner (preserved safely with null check)
        val reportText = crashReport
        if (!reportText.isNullOrBlank()) {
            Spacer(modifier = Modifier.height(10.dp))
            Surface(
                shape = RoundedCornerShape(StudioDesignTokens.RadiusMd),
                color = Color(0xFF3A1F24),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(modifier = Modifier.padding(12.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = "Önceki Çökme Raporu",
                            color = Color(0xFFFF8A80),
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Bold
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            TextButton(onClick = {
                                val cm = homeCtx.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                                cm?.setPrimaryClip(ClipData.newPlainText("crash", reportText))
                            }) {
                                Text("Kopyala", color = StudioDesignTokens.Accent, fontSize = 11.sp)
                            }
                            TextButton(onClick = {
                                CrashGuard.clearLastCrash(homeCtx)
                                KastamonuApp.startupError = null
                                crashReport = null
                            }) {
                                Text("Kapat", color = Color.White, fontSize = 11.sp)
                            }
                        }
                    }
                    Text(
                        text = reportText.lines().take(5).joinToString("\n"),
                        color = Color(0xFFFFCDD2),
                        fontSize = 11.sp,
                        maxLines = 5,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
        }

        // Compact Auto-save Recovery Strip
        if (hasAutosave) {
            Spacer(modifier = Modifier.height(10.dp))
            HomeCompactAutosaveStrip(
                onResume = onResumeAutosave,
                onDismiss = onDismissAutosave
            )
        }

        // Visual-First Hero Studio Card
        Spacer(modifier = Modifier.height(14.dp))
        HomeHeroStudioCard(
            latestPhoto = savedPhotos.firstOrNull(),
            fonts = fonts,
            onPickPhoto = onPickPhoto
        )

        // 1-Tap Horizontal Quick Action Bar
        Spacer(modifier = Modifier.height(12.dp))
        HomeQuickActionBar(
            onOpenNewCanvasDialog = { showNewCanvasDialog = true },
            onQuickCreateCanvas = onCreateCanvas
        )

        // Clean Glass 2-Tab Hub
        Spacer(modifier = Modifier.height(16.dp))
        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .height(40.dp),
            shape = RoundedCornerShape(12.dp),
            color = StudioDesignTokens.Surface1,
            border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder)
        ) {
            Row(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(3.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                HomeHubTabChip(
                    title = "Projelerim (${projectDrafts.size})",
                    selected = activeTab == 0,
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                    onClick = {
                        if (activeTab != 0) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            activeTab = 0
                        }
                    }
                )
                HomeHubTabChip(
                    title = "Kaydedilenler (${savedPhotos.size})",
                    selected = activeTab == 1,
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                    onClick = {
                        if (activeTab != 1) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            activeTab = 1
                        }
                    }
                )
            }
        }

        Spacer(modifier = Modifier.height(12.dp))

        // Gallery / Projects Grid
        if (activeTab == 0) {
            if (projectDrafts.isEmpty()) {
                HomeEmptyState(
                    icon = StudioIcons.LayersStack,
                    title = "Henüz kaydedilmiş proje yok",
                    subtitle = "Stüdyoda çalışırken Kaydet > Proje (.pcraft) ile saklayabilirsin",
                    modifier = Modifier.weight(1f).fillMaxWidth()
                )
            } else {
                LazyVerticalGrid(
                    columns = GridCells.Fixed(2),
                    modifier = Modifier.weight(1f).fillMaxWidth(),
                    contentPadding = PaddingValues(bottom = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    items(projectDrafts, key = { it.file.absolutePath }) { item ->
                        StudioProjectDraftCard(
                            item = item,
                            onClick = { onOpenProjectDraft(item) },
                            onDelete = { onDeleteProjectDraft(item) }
                        )
                    }
                }
            }
        } else {
            if (savedPhotos.isEmpty()) {
                HomeEmptyState(
                    icon = StudioIcons.PhotoFramePlus,
                    title = "Henüz kaydedilen fotoğraf yok",
                    subtitle = "Düzenlediğin çalışmaları kaydettiğinde burada görünür",
                    modifier = Modifier.weight(1f).fillMaxWidth()
                )
            } else {
                LazyVerticalGrid(
                    columns = GridCells.Fixed(3),
                    modifier = Modifier.weight(1f).fillMaxWidth(),
                    contentPadding = PaddingValues(bottom = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    items(savedPhotos, key = { it.id }) { item ->
                        StudioSavedPhotoCard(
                            item = item,
                            onClick = { onOpenSavedPhoto(item) },
                            onDelete = { onDeleteSavedPhoto(item) }
                        )
                    }
                }
            }
        }
    }

    if (showSettingsDialog) {
        QualitySettingsDialog(
            versionLabel = versionLabel,
            currentProfile = qualityProfile,
            currentHistoryLimit = historyLimit,
            onSelect = onSelectQuality,
            onSelectHistoryLimit = onSelectHistoryLimit,
            onDismiss = { showSettingsDialog = false }
        )
    }

    if (showNewCanvasDialog) {
        NewCanvasPresetDialog(
            maxCanvasEdge = qualityProfile.maxCanvasEdge,
            customPresets = customDocPresets,
            recentSizes = recentCanvasSizes,
            onSavePreset = onSaveCustomPreset,
            onRenamePreset = onRenameCustomPreset,
            onDeletePreset = onDeleteCustomPreset,
            onSelect = { w, h, title ->
                showNewCanvasDialog = false
                onCreateCanvas(w, h, title)
            },
            onDismiss = { showNewCanvasDialog = false }
        )
    }
}

@Composable
private fun HomeHubTabChip(
    title: String,
    selected: Boolean,
    modifier: Modifier = Modifier,
    onClick: () -> Unit
) {
    val shape = RoundedCornerShape(9.dp)
    Surface(
        modifier = modifier
            .clip(shape)
            .clickable(onClick = onClick),
        shape = shape,
        color = if (selected) StudioDesignTokens.Surface2 else Color.Transparent,
        border = if (selected) BorderStroke(1.dp, StudioDesignTokens.AccentBorder) else null
    ) {
        Box(contentAlignment = Alignment.Center) {
            Text(
                text = title,
                color = if (selected) StudioDesignTokens.TextPrimary else StudioDesignTokens.TextSecondary,
                fontSize = 12.sp,
                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
private fun HomeEmptyState(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    title: String,
    subtitle: String,
    modifier: Modifier = Modifier
) {
    Column(
        modifier = modifier.padding(horizontal = 24.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = StudioDesignTokens.TextMuted,
            modifier = Modifier.size(40.dp)
        )
        Spacer(modifier = Modifier.height(10.dp))
        Text(
            text = title,
            color = StudioDesignTokens.TextSecondary,
            fontSize = 14.sp,
            fontWeight = FontWeight.Medium,
            textAlign = TextAlign.Center
        )
        Spacer(modifier = Modifier.height(4.dp))
        Text(
            text = subtitle,
            color = StudioDesignTokens.TextMuted,
            fontSize = 12.sp,
            textAlign = TextAlign.Center
        )
    }
}
