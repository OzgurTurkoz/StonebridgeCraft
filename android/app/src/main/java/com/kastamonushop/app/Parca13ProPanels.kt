package com.kastamonushop.app

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.ui.canvas.VulkanCanvasView
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applyOffsetPathPro
import com.kastamonushop.app.viewmodel.applyRadialArrayPro
import com.kastamonushop.app.viewmodel.artboardAddBesidePro
import com.kastamonushop.app.viewmodel.artboardFromLayersPro
import com.kastamonushop.app.viewmodel.artboardNewPro
import com.kastamonushop.app.viewmodel.sliceActionPro
import com.kastamonushop.app.viewmodel.typeOpenTypeTogglePro
import com.kastamonushop.app.viewmodel.typeOrientationPro
import com.kastamonushop.app.viewmodel.typePathOrConvertPro
import com.kastamonushop.app.viewmodel.updateProxyRadialArrayPro
import com.kastamonushop.app.viewmodel.vectorAddAnchorPro
import com.kastamonushop.app.viewmodel.vectorConvertPointPro
import com.kastamonushop.app.viewmodel.vectorDeleteAnchorPro
import com.kastamonushop.app.viewmodel.vectorPathSelectionPro
import com.kastamonushop.app.viewmodel.loadActiveVectorPathAsync
import com.kastamonushop.app.viewmodel.refreshSliceCountAsync
import kotlin.math.hypot
import kotlin.math.roundToInt

/**
 * Parça 13 (v2.9.16 — 3. Parça: Profesyonel Logo, OpenType Tipografi & Artboard Stüdyosu):
 *  1. Artboard & Dilimleme + Çoklu Sayfa PDF Dışa Aktarma
 *  2. OpenType Logo Tipografisi & Yol Metni / Vektöre Çevirme
 *  3. Vektör Düğüm/Köşe Düzenleyici + Yol→Seçim + .svg Dışa Aktarma
 *  4. Logo Geometrisi: Dairesel Çoğaltma (2–24 parça) & Ofset Yol
 *  5. Tuvalde Sürüklenebilir Canlı Degrade Tutamaçları (GradientHandleOverlay)
 */
@Composable
internal fun Parca13ExtendedPanelHost(
    panel: BottomPanel,
    vm: EditorViewModel,
    state: EditorUiState,
    s: StudioSessionState,
    onExportArtboardsPdf: () -> Unit,
    onExportSvg: () -> Unit
) {
    val closeToDock = {
        s.requestCloseActivePanelAction?.invoke() ?: run {
            vm.endProxyPreview()
            s.activePanel = BottomPanel.DOCK
            s.activeWorkspaceV2 = s.lastWorkspaceV2
        }
    }
    val commitToDock = {
        s.activePanel = BottomPanel.DOCK
        s.activeWorkspaceV2 = null
    }
    when (panel) {
        BottomPanel.ARTBOARD_SLICE_PRO_EDIT -> ArtboardSliceProPanel(vm, s, closeToDock, onExportArtboardsPdf)
        BottomPanel.OPENTYPE_PRO_EDIT -> OpenTypeProPanel(vm, s, closeToDock)
        BottomPanel.VECTOR_NODE_PRO_EDIT -> VectorNodeProPanel(vm, s, closeToDock, onExportSvg)
        BottomPanel.LOGO_GEOMETRY_PRO_EDIT -> LogoGeometryProPanel(vm, s, closeToDock, commitToDock)
        else -> Unit
    }
}

