package com.kastamonushop.app

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.findAndReplaceTextPro
import com.kastamonushop.app.viewmodel.manageTextStylePro
import com.kastamonushop.app.viewmodel.toggleOpenTypeStylisticSetPro
import org.json.JSONObject

private val TEXT_PRO_SHEET_TABS = listOf("Bul & Değiştir", "Stil Yönetimi", "OpenType Setleri")

@Composable
internal fun TextFindStyleProSheet(
    vm: EditorViewModel,
    charStyles: List<Pair<Int, String>>,
    paraStyles: List<Pair<Int, String>>,
    onRefreshStyles: () -> Unit
) {
    var subTab by remember { mutableIntStateOf(0) }
    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        TabRow(selectedTabIndex = subTab, containerColor = Color(0xFF1A1E28)) {
            TEXT_PRO_SHEET_TABS.forEachIndexed { idx, label ->
                Tab(
                    selected = subTab == idx,
                    onClick = { subTab = idx },
                    modifier = Modifier.heightIn(min = 44.dp),
                    text = { Text(label, fontSize = 10.sp, maxLines = 1) }
                )
            }
        }
        when (subTab) {
            0 -> TextFindReplaceSection(vm = vm)
            1 -> TextStyleManageSection(
                vm = vm,
                charStyles = charStyles,
                paraStyles = paraStyles,
                onRefreshStyles = onRefreshStyles
            )
            else -> TextOpenTypeSetsSection(vm = vm)
        }
    }
}

@Composable
private fun TextFindReplaceSection(vm: EditorViewModel) {
    var findText by remember { mutableStateOf("") }
    var replaceText by remember { mutableStateOf("") }
    var caseSensitive by remember { mutableStateOf(false) }
    var wholeWord by remember { mutableStateOf(false) }
    var allLayers by remember { mutableStateOf(true) }
    var lastCount by remember { mutableIntStateOf(-1) }

    OutlinedTextField(
        value = findText,
        onValueChange = { findText = it },
        label = { Text("Aranan Metin", fontSize = 11.sp) },
        singleLine = true,
        modifier = Modifier.fillMaxWidth()
    )
    OutlinedTextField(
        value = replaceText,
        onValueChange = { replaceText = it },
        label = { Text("Yeni Metin", fontSize = 11.sp) },
        singleLine = true,
        modifier = Modifier.fillMaxWidth()
    )
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            Text("Büyük/Küçük", color = Color(0xFFD0D6E6), fontSize = 10.sp)
            Switch(checked = caseSensitive, onCheckedChange = { caseSensitive = it })
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            Text("Tam Kelime", color = Color(0xFFD0D6E6), fontSize = 10.sp)
            Switch(checked = wholeWord, onCheckedChange = { wholeWord = it })
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            Text("Tümü", color = Color(0xFFD0D6E6), fontSize = 10.sp)
            Switch(checked = allLayers, onCheckedChange = { allLayers = it })
        }
    }
    if (lastCount >= 0) {
        Text(
            "Son işlem eşleşme sayısı: $lastCount",
            color = Color(0xFF38BDF8),
            fontSize = 11.sp,
            fontWeight = FontWeight.Medium
        )
    }
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        OutlinedButton(
            onClick = {
                vm.findAndReplaceTextPro(findText, replaceText, "findNext", caseSensitive, wholeWord, true, allLayers) {
                    lastCount = it
                }
            },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Sonrakini Bul", fontSize = 10.sp) }
        OutlinedButton(
            onClick = {
                vm.findAndReplaceTextPro(findText, replaceText, "change", caseSensitive, wholeWord, true, allLayers) {
                    lastCount = it
                }
            },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Değiştir", fontSize = 10.sp) }
        Button(
            onClick = {
                vm.findAndReplaceTextPro(findText, replaceText, "changeAll", caseSensitive, wholeWord, true, allLayers) {
                    lastCount = it
                }
            },
            modifier = Modifier.weight(1f).heightIn(min = 44.dp)
        ) { Text("Tümünü Değiştir", fontSize = 10.sp) }
    }
}

