package com.kastamonushop.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorUiState
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.applySymmetryPro

@Composable
internal fun StudioSymmetryHudCapsule(
    s: StudioSessionState,
    state: EditorUiState,
    vm: EditorViewModel
) {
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
        border = BorderStroke(1.dp, Color(0xAA60A5FA))
    ) {
        Row(modifier = Modifier.heightIn(min = 44.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(
                modifier = Modifier
                    .heightIn(min = 44.dp)
                    .clickable {
                        val cycle = listOf("vertical", "horizontal", "dual", "radial")
                        val nextMode = cycle[(cycle.indexOf(s.symMode) + 1) % cycle.size]
                        val docW = (state.docInfo?.width ?: 2048u).toFloat()
                        val docH = (state.docInfo?.height ?: 2048u).toFloat()
                        s.symMode = nextMode; s.symPathLabel = null; s.symShowGuide = true
                        vm.applySymmetryPro(nextMode, s.symCenterXNorm * docW, s.symCenterYNorm * docH, s.symRotationDeg, s.symSegments)
                        val hud = when (nextMode) {
                            "vertical" -> "Simetri: Dikey"
                            "horizontal" -> "Simetri: Yatay"
                            "dual" -> "Simetri: 4'lü (Çift Eksen)"
                            else -> "Simetri: Radyal (${s.symSegments})"
                        }
                        vm.showActionHud(hud)
                    }
                    .padding(start = 14.dp, end = 10.dp),
                contentAlignment = Alignment.Center
            ) {
                Text("Simetri: $symLabel", color = Color.White, fontSize = 11.5.sp, fontWeight = FontWeight.Medium)
            }
            Box(modifier = Modifier.width(1.dp).height(20.dp).background(Color(0x5593C5FD)))
            Box(
                modifier = Modifier.size(44.dp).clickable { s.activePanel = BottomPanel.SYMMETRY_PRO_EDIT },
                contentAlignment = Alignment.Center
            ) {
                Icon(StudioIcons.TuneSliders, "Simetri Ayarları", tint = Color(0xFFDBEAFE), modifier = Modifier.size(16.dp))
            }
            Box(modifier = Modifier.width(1.dp).height(20.dp).background(Color(0x5593C5FD)))
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clickable {
                        s.symMode = "off"; s.symPathLabel = null
                        vm.applySymmetryPro("off", 0f, 0f, 0f, s.symSegments)
                        vm.showActionHud("Simetri kapatıldı")
                    },
                contentAlignment = Alignment.Center
            ) {
                Icon(StudioIcons.CloseThin, "Simetriyi Kapat", tint = Color(0xFFBFDBFE), modifier = Modifier.size(15.dp))
            }
        }
    }
}