// =============================================================================
// 1. ARTBOARD & DİLİMLEME PRO (artboard_cmds & slice_cmds)
// =============================================================================
@Composable
private fun ArtboardSliceProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit,
    onExportPdf: () -> Unit
) {
    LaunchedEffect(Unit) {
        vm.refreshSliceCountAsync { s.abSliceCount = it }
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        BottomEditorHeader(
            title = if (s.abTab == 0) "Artboard (Tasarım Yüzeyi)" else "Dilimleme (Slices · ${s.abSliceCount})",
            subtitle = if (s.abTab == 0) "Çoklu sayfa / ekran oluştur ve çoklu sayfa PDF çıkar" else "Katman, kılavuz veya ızgara bazlı dilimleme",
            applyLabel = "PDF Kaydet",
            onClose = onClose,
            onApply = onExportPdf
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(selected = s.abTab == 0, onClick = { s.abTab = 0 }, label = { Text("Artboard", fontSize = 10.5.sp) })
            ProPill(selected = s.abTab == 1, onClick = { s.abTab = 1 }, label = { Text("Dilimler (${s.abSliceCount})", fontSize = 10.5.sp) })
        }

        if (s.abTab == 0) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                ProPill(
                    selected = false,
                    onClick = { vm.artboardNewPro("Tasarım Yüzeyi", s.abWidth.roundToInt(), s.abHeight.roundToInt(), s.abBgMode) },
                    label = { Text("+ Yeni Artboard", fontSize = 10.5.sp) }
                )
                ProPill(
                    selected = false,
                    onClick = { vm.artboardAddBesidePro("right", duplicate = false) },
                    label = { Text("+ Sağa Ekle", fontSize = 10.5.sp) }
                )
                ProPill(
                    selected = false,
                    onClick = { vm.artboardAddBesidePro("right", duplicate = true) },
                    label = { Text("+ Çoğalt", fontSize = 10.5.sp) }
                )
                ProPill(
                    selected = false,
                    onClick = { vm.artboardFromLayersPro("Seçim Artboard") },
                    label = { Text("Katmanlardan", fontSize = 10.5.sp) }
                )
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                listOf("white" to "Beyaz", "transparent" to "Şeffaf", "black" to "Siyah").forEach { (id, lbl) ->
                    ProPill(selected = s.abBgMode == id, onClick = { s.abBgMode = id }, label = { Text(lbl, fontSize = 10.5.sp) })
                }
                ProPill(
                    selected = s.abPdfIncludeName,
                    onClick = { s.abPdfIncludeName = !s.abPdfIncludeName },
                    label = { Text("PDF Başlık", fontSize = 10.5.sp) }
                )
            }
            CompactSliderRow(
                label = "Genişlik (px)",
                value = s.abWidth,
                range = 256f..2400f,
                defaultValue = 1080f,
                valueText = "${s.abWidth.roundToInt()} px",
                onChange = { s.abWidth = it }
            )
            CompactSliderRow(
                label = "Yükseklik (px)",
                value = s.abHeight,
                range = 256f..2400f,
                defaultValue = 1080f,
                valueText = "${s.abHeight.roundToInt()} px",
                onChange = { s.abHeight = it }
            )
        } else {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                ProPill(
                    selected = false,
                    onClick = { vm.sliceActionPro("fromLayer") { s.abSliceCount = it } },
                    label = { Text("Katmandan Dilim", fontSize = 10.5.sp) }
                )
                ProPill(
                    selected = false,
                    onClick = { vm.sliceActionPro("fromGuides") { s.abSliceCount = it } },
                    label = { Text("Kılavuzlardan", fontSize = 10.5.sp) }
                )
                ProPill(
                    selected = false,
                    onClick = { vm.sliceActionPro("divide", s.abSliceRows.roundToInt(), s.abSliceCols.roundToInt()) { s.abSliceCount = it } },
                    label = { Text("Izgara Böl", fontSize = 10.5.sp) }
                )
                ProPill(
                    selected = false,
                    onClick = { vm.sliceActionPro("clear") { s.abSliceCount = it } },
                    label = { Text("Temizle", fontSize = 10.5.sp) }
                )
            }
            CompactSliderRow(
                label = "Satır",
                value = s.abSliceRows,
                range = 1f..8f,
                defaultValue = 2f,
                valueText = "${s.abSliceRows.roundToInt()}",
                onChange = { s.abSliceRows = it }
            )
            CompactSliderRow(
                label = "Sütun",
                value = s.abSliceCols,
                range = 1f..8f,
                defaultValue = 2f,
                valueText = "${s.abSliceCols.roundToInt()}",
                onChange = { s.abSliceCols = it }
            )
        }
    }
}

