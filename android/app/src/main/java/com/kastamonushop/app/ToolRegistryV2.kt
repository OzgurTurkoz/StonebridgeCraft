package com.kastamonushop.app

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.vector.ImageVector
import com.kastamonushop.app.viewmodel.ActiveTool
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.beginLiquify
import com.kastamonushop.app.viewmodel.copyMergedToNewLayerPro
import com.kastamonushop.app.viewmodel.defineBrushFromSelectionPro
import com.kastamonushop.app.viewmodel.duplicateDocumentPro
import com.kastamonushop.app.viewmodel.ensureStudioFontsLoaded
import com.kastamonushop.app.viewmodel.layerViaCutPro
import com.kastamonushop.app.viewmodel.loadCinemaThumbs
import com.kastamonushop.app.viewmodel.loadGalleryThumbs
import com.kastamonushop.app.viewmodel.loadLightDistortThumbs
import com.kastamonushop.app.viewmodel.loadLuminositySelectionPro
import com.kastamonushop.app.viewmodel.nextUniqueStampBrushName
import com.kastamonushop.app.viewmodel.purgeHistoryRamPro
import com.kastamonushop.app.viewmodel.refreshHistogram
import com.kastamonushop.app.viewmodel.reselectPro
import com.kastamonushop.app.viewmodel.selectAllCanvas
import com.kastamonushop.app.viewmodel.selectSubject
import com.kastamonushop.app.viewmodel.setColorBlindnessProofPro
import com.kastamonushop.app.viewmodel.smartPortraitBlur
import com.kastamonushop.app.viewmodel.applyDesaturate
import com.kastamonushop.app.viewmodel.applyEqualize
import com.kastamonushop.app.viewmodel.applyQuickFilterV2
import com.kastamonushop.app.viewmodel.convertForSmartFilters
import com.kastamonushop.app.viewmodel.toggleInvert
import com.kastamonushop.app.viewmodel.updateProxyMatchColor
import com.kastamonushop.app.viewmodel.updateProxyShadowsHighlights
import com.kastamonushop.app.viewmodel.toggleIsolateActiveLayerPro
import com.kastamonushop.app.viewmodel.toggleQuickMaskMode
import com.kastamonushop.app.viewmodel.toggleRuler
import com.kastamonushop.app.viewmodel.updateProxyAdjustment
import com.kastamonushop.app.viewmodel.updateProxyCinemaLook
import com.kastamonushop.app.viewmodel.updateProxyColorRange
import com.kastamonushop.app.viewmodel.updateProxyContentAwareFill
import com.kastamonushop.app.viewmodel.updateProxyFocusArea
import com.kastamonushop.app.viewmodel.updateProxyGradient
import com.kastamonushop.app.viewmodel.updateProxyModifySelection
import com.kastamonushop.app.viewmodel.updateProxyMotionBlur
import com.kastamonushop.app.viewmodel.updateProxyRadialBlur
import com.kastamonushop.app.viewmodel.updateProxyRefineEdge
import com.kastamonushop.app.viewmodel.updateProxySelectSky
import com.kastamonushop.app.viewmodel.updateProxyShape
import com.kastamonushop.app.viewmodel.updateProxyWarpPro
import com.kastamonushop.app.viewmodel.inspectActiveTextLayer
import com.kastamonushop.app.viewmodel.loadActiveLayerBoundsAsync

/**
 * Studio v2.0 Fixed 4-Workspace Geometry.
 *
 * Scalability Rule 1: The bottom dock NEVER scrolls and NEVER adds a 5th category tab.
 * Every existing and future tool registers into one of these 4 fixed workspaces
 * so spatial muscle memory stays intact even with 150+ features.
 */
internal enum class StudioWorkspace(
    val shortTitle: String,
    val fullTitle: String,
    val subtitle: String,
    val icon: ImageVector
) {
    LIGHT(
        shortTitle = "Işık",
        fullTitle = "Işık & Renk",
        subtitle = "Pozlama, eğriler, HSL, 3D LUT ve sinematik görünümler",
        icon = Icons.Default.WbSunny
    ),
    DRAW(
        shortTitle = "Çiz",
        fullTitle = "Çiz & Rötuş",
        subtitle = "60 FPS fırçalar, onarım, akıllı dolgu ve sıvılaştır",
        icon = Icons.Default.Brush
    ),
    SELECT(
        shortTitle = "Seç",
        fullTitle = "Seç & Maske",
        subtitle = "Kement, gökyüzü, renk aralığı, odak alanı ve hızlı maske",
        icon = Icons.Default.SelectAll
    ),
    STUDIO(
        shortTitle = "Stüdyo",
        fullTitle = "Stüdyo & Efekt",
        subtitle = "Kırp, metin, şekil, katman stilleri, bulanıklık ve filtreler",
        icon = Icons.Default.AutoAwesome
    )
}

internal enum class EnginePipeline(val badge: String) {
    LIVE_60FPS("60 FPS"),
    COALESCED_PROXY("Proxy"),
    INSTANT_OP("Anlık")
}

internal data class StudioLaunchContext(
    val vm: EditorViewModel,
    val state: EditorUiState,
    val s: StudioSessionState,
    val context: Context,
    val onPushMirrorProxyPreview: (MirrorModeOption, Float) -> Unit,
    val onClearGpuPreview: () -> Unit
)

internal data class StudioToolSpec(
    val id: String,
    val title: String,
    val workspace: StudioWorkspace,
    val group: String,
    val icon: ImageVector,
    val keywords: List<String>,
    val pipeline: EnginePipeline,
    val onLaunch: StudioLaunchContext.() -> Unit
)

/**
 * Single source of truth for all StonebridgeCraft tools & panels.
 * Adding any future feature requires only a single StudioToolSpec entry here:
 * it automatically appears in its workspace sheet, sub-group filter, Favorites, and instant Search.
 */
internal object ToolRegistryV2 {

    val defaultPinnedIds: Set<String> = setOf(
        "light_live",
        "camera_light",
        "brush",
        "remove_tool",
        "select_sky",
        "blur_edit",
        "crop_ratio",
        "text_edit"
    )

