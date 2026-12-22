package com.kastamonushop.app

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.BitmapFactory
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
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
import com.kastamonushop.app.viewmodel.listDocumentPresetsAsync
import com.kastamonushop.app.viewmodel.listRecentCanvasSizesAsync
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

internal val StudioDarkScheme = darkColorScheme(
    primary = Color(0xFFF59E0B),
    secondary = Color(0xFF22C55E),
    background = Color(0xFF111215),
    surface = Color(0xFF181A20),
    surfaceVariant = Color(0xFF20232B),
    onBackground = Color(0xFFF3F4F6),
    onSurface = Color(0xFFF3F4F6),
    onSurfaceVariant = Color(0xFFB4BAC6)
)

private data class CanvasPresetSpec(
    val title: String,
    val subtitle: String,
    val width: Int,
    val height: Int
)

private val CANVAS_PRESETS = listOf(
    CanvasPresetSpec("Instagram Post (4:5)", "1080 × 1350 · Dikey", 1080, 1350),
    CanvasPresetSpec("Reels / Story (9:16)", "1080 × 1920 · Tam Ekran", 1080, 1920),
    CanvasPresetSpec("YouTube Kapak (16:9)", "1280 × 720 · HD", 1280, 720),
    CanvasPresetSpec("Logo / Kare HD (1:1)", "2048 × 2048 · Yüksek", 2048, 2048),
    CanvasPresetSpec("A4 Baskı (300 DPI)", "2480 × 3508 · Baskı", 2480, 3508),
    CanvasPresetSpec("Kartvizit (300 DPI)", "1050 × 600 · Baskı", 1050, 600)
)