// =============================================================================
// 2. OPENTYPE LOGO TİPOGRAFİSİ & YOL METNİ (type_extra_cmds)
// =============================================================================
@Composable
private fun OpenTypeProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 260.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        BottomEditorHeader(
            title = "OpenType & Yol Metni",
            subtitle = "Aktif metin katmanında ligatür, swash, yol metni ve vektör dönüşümü",
            applyLabel = "Kapat",
            onClose = onClose,
            onApply = onClose
        )

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(selected = s.otStdLig, onClick = { s.otStdLig = !s.otStdLig; vm.typeOpenTypeTogglePro("standardLigatures", s.otStdLig) }, label = { Text("Ligatür", fontSize = 10.5.sp) })
            ProPill(selected = s.otDiscLig, onClick = { s.otDiscLig = !s.otDiscLig; vm.typeOpenTypeTogglePro("discretionaryLigatures", s.otDiscLig) }, label = { Text("Özel Ligatür", fontSize = 10.5.sp) })
            ProPill(selected = s.otSwash, onClick = { s.otSwash = !s.otSwash; vm.typeOpenTypeTogglePro("swash", s.otSwash) }, label = { Text("Swash", fontSize = 10.5.sp) })
            ProPill(selected = s.otStylAlt, onClick = { s.otStylAlt = !s.otStylAlt; vm.typeOpenTypeTogglePro("stylisticAlternates", s.otStylAlt) }, label = { Text("Stilistik Alt.", fontSize = 10.5.sp) })
            ProPill(selected = s.otCtxAlt, onClick = { s.otCtxAlt = !s.otCtxAlt; vm.typeOpenTypeTogglePro("contextualAlternates", s.otCtxAlt) }, label = { Text("Bağlamsal", fontSize = 10.5.sp) })
            ProPill(selected = s.otTitling, onClick = { s.otTitling = !s.otTitling; vm.typeOpenTypeTogglePro("titlingAlternates", s.otTitling) }, label = { Text("Başlık", fontSize = 10.5.sp) })
            ProPill(selected = s.otFractions, onClick = { s.otFractions = !s.otFractions; vm.typeOpenTypeTogglePro("fractions", s.otFractions) }, label = { Text("Kesirler", fontSize = 10.5.sp) })
            ProPill(selected = s.otOldstyle, onClick = { s.otOldstyle = !s.otOldstyle; vm.typeOpenTypeTogglePro("oldstyle", s.otOldstyle) }, label = { Text("Eski Stil", fontSize = 10.5.sp) })
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(selected = !s.otVertical, onClick = { s.otVertical = false; vm.typeOrientationPro(false) }, label = { Text("Yatay Metin", fontSize = 10.5.sp) })
            ProPill(selected = s.otVertical, onClick = { s.otVertical = true; vm.typeOrientationPro(true) }, label = { Text("Dikey Metin", fontSize = 10.5.sp) })
            ProPill(selected = false, onClick = { vm.typePathOrConvertPro("attachToPath", "Yola metin bağlama") }, label = { Text("Yola Bağla", fontSize = 10.5.sp) })
            ProPill(selected = false, onClick = { vm.typePathOrConvertPro("detachFromPath", "Yoldan ayırma") }, label = { Text("Yoldan Ayır", fontSize = 10.5.sp) })
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(selected = true, onClick = { vm.typePathOrConvertPro("convertToShape", "Vektör şekle çevirme") }, label = { Text("Metni Vektör Şekle Çevir", fontSize = 10.5.sp) })
            ProPill(selected = false, onClick = { vm.typePathOrConvertPro("createWorkPath", "Çalışma yolu oluşturma") }, label = { Text("Çalışma Yolu Oluştur", fontSize = 10.5.sp) })
        }
    }
}