    val allTools: List<StudioToolSpec> = listOf(
        StudioToolSpec(
            id = "light_live",
            title = "Işık & Kontrast",
            workspace = StudioWorkspace.LIGHT,
            group = "Temel",
            icon = Icons.Default.Brightness6,
            keywords = listOf("parlaklık", "kontrast", "pozlama", "ışık", "brightness", "contrast"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.brightnessVal = 0f
            s.contrastVal = 0f
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.LIGHT_LIVE
        },
        StudioToolSpec(
            id = "camera_light",
            title = "Kamera Işığı",
            workspace = StudioWorkspace.LIGHT,
            group = "Temel",
            icon = Icons.Default.Camera,
            keywords = listOf("raw", "pozlama", "gölge", "açık ton", "canlılık", "sıcaklık", "dehaze", "clarity"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.camExposureVal = 0f; s.camShadowsVal = 0f; s.camHighlightsVal = 0f; s.camVibranceVal = 0f
            s.camTempVal = 0f; s.camTintVal = 0f; s.camClarityVal = 0f; s.camDehazeVal = 0f
            s.showCamFineTune = false
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.CAMERA_LIGHT_LIVE
        },
        StudioToolSpec(
            id = "color_live",
            title = "Renk & Doygunluk",
            workspace = StudioWorkspace.LIGHT,
            group = "Temel",
            icon = Icons.Default.Palette,
            keywords = listOf("renk", "ton", "doygunluk", "hue", "saturation"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.hueVal = 0f
            s.saturationVal = 0f
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.COLOR_LIVE
        },
        StudioToolSpec(
            id = "auto_enhance",
            title = "Oto İyileştir",
            workspace = StudioWorkspace.LIGHT,
            group = "Temel",
            icon = Icons.Default.AutoFixHigh,
            keywords = listOf("oto", "otomatik", "iyileştir", "auto", "enhance", "ton"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.AUTO_ENHANCE_MENU
        },
        StudioToolSpec(
            id = "cinema_look",
            title = "Sinema Görünümü",
            workspace = StudioWorkspace.LIGHT,
            group = "Temel",
            icon = Icons.Default.Movie,
            keywords = listOf("sinema", "film", "preset", "efekt", "gren", "vinyet"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.cinemaGrain = 12f
            vm.loadCinemaThumbs()
            vm.beginProxyPreview()
            vm.updateProxyCinemaLook(s.cinemaPreset, s.cinemaIntensity, s.cinemaVignette, s.cinemaGrain)
            s.activePanel = BottomPanel.CINEMA_LOOK_EDIT
        },
        StudioToolSpec(
            id = "lut_import",
            title = "3D LUT (.cube)",
            workspace = StudioWorkspace.LIGHT,
            group = "Temel",
            icon = Icons.Default.ColorLens,
            keywords = listOf("lut", "cube", "renk profili", "sinematik"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.LUT_IMPORT_EDIT
        },
        StudioToolSpec(
            id = "local_light_mask_pro",
            title = "Bölgesel Işık Maskesi",
            workspace = StudioWorkspace.LIGHT,
            group = "Tonlama & Bölgesel",
            icon = Icons.Default.Flare,
            keywords = listOf("bölgesel", "ışık", "maske", "radyal", "doğrusal", "pozlama", "gradyan", "local"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetLocalLightMask()
            s.activePanel = BottomPanel.LOCAL_LIGHT_MASK_PRO_EDIT
        },
        StudioToolSpec(
            id = "hsl_mixer",
            title = "HSL Mikseri",
            workspace = StudioWorkspace.LIGHT,
            group = "Tonlama & Bölgesel",
            icon = Icons.Default.Tune,
            keywords = listOf("hsl", "renk mikseri", "kanal", "kırmızı", "mavi", "yeşil"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetHslPro()
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.HSL_MIXER_LIVE
        },
        StudioToolSpec(
            id = "curves_live",
            title = "Eğriler (Curves)",
            workspace = StudioWorkspace.LIGHT,
            group = "Tonlama & Bölgesel",
            icon = Icons.Default.ShowChart,
            keywords = listOf("eğri", "curves", "rgb", "ton", "kontrast"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetAllCurves()
            s.curveUndoStack = emptyList()
            s.curveRedoStack = emptyList()
            s.curveOverlayExpanded = true
            vm.beginProxyPreview()
            vm.refreshHistogram(force = true)
            s.activePanel = BottomPanel.CURVES_LIVE
        },
        StudioToolSpec(
            id = "levels_live",
            title = "Seviyeler (Levels)",
            workspace = StudioWorkspace.LIGHT,
            group = "Tonlama & Bölgesel",
            icon = Icons.Default.Equalizer,
            keywords = listOf("seviye", "levels", "gama", "siyah", "beyaz"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetLevelsPro()
            vm.beginProxyPreview()
            vm.refreshHistogram(force = true)
            s.activePanel = BottomPanel.LEVELS_LIVE
        },
        StudioToolSpec(
            id = "color_balance",
            title = "Renk Dengesi",
            workspace = StudioWorkspace.LIGHT,
            group = "Tonlama & Bölgesel",
            icon = Icons.Default.Contrast,
            keywords = listOf("renk dengesi", "color balance", "camgöbeği", "macenta", "sarı"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetColorBalancePro()
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.COLOR_BAL_LIVE
        },
        StudioToolSpec(
            id = "bw_pro",
            title = "Siyah-Beyaz Pro",
            workspace = StudioWorkspace.LIGHT,
            group = "Tonlama & Bölgesel",
            icon = Icons.Default.FilterBAndW,
            keywords = listOf("siyah beyaz", "bw", "monokrom", "sepya", "kanal"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetBwPro()
            vm.beginProxyPreview()
            vm.updateProxyAdjustment("blackWhite", s.buildBwProJson())
            s.activePanel = BottomPanel.BW_PRO_EDIT
        },
        StudioToolSpec(
            id = "photo_filter",
            title = "Fotoğraf Filtresi",
            workspace = StudioWorkspace.LIGHT,
            group = "Tonlama & Bölgesel",
            icon = Icons.Default.FilterVintage,
            keywords = listOf("fotoğraf filtresi", "ısıtma", "soğutma", "sepya", "optik"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetPhotoFilterPro()
            vm.beginProxyPreview()
            vm.updateProxyAdjustment("photoFilter", s.buildPhotoFilterJson())
            s.activePanel = BottomPanel.PHOTO_FILTER_EDIT
        },
        StudioToolSpec(
            id = "adj_layer_pro",
            title = "Ayar Katmanı Ekle",
            workspace = StudioWorkspace.LIGHT,
            group = "Tonlama & Bölgesel",
            icon = Icons.Default.Layers,
            keywords = listOf("ayar katmanı", "adjustment layer", "tahribatsız", "pozlama", "canlılık", "siyah beyaz"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.ADJ_LAYER_PRO_EDIT
        },
        StudioToolSpec(
            id = "selective_color",
            title = "Seçici Renk",
            workspace = StudioWorkspace.LIGHT,
            group = "Gelişmiş & Matbaa",
            icon = Icons.Default.Palette,
            keywords = listOf("seçici renk", "selective", "cmyk", "cyan", "macenta"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetSelectiveColorPro()
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.SELECTIVE_COLOR_EDIT
        },
        StudioToolSpec(
            id = "gradient_map",
            title = "Degrade Eşleme",
            workspace = StudioWorkspace.LIGHT,
            group = "Gelişmiş & Matbaa",
            icon = Icons.Default.Gradient,
            keywords = listOf("degrade eşleme", "gradient map", "duotone", "sinematik"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetGradientMapPro()
            vm.beginProxyPreview()
            vm.updateProxyAdjustment("gradientMap", s.buildGradientMapJson())
            s.activePanel = BottomPanel.GRADIENT_MAP_EDIT
        },
        StudioToolSpec(
            id = "channel_mixer",
            title = "Kanal Karıştırıcı",
            workspace = StudioWorkspace.LIGHT,
            group = "Gelişmiş & Matbaa",
            icon = Icons.Default.Tune,
            keywords = listOf("kanal karıştırıcı", "channel mixer", "rgb", "monokrom"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetChannelMixerPro()
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.CHANNEL_MIXER_EDIT
        },
        StudioToolSpec(
            id = "poster_thresh",
            title = "Posterize / Eşik",
            workspace = StudioWorkspace.LIGHT,
            group = "Gelişmiş & Matbaa",
            icon = Icons.Default.FilterBAndW,
            keywords = listOf("posterize", "eşik", "threshold", "grafik"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.posterLevels = 6f; s.threshLevel = 128f; s.posterTouched = false
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.POSTER_THRESH_LIVE
        },
        StudioToolSpec(
            id = "shadows_highlights",
            title = "Gölgeler / Aydınlıklar",
            workspace = StudioWorkspace.LIGHT,
            group = "Ton & Işık",
            icon = Icons.Default.Tonality,
            keywords = listOf("gölge", "aydınlık", "shadows", "highlights", "ton", "kurtarma"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetShadowsHighlights()
            vm.beginProxyPreview()
            vm.updateProxyShadowsHighlights(
                s.shShadowAmount, s.shShadowTone, s.shShadowRadius,
                s.shHighlightAmount, s.shHighlightTone, s.shHighlightRadius,
                s.shColor, s.shMidtone, s.shBlackClip, s.shWhiteClip
            )
            s.activePanel = BottomPanel.SHADOWS_HIGHLIGHTS_EDIT
        },
        StudioToolSpec(
            id = "replace_color",
            title = "Renk Değiştir",
            workspace = StudioWorkspace.LIGHT,
            group = "Renk & LUT",
            icon = Icons.Default.Colorize,
            keywords = listOf("renk değiştir", "replace color", "fuzziness", "ton", "doygunluk"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetReplaceColor(state.colorHex)
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.REPLACE_COLOR_EDIT
        },
        StudioToolSpec(
            id = "match_color",
            title = "Renk Eşleştir",
            workspace = StudioWorkspace.LIGHT,
            group = "Renk & LUT",
            icon = Icons.Default.Compare,
            keywords = listOf("renk eşleştir", "match color", "nötrleştir", "parlaklık", "uyum"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetMatchColor()
            vm.beginProxyPreview()
            vm.updateProxyMatchColor(s.mcSourceLayerId, s.mcLuminance, s.mcIntensity, s.mcFade, s.mcNeutralize, s.mcUseSelectionInSource, s.mcUseSelectionInTarget)
            s.activePanel = BottomPanel.MATCH_COLOR_EDIT
        },
        StudioToolSpec(
            id = "equalize",
            title = "Histogram Eşitle (Equalize)",
            workspace = StudioWorkspace.LIGHT,
            group = "Gelişmiş & Matbaa",
            icon = Icons.Default.Equalizer,
            keywords = listOf("equalize", "histogram eşitle", "kontrast", "otomatik"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            if (state.selectionBounds != null) {
                s.showEqualizeSelectionDialog = true
            } else {
                vm.applyEqualize(true)
            }
            s.activeWorkspaceV2 = null
        },
        StudioToolSpec(
            id = "desaturate",
            title = "Rengi Kaldır (Desaturate)",
            workspace = StudioWorkspace.LIGHT,
            group = "Gelişmiş & Matbaa",
            icon = Icons.Default.FilterBAndW,
            keywords = listOf("desaturate", "rengi kaldır", "gri ton", "siyah beyaz"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.applyDesaturate()
            s.activeWorkspaceV2 = null
        },
        StudioToolSpec(
            id = "export_lut_cube",
            title = "3D LUT (.cube) Dışa Aktar",
            workspace = StudioWorkspace.LIGHT,
            group = "Renk & LUT",
            icon = Icons.Default.FileDownload,
            keywords = listOf("lut dışa aktar", "export lut", "cube", "3d lut", "kaydet"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            s.showExportLutDialog = true
            s.activeWorkspaceV2 = null
        },
        StudioToolSpec(
            id = "effect_menu",
            title = "Negatif (Ters Çevir)",
            workspace = StudioWorkspace.LIGHT,
            group = "Gelişmiş & Matbaa",
            icon = Icons.Default.InvertColors,
            keywords = listOf("negatif", "invert", "ters çevir", "ters", "efekt"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.toggleInvert()
            s.activeWorkspaceV2 = null
        },
        StudioToolSpec(
            id = "palette_studio_pro",
            title = "Renk Paleti & Uyum",
            workspace = StudioWorkspace.DRAW,
            group = "Özel Fırça & Renk",
            icon = Icons.Default.ColorLens,
            keywords = listOf("palet", "uyum", "dominant", "marka", "renk", "palette", "harmony"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.PALETTE_STUDIO_PRO_EDIT
        },
        StudioToolSpec(
            id = "color_samplers_pro",
            title = "Renk İğneleri (Sampler)",
            workspace = StudioWorkspace.LIGHT,
            group = "Gelişmiş & Matbaa",
            icon = Icons.Default.PushPin,
            keywords = listOf("renk iğnesi", "damlalık", "sampler", "rgb", "cmyk", "iğne", "pin", "ölçüm"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.COLOR_SAMPLERS_PRO_EDIT
        },
        StudioToolSpec(
            id = "channels_print_pro",
            title = "Kanallar & Baskı (Trap)",
            workspace = StudioWorkspace.STUDIO,
            group = "Gelişmiş, Otomasyon & Sistem",
            icon = Icons.Default.Layers,
            keywords = listOf("kanal", "channel", "alfa", "spot", "multichannel", "trap", "cmyk", "baskı"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.presetLibraryTab = 2
            s.activePanel = BottomPanel.NOTES_VARS_CHANNELS_PRO_EDIT
        },
        StudioToolSpec(
            id = "proof_protanopia_pro",
            title = "Renk Körlüğü: Protanopi",
            workspace = StudioWorkspace.LIGHT,
            group = "Gelişmiş & Matbaa",
            icon = Icons.Default.Visibility,
            keywords = listOf("renk körlüğü", "color blindness", "protanopia", "protanopi", "kırmızı", "soft proof", "erişilebilirlik"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setColorBlindnessProofPro(if (state.colorBlindnessMode == "protanopia") "off" else "protanopia")
            s.activeWorkspaceV2 = null
        },
        StudioToolSpec(
            id = "proof_deuteranopia_pro",
            title = "Renk Körlüğü: Döteranopi",
            workspace = StudioWorkspace.LIGHT,
            group = "Gelişmiş & Matbaa",
            icon = Icons.Default.Visibility,
            keywords = listOf("renk körlüğü", "color blindness", "deuteranopia", "döteranopi", "yeşil", "soft proof", "erişilebilirlik"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setColorBlindnessProofPro(if (state.colorBlindnessMode == "deuteranopia") "off" else "deuteranopia")
            s.activeWorkspaceV2 = null
        },
        StudioToolSpec(
            id = "brush",
            title = "Fırça",
            workspace = StudioWorkspace.DRAW,
            group = "Temel Çizim",
            icon = Icons.Default.Brush,
            keywords = listOf("fırça", "brush", "boya", "çizim", "simetri", "karıştırıcı", "abr"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.BRUSH)
            s.showToolPopover = false
            s.activePanel = BottomPanel.DRAW_MENU
        },
        StudioToolSpec(
            id = "paint_eraser",
            title = "Boya Silgisi (Resmi Koru)",
            workspace = StudioWorkspace.DRAW,
            group = "Temel Çizim",
            icon = Icons.Default.History,
            keywords = listOf("boya silgisi", "resmi koru", "silgi", "fırça sil", "erase to history"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.PAINT_ERASER)
            s.showToolPopover = false
            s.activePanel = BottomPanel.DRAW_MENU
        },
        StudioToolSpec(
            id = "eraser",
            title = "Silgi",
            workspace = StudioWorkspace.DRAW,
            group = "Temel Çizim",
            icon = Icons.Default.AutoFixNormal,
            keywords = listOf("silgi", "eraser", "temizle"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.ERASER)
            s.showToolPopover = false
            s.activePanel = BottomPanel.DRAW_MENU
        },
        StudioToolSpec(
            id = "pencil",
            title = "Keskin Kalem",
            workspace = StudioWorkspace.DRAW,
            group = "Temel Çizim",
            icon = Icons.Default.Edit,
            keywords = listOf("kalem", "pencil", "piksel", "sert uç", "çiz"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.PENCIL)
            s.showToolPopover = false
            s.activePanel = BottomPanel.DRAW_MENU
        },
        StudioToolSpec(
            id = "bucket",
            title = "Boya Kovası",
            workspace = StudioWorkspace.DRAW,
            group = "Temel Çizim",
            icon = Icons.Default.FormatColorFill,
            keywords = listOf("kova", "doldur", "bucket", "fill"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.BUCKET)
            s.showToolPopover = false
            s.activePanel = BottomPanel.DRAW_MENU
        },
        StudioToolSpec(
            id = "eyedropper",
            title = "Damlalık",
            workspace = StudioWorkspace.DRAW,
            group = "Temel Çizim",
            icon = Icons.Default.Colorize,
            keywords = listOf("damlalık", "eyedropper", "renk al"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.EYEDROPPER)
            s.showToolPopover = false
            s.activePanel = BottomPanel.DRAW_MENU
        },
        StudioToolSpec(
            id = "draw_ruler",
            title = "Cetvel (Düz Çizgi)",
            workspace = StudioWorkspace.DRAW,
            group = "Temel Çizim",
            icon = Icons.Default.Straighten,
            keywords = listOf("cetvel", "ruler", "düz çizgi", "hiza"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.toggleRuler()
            if (state.activeTool == ActiveTool.NONE) vm.setTool(ActiveTool.BRUSH)
            s.showToolPopover = false
            s.activePanel = BottomPanel.DRAW_MENU
        },
        StudioToolSpec(
            id = "face_portrait_pro",
            title = "Yüz & Portre (AI)",
            workspace = StudioWorkspace.STUDIO,
            group = "Portre & Filtreler",
            icon = Icons.Default.FaceRetouchingNatural,
            keywords = listOf("yüz", "portre", "cilt", "göz", "diş", "face", "portrait", "beauty", "yunet", "rötuş"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.FACE_PORTRAIT_PRO_EDIT
        },
        StudioToolSpec(
            id = "spot_heal",
            title = "Nokta & Rötuş",
            workspace = StudioWorkspace.DRAW,
            group = "Rötuş & Portre",
            icon = Icons.Default.Healing,
            keywords = listOf("rötuş", "leke", "onarım", "spot heal", "klon", "soldur", "yak", "dağıt"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.SPOT_HEAL)
            s.showToolPopover = false
            s.activePanel = BottomPanel.RETOUCH_MENU
        },
        StudioToolSpec(
            id = "remove_tool",
            title = "Akıllı Kaldır",
            workspace = StudioWorkspace.DRAW,
            group = "Rötuş & Portre",
            icon = Icons.Default.CleaningServices,
            keywords = listOf("kaldır", "remove", "nesne sil", "temizle"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.REMOVE_TOOL)
            s.showToolPopover = false
            s.activePanel = BottomPanel.RETOUCH_MENU
        },
        StudioToolSpec(
            id = "ca_fill",
            title = "İçeriğe Uygun Dolgu",
            workspace = StudioWorkspace.SELECT,
            group = "Seçim İşlemleri & Maske",
            icon = Icons.Default.AutoFixHigh,
            keywords = listOf("içeriğe uygun", "content aware", "dolgu", "fill"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            s.cafRotationAdaptation = "none"; s.cafScale = false
            s.cafMirror = false; s.cafSampleAllLayers = false; s.cafOutput = "current"
            vm.setTool(ActiveTool.NONE)
            vm.beginProxyPreview()
            vm.updateProxyContentAwareFill("auto", "default", "none", false, false, false, "current")
            s.activePanel = BottomPanel.CONTENT_AWARE_FILL_EDIT
        },
        StudioToolSpec(
            id = "clone_stamp",
            title = "Klon Damgası",
            workspace = StudioWorkspace.DRAW,
            group = "Rötuş & Portre",
            icon = Icons.Default.ContentCopy,
            keywords = listOf("klon", "clone", "stamp", "kopyala"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.CLONE_STAMP)
            s.showToolPopover = false
            s.activePanel = BottomPanel.RETOUCH_MENU
        },
        StudioToolSpec(
            id = "healing_brush",
            title = "Onarım Fırçası",
            workspace = StudioWorkspace.DRAW,
            group = "Rötuş & Portre",
            icon = Icons.Default.MyLocation,
            keywords = listOf("onarım fırçası", "healing brush", "kaynak", "doku"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.HEALING_BRUSH)
            s.showToolPopover = false
            s.activePanel = BottomPanel.RETOUCH_MENU
        },
        StudioToolSpec(
            id = "patch_tool",
            title = "Yama Aracı",
            workspace = StudioWorkspace.DRAW,
            group = "Rötuş & Portre",
            icon = Icons.Default.Texture,
            keywords = listOf("yama", "patch", "doku taşı"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.PATCH)
            s.showToolPopover = false
            s.activePanel = BottomPanel.RETOUCH_MENU
        },
        StudioToolSpec(
            id = "blur_brush",
            title = "Bulanık Fırça",
            workspace = StudioWorkspace.DRAW,
            group = "Rötuş & Portre",
            icon = Icons.Default.BlurOn,
            keywords = listOf("bulanık fırça", "blur brush", "yumuşat"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.BLUR_BRUSH)
            s.showToolPopover = false
            s.activePanel = BottomPanel.RETOUCH_MENU
        },
        StudioToolSpec(
            id = "sharpen_brush",
            title = "Keskin Fırça",
            workspace = StudioWorkspace.DRAW,
            group = "Rötuş & Portre",
            icon = Icons.Default.Details,
            keywords = listOf("keskin fırça", "sharpen brush", "netleştir"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.SHARPEN_BRUSH)
            s.showToolPopover = false
            s.activePanel = BottomPanel.RETOUCH_MENU
        },
        StudioToolSpec(
            id = "dodge_tool",
            title = "Aydınlat (Dodge)",
            workspace = StudioWorkspace.DRAW,
            group = "Rötuş & Portre",
            icon = Icons.Default.WbSunny,
            keywords = listOf("aydınlat", "dodge", "ışık ver"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.DODGE)
            s.showToolPopover = false
            s.activePanel = BottomPanel.RETOUCH_MENU
        },
        StudioToolSpec(
            id = "burn_tool",
            title = "Koyulaştır (Burn)",
            workspace = StudioWorkspace.DRAW,
            group = "Rötuş & Portre",
            icon = Icons.Default.NightsStay,
            keywords = listOf("koyulaştır", "burn", "gölgele"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.BURN)
            s.showToolPopover = false
            s.activePanel = BottomPanel.RETOUCH_MENU
        },
        StudioToolSpec(
            id = "brush_dynamics_pro",
            title = "Fırça Ayarları Pro",
            workspace = StudioWorkspace.DRAW,
            group = "Özel Fırça & Vektör",
            icon = Icons.Default.AutoFixNormal,
            keywords = listOf("fırça", "dinamik", "dağılma", "scatter", "jitter", "aralık", "özel fırça"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.BRUSH)
            s.activePanel = BottomPanel.BRUSH_DYNAMICS_PRO_EDIT
        },
        StudioToolSpec(
            id = "symmetry_pro",
            title = "Simetri & Mandala Pro",
            workspace = StudioWorkspace.DRAW,
            group = "Özel Fırça & Vektör",
            icon = Icons.Default.AutoAwesomeMosaic,
            keywords = listOf("simetri", "mandala", "radyal", "ayna", "eksen", "yol", "symmetry"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            s.activePanel = BottomPanel.SYMMETRY_PRO_EDIT
        },
        StudioToolSpec(
            id = "bg_eraser",
            title = "Arka Plan Silgi",
            workspace = StudioWorkspace.SELECT,
            group = "Seçim İşlemleri & Maske",
            icon = Icons.Default.ContentCut,
            keywords = listOf("arka plan silgi", "background eraser", "şeffaf"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.BG_ERASER)
            s.showToolPopover = false
            s.activePanel = BottomPanel.DRAW_MENU
        },
        StudioToolSpec(
            id = "magic_eraser",
            title = "Sihirli Silgi",
            workspace = StudioWorkspace.SELECT,
            group = "Seçim İşlemleri & Maske",
            icon = Icons.Default.AutoAwesome,
            keywords = listOf("sihirli silgi", "magic eraser", "tek tık sil"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.MAGIC_ERASER)
            s.showToolPopover = false
            s.activePanel = BottomPanel.DRAW_MENU
        },
        StudioToolSpec(
            id = "mixer_brush",
            title = "Karıştırıcı Fırça",
            workspace = StudioWorkspace.DRAW,
            group = "Özel Fırça & Vektör",
            icon = Icons.Default.WaterDrop,
            keywords = listOf("karıştırıcı", "mixer", "ıslak boya", "yağlı boya"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.MIXER_BRUSH)
            s.showToolPopover = false
            s.activePanel = BottomPanel.DRAW_MENU
        },
        StudioToolSpec(
            id = "color_replace",
            title = "Renk Değiştirici",
            workspace = StudioWorkspace.DRAW,
            group = "Özel Fırça & Vektör",
            icon = Icons.Default.InvertColors,
            keywords = listOf("renk değiştir", "color replace", "ton değiştir"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.COLOR_REPLACE)
            s.showToolPopover = false
            s.activePanel = BottomPanel.DRAW_MENU
        },
        StudioToolSpec(
            id = "adjust_brush",
            title = "Ayar Fırçası",
            workspace = StudioWorkspace.LIGHT,
            group = "Tonlama & Bölgesel",
            icon = Icons.Default.Flare,
            keywords = listOf("ayar fırçası", "adjustment brush", "bölgesel pozlama"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.ADJUST_BRUSH)
            s.showToolPopover = false
            s.activePanel = BottomPanel.DRAW_MENU
        },
        StudioToolSpec(
            id = "pattern_stamp",
            title = "Desen Damgası",
            workspace = StudioWorkspace.DRAW,
            group = "Özel Fırça & Vektör",
            icon = Icons.Default.GridView,
            keywords = listOf("desen damgası", "pattern stamp", "doku boya", "desen fırça"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.PATTERN_STAMP)
            s.activePanel = BottomPanel.DRAW_MENU
        },
        StudioToolSpec(
            id = "define_brush_selection_pro",
            title = "Seçimden Fırça / İmza Yap",
            workspace = StudioWorkspace.DRAW,
            group = "Özel Fırça & Vektör",
            icon = Icons.Default.Brush,
            keywords = listOf("seçimden fırça", "define brush", "imza", "filigran", "damga", "watermark"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.defineBrushFromSelectionPro(vm.nextUniqueStampBrushName()) {
                s.brushPresetsRefreshTick++
                vm.setTool(ActiveTool.BRUSH)
            }
            s.activePanel = BottomPanel.BRUSH_DYNAMICS_PRO_EDIT
        },
        StudioToolSpec(
            id = "pen_path_pro",
            title = "Vektör Kalem (Pen)",
            workspace = StudioWorkspace.STUDIO,
            group = "Vektör & Şekiller",
            icon = Icons.Default.Draw,
            keywords = listOf("kalem", "pen", "bezier", "yol", "path", "vektör", "çizim"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.PEN_PATH_PRO_EDIT
        },
        StudioToolSpec(
            id = "ca_move",
            title = "İçeriğe Uygun Taşı",
            workspace = StudioWorkspace.SELECT,
            group = "Seçim İşlemleri & Maske",
            icon = Icons.Default.OpenWith,
            keywords = listOf("taşı", "content aware move", "uzat", "extend"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            s.camMoveDx = 0f; s.camMoveDy = 0f; s.camMoveMode = "move"
            s.camMoveStructure = 4f; s.camMoveColor = 0f
            s.camMoveScale = 100f; s.camMoveRotate = 0f; s.camMoveSampleAll = false
            vm.setTool(ActiveTool.NONE)
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.CONTENT_AWARE_MOVE_EDIT
        },
        StudioToolSpec(
            id = "smudge_tool",
            title = "Dağıt (Smudge)",
            workspace = StudioWorkspace.DRAW,
            group = "Gelişmiş & Niş",
            icon = Icons.Default.Gesture,
            keywords = listOf("dağıt", "smudge", "yay", "parmak"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.SMUDGE)
            s.showToolPopover = false
            s.activePanel = BottomPanel.RETOUCH_MENU
        },
        StudioToolSpec(
            id = "sponge_sat",
            title = "Sünger (+ Doygun)",
            workspace = StudioWorkspace.DRAW,
            group = "Gelişmiş & Niş",
            icon = Icons.Default.Tonality,
            keywords = listOf("sünger", "sponge", "doygunluk"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.SPONGE_SAT)
            s.showToolPopover = false
            s.activePanel = BottomPanel.RETOUCH_MENU
        },
        StudioToolSpec(
            id = "sponge_desat",
            title = "Sünger (- Soldur)",
            workspace = StudioWorkspace.DRAW,
            group = "Gelişmiş & Niş",
            icon = Icons.Default.FilterBAndW,
            keywords = listOf("sünger", "soldur", "desaturate"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.SPONGE_DESAT)
            s.showToolPopover = false
            s.activePanel = BottomPanel.RETOUCH_MENU
        },
        StudioToolSpec(
            id = "red_eye",
            title = "Kırmızı Göz",
            workspace = StudioWorkspace.DRAW,
            group = "Gelişmiş & Niş",
            icon = Icons.Default.RemoveRedEye,
            keywords = listOf("kırmızı göz", "red eye", "portre"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.RED_EYE)
            s.showToolPopover = false
            s.activePanel = BottomPanel.RETOUCH_MENU
        },
        StudioToolSpec(
            id = "history_brush",
            title = "Geçmiş Fırçası",
            workspace = StudioWorkspace.DRAW,
            group = "Gelişmiş & Niş",
            icon = Icons.Default.History,
            keywords = listOf("geçmiş fırçası", "history brush", "sanat geçmişi", "geri boya"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.HISTORY_BRUSH)
            s.showToolPopover = false
            s.activePanel = BottomPanel.DRAW_MENU
        },
        StudioToolSpec(
            id = "art_history_brush",
            title = "Sanat Geçmişi",
            workspace = StudioWorkspace.DRAW,
            group = "Gelişmiş & Niş",
            icon = Icons.Default.ColorLens,
            keywords = listOf("sanat geçmişi", "art history", "fırça"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.ART_HISTORY_BRUSH)
            s.showToolPopover = false
            s.activePanel = BottomPanel.DRAW_MENU
        },
        StudioToolSpec(
            id = "vector_node_pro",
            title = "Düğüm & SVG",
            workspace = StudioWorkspace.STUDIO,
            group = "Vektör & Şekiller",
            icon = Icons.Default.Timeline,
            keywords = listOf("düğüm", "node", "köşe", "bezier", "vektör", "yol", "svg", "kalem"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.VECTOR_NODE_PRO_EDIT
        },
        StudioToolSpec(
            id = "remove_bg_pro",
            title = "Arka Planı Kaldır",
            workspace = StudioWorkspace.SELECT,
            group = "Tek Dokunuş & Akıllı",
            icon = Icons.Default.AutoFixHigh,
            keywords = listOf("arka plan", "kaldır", "sil", "remove background", "dekupe", "maske", "şeffaf"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.REMOVE_BG_PRO_EDIT
        },
        StudioToolSpec(
            id = "select_subject",
            title = "Konuyu Seç",
            workspace = StudioWorkspace.SELECT,
            group = "Tek Dokunuş & Akıllı",
            icon = Icons.Default.PersonSearch,
            keywords = listOf("konuyu seç", "subject", "nesne", "otomatik"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.selectSubject()
            s.activePanel = BottomPanel.SELECT_MENU
        },
        StudioToolSpec(
            id = "select_sky",
            title = "Gökyüzü Seç",
            workspace = StudioWorkspace.SELECT,
            group = "Tek Dokunuş & Akıllı",
            icon = Icons.Default.Cloud,
            keywords = listOf("gökyüzü", "sky", "bulut", "otomatik"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            vm.beginProxyPreview()
            vm.updateProxySelectSky(s.skyThreshold, s.skySoftness, s.skyMode, s.skySampleAll)
            s.activePanel = BottomPanel.SELECT_SKY_EDIT
        },
        StudioToolSpec(
            id = "select_object",
            title = "Nesne Seçimi",
            workspace = StudioWorkspace.SELECT,
            group = "Tek Dokunuş & Akıllı",
            icon = Icons.Default.CenterFocusWeak,
            keywords = listOf("nesne seç", "object select", "otomatik"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.SELECT_OBJECT)
            s.activePanel = BottomPanel.SELECT_MENU
        },
        StudioToolSpec(
            id = "select_quick",
            title = "Hızlı Seçim",
            workspace = StudioWorkspace.SELECT,
            group = "Tek Dokunuş & Akıllı",
            icon = Icons.Default.TouchApp,
            keywords = listOf("hızlı seçim", "quick select", "seç"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.SELECT_QUICK)
            s.activePanel = BottomPanel.SELECT_MENU
        },
        StudioToolSpec(
            id = "select_brush",
            title = "Seçim Fırçası",
            workspace = StudioWorkspace.SELECT,
            group = "Manuel Seçim",
            icon = Icons.Default.AddCircleOutline,
            keywords = listOf("fırça seçim", "ekle", "sil", "boyayarak seç"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.SELECT_BRUSH_ADD)
            s.activePanel = BottomPanel.SELECT_MENU
        },
        StudioToolSpec(
            id = "select_lasso",
            title = "Kement Seçim",
            workspace = StudioWorkspace.SELECT,
            group = "Manuel Seçim",
            icon = Icons.Default.Gesture,
            keywords = listOf("kement", "lasso", "serbest seçim"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.SELECT_LASSO)
            s.activePanel = BottomPanel.SELECT_MENU
        },
        StudioToolSpec(
            id = "select_rect",
            title = "Kutu / Elips",
            workspace = StudioWorkspace.SELECT,
            group = "Manuel Seçim",
            icon = Icons.Default.CropSquare,
            keywords = listOf("kare", "kutu", "dikdörtgen", "elips", "daire"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.SELECT_RECT)
            s.activePanel = BottomPanel.SELECT_MENU
        },
        StudioToolSpec(
            id = "select_wand",
            title = "Sihirli Değnek",
            workspace = StudioWorkspace.SELECT,
            group = "Manuel Seçim",
            icon = Icons.Default.AutoAwesome,
            keywords = listOf("sihirli değnek", "wand", "benzer renk"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.SELECT_WAND)
            s.activePanel = BottomPanel.SELECT_MENU
        },
        StudioToolSpec(
            id = "select_mag_lasso",
            title = "Manyetik Kement",
            workspace = StudioWorkspace.SELECT,
            group = "Manuel Seçim",
            icon = Icons.Default.Attractions,
            keywords = listOf("manyetik", "magnetic lasso", "kenar"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.SELECT_MAGNETIC_LASSO)
            s.activePanel = BottomPanel.SELECT_MENU
        },
        StudioToolSpec(
            id = "select_all",
            title = "Tümünü Seç",
            workspace = StudioWorkspace.SELECT,
            group = "Manuel Seçim",
            icon = Icons.Default.SelectAll,
            keywords = listOf("tümü", "hepsi", "select all"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.selectAllCanvas()
            s.activePanel = BottomPanel.DOCK
            s.activeWorkspaceV2 = null
        },
        StudioToolSpec(
            id = "refine_edge_pro",
            title = "Seç ve Maskele",
            workspace = StudioWorkspace.SELECT,
            group = "Seçim İşlemleri & Maske",
            icon = Icons.Default.AutoAwesome,
            keywords = listOf("refine edge", "saç", "kürk", "kenar incelt", "seç ve maskele"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetRefineEdgePro()
            vm.beginProxyPreview()
            vm.updateProxyRefineEdge(s.reRadius, s.reSmartRadius, s.reSmooth, s.reFeather, s.reContrast, s.reShiftEdge, s.reDecontaminate, s.reDecontamAmount, s.reOutput)
            s.activePanel = BottomPanel.REFINE_EDGE_EDIT
        },
        StudioToolSpec(
            id = "select_modify",
            title = "Seçimi İncelt",
            workspace = StudioWorkspace.SELECT,
            group = "Seçim İşlemleri & Maske",
            icon = Icons.Default.Tune,
            keywords = listOf("genişlet", "daralt", "yumuşat", "feather", "border", "smooth", "modify"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            vm.beginProxyPreview()
            vm.updateProxyModifySelection(s.selModifyOp, s.selModifyRadius)
            s.activePanel = BottomPanel.SELECT_MODIFY_EDIT
        },
        StudioToolSpec(
            id = "layer_via_cut_pro",
            title = "Katmana Kes",
            workspace = StudioWorkspace.SELECT,
            group = "Seçim İşlemleri & Maske",
            icon = Icons.Default.ContentCut,
            keywords = listOf("katmana kes", "layer via cut", "kes", "ayır"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.layerViaCutPro()
        },
        StudioToolSpec(
            id = "copy_merged_pro",
            title = "Birleştirip Yeni Katmana Kopyala",
            workspace = StudioWorkspace.SELECT,
            group = "Seçim İşlemleri & Maske",
            icon = Icons.Default.Layers,
            keywords = listOf("birleştirip kopyala", "copy merged", "stamp visible", "tüm katmanlar"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.copyMergedToNewLayerPro()
        },
        StudioToolSpec(
            id = "reselect_pro",
            title = "Son Seçimi Geri Getir",
            workspace = StudioWorkspace.SELECT,
            group = "Seçim İşlemleri & Maske",
            icon = Icons.Default.Replay,
            keywords = listOf("reselect", "son seçim", "geri getir", "seçimi kurtar"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.reselectPro()
            s.activePanel = BottomPanel.SELECT_MENU
        },
        StudioToolSpec(
            id = "quick_mask",
            title = "Hızlı Maske (Q)",
            workspace = StudioWorkspace.SELECT,
            group = "Seçim İşlemleri & Maske",
            icon = Icons.Default.Masks,
            keywords = listOf("hızlı maske", "quick mask", "kırmızı maske"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.toggleQuickMaskMode(!state.quickMaskMode)
            s.activePanel = BottomPanel.SELECT_MENU
        },
        StudioToolSpec(
            id = "transform_selection",
            title = "Seçimi Dönüştür",
            workspace = StudioWorkspace.SELECT,
            group = "Seçim İşlemleri & Maske",
            icon = Icons.Default.Transform,
            keywords = listOf("seçimi dönüştür", "transform selection", "döndür", "perspektif"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetTransformSelectionPro()
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.TRANSFORM_SELECTION_EDIT
        },
        StudioToolSpec(
            id = "select_color_range",
            title = "Renk Aralığı",
            workspace = StudioWorkspace.SELECT,
            group = "Gelişmiş & Niş",
            icon = Icons.Default.Colorize,
            keywords = listOf("renk aralığı", "color range", "seçim"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            vm.beginProxyPreview()
            vm.updateProxyColorRange(s.crPreset, s.crColorHex, s.crFuzziness, s.crInvert, s.crMode, s.crSampleAll)
            s.activePanel = BottomPanel.SELECT_COLOR_RANGE_EDIT
        },
        StudioToolSpec(
            id = "select_focus_area",
            title = "Odak Alanı Seç",
            workspace = StudioWorkspace.SELECT,
            group = "Gelişmiş & Niş",
            icon = Icons.Default.CenterFocusWeak,
            keywords = listOf("odak", "focus area", "net alan", "bokeh"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            vm.beginProxyPreview()
            vm.updateProxyFocusArea(s.focusRange, s.focusNoise, s.focusMode, s.focusSampleAll)
            s.activePanel = BottomPanel.SELECT_FOCUS_AREA_EDIT
        },
        StudioToolSpec(
            id = "luminosity_select_pro",
            title = "Işıklılığı Seç",
            workspace = StudioWorkspace.SELECT,
            group = "Gelişmiş & Niş",
            icon = Icons.Default.WbSunny,
            keywords = listOf("luminosity", "ışıklılık", "parlaklık seç", "glow", "highlight"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.loadLuminositySelectionPro()
            s.activePanel = BottomPanel.SELECT_MENU
        },
        StudioToolSpec(
            id = "color_to_alpha_pro",
            title = "Renkten Şeffaflığa",
            workspace = StudioWorkspace.SELECT,
            group = "Tek Dokunuş & Akıllı",
            icon = Icons.Default.Opacity,
            keywords = listOf("renkten şeffaflığa", "color to alpha", "arka plan", "beyaz sil", "imza", "logo"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.c2aPickingColor = false
            s.activePanel = BottomPanel.COLOR_TO_ALPHA_PRO_EDIT
        },
        StudioToolSpec(
            id = "vector_mask_pro",
            title = "Vektör Maske Pro",
            workspace = StudioWorkspace.SELECT,
            group = "Gelişmiş & Niş",
            icon = Icons.Default.CropFree,
            keywords = listOf("vektör maske", "vector mask", "yıldız", "elips", "altıgen", "maske"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.VECTOR_MASK_PRO_EDIT
        },
        StudioToolSpec(
            id = "liquify",
            title = "Sıvılaştır (Liquify)",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüştür & Bükme",
            icon = Icons.Default.Waves,
            keywords = listOf("sıvılaştır", "liquify", "bük", "şekillendir", "yüz"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.NONE)
            val docMax = maxOf(state.docInfo?.width?.toInt() ?: 1024, state.docInfo?.height?.toInt() ?: 1024).toFloat()
            s.liquifySize = (docMax * 0.14f).coerceIn(48f, 220f)
            s.liquifyPressure = 75f
            vm.beginLiquify()
            s.activePanel = BottomPanel.LIQUIFY_EDIT
        },
        StudioToolSpec(
            id = "puppet_warp",
            title = "Kukla Bük (Puppet)",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüştür & Bükme",
            icon = Icons.Default.Hub,
            keywords = listOf("kukla", "puppet", "warp", "iğne", "pin"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.puppetMode = "normal"
            s.puppetUndoStack = emptyList()
            s.puppetRedoStack = emptyList()
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.PUPPET_WARP_EDIT
        },
        StudioToolSpec(
            id = "crop_ratio",
            title = "Kırp & Döndür",
            workspace = StudioWorkspace.STUDIO,
            group = "Temel Tasarım & Kırp",
            icon = Icons.Default.Crop,
            keywords = listOf("kırp", "crop", "döndür", "oran", "çevir"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.NONE)
            s.pendingQuarterTurns = 0
            s.pendingFlipH = false
            s.pendingFlipV = false
            s.activePanel = BottomPanel.CROP_MENU
        },
        StudioToolSpec(
            id = "text_edit",
            title = "Metin Ekle",
            workspace = StudioWorkspace.STUDIO,
            group = "Temel Tasarım & Kırp",
            icon = Icons.Default.Title,
            keywords = listOf("metin", "yazı", "font", "text", "tipografi"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.NONE)
            vm.ensureStudioFontsLoaded(context)
            vm.beginProxyPreview()
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            s.resetTextProDefaults(docW)
            s.markTextStateCommitted()
            vm.inspectActiveTextLayer { existing ->
                if (existing != null) {
                    s.applyInspectedTextStyle(existing, docW)
                }
            }
            s.activePanel = BottomPanel.TEXT_EDIT
        },
        StudioToolSpec(
            id = "image_resize",
            title = "Yeniden Boyutlandır",
            workspace = StudioWorkspace.STUDIO,
            group = "Temel Tasarım & Kırp",
            icon = Icons.Default.PhotoSizeSelectLarge,
            keywords = listOf("boyut", "resize", "çözünürlük", "piksel"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            val dw0 = state.docInfo?.width?.toInt() ?: 1080
            val dh0 = state.docInfo?.height?.toInt() ?: 1080
            s.resizeWidthText = dw0.toString()
            s.resizeHeightText = dh0.toString()
            s.resizeLockAspect = true
            s.resizeResample = "lanczos"
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.IMAGE_RESIZE_EDIT
        },
        StudioToolSpec(
            id = "shape_edit",
            title = "Vektör Şekil",
            workspace = StudioWorkspace.STUDIO,
            group = "Temel Tasarım & Kırp",
            icon = Icons.Default.Category,
            keywords = listOf("şekil", "shape", "kare", "daire", "yıldız", "ok"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            s.shapeX0Norm = 0.25f; s.shapeY0Norm = 0.25f
            s.shapeX1Norm = 0.75f; s.shapeY1Norm = 0.75f
            s.shapeRotDeg = 0f
            s.showShapeFineTune = false
            vm.beginProxyPreview()
            vm.updateProxyShape(
                s.shapeKind,
                docW * s.shapeX0Norm, docH * s.shapeY0Norm,
                docW * s.shapeX1Norm, docH * s.shapeY1Norm,
                s.shapeFillHex, s.shapeStrokeHex, s.shapeStrokeWidth, s.shapeCornerRadius, s.shapeSides
            )
            s.activePanel = BottomPanel.SHAPE_EDIT
        },
        StudioToolSpec(
            id = "gradient_edit",
            title = "Degrade",
            workspace = StudioWorkspace.STUDIO,
            group = "Temel Tasarım & Kırp",
            icon = Icons.Default.Gradient,
            keywords = listOf("degrade", "gradient", "renk geçişi"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            val docW = (state.docInfo?.width?.toInt() ?: 2048).toFloat()
            val docH = (state.docInfo?.height?.toInt() ?: 2048).toFloat()
            s.gradFromNormX = 0.20f; s.gradFromNormY = 0.20f
            s.gradToNormX = 0.80f; s.gradToNormY = 0.80f
            vm.beginProxyPreview()
            vm.updateProxyGradient(
                docW * s.gradFromNormX, docH * s.gradFromNormY,
                docW * s.gradToNormX, docH * s.gradToNormY,
                s.gradStyle, s.gradStartHex, s.gradEndHex, s.gradOpacity
            )
            s.activePanel = BottomPanel.GRADIENT_EDIT
        },
        StudioToolSpec(
            id = "pattern_fill_pro",
            title = "Desen Dolgu & Tanımla",
            workspace = StudioWorkspace.STUDIO,
            group = "Temel Tasarım & Kırp",
            icon = Icons.Default.GridView,
            keywords = listOf("desen", "pattern", "dolgu", "doku", "tekrar", "motif", "tanımla"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.PATTERN_FILL_PRO_EDIT
        },
        StudioToolSpec(
            id = "frame_pro",
            title = "Çerçeve Aracı (Frame)",
            workspace = StudioWorkspace.STUDIO,
            group = "Temel Tasarım & Kırp",
            icon = Icons.Default.FilterFrames,
            keywords = listOf("çerçeve", "frame", "yerleşim", "maske", "avatar", "elips"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.FRAME_PRO_EDIT
        },
        StudioToolSpec(
            id = "stroke_pro",
            title = "Kontur (Stroke) Pro",
            workspace = StudioWorkspace.STUDIO,
            group = "Temel Tasarım & Kırp",
            icon = Icons.Default.BorderColor,
            keywords = listOf("kontur", "stroke", "kenarlık", "çerçeve", "border"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.STROKE_PRO_EDIT
        },
        StudioToolSpec(
            id = "blur_edit",
            title = "Gauss Bulanıklık",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.BlurOn,
            keywords = listOf("bulanıklık", "blur", "gauss", "flu"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.blurRadiusVal = 0f
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.BLUR_EDIT
        },
        StudioToolSpec(
            id = "sharpen_edit",
            title = "Keskinleştir",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.Details,
            keywords = listOf("keskinleştir", "sharpen", "netleştir"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.sharpenAmountVal = 0f
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.SHARPEN_EDIT
        },
        StudioToolSpec(
            id = "tilt_iris_pro",
            title = "Alan Derinliği (Odak)",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.BlurCircular,
            keywords = listOf("tilt shift", "iris", "bokeh", "alan derinliği", "odak", "bulanıklık"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.TILT_IRIS_PRO_EDIT
        },
        StudioToolSpec(
            id = "motion_blur",
            title = "Hareket Bulanıklığı",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.BlurLinear,
            keywords = listOf("hareket", "motion blur", "hız"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.motionBlurAngle = 0f; s.motionBlurDistance = 24f
            vm.beginProxyPreview()
            vm.updateProxyMotionBlur(s.motionBlurAngle, s.motionBlurDistance)
            s.activePanel = BottomPanel.MOTION_BLUR_EDIT
        },
        StudioToolSpec(
            id = "radial_blur",
            title = "Radyal Bulanıklık",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.BlurCircular,
            keywords = listOf("radyal", "radial blur", "zoom", "dönme"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.radialBlurAmount = 14f; s.radialBlurMethod = "zoom"
            vm.beginProxyPreview()
            vm.updateProxyRadialBlur(s.radialBlurAmount, s.radialBlurMethod)
            s.activePanel = BottomPanel.RADIAL_BLUR_EDIT
        },
        StudioToolSpec(
            id = "smart_portrait_blur",
            title = "Portre Bulanıklık (AI)",
            workspace = StudioWorkspace.STUDIO,
            group = "Portre & Filtreler",
            icon = Icons.Default.BlurOn,
            keywords = listOf("portre", "bulanıklık", "bokeh", "arka plan bulanık", "portrait blur"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.smartPortraitBlur()
            s.activePanel = BottomPanel.DOCK
            s.activeWorkspaceV2 = null
        },
        StudioToolSpec(
            id = "light_distort",
            title = "Işık & Bükme (Girdap/Bokeh)",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.Flare,
            keywords = listOf("ışık", "distorsiyon", "mercek", "lens flare", "bokeh", "dalga", "wave", "küre", "spherize", "girdap", "twirl"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.ldKind = "none"
            s.ldAmount = 50f
            s.ldDetail = 50f
            vm.loadLightDistortThumbs()
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.LIGHT_DISTORT_EDIT
        },
        StudioToolSpec(
            id = "filter_gallery",
            title = "Yağlı Boya & Mozaik",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.Apps,
            keywords = listOf("yağlı boya", "oil paint", "mozaik", "mosaic", "kristal", "crystallize", "noktalama", "pointillize", "kabartma", "emboss", "renkli tram", "halftone", "pikselleştir", "filtre galerisi"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.galleryKind = "none"
            s.galleryAmount = 45f
            s.galleryDetail = 50f
            vm.loadGalleryThumbs()
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.FILTER_GALLERY_EDIT
        },
        StudioToolSpec(
            id = "art_gallery_pro",
            title = "Sanat Galerisi (47)",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.Palette,
            keywords = listOf("sanat", "galeri", "kuru fırça", "film greni", "neon", "vitray", "mozaik", "eskiz", "kömür", "suluboya"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.artGalleryTab = 0
            if (s.artGalleryStack.isEmpty()) s.artGalleryCmd = "none"
            s.artGallerySelectedStackIndex = -1
            s.activePanel = BottomPanel.ART_GALLERY_PRO_EDIT
        },
        StudioToolSpec(
            id = "mirror_edit",
            title = "Ayna & Efektler",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.Flip,
            keywords = listOf("ayna", "mirror", "kaleydoskop", "siyah beyaz", "ters çevir"),
            pipeline = EnginePipeline.LIVE_60FPS
        ) {
            vm.setTool(ActiveTool.NONE)
            s.selectedMirrorMode = MIRROR_MODES.first()
            s.mirrorAxisRatio = 0.50f
            s.panelHasUnsavedEdits = false
            s.canvasViewRef?.fitToDocument(0)
            vm.beginProxyPreview()
            onPushMirrorProxyPreview(s.selectedMirrorMode, s.mirrorAxisRatio)
            s.activePanel = BottomPanel.MIRROR_EDIT
        },
        StudioToolSpec(
            id = "filter_studio_pro",
            title = "Filtre Stüdyosu Pro",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.AutoFixHigh,
            keywords = listOf("filtre", "surface blur", "unsharp mask", "smart sharpen", "high pass", "noise", "kumlama", "hdr", "offset", "wind", "solarize", "clouds"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.FILTER_STUDIO_PRO_EDIT
        },
        StudioToolSpec(
            id = "fade_last_edit",
            title = "Son İşlemi Yumuşat (Fade)",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.Opacity,
            keywords = listOf("fade", "yumuşat", "son işlem", "harmanla", "opaklık"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.FADE_PRO_EDIT
        },
        StudioToolSpec(
            id = "transform_pro",
            title = "Dönüştür Pro",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüştür & Bükme",
            icon = Icons.Default.Transform,
            keywords = listOf("dönüştür", "transform", "skew", "eğme", "perspektif", "pivot", "çevir"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetTransformPro()
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.LAYER_TRANSFORM
        },
        StudioToolSpec(
            id = "perspective_crop_pro",
            title = "Perspektif Kırpma",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüşüm & Fotoğraf",
            icon = Icons.Default.CropFree,
            keywords = listOf("perspektif", "kırp", "perspective crop", "belge", "düzelt", "köşe", "tarama"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            val d = state.docInfo
            s.resetPerspCorners((d?.width ?: 2048u).toFloat(), (d?.height ?: 2048u).toFloat())
            s.activePanel = BottomPanel.PERSPECTIVE_CROP_EDIT
        },
        StudioToolSpec(
            id = "lens_corr",
            title = "Lens Düzeltme",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüşüm & Fotoğraf",
            icon = Icons.Default.CameraEnhance,
            keywords = listOf("lens", "bükülme", "vinyet", "kromatik"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.lensDistortion = 0f; s.lensVignette = 0f
            s.lensRedCyan = 0f; s.lensBlueYellow = 0f
            s.lensVertical = 0f; s.lensHorizontal = 0f
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.LENS_CORRECTION_EDIT
        },
        StudioToolSpec(
            id = "canvas_size_pro",
            title = "Tuval Boyutu & Trim Pro",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüşüm & Fotoğraf",
            icon = Icons.Default.AspectRatio,
            keywords = listOf("tuval", "canvas size", "trim", "reveal all", "döndür", "çerçeve", "boşluk"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.canvasSizeW = state.docInfo?.width?.toInt() ?: 2048
            s.canvasSizeH = state.docInfo?.height?.toInt() ?: 2048
            s.canvasRotateDeg = 0f
            s.activePanel = BottomPanel.CANVAS_SIZE_EDIT
        },
        StudioToolSpec(
            id = "warp_pro",
            title = "Şablon Bükme (Yay/Dalga)",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüştür & Bükme",
            icon = Icons.Default.Waves,
            keywords = listOf("warp", "bükme", "yay", "bayrak", "dalga", "silindir", "mesh"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetWarpPro()
            vm.beginProxyPreview()
            vm.updateProxyWarpPro(s.warpStyle, s.warpBend, s.warpHDist, s.warpVDist, s.warpVertical, s.warpInterp)
            s.activePanel = BottomPanel.WARP_PRO_EDIT
        },
        StudioToolSpec(
            id = "cast_shadow_wrap_pro",
            title = "Zemin Gölgesi & Işık",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüşüm & Fotoğraf",
            icon = Icons.Default.WbSunny,
            keywords = listOf("zemin gölgesi", "cast shadow", "ışık sarma", "light wrap", "manipülasyon", "gölge"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.CAST_SHADOW_WRAP_PRO_EDIT
        },
        StudioToolSpec(
            id = "crop_straighten_pro",
            title = "Oto Kırp & Düzleştir",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüşüm & Fotoğraf",
            icon = Icons.Default.CropRotate,
            keywords = listOf("oto kırp", "düzleştir", "tarama", "scan", "straighten"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.CROP_STRAIGHTEN_PRO_EDIT
        },
        StudioToolSpec(
            id = "photomerge_pro",
            title = "Panorama Birleştirme",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüşüm & Fotoğraf",
            icon = Icons.Default.Panorama,
            keywords = listOf("panorama", "photomerge", "birleştir", "geniş", "silindirik", "küresel"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.PHOTOMERGE_PRO_EDIT
        },
        StudioToolSpec(
            id = "hdr_pro",
            title = "HDR Pro Birleştirme",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüşüm & Fotoğraf",
            icon = Icons.Default.HdrOn,
            keywords = listOf("hdr", "pozlama", "tone mapping", "dinamik aralık", "birleştir"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.HDR_PRO_EDIT
        },
        StudioToolSpec(
            id = "timeline_anim_pro",
            title = "Kare Animasyon & GIF",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüşüm & Fotoğraf",
            icon = Icons.Default.Movie,
            keywords = listOf("animasyon", "kare", "zaman", "çizelge", "timeline", "gif", "fps", "oynat"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.tlPlaying = false
            s.activePanel = BottomPanel.TIMELINE_ANIM_PRO_EDIT
        },
        StudioToolSpec(
            id = "render_studio_pro",
            title = "Işık & Render Pro",
            workspace = StudioWorkspace.STUDIO,
            group = "Gelişmiş, Otomasyon & Sistem",
            icon = Icons.Default.WbIncandescent,
            keywords = listOf("render", "3d ışık", "lighting", "relight", "alev", "ağaç", "çerçeve", "lifler", "bulut"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.RENDER_STUDIO_PRO_EDIT
        },
        StudioToolSpec(
            id = "ca_scale",
            title = "Akıllı Ölçek",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüştür & Bükme",
            icon = Icons.Default.AspectRatio,
            keywords = listOf("akıllı ölçek", "content aware scale", "seam"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.casScaleX = 100f; s.casScaleY = 100f; s.casAmount = 100f; s.casProtectSkinTones = true; s.casBrushActive = false; s.casProtectStrokes = emptyList(); s.casActiveScreenStroke = emptyList()
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.CONTENT_AWARE_SCALE_EDIT
        },
        StudioToolSpec(
            id = "mesh_warp_pro",
            title = "Kafes Bükme (Mesh)",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüştür & Bükme",
            icon = Icons.Default.GridOn,
            keywords = listOf("kafes", "mesh", "warp", "bükme", "ızgara", "nokta", "kukla"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            val w = (state.docInfo?.width ?: 2048u).toFloat()
            val h = (state.docInfo?.height ?: 2048u).toFloat()
            vm.loadActiveLayerBoundsAsync { bounds -> s.resetMeshWarpGrid(w, h, 4, 4, bounds) }
            s.activePanel = BottomPanel.MESH_WARP_PRO_EDIT
        },
        StudioToolSpec(
            id = "free_distort_pro",
            title = "4 Köşe Çarpıtma",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüştür & Bükme",
            icon = Icons.Default.Transform,
            keywords = listOf("çarpıtma", "distort", "4 köşe", "perspektif", "serbest", "ekran", "tabela"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            val w = (state.docInfo?.width ?: 2048u).toFloat()
            val h = (state.docInfo?.height ?: 2048u).toFloat()
            vm.loadActiveLayerBoundsAsync { bounds -> s.resetFreeDistortQuad(w, h, bounds) }
            s.activePanel = BottomPanel.FREE_DISTORT_PRO_EDIT
        },
        StudioToolSpec(
            id = "layer_matting",
            title = "Kenar Temizle (Matting)",
            workspace = StudioWorkspace.SELECT,
            group = "Seçim İşlemleri & Maske",
            icon = Icons.Default.AutoFixHigh,
            keywords = listOf("defringe", "matting", "saçak", "hale", "siyah mat", "beyaz mat"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.LAYER_MATTING_EDIT
        },
        StudioToolSpec(
            id = "freq_sep_pro",
            title = "Frekans Ayrıştırma",
            workspace = StudioWorkspace.STUDIO,
            group = "Portre & Filtreler",
            icon = Icons.Default.Grain,
            keywords = listOf("frekans", "ayrıştırma", "frequency", "separation", "portre", "cilt", "doku", "rötuş"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.fsRadiusPx = 4f
            s.fsPreviewMode = "combined"
            s.activePanel = BottomPanel.FREQ_SEP_PRO_EDIT
        },
        StudioToolSpec(
            id = "shape_boolean_pro",
            title = "Şekil Birleştir (Boolean)",
            workspace = StudioWorkspace.STUDIO,
            group = "Gelişmiş, Otomasyon & Sistem",
            icon = Icons.Default.JoinInner,
            keywords = listOf("şekil", "boolean", "birleştir", "çıkar", "kesiştir", "hariç tut", "logo"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.SHAPE_BOOLEAN_EDIT
        },
        StudioToolSpec(
            id = "opentype_pro",
            title = "OpenType & Yol Metni",
            workspace = StudioWorkspace.STUDIO,
            group = "Temel Tasarım & Kırp",
            icon = Icons.Default.TextFields,
            keywords = listOf("opentype", "ligatür", "swash", "tipografi", "metin", "yol", "vektör", "logo"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.OPENTYPE_PRO_EDIT
        },
        StudioToolSpec(
            id = "logo_geometry_pro",
            title = "Ofset Yol & Dairesel",
            workspace = StudioWorkspace.STUDIO,
            group = "Gelişmiş, Otomasyon & Sistem",
            icon = Icons.Default.AllInclusive,
            keywords = listOf("ofset", "offset", "kontur", "dairesel", "radial", "array", "çoğaltma", "amblem", "logo"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.LOGO_GEOMETRY_PRO_EDIT
        },
        StudioToolSpec(
            id = "artboard_slice_pro",
            title = "Artboard & Dilimler",
            workspace = StudioWorkspace.STUDIO,
            group = "Gelişmiş, Otomasyon & Sistem",
            icon = Icons.Default.Dashboard,
            keywords = listOf("artboard", "sayfa", "dilim", "slice", "pdf", "çoklu", "tasarım"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.ARTBOARD_SLICE_PRO_EDIT
        },
        StudioToolSpec(
            id = "vanishing_point_pro",
            title = "3D Perspektif (VP)",
            workspace = StudioWorkspace.STUDIO,
            group = "Dönüştür & Bükme",
            icon = Icons.Default.ViewInAr,
            keywords = listOf("vanishing point", "3d", "perspektif", "düzlem", "mockup", "duvar", "klon"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            val d = state.docInfo
            s.resetPerspCorners((d?.width ?: 2048u).toFloat(), (d?.height ?: 2048u).toFloat())
            s.activePanel = BottomPanel.VANISHING_POINT_EDIT
        },
        StudioToolSpec(
            id = "actions_grid_pro",
            title = "Izgara & Kılavuz",
            workspace = StudioWorkspace.STUDIO,
            group = "Gelişmiş, Otomasyon & Sistem",
            icon = Icons.Default.GridOn,
            keywords = listOf("ızgara", "grid", "kılavuz", "guide", "cetvel"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.ACTIONS_GRID_PRO_EDIT
        },
        StudioToolSpec(
            id = "actions_recorder_pro",
            title = "Aksiyon & Makro (.atn)",
            workspace = StudioWorkspace.STUDIO,
            group = "Gelişmiş, Otomasyon & Sistem",
            icon = Icons.Default.PlayCircleOutline,
            keywords = listOf("aksiyon", "makro", "tarif", "kayıt", "atn", "otomasyon", "action", "macro", "record"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.activePanel = BottomPanel.ACTIONS_RECORDER_PRO_EDIT
        },
        StudioToolSpec(
            id = "notes_pro",
            title = "Belge Notları",
            workspace = StudioWorkspace.STUDIO,
            group = "Gelişmiş, Otomasyon & Sistem",
            icon = Icons.Default.StickyNote2,
            keywords = listOf("not", "notes", "açıklama", "yorum", "psd not", "yapışkan"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.presetLibraryTab = 0
            s.activePanel = BottomPanel.NOTES_VARS_CHANNELS_PRO_EDIT
        },
        StudioToolSpec(
            id = "variables_pro",
            title = "Değişkenler (Data Set)",
            workspace = StudioWorkspace.STUDIO,
            group = "Gelişmiş, Otomasyon & Sistem",
            icon = Icons.Default.DataObject,
            keywords = listOf("değişken", "variables", "dataset", "veri kümesi", "toplu", "şablon"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.presetLibraryTab = 1
            s.activePanel = BottomPanel.NOTES_VARS_CHANNELS_PRO_EDIT
        },
        StudioToolSpec(
            id = "duplicate_doc_pro",
            title = "Belgeyi Çoğalt (Yeni Sekme)",
            workspace = StudioWorkspace.STUDIO,
            group = "Gelişmiş, Otomasyon & Sistem",
            icon = Icons.Default.FileCopy,
            keywords = listOf("belgeyi çoğalt", "duplicate document", "kopya sekme", "yedek", "yeni sekme"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.duplicateDocumentPro()
            s.activeWorkspaceV2 = null
        },
        StudioToolSpec(
            id = "isolate_layer_pro",
            title = "Katmanı İzole Et / Göster",
            workspace = StudioWorkspace.STUDIO,
            group = "Gelişmiş, Otomasyon & Sistem",
            icon = Icons.Default.FilterCenterFocus,
            keywords = listOf("katmanı izole et", "isolate layer", "solo", "tek katman", "filtrele"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.toggleIsolateActiveLayerPro()
            s.activeWorkspaceV2 = null
            s.showLayers = true
        },
        StudioToolSpec(
            id = "purge_history_ram_pro",
            title = "RAM & Geçmiş Önbelleğini Boşalt",
            workspace = StudioWorkspace.STUDIO,
            group = "Gelişmiş, Otomasyon & Sistem",
            icon = Icons.Default.CleaningServices,
            keywords = listOf("ram temizle", "purge", "bellek boşalt", "geçmiş temizle", "hızlandır"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            s.activeWorkspaceV2 = null
            s.confirmDestructiveAction = "Geçmiş önbelleğini temizleyip RAM boşaltmak istiyor musunuz? Önceki Geri Al adımları silinir." to {
                vm.purgeHistoryRamPro()
            }
        },
        // =========================================================================
        // Phase 7 (v3.2.0): Smart Filters, Core Blur/Sharpen, Morph, Custom 5x5,
        // Displace, Adaptive Wide Angle, Mezzotint, HSB/HSL, Video & Quick Filters
        // =========================================================================
        StudioToolSpec(
            id = "convert_for_smart_filters",
            title = "Akıllı Filtrelere Dönüştür",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.AutoFixHigh,
            keywords = listOf("akıllı filtre", "smart filters", "smart object", "tahribatsız", "dönüştür"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.convertForSmartFilters()
        },
        StudioToolSpec(
            id = "smart_blur_pro",
            title = "Akıllı Bulanıklık",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.BlurOn,
            keywords = listOf("akıllı bulanıklık", "smart blur", "kenar koruma", "yumuşat"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetSmartBlur()
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.SMART_BLUR_EDIT
        },
        StudioToolSpec(
            id = "morph_minimum_pro",
            title = "Minimum (Aşındır)",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.Compress,
            keywords = listOf("minimum", "aşındır", "erode", "morfoloji", "daralt"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetMorphFilter("minimum")
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.MORPH_MIN_MAX_EDIT
        },
        StudioToolSpec(
            id = "morph_maximum_pro",
            title = "Maksimum (Genişlet)",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.Expand,
            keywords = listOf("maksimum", "maximum", "genişlet", "dilate", "morfoloji"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetMorphFilter("maximum")
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.MORPH_MIN_MAX_EDIT
        },
        StudioToolSpec(
            id = "custom_kernel_5x5",
            title = "Özel 5×5 Çekirdek",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.GridOn,
            keywords = listOf("özel", "custom", "konvolüsyon", "çekirdek", "kernel", "matris", "5x5"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetCustomKernel()
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.CUSTOM_KERNEL_EDIT
        },
        StudioToolSpec(
            id = "displace_filter_pro",
            title = "Yer Değiştir (Displace)",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.Waves,
            keywords = listOf("yer değiştir", "displace", "harita", "bozma", "distort"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetDisplace()
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.DISPLACE_EDIT
        },
        StudioToolSpec(
            id = "adaptive_wide_angle",
            title = "Geniş Açı Düzeltme",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.PanoramaWideAngle,
            keywords = listOf("geniş açı", "adaptive wide angle", "balık gözü", "fisheye", "lens", "perspektif"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetAdaptiveWideAngle()
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.ADAPTIVE_WIDE_ANGLE_EDIT
        },
        StudioToolSpec(
            id = "mezzotint_pro",
            title = "Mezzotint",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.Grain,
            keywords = listOf("mezzotint", "nokta", "gravür", "piksel", "doku"),
            pipeline = EnginePipeline.COALESCED_PROXY
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetMezzotintVideo(tab = 0)
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.MEZZOTINT_VIDEO_EDIT
        },
        StudioToolSpec(
            id = "hsb_hsl_filter",
            title = "HSB / HSL Dönüşüm",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.Palette,
            keywords = listOf("hsb", "hsl", "rgb", "renk uzayı", "dönüşüm"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetMezzotintVideo(tab = 1)
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.MEZZOTINT_VIDEO_EDIT
        },
        StudioToolSpec(
            id = "video_deinterlace",
            title = "Taramayı Kaldır (De-Interlace)",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.ViewStream,
            keywords = listOf("deinterlace", "tarama", "video", "satır", "alan"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.setTool(ActiveTool.NONE)
            s.resetMezzotintVideo(tab = 2)
            vm.beginProxyPreview()
            s.activePanel = BottomPanel.MEZZOTINT_VIDEO_EDIT
        },
        StudioToolSpec(
            id = "quick_filter_average",
            title = "Ortalama Bulanıklık",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.BlurLinear,
            keywords = listOf("ortalama", "average", "bulanık", "tek renk"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.applyQuickFilterV2("filter.blur.average", "Ortalama Bulanıklık")
        },
        StudioToolSpec(
            id = "quick_filter_blur",
            title = "Hızlı Bulanıklaştır",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.BlurCircular,
            keywords = listOf("bulanıklaştır", "blur", "hafif yumuşat"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.applyQuickFilterV2("filter.blur.blur", "Bulanıklaştır")
        },
        StudioToolSpec(
            id = "quick_filter_blur_more",
            title = "Daha Fazla Bulanıklaştır",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.BlurOn,
            keywords = listOf("daha fazla bulanıklaştır", "blur more", "güçlü yumuşat"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.applyQuickFilterV2("filter.blur.blurMore", "Daha Fazla Bulanıklaştır")
        },
        StudioToolSpec(
            id = "quick_filter_sharpen",
            title = "Hızlı Keskinleştir",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.Details,
            keywords = listOf("keskinleştir", "sharpen", "netleştir"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.applyQuickFilterV2("filter.sharpen.sharpen", "Keskinleştir")
        },
        StudioToolSpec(
            id = "quick_filter_sharpen_more",
            title = "Daha Fazla Keskinleştir",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.Details,
            keywords = listOf("daha fazla keskinleştir", "sharpen more", "güçlü netleştir"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.applyQuickFilterV2("filter.sharpen.sharpenMore", "Daha Fazla Keskinleştir")
        },
        StudioToolSpec(
            id = "quick_filter_sharpen_edges",
            title = "Kenarları Keskinleştir",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.FilterCenterFocus,
            keywords = listOf("kenarları keskinleştir", "sharpen edges", "kontur netleştir"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.applyQuickFilterV2("filter.sharpen.sharpenEdges", "Kenarları Keskinleştir")
        },
        StudioToolSpec(
            id = "quick_filter_facet",
            title = "Faset (Facet)",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.Hexagon,
            keywords = listOf("faset", "facet", "kristal", "boya", "piksel"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.applyQuickFilterV2("filter.pixelate.facet", "Faset")
        },
        StudioToolSpec(
            id = "quick_filter_fragment",
            title = "Parçala (Fragment)",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.BrokenImage,
            keywords = listOf("parçala", "fragment", "çift görüntü", "piksel"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.applyQuickFilterV2("filter.pixelate.fragment", "Parçala")
        },
        StudioToolSpec(
            id = "quick_filter_despeckle",
            title = "Leke Gider (Despeckle)",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.CleaningServices,
            keywords = listOf("leke gider", "despeckle", "gürültü", "noise"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.applyQuickFilterV2("filter.noise.despeckle", "Leke Gider")
        },
        StudioToolSpec(
            id = "quick_filter_ntsc",
            title = "NTSC Renkleri",
            workspace = StudioWorkspace.STUDIO,
            group = "Filtre & Bulanıklık",
            icon = Icons.Default.Tv,
            keywords = listOf("ntsc", "video", "yayın", "renk gamı"),
            pipeline = EnginePipeline.INSTANT_OP
        ) {
            vm.applyQuickFilterV2("filter.video.ntscColors", "NTSC Renkleri")
        }
    )

    private fun groupOrderFor(workspace: StudioWorkspace): List<String> = when (workspace) {
        StudioWorkspace.LIGHT -> listOf(
            "Temel",
            "Tonlama & Bölgesel",
            "Gelişmiş & Matbaa"
        )
        StudioWorkspace.DRAW -> listOf(
            "Temel Çizim",
            "Rötuş & Portre",
            "Özel Fırça & Renk",
            "Özel Fırça & Vektör",
            "Gelişmiş & Niş"
        )
        StudioWorkspace.SELECT -> listOf(
            "Tek Dokunuş & Akıllı",
            "Manuel Seçim",
            "Seçim İşlemleri & Maske",
            "Gelişmiş & Niş"
        )
        StudioWorkspace.STUDIO -> listOf(
            "Temel Tasarım & Kırp",
            "Dönüştür & Bükme",
            "Filtre & Bulanıklık",
            "Portre & Filtreler",
            "Vektör & Şekiller",
            "Dönüşüm & Fotoğraf",
            "Gelişmiş, Otomasyon & Sistem"
        )
    }

    fun toolsFor(workspace: StudioWorkspace): List<StudioToolSpec> {
        val order = groupOrderFor(workspace)
        return allTools
            .filter { it.workspace == workspace }
            .sortedBy { order.indexOf(it.group).let { idx -> if (idx >= 0) idx else Int.MAX_VALUE } }
    }

    fun groupsFor(workspace: StudioWorkspace): List<String> {
        val order = groupOrderFor(workspace)
        val distinctGroups = allTools
            .filter { it.workspace == workspace }
            .map { it.group }
            .distinct()
            .sortedBy { order.indexOf(it).let { idx -> if (idx >= 0) idx else Int.MAX_VALUE } }
        return listOf("Tümü", "Sabitlenenler") + distinctGroups
    }

    fun search(query: String): List<StudioToolSpec> {
        val q = query.trim().lowercase()
        if (q.isEmpty()) return allTools
        return allTools.filter { tool ->
            tool.title.lowercase().contains(q) ||
                tool.group.lowercase().contains(q) ||
                tool.workspace.fullTitle.lowercase().contains(q) ||
                tool.keywords.any { it.lowercase().contains(q) }
        }
    }
}