@Composable
fun StonebridgeAppRoot(vm: EditorViewModel = viewModel()) {
    val context = LocalContext.current
    val state by vm.uiState.collectAsState()
    var isHomeScreen by remember { mutableStateOf(true) }
    var projectDrafts by remember { mutableStateOf<List<ProjectDraftItem>>(emptyList()) }
    var hasAutosave by remember { mutableStateOf(false) }
    var customDocPresets by remember { mutableStateOf<List<Triple<String, Int, Int>>>(emptyList()) }
    var recentCanvasSizes by remember { mutableStateOf<List<com.kastamonushop.app.viewmodel.RecentCanvasSize>>(emptyList()) }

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
    recentCanvasSizes: List<com.kastamonushop.app.viewmodel.RecentCanvasSize> = emptyList(),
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
    val versionLabel = remember(homeCtx) {
        runCatching {
            val pi = homeCtx.packageManager.getPackageInfo(homeCtx.packageName, 0)
            "v${pi.versionName ?: "2.9.1"}"
        }.getOrDefault("v2.9.1")
    }

    var showSettingsDialog by remember { mutableStateOf(false) }
    var showNewCanvasDialog by remember { mutableStateOf(false) }
    var activeTab by remember { mutableIntStateOf(if (projectDrafts.isNotEmpty()) 0 else 1) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(StudioDesignTokens.Surface0)
            .statusBarsPadding()
            .navigationBarsPadding().imePadding()
            .padding(horizontal = 18.dp, vertical = 14.dp)
    ) {
        // Header: Title + Real Version Badge + Compact Settings Button
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Column {
                Text(
                    text = "StonebridgeCraft",
                    color = StudioDesignTokens.TextPrimary,
                    fontSize = 20.sp,
                    fontWeight = FontWeight.Bold
                )
                Text(
                    text = "Kalite: ${qualityProfile.labelTr.substringBefore(" (")} · $historyLimit Geri Alma",
                    color = StudioDesignTokens.TextMuted,
                    fontSize = 11.sp
                )
            }
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Surface(
                    shape = RoundedCornerShape(StudioDesignTokens.RadiusMd),
                    color = StudioDesignTokens.Surface2
                ) {
                    Text(
                        text = versionLabel,
                        color = StudioDesignTokens.Accent,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp)
                    )
                }
                Surface(
                    modifier = Modifier
                        .size(48.dp)
                        .clip(RoundedCornerShape(StudioDesignTokens.RadiusMd))
                        .clickable { showSettingsDialog = true },
                    shape = RoundedCornerShape(StudioDesignTokens.RadiusMd),
                    color = StudioDesignTokens.Surface2,
                    border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder)
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            imageVector = Icons.Default.Settings,
                            contentDescription = "Ayarlar",
                            tint = StudioDesignTokens.Accent,
                            modifier = Modifier.size(24.dp)
                        )
                    }
                }
            }
        }

        // Crash report banner (preserved)
        var crashReport by remember {
            mutableStateOf(KastamonuApp.startupError ?: CrashGuard.readLastCrash(homeCtx))
        }
        if (!crashReport.isNullOrBlank()) {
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
                                cm?.setPrimaryClip(ClipData.newPlainText("crash", crashReport))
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
                        text = crashReport!!.lines().take(5).joinToString("\n"),
                        color = Color(0xFFFFCDD2),
                        fontSize = 11.sp,
                        maxLines = 5,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
        }

        // Auto-save recovery banner
        if (hasAutosave) {
            Spacer(modifier = Modifier.height(10.dp))
            Surface(
                shape = RoundedCornerShape(StudioDesignTokens.RadiusMd),
                color = StudioDesignTokens.Surface2,
                border = BorderStroke(1.dp, StudioDesignTokens.AccentBorder),
                modifier = Modifier.fillMaxWidth()
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Icon(
                        imageVector = Icons.Default.Restore,
                        contentDescription = null,
                        tint = StudioDesignTokens.Accent,
                        modifier = Modifier.size(22.dp)
                    )
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Kaldığın yerden devam et",
                            color = StudioDesignTokens.TextPrimary,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold
                        )
                        Text(
                            text = "Son çalışma otomatik olarak yedeklendi (.pcraft)",
                            color = StudioDesignTokens.TextMuted,
                            fontSize = 11.sp
                        )
                    }
                    TextButton(onClick = onDismissAutosave) {
                        Text("Sil", color = StudioDesignTokens.TextMuted, fontSize = 12.sp)
                    }
                    Button(
                        onClick = onResumeAutosave,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = StudioDesignTokens.Accent,
                            contentColor = Color(0xFF111215)
                        ),
                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                        shape = RoundedCornerShape(StudioDesignTokens.RadiusSm)
                    ) {
                        Text("Aç", fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }

        Spacer(modifier = Modifier.height(16.dp))

        // Primary Entry Cards: Photo Edit + New Canvas Presets
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Surface(
                modifier = Modifier
                    .weight(1f)
                    .height(112.dp)
                    .clip(RoundedCornerShape(StudioDesignTokens.RadiusLg))
                    .clickable(onClick = onPickPhoto),
                shape = RoundedCornerShape(StudioDesignTokens.RadiusLg),
                color = StudioDesignTokens.Surface1,
                border = BorderStroke(1.5.dp, StudioDesignTokens.AccentBorder)
            ) {
                Column(
                    modifier = Modifier.fillMaxSize().padding(14.dp),
                    verticalArrangement = Arrangement.Center,
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Icon(
                        imageVector = Icons.Default.AddPhotoAlternate,
                        contentDescription = "Fotoğraf Düzenle",
                        tint = StudioDesignTokens.Accent,
                        modifier = Modifier.size(34.dp)
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    Text(
                        text = "Fotoğraf Düzenle",
                        color = StudioDesignTokens.TextPrimary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }

            Surface(
                modifier = Modifier
                    .weight(1f)
                    .height(112.dp)
                    .clip(RoundedCornerShape(StudioDesignTokens.RadiusLg))
                    .clickable { showNewCanvasDialog = true },
                shape = RoundedCornerShape(StudioDesignTokens.RadiusLg),
                color = StudioDesignTokens.Surface1,
                border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder)
            ) {
                Column(
                    modifier = Modifier.fillMaxSize().padding(14.dp),
                    verticalArrangement = Arrangement.Center,
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Icon(
                        imageVector = Icons.Default.DashboardCustomize,
                        contentDescription = "Yeni Proje",
                        tint = StudioDesignTokens.TextPrimary,
                        modifier = Modifier.size(32.dp)
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    Text(
                        text = "Yeni Proje & Şablon",
                        color = StudioDesignTokens.TextPrimary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
        }

        Spacer(modifier = Modifier.height(16.dp))

        // 2-Tab Hub: Projelerim (.pcraft) | Kaydedilenler
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(StudioDesignTokens.RadiusMd))
                .background(StudioDesignTokens.Surface1)
                .padding(4.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            val tabs = listOf(
                "Projelerim (${projectDrafts.size})",
                "Kaydedilenler (${savedPhotos.size})"
            )
            tabs.forEachIndexed { idx, title ->
                val selected = activeTab == idx
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .height(38.dp)
                        .clip(RoundedCornerShape(StudioDesignTokens.RadiusSm))
                        .background(if (selected) StudioDesignTokens.Surface3 else Color.Transparent)
                        .clickable { activeTab = idx },
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = title,
                        color = if (selected) StudioDesignTokens.Accent else StudioDesignTokens.TextSecondary,
                        fontSize = 12.sp,
                        fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium
                    )
                }
            }
        }

        Spacer(modifier = Modifier.height(12.dp))

        if (activeTab == 0) {
            if (projectDrafts.isEmpty()) {
                EmptyHubPlaceholder(
                    icon = Icons.Default.Layers,
                    message = "Katmanlı .pcraft taslakların burada görünecek"
                )
            } else {
                LazyVerticalGrid(
                    columns = GridCells.Fixed(2),
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    items(projectDrafts, key = { it.file.absolutePath }) { draft ->
                        ProjectDraftCard(
                            item = draft,
                            onClick = { onOpenProjectDraft(draft) },
                            onDelete = { onDeleteProjectDraft(draft) }
                        )
                    }
                }
            }
        } else {
            if (savedPhotos.isEmpty()) {
                EmptyHubPlaceholder(
                    icon = Icons.Default.PhotoLibrary,
                    message = "Kaydettiğin fotoğraflar burada görünecek"
                )
            } else {
                LazyVerticalGrid(
                    columns = GridCells.Fixed(3),
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    items(savedPhotos, key = { it.id }) { item ->
                        SavedPhotoCard(
                            item = item,
                            onClick = { onOpenSavedPhoto(item) },
                            onDelete = { onDeleteSavedPhoto(item) }
                        )
                    }
                }
            }
        }
    }

    // Settings Dialog (Performance & Preview Quality)
    if (showSettingsDialog) {
        QualitySettingsDialog(
            currentProfile = qualityProfile,
            currentHistoryLimit = historyLimit,
            onSelect = { profile -> onSelectQuality(profile) },
            onSelectHistoryLimit = { steps -> onSelectHistoryLimit(steps) },
            onDismiss = { showSettingsDialog = false }
        )
    }

    // New Canvas Presets Dialog
    if (showNewCanvasDialog) {
        NewCanvasPresetDialog(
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
private fun ColumnScope.EmptyHubPlaceholder(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    message: String
) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .weight(1f),
        contentAlignment = Alignment.Center
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = StudioDesignTokens.Surface3,
                modifier = Modifier.size(44.dp)
            )
            Spacer(modifier = Modifier.height(8.dp))
            Text(
                text = message,
                color = StudioDesignTokens.TextMuted,
                fontSize = 12.sp
            )
        }
    }
}