// =============================================================================
// 3. VEKTÖR DÜĞÜM DÜZENLEYİCİ, YOL SEÇİMİ & .SVG DIŞA AKTARMA
// =============================================================================
@Composable
private fun VectorNodeProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit,
    onExportSvg: () -> Unit
) {
    val refreshPath = {
        vm.loadActiveVectorPathAsync { src, knots ->
            s.vnSource = src
            s.vnKnots = knots
        }
    }
    LaunchedEffect(Unit) { refreshPath() }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 250.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        BottomEditorHeader(
            title = "Vektör Düğüm & SVG",
            subtitle = if (s.vnKnots.isEmpty()) "Önce bir vektör şekil veya çalışma yolu seçin" else "${s.vnKnots.size} düğüm · Tuvalde sürükle veya düzenle",
            applyLabel = "SVG Kaydet",
            onClose = onClose,
            onApply = onExportSvg
        )

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(
                selected = false,
                onClick = { vm.vectorConvertPointPro(s.vnSelectedSubpath, s.vnSelectedKnot) { refreshPath() } },
                label = { Text("Köşe ↔ Eğri", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = false,
                onClick = { vm.vectorAddAnchorPro(s.vnSelectedSubpath, s.vnSelectedKnot) { refreshPath() } },
                label = { Text("+ Düğüm Ekle", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = false,
                onClick = { vm.vectorDeleteAnchorPro(s.vnSelectedSubpath, s.vnSelectedKnot) { refreshPath() } },
                label = { Text("Düğüm Sil", fontSize = 10.5.sp) }
            )
            ProPill(
                selected = false,
                onClick = { refreshPath() },
                label = { Text("Yenile", fontSize = 10.5.sp) }
            )
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(selected = false, onClick = { vm.vectorPathSelectionPro("replace") }, label = { Text("Yolu Seçim Yap", fontSize = 10.5.sp) })
            ProPill(selected = false, onClick = { vm.vectorPathSelectionPro("add") }, label = { Text("Seçime Ekle", fontSize = 10.5.sp) })
            ProPill(selected = false, onClick = { vm.vectorPathSelectionPro("subtract") }, label = { Text("Seçimden Çıkar", fontSize = 10.5.sp) })
            ProPill(selected = false, onClick = { vm.vectorPathSelectionPro("intersect") }, label = { Text("Kesiştir", fontSize = 10.5.sp) })
        }
    }
}

// =============================================================================
// 4. LOGO GEOMETRİSİ: DAİRESEL ÇOĞALTMA (2-24) & OFSET YOL
// =============================================================================
@Composable
private fun LogoGeometryProPanel(
    vm: EditorViewModel,
    s: StudioSessionState,
    onClose: () -> Unit,
    onCommitted: () -> Unit
) {
    DisposableEffect(Unit) {
        onDispose { vm.endProxyPreview() }
    }

    val pushLgPreview: () -> Unit = {
        if (s.lgTab == 0) {
            vm.updateProxyRadialArrayPro(
                count = s.lgRadialCount.roundToInt(),
                radiusPx = s.lgRadialRadius,
                startAngleDeg = s.lgRadialStartAngle,
                rotateCopies = s.lgRadialRotateCopies
            )
        } else {
            vm.endProxyPreview()
        }
    }
    LaunchedEffect(s.lgTab) {
        pushLgPreview()
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 250.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        BottomEditorHeader(
            title = if (s.lgTab == 0) "Dairesel Çoğaltma (Radial Array)" else "Ofset Yol (Offset Path)",
            subtitle = if (s.lgTab == 0) "Aktif katmanı 2–24 parça amblem halinde çoğaltır" else "Vektör şekil veya yola paralel iç/dış kontur üretir",
            applyLabel = "Uygula",
            onClose = onClose,
            onApply = {
                if (s.lgTab == 0) {
                    vm.applyRadialArrayPro(
                        count = s.lgRadialCount.roundToInt(),
                        radiusPx = s.lgRadialRadius,
                        startAngleDeg = s.lgRadialStartAngle,
                        rotateCopies = s.lgRadialRotateCopies,
                        onSuccess = onCommitted
                    )
                } else {
                    vm.applyOffsetPathPro(s.lgOffsetPx, onSuccess = onCommitted)
                }
            }
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            ProPill(selected = s.lgTab == 0, onClick = { s.lgTab = 0 }, label = { Text("Dairesel Çoğaltma", fontSize = 10.5.sp) })
            ProPill(selected = s.lgTab == 1, onClick = { s.lgTab = 1 }, label = { Text("Ofset Yol", fontSize = 10.5.sp) })
            if (s.lgTab == 0) {
                ProPill(
                    selected = s.lgRadialRotateCopies,
                    onClick = { s.lgRadialRotateCopies = !s.lgRadialRotateCopies; pushLgPreview() },
                    label = { Text(if (s.lgRadialRotateCopies) "Döndür: Açık" else "Döndür: Kapalı", fontSize = 10.5.sp) }
                )
            }
        }

        if (s.lgTab == 0) {
            CompactSliderRow(
                label = "Parça Sayısı",
                value = s.lgRadialCount,
                range = 2f..24f,
                defaultValue = 8f,
                valueText = "${s.lgRadialCount.roundToInt()} adet",
                onChange = { s.lgRadialCount = it; pushLgPreview() }
            )
            CompactSliderRow(
                label = "Yarıçap (px)",
                value = s.lgRadialRadius,
                range = 0f..500f,
                defaultValue = 140f,
                valueText = "${s.lgRadialRadius.roundToInt()} px",
                onChange = { s.lgRadialRadius = it; pushLgPreview() }
            )
            CompactSliderRow(
                label = "Başlangıç Açısı",
                value = s.lgRadialStartAngle,
                range = 0f..360f,
                defaultValue = 0f,
                valueText = "${s.lgRadialStartAngle.roundToInt()}°",
                onChange = { s.lgRadialStartAngle = it; pushLgPreview() }
            )
        } else {
            CompactSliderRow(
                label = "Ofset Mesafesi (px)",
                value = s.lgOffsetPx,
                range = -100f..100f,
                defaultValue = 0f,
                valueText = "${s.lgOffsetPx.roundToInt()} px",
                onChange = { s.lgOffsetPx = it }
            )
        }
    }
}

// =============================================================================
// 5. ON-CANVAS OVERLAYS: VectorNodeOverlay & GradientHandleOverlay
// =============================================================================
@Composable
internal fun VectorNodeOverlay(
    canvasView: VulkanCanvasView?,
    cameraTick: Int,
    knots: List<VectorKnotUi>,
    selectedSubpath: Int,
    selectedKnot: Int,
    onSelectKnot: (Int, Int) -> Unit,
    onMoveKnotCommit: (Int, Int, Float, Float) -> Unit,
    onMoveHandleCommit: (Int, Int, String, Float, Float) -> Unit = { _, _, _, _, _ -> }
) {
    val curKnots by rememberUpdatedState(knots)
    val curSelSp by rememberUpdatedState(selectedSubpath)
    val curSelKn by rememberUpdatedState(selectedKnot)
    var draggingIdx by remember { mutableIntStateOf(-1) }
    var dragMode by remember { mutableIntStateOf(0) }
    var dragOffsetDoc by remember { mutableStateOf(0f to 0f) }

    Canvas(
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(canvasView) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    val cv = canvasView ?: return@awaitEachGesture
                    var hitIdx = -1
                    var hitMode = 0
                    var bestD = 56f

                    val selIdx = curKnots.indexOfFirst { it.subpath == curSelSp && it.knot == curSelKn }
                    if (selIdx >= 0) {
                        val sk = curKnots[selIdx]
                        val ip = cv.docToScreen(sk.ix, sk.iy)
                        val op = cv.docToScreen(sk.ox, sk.oy)
                        val di = hypot(down.position.x - ip.first, down.position.y - ip.second)
                        val dOut = hypot(down.position.x - op.first, down.position.y - op.second)
                        if (di < 46f && hypot(sk.ix - sk.ax, sk.iy - sk.ay) > 1f) {
                            bestD = di; hitIdx = selIdx; hitMode = 1
                        }
                        if (dOut < bestD && dOut < 46f && hypot(sk.ox - sk.ax, sk.oy - sk.ay) > 1f) {
                            bestD = dOut; hitIdx = selIdx; hitMode = 2
                        }
                    }

                    if (hitMode == 0) {
                        curKnots.forEachIndexed { i, k ->
                            val sp = cv.docToScreen(k.ax, k.ay)
                            val d = hypot(down.position.x - sp.first, down.position.y - sp.second)
                            if (d < bestD) {
                                bestD = d; hitIdx = i; hitMode = 0
                            }
                        }
                    }

                    if (hitIdx >= 0) {
                        val k = curKnots[hitIdx]
                        onSelectKnot(k.subpath, k.knot)
                        draggingIdx = hitIdx
                        dragMode = hitMode
                        dragOffsetDoc = 0f to 0f
                    }
                    val startDoc = cv.screenToDoc(down.position.x, down.position.y)
                    var lastDx = 0f
                    var lastDy = 0f
                    while (true) {
                        val ev = awaitPointerEvent()
                        val pressed = ev.changes.filter { it.pressed }
                        if (pressed.isEmpty()) break
                        if (pressed.size >= 2) {
                            draggingIdx = -1
                            val zoom = ev.calculateZoom()
                            val pan = ev.calculatePan()
                            val centroid = ev.calculateCentroid(useCurrent = true)
                            cv.applyExternalPinchPan(zoom, pan.x, pan.y, centroid.x, centroid.y)
                            ev.changes.forEach { it.consume() }
                        } else if (draggingIdx >= 0) {
                            val ch = pressed.first()
                            val nowDoc = cv.screenToDoc(ch.position.x, ch.position.y)
                            lastDx = nowDoc.first - startDoc.first
                            lastDy = nowDoc.second - startDoc.second
                            dragOffsetDoc = lastDx to lastDy
                            ch.consume()
                        }
                    }
                    if (draggingIdx >= 0 && draggingIdx < curKnots.size && hypot(lastDx, lastDy) > 0.5f) {
                        val k = curKnots[draggingIdx]
                        when (dragMode) {
                            1 -> onMoveHandleCommit(k.subpath, k.knot, "in", k.ix + lastDx, k.iy + lastDy)
                            2 -> onMoveHandleCommit(k.subpath, k.knot, "out", k.ox + lastDx, k.oy + lastDy)
                            else -> onMoveKnotCommit(k.subpath, k.knot, lastDx, lastDy)
                        }
                    }
                    draggingIdx = -1
                    dragMode = 0
                    dragOffsetDoc = 0f to 0f
                }
            }
    ) {
        @Suppress("UNUSED_VARIABLE")
        val tick = cameraTick
        val cv = canvasView ?: return@Canvas
        knots.forEachIndexed { idx, k ->
            val adx = if (idx == draggingIdx && dragMode == 0) dragOffsetDoc.first else 0f
            val ady = if (idx == draggingIdx && dragMode == 0) dragOffsetDoc.second else 0f
            val idxDx = if (idx == draggingIdx && (dragMode == 0 || dragMode == 1)) dragOffsetDoc.first else 0f
            val idxDy = if (idx == draggingIdx && (dragMode == 0 || dragMode == 1)) dragOffsetDoc.second else 0f
            val odx = if (idx == draggingIdx && (dragMode == 0 || dragMode == 2)) dragOffsetDoc.first else 0f
            val ody = if (idx == draggingIdx && (dragMode == 0 || dragMode == 2)) dragOffsetDoc.second else 0f

            val sp = cv.docToScreen(k.ax + adx, k.ay + ady)
            val center = Offset(sp.first, sp.second)
            val isSel = k.subpath == selectedSubpath && k.knot == selectedKnot

            if (isSel) {
                val ip = cv.docToScreen(k.ix + idxDx, k.iy + idxDy)
                val op = cv.docToScreen(k.ox + odx, k.oy + ody)
                drawLine(Color(0xCC38BDF8), center, Offset(ip.first, ip.second), strokeWidth = 2f)
                drawLine(Color(0xCC38BDF8), center, Offset(op.first, op.second), strokeWidth = 2f)
                drawCircle(Color(0xFF38BDF8), radius = 9f, center = Offset(ip.first, ip.second))
                drawCircle(Color.White, radius = 9f, center = Offset(ip.first, ip.second), style = Stroke(width = 2f))
                drawCircle(Color(0xFF38BDF8), radius = 9f, center = Offset(op.first, op.second))
                drawCircle(Color.White, radius = 9f, center = Offset(op.first, op.second), style = Stroke(width = 2f))
            }
            drawCircle(
                color = if (isSel) Color(0xFFF59E0B) else Color(0xFF2563EB),
                radius = if (isSel) 12f else 9f,
                center = center
            )
            drawCircle(
                color = Color.White,
                radius = if (isSel) 12f else 9f,
                center = center,
                style = Stroke(width = 2.5f)
            )
        }
    }
}