@Composable
private fun TextStyleManageSection(
    vm: EditorViewModel,
    charStyles: List<Pair<Int, String>>,
    paraStyles: List<Pair<Int, String>>,
    onRefreshStyles: () -> Unit
) {
    var isParagraph by remember { mutableStateOf(false) }
    val styles = if (isParagraph) paraStyles else charStyles
    var selectedId by remember(isParagraph, styles) { mutableIntStateOf(styles.firstOrNull()?.first ?: 0) }
    var renameText by remember { mutableStateOf("") }
    var trackingVal by remember { mutableStateOf("20") }

    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        ProPill(selected = !isParagraph, onClick = { isParagraph = false }, label = { Text("Karakter Stili", fontSize = 10.sp) }, modifier = Modifier.heightIn(min = 44.dp))
        ProPill(selected = isParagraph, onClick = { isParagraph = true }, label = { Text("Paragraf Stili", fontSize = 10.sp) }, modifier = Modifier.heightIn(min = 44.dp))
    }
    if (styles.isEmpty()) {
        Text("Kayıtlı stil bulunamadı. Önce 'Stiller' sekmesinden yeni stil oluşturun.", color = Color(0xFF9AA4BD), fontSize = 11.sp)
    } else {
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            styles.forEach { (id, name) ->
                ProPill(selected = selectedId == id, onClick = { selectedId = id }, label = { Text(name, fontSize = 10.sp) }, modifier = Modifier.heightIn(min = 44.dp))
            }
        }
        val targetId = if (selectedId > 0) selectedId.toUInt() else null
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            OutlinedButton(
                onClick = { vm.manageTextStylePro(isParagraph, "duplicate", targetId) { onRefreshStyles() } },
                modifier = Modifier.weight(1f).heightIn(min = 44.dp)
            ) { Text("Çoğalt", fontSize = 11.sp) }
            OutlinedButton(
                onClick = { vm.manageTextStylePro(isParagraph, "redefine", targetId) { onRefreshStyles() } },
                modifier = Modifier.weight(1f).heightIn(min = 44.dp)
            ) { Text("Yeniden Tanımla", fontSize = 10.sp) }
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            OutlinedTextField(
                value = renameText,
                onValueChange = { renameText = it },
                label = { Text("Yeni Stil Adı", fontSize = 10.sp) },
                singleLine = true,
                modifier = Modifier.weight(1f)
            )
            OutlinedButton(
                onClick = {
                    if (renameText.isNotBlank()) {
                        vm.manageTextStylePro(isParagraph, "rename", targetId, name = renameText.trim()) {
                            renameText = ""
                            onRefreshStyles()
                        }
                    }
                },
                modifier = Modifier.heightIn(min = 44.dp)
            ) { Text("Adlandır", fontSize = 11.sp) }
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            OutlinedTextField(
                value = trackingVal,
                onValueChange = { trackingVal = it },
                label = { Text(if (isParagraph) "Sonrası Boşluk (px)" else "Harf Aralığı (tracking)", fontSize = 10.sp) },
                singleLine = true,
                modifier = Modifier.weight(1f)
            )
            Button(
                onClick = {
                    val num = trackingVal.toDoubleOrNull() ?: 0.0
                    val attrs = JSONObject().apply {
                        if (isParagraph) put("spaceAfter", num) else put("tracking", num)
                    }
                    vm.manageTextStylePro(isParagraph, "set", targetId, attrsJson = attrs.toString(), replaceAttrs = false) {
                        onRefreshStyles()
                    }
                },
                modifier = Modifier.heightIn(min = 44.dp)
            ) { Text("Özellik Güncelle", fontSize = 10.sp) }
        }
    }
}

@Composable
private fun TextOpenTypeSetsSection(vm: EditorViewModel) {
    var activeSet by remember { mutableIntStateOf(0) }
    Text(
        "OpenType Stilistik Setler (ss01 – ss20):",
        color = Color(0xFFD0D6E6),
        fontSize = 11.sp,
        fontWeight = FontWeight.Medium
    )
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        (1..20).forEach { idx ->
            val tag = "ss${idx.toString().padStart(2, '0')}"
            ProPill(
                selected = activeSet == idx,
                onClick = {
                    activeSet = idx
                    vm.toggleOpenTypeStylisticSetPro(idx.toUInt())
                },
                label = { Text(tag, fontSize = 11.sp) },
                modifier = Modifier.heightIn(min = 44.dp)
            )
        }
    }
}