@Composable
private fun QualitySettingsDialog(
    currentProfile: QualityProfile,
    currentHistoryLimit: Int,
    onSelect: (QualityProfile) -> Unit,
    onSelectHistoryLimit: (Int) -> Unit,
    onDismiss: () -> Unit
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = StudioDesignTokens.Surface1,
        title = {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Icon(
                    imageVector = Icons.Default.Tune,
                    contentDescription = null,
                    tint = StudioDesignTokens.Accent
                )
                Text(
                    text = "Ayarlar · Performans",
                    color = StudioDesignTokens.TextPrimary,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Bold
                )
            }
        },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Text(
                    text = "Canlı önizleme keskinliğini ve bellek tavanını cihazına göre seçebilirsin. Dışa aktarma her zaman tam çözünürlükte yapılır.",
                    color = StudioDesignTokens.TextSecondary,
                    fontSize = 12.sp
                )
                QualityProfile.entries.forEach { profile ->
                    val selected = profile == currentProfile
                    Surface(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(StudioDesignTokens.RadiusMd))
                            .clickable { onSelect(profile) },
                        shape = RoundedCornerShape(StudioDesignTokens.RadiusMd),
                        color = if (selected) StudioDesignTokens.AccentSoft else StudioDesignTokens.Surface2,
                        border = BorderStroke(
                            width = if (selected) 1.5.dp else 1.dp,
                            color = if (selected) StudioDesignTokens.Accent else StudioDesignTokens.HairlineBorder
                        )
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            RadioButton(
                                selected = selected,
                                onClick = { onSelect(profile) },
                                colors = RadioButtonDefaults.colors(
                                    selectedColor = StudioDesignTokens.Accent,
                                    unselectedColor = StudioDesignTokens.TextMuted
                                )
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = profile.labelTr,
                                    color = if (selected) StudioDesignTokens.Accent else StudioDesignTokens.TextPrimary,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.SemiBold
                                )
                                Text(
                                    text = profile.subtitleTr,
                                    color = StudioDesignTokens.TextMuted,
                                    fontSize = 11.sp
                                )
                            }
                        }
                    }
                }
                Spacer(modifier = Modifier.height(6.dp))
                Text(
                    text = "Geri Alma Limiti (Bağımsız)",
                    color = StudioDesignTokens.TextPrimary,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.SemiBold
                )
                Text(
                    text = "Önizleme kalitesinden bağımsız olarak kaç geri alma adımı saklanacağını seç.",
                    color = StudioDesignTokens.TextMuted,
                    fontSize = 11.sp
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    com.kastamonushop.app.data.QualitySettingsStore.HISTORY_LIMIT_OPTIONS.forEach { steps ->
                        val active = steps == currentHistoryLimit
                        Surface(
                            modifier = Modifier
                                .weight(1f)
                                .height(38.dp)
                                .clip(RoundedCornerShape(StudioDesignTokens.RadiusSm))
                                .clickable { onSelectHistoryLimit(steps) },
                            shape = RoundedCornerShape(StudioDesignTokens.RadiusSm),
                            color = if (active) StudioDesignTokens.Accent else StudioDesignTokens.Surface2,
                            border = BorderStroke(1.dp, if (active) StudioDesignTokens.Accent else StudioDesignTokens.HairlineBorder)
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Text(
                                    text = "$steps",
                                    color = if (active) Color(0xFF111215) else StudioDesignTokens.TextPrimary,
                                    fontSize = 12.sp,
                                    fontWeight = if (active) FontWeight.Bold else FontWeight.Medium
                                )
                            }
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) {
                Text("Tamam", color = StudioDesignTokens.Accent, fontWeight = FontWeight.Bold)
            }
        }
    )
}