@Composable
internal fun GradientHandleOverlay(
    canvasView: VulkanCanvasView?,
    cameraTick: Int,
    docW: Float,
    docH: Float,
    fromXNorm: Float,
    fromYNorm: Float,
    toXNorm: Float,
    toYNorm: Float,
    onHandlesChanged: (Float, Float, Float, Float) -> Unit
) {
    val curFx by rememberUpdatedState(fromXNorm)
    val curFy by rememberUpdatedState(fromYNorm)
    val curTx by rememberUpdatedState(toXNorm)
    val curTy by rememberUpdatedState(toYNorm)

    Canvas(
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(canvasView, docW, docH) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    val cv = canvasView ?: return@awaitEachGesture
                    val p0 = cv.docToScreen(curFx * docW, curFy * docH)
                    val p1 = cv.docToScreen(curTx * docW, curTy * docH)
                    val d0 = hypot(down.position.x - p0.first, down.position.y - p0.second)
                    val d1 = hypot(down.position.x - p1.first, down.position.y - p1.second)
                    val dragIdx = when {
                        d0 <= 64f && d0 <= d1 -> 0
                        d1 <= 64f -> 1
                        else -> -1
                    }
                    while (true) {
                        val ev = awaitPointerEvent()
                        val pressed = ev.changes.filter { it.pressed }
                        if (pressed.isEmpty()) break
                        if (pressed.size >= 2) {
                            val zoom = ev.calculateZoom()
                            val pan = ev.calculatePan()
                            val centroid = ev.calculateCentroid(useCurrent = true)
                            cv.applyExternalPinchPan(zoom, pan.x, pan.y, centroid.x, centroid.y)
                            ev.changes.forEach { it.consume() }
                        } else if (dragIdx >= 0) {
                            val ch = pressed.first()
                            val dp = cv.screenToDoc(ch.position.x, ch.position.y)
                            val nx = (dp.first / docW.coerceAtLeast(1f)).coerceIn(0f, 1f)
                            val ny = (dp.second / docH.coerceAtLeast(1f)).coerceIn(0f, 1f)
                            if (dragIdx == 0) onHandlesChanged(nx, ny, curTx, curTy)
                            else onHandlesChanged(curFx, curFy, nx, ny)
                            ch.consume()
                        }
                    }
                }
            }
    ) {
        @Suppress("UNUSED_VARIABLE")
        val tick = cameraTick
        val cv = canvasView ?: return@Canvas
        val p0 = cv.docToScreen(fromXNorm * docW, fromYNorm * docH)
        val p1 = cv.docToScreen(toXNorm * docW, toYNorm * docH)
        val s0 = Offset(p0.first, p0.second)
        val s1 = Offset(p1.first, p1.second)
        drawLine(
            color = Color(0xEEFFFFFF),
            start = s0,
            end = s1,
            strokeWidth = 3f,
            pathEffect = PathEffect.dashPathEffect(floatArrayOf(12f, 8f))
        )
        drawCircle(color = Color(0xFF3B82F6), radius = 15f, center = s0)
        drawCircle(color = Color.White, radius = 15f, center = s0, style = Stroke(width = 3f))
        drawCircle(color = Color(0xFFA855F7), radius = 15f, center = s1)
        drawCircle(color = Color.White, radius = 15f, center = s1, style = Stroke(width = 3f))
    }
}
