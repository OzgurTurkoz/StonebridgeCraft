package com.kastamonushop.app.paintstudio

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Icon
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.StudioDesignTokens
import com.kastamonushop.app.StudioV2Colors
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.exportArtworkQuick
import com.kastamonushop.app.viewmodel.exportTimelapseGifToDownloads
import com.kastamonushop.app.viewmodel.getTimelapseFrameCountAsync
import com.kastamonushop.app.viewmodel.renderCurrentDocumentPreviewAsync
import com.kastamonushop.app.viewmodel.setTimelapseEnabledPro

@Composable
internal fun PaintArtworkReadySheet(
    vm: EditorViewModel,
    beforeBitmap: ImageBitmap?,
    timelapseEnabled: Boolean,
    onToggleTimelapse: (Boolean) -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier
) {
    val context = LocalContext.current
    var afterBitmap by remember { mutableStateOf<ImageBitmap?>(null) }
    var splitRatio by remember { mutableFloatStateOf(0.5f) }
    var timelapseFrames by remember { mutableIntStateOf(0) }

    LaunchedEffect(Unit) {
        vm.renderCurrentDocumentPreviewAsync { afterBitmap = it }
        vm.getTimelapseFrameCountAsync { timelapseFrames = it }
    }

    Surface(
        modifier = modifier.widthIn(max = 360.dp).fillMaxWidth(),
        shape = RoundedCornerShape(16.dp),
        color = StudioV2Colors.GlassBar,
        border = BorderStroke(1.dp, StudioDesignTokens.HairlineBorder),
        tonalElevation = 10.dp
    ) {
        Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                Text("Eserin Hazır · Önce / Sonra", color = StudioDesignTokens.TextPrimary, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                Icon(Icons.Default.Close, "Kapat", tint = StudioDesignTokens.TextSecondary, modifier = Modifier.size(18.dp).clickable(onClick = onDismiss))
            }
            BeforeAfterPreviewBox(beforeBitmap = beforeBitmap, afterBitmap = afterBitmap, splitRatio = splitRatio)
            Slider(
                value = splitRatio,
                onValueChange = { splitRatio = it },
                valueRange = 0.05f..0.95f,
                colors = SliderDefaults.colors(thumbColor = StudioDesignTokens.Accent, activeTrackColor = StudioDesignTokens.Accent)
            )
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                Text("Time-Lapse Kayıt ($timelapseFrames kare)", color = StudioDesignTokens.TextPrimary, fontSize = 10.5.sp)
                Switch(
                    checked = timelapseEnabled,
                    onCheckedChange = { onToggleTimelapse(it); vm.setTimelapseEnabledPro(it) },
                    colors = SwitchDefaults.colors(checkedThumbColor = StudioDesignTokens.Accent, checkedTrackColor = StudioDesignTokens.AccentSoft)
                )
            }
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(6.dp)) {
                ReadyActionBtn("PNG Kaydet", Modifier.weight(1f)) { vm.exportArtworkQuick(context, "png", false) }
                ReadyActionBtn("JPG Kaydet", Modifier.weight(1f)) { vm.exportArtworkQuick(context, "jpg", false) }
                ReadyActionBtn("Paylaş", Modifier.weight(1f)) { vm.exportArtworkQuick(context, "png", true) }
            }
            ReadyActionBtn("Time-Lapse GIF Dışa Aktar ($timelapseFrames kare)", Modifier.fillMaxWidth()) {
                vm.exportTimelapseGifToDownloads(context, fps = 8)
            }
        }
    }
}

@Composable
private fun BeforeAfterPreviewBox(
    beforeBitmap: ImageBitmap?,
    afterBitmap: ImageBitmap?,
    splitRatio: Float
) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(170.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(Color(0xFF0D1017))
            .border(1.dp, StudioDesignTokens.HairlineBorder, RoundedCornerShape(12.dp)),
        contentAlignment = Alignment.Center
    ) {
        if (afterBitmap != null) {
            Image(bitmap = afterBitmap, contentDescription = "Sonra", contentScale = ContentScale.Fit, modifier = Modifier.fillMaxSize())
        }
        if (beforeBitmap != null) {
            Image(
                bitmap = beforeBitmap,
                contentDescription = "Önce",
                contentScale = ContentScale.Fit,
                modifier = Modifier.fillMaxSize().drawWithContent {
                    clipRect(right = size.width * splitRatio) {
                        this@drawWithContent.drawContent()
                    }
                }
            )
        }
        if (afterBitmap == null && beforeBitmap == null) {
            Text("Önizleme hazırlanıyor...", color = StudioDesignTokens.TextSecondary, fontSize = 11.sp)
        }
    }
}

@Composable
private fun ReadyActionBtn(label: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(10.dp))
            .background(StudioDesignTokens.AccentSoft)
            .border(1.dp, StudioDesignTokens.AccentBorder, RoundedCornerShape(10.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(label, color = StudioDesignTokens.Accent, fontSize = 10.5.sp, fontWeight = FontWeight.SemiBold)
    }
}