@Composable
private fun NewCanvasPresetDialog(
    customPresets: List<Triple<String, Int, Int>> = emptyList(),
    recentSizes: List<com.kastamonushop.app.viewmodel.RecentCanvasSize> = emptyList(),
    onSavePreset: (String, Int, Int) -> Unit = { _, _, _ -> },
    onRenamePreset: (String, String) -> Unit = { _, _ -> },
    onDeletePreset: (String) -> Unit = {},
    onSelect: (Int, Int, String) -> Unit,
    onDismiss: () -> Unit
) {
    var customW by remember { mutableStateOf("1920") }
    var customH by remember { mutableStateOf("1080") }
    var presetName by remember { mutableStateOf("") }
    var renamingPreset by remember { mutableStateOf<String?>(null) }
    var renameText by remember { mutableStateOf("") }

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = StudioDesignTokens.Surface1,
        title = {
            Text(
                text = "Yeni Proje · Tuval Boyutu",
                color = StudioDesignTokens.TextPrimary,
                fontSize = 16.sp,
                fontWeight = FontWeight.Bold
            )
        },
        text = {
            Column(
                modifier = Modifier.heightIn(max = 420.dp).imePadding().verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                if (recentSizes.isNotEmpty()) {
                    Text(
                        text = "Son Kullanılan Boyutlar",
                        color = StudioDesignTokens.Accent,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        recentSizes.take(8).forEach { rc ->
                            Surface(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(StudioDesignTokens.RadiusSm))
                                    .clickable { onSelect(rc.width, rc.height, "${rc.width}×${rc.height}") },
                                shape = RoundedCornerShape(StudioDesignTokens.RadiusSm),
                                color = StudioDesignTokens.Surface2,
                                border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder)
                            ) {
                                Text(
                                    text = "${rc.width}×${rc.height}",
                                    color = StudioDesignTokens.TextPrimary,
                                    fontSize = 11.5.sp,
                                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp)
                                )
                            }
                        }
                    }
                    HorizontalDivider(color = StudioDesignTokens.HairlineBorder)
                }
                if (renamingPreset != null) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        OutlinedTextField(
                            value = renameText,
                            onValueChange = { renameText = it.take(32) },
                            label = { Text("Yeni şablon adı", fontSize = 10.sp) },
                            singleLine = true,
                            modifier = Modifier.imePadding().weight(1f)
                        )
                        Button(
                            onClick = {
                                val old = renamingPreset
                                val nw = renameText.trim()
                                if (old != null && nw.isNotEmpty()) onRenamePreset(old, nw)
                                renamingPreset = null
                                renameText = ""
                            },
                            modifier = Modifier.heightIn(min = 44.dp)
                        ) {
                            Text("Kaydet", fontSize = 11.sp)
                        }
                    }
                }
                if (customPresets.isNotEmpty()) {
                    Text(
                        text = "Özel Şablonlarım",
                        color = StudioDesignTokens.Accent,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                    customPresets.forEach { (pName, pw, ph) ->
                        Surface(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(StudioDesignTokens.RadiusSm))
                                .clickable { onSelect(pw, ph, pName) },
                            shape = RoundedCornerShape(StudioDesignTokens.RadiusSm),
                            color = StudioDesignTokens.Surface2,
                            border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder)
                        ) {
                            Row(
                                modifier = Modifier.padding(start = 12.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(pName, color = StudioDesignTokens.TextPrimary, fontSize = 13.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    Text("$pw × $ph px", color = StudioDesignTokens.TextMuted, fontSize = 11.sp)
                                }
                                IconButton(
                                    onClick = {
                                        renamingPreset = pName
                                        renameText = pName
                                    },
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(Icons.Default.Edit, contentDescription = "Yeniden Adlandır", tint = Color(0xFF93C5FD), modifier = Modifier.size(18.dp))
                                }
                                IconButton(
                                    onClick = { onDeletePreset(pName) },
                                    modifier = Modifier.size(44.dp)
                                ) {
                                    Icon(Icons.Default.Delete, contentDescription = "Şablonu Sil", tint = Color(0xFFFF8A8A), modifier = Modifier.size(18.dp))
                                }
                            }
                        }
                    }
                    HorizontalDivider(color = StudioDesignTokens.HairlineBorder)
                }
                CANVAS_PRESETS.forEach { preset ->
                    Surface(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(StudioDesignTokens.RadiusSm))
                            .clickable { onSelect(preset.width, preset.height, preset.title) },
                        shape = RoundedCornerShape(StudioDesignTokens.RadiusSm),
                        color = StudioDesignTokens.Surface2
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text(
                                text = preset.title,
                                color = StudioDesignTokens.TextPrimary,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Medium
                            )
                            Text(
                                text = preset.subtitle,
                                color = StudioDesignTokens.TextMuted,
                                fontSize = 11.sp
                            )
                        }
                    }
                }
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "Özel Boyut (px)",
                    color = StudioDesignTokens.TextSecondary,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold
                )
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    OutlinedTextField(
                        value = customW,
                        onValueChange = { customW = it.filter(Char::isDigit).take(4) },
                        label = { Text("Genişlik", fontSize = 11.sp) },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.imePadding().weight(1f)
                    )
                    OutlinedTextField(
                        value = customH,
                        onValueChange = { customH = it.filter(Char::isDigit).take(4) },
                        label = { Text("Yükseklik", fontSize = 11.sp) },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.weight(1f)
                    )
                    Button(
                        onClick = {
                            val w = (customW.toIntOrNull() ?: 1920).coerceIn(128, 4096)
                            val h = (customH.toIntOrNull() ?: 1080).coerceIn(128, 4096)
                            onSelect(w, h, presetName.trim().ifBlank { "Özel ${w}x${h}" })
                        },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = StudioDesignTokens.Accent,
                            contentColor = Color(0xFF111215)
                        ),
                        shape = RoundedCornerShape(StudioDesignTokens.RadiusSm)
                    ) {
                        Text("Oluştur", fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    }
                }
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    OutlinedTextField(
                        value = presetName,
                        onValueChange = { presetName = it.take(32) },
                        label = { Text("Şablon Adı (isteğe bağlı)", fontSize = 11.sp) },
                        singleLine = true,
                        modifier = Modifier.imePadding().weight(1f)
                    )
                    OutlinedButton(
                        onClick = {
                            val w = (customW.toIntOrNull() ?: 1920).coerceIn(128, 4096)
                            val h = (customH.toIntOrNull() ?: 1080).coerceIn(128, 4096)
                            val nm = presetName.trim().ifBlank { "Şablon ${w}x${h}" }
                            onSavePreset(nm, w, h)
                            presetName = ""
                        },
                        modifier = Modifier.heightIn(min = 44.dp),
                        shape = RoundedCornerShape(StudioDesignTokens.RadiusSm)
                    ) {
                        Text("Kaydet", fontSize = 11.5.sp, color = StudioDesignTokens.Accent)
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) {
                Text("Kapat", color = StudioDesignTokens.TextMuted)
            }
        }
    )
}

@Composable
private fun ProjectDraftCard(
    item: ProjectDraftItem,
    onClick: () -> Unit,
    onDelete: () -> Unit
) {
    val thumbBitmap by produceState<ImageBitmap?>(initialValue = null, key1 = item.thumbFile?.absolutePath) {
        value = withContext(Dispatchers.IO) {
            item.thumbFile?.let { f ->
                runCatching { BitmapFactory.decodeFile(f.absolutePath)?.asImageBitmap() }.getOrNull()
            }
        }
    }
    Box(
        modifier = Modifier
            .aspectRatio(1.15f)
            .clip(RoundedCornerShape(StudioDesignTokens.RadiusMd))
            .background(StudioDesignTokens.Surface2)
            .border(1.dp, StudioDesignTokens.HairlineBorder, RoundedCornerShape(StudioDesignTokens.RadiusMd))
            .clickable(onClick = onClick)
    ) {
        val bmp = thumbBitmap
        if (bmp != null) {
            Image(
                bitmap = bmp,
                contentDescription = item.title,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize()
            )
        } else {
            Icon(
                imageVector = Icons.Default.Layers,
                contentDescription = null,
                tint = StudioDesignTokens.TextMuted,
                modifier = Modifier.align(Alignment.Center).size(32.dp)
            )
        }
        Box(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .padding(6.dp)
                .size(28.dp)
                .clip(CircleShape)
                .background(Color(0xCC111215))
                .clickable(onClick = onDelete),
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = Icons.Default.Close,
                contentDescription = "Sil",
                tint = Color.White,
                modifier = Modifier.size(15.dp)
            )
        }
        Column(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .background(Color(0xC8111215))
                .padding(horizontal = 8.dp, vertical = 5.dp)
        ) {
            Text(
                text = item.title,
                color = Color.White,
                fontSize = 11.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            Text(
                text = ".pcraft · ${item.sizeKb} KB",
                color = StudioDesignTokens.Accent,
                fontSize = 10.sp
            )
        }
    }
}

@Composable
private fun SavedPhotoCard(
    item: SavedPhotoItem,
    onClick: () -> Unit,
    onDelete: () -> Unit
) {
    val thumbBitmap by produceState<ImageBitmap?>(initialValue = null, key1 = item.thumbPath) {
        value = withContext(Dispatchers.IO) {
            runCatching { BitmapFactory.decodeFile(item.thumbPath)?.asImageBitmap() }.getOrNull()
        }
    }
    Box(
        modifier = Modifier
            .aspectRatio(1f)
            .clip(RoundedCornerShape(StudioDesignTokens.RadiusMd))
            .background(StudioDesignTokens.Surface2)
            .border(1.dp, StudioDesignTokens.HairlineBorder, RoundedCornerShape(StudioDesignTokens.RadiusMd))
            .clickable(onClick = onClick)
    ) {
        val bmp = thumbBitmap
        if (bmp != null) {
            Image(
                bitmap = bmp,
                contentDescription = item.displayName,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize()
            )
        } else {
            Icon(
                imageVector = Icons.Default.Image,
                contentDescription = null,
                tint = StudioDesignTokens.TextMuted,
                modifier = Modifier.align(Alignment.Center).size(28.dp)
            )
        }
        Box(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .padding(5.dp)
                .size(28.dp)
                .clip(CircleShape)
                .background(Color(0xCC111215))
                .clickable(onClick = onDelete),
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = Icons.Default.Close,
                contentDescription = "Sil",
                tint = Color.White,
                modifier = Modifier.size(14.dp)
            )
        }
        Box(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .background(Color(0xB8111215))
                .padding(horizontal = 6.dp, vertical = 3.dp)
        ) {
            Text(
                text = item.displayName,
                color = Color.White,
                fontSize = 10.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}
