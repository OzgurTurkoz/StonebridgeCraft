package com.kastamonushop.app

import android.util.Log
import com.kastamonushop.app.viewmodel.EditorViewModel
import com.kastamonushop.app.viewmodel.redo
import com.kastamonushop.app.viewmodel.resetProxyPreview
import com.kastamonushop.app.viewmodel.undo
import com.kastamonushop.app.viewmodel.updateProxyPuppetWarp
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

internal data class TextEditSnapshot(
    val text: String, val xNorm: Float, val yNorm: Float, val sizePx: Float,
    val rotDeg: Float, val colorHex: String, val fontName: String,
    val bold: Boolean, val italic: Boolean, val weight: Int,
    val underline: Boolean, val strikethrough: Boolean, val align: String,
    val hScale: Float, val vScale: Float, val lineHeight: Float,
    val letterSpacing: Float, val warpStyle: String, val warpAmount: Float, val runs: List<TextRunOverride>
)

internal fun StudioSessionState.snapshotTextEdit(): TextEditSnapshot = TextEditSnapshot(
    text = textDraft, xNorm = textNormX, yNorm = textNormY, sizePx = textSizePx,
    rotDeg = textRotationDeg, colorHex = textColorHex, fontName = textFontFamily,
    bold = textBold, italic = textItalic, weight = textWeight,
    underline = textUnderline, strikethrough = textStrike, align = textAlign,
    hScale = textHScale, vScale = textVScale, lineHeight = textLineHeight,
    letterSpacing = textTracking, warpStyle = textWarpStyle, warpAmount = textWarpBend,
    runs = textStyleRuns.toList()
)

internal fun StudioSessionState.pushTextUndoSnapshot() {
    val snap = snapshotTextEdit()
    if (textUndoStack.lastOrNull() == snap) return
    textUndoStack = (textUndoStack + snap).takeLast(30); textRedoStack = emptyList()
}

internal fun StudioSessionState.restoreTextEdit(snap: TextEditSnapshot) {
    textDraft = snap.text; textNormX = snap.xNorm; textNormY = snap.yNorm
    textSizePx = snap.sizePx; textRotationDeg = snap.rotDeg; textColorHex = snap.colorHex
    textFontFamily = snap.fontName; textBold = snap.bold; textItalic = snap.italic
    textWeight = snap.weight; textFauxBold = snap.bold; textFauxItalic = snap.italic
    textUnderline = snap.underline; textStrike = snap.strikethrough; textAlign = snap.align
    textHScale = snap.hScale; textVScale = snap.vScale; textLineHeight = snap.lineHeight
    textTracking = snap.letterSpacing; textWarpStyle = snap.warpStyle
    textWarpBend = snap.warpAmount; textStyleRuns = snap.runs; textProxyRefreshTick++
}

internal fun StudioSessionState.clearTextUndoHistory() { textUndoStack = emptyList(); textRedoStack = emptyList() }

internal fun parseTextStyleRunsJson(rawJson: String): List<TextRunOverride> {
    val trimmed = rawJson.trim()
    if (!trimmed.startsWith("[") || trimmed.length < 3) return emptyList()
    return try {
        val arr = JSONArray(trimmed)
        val out = ArrayList<TextRunOverride>(arr.length())
        for (i in 0 until arr.length()) {
            val obj = arr.optJSONObject(i) ?: continue
            val start = obj.optInt("start", -1); val end = obj.optInt("end", -1)
            if (start < 0 || end <= start) continue
            out.add(TextRunOverride(
                    start = start, end = end,
                    colorHex = obj.optString("color").takeIf { it.isNotBlank() },
                    sizeScale = if (obj.has("sizeScale")) obj.optDouble("sizeScale", 1.0).toFloat().coerceIn(0.4f, 3.0f) else null,
                    bold = if (obj.has("bold")) obj.optBoolean("bold") else null,
                    italic = if (obj.has("italic")) obj.optBoolean("italic") else null,
                    underline = if (obj.has("underline")) obj.optBoolean("underline") else null,
                    strikethrough = if (obj.has("strikethrough")) obj.optBoolean("strikethrough") else null,
                    fontFamily = obj.optString("font").takeIf { it.isNotBlank() },
                    weight = if (obj.has("weight")) obj.optInt("weight").coerceIn(100, 900) else null,
                    tracking = if (obj.has("tracking")) obj.optDouble("tracking", 0.0).toFloat().coerceIn(-200f, 500f) else null,
                    kerning = if (obj.has("kerning")) obj.optDouble("kerning", 0.0).toFloat().coerceIn(-500f, 500f) else null,
                    baselineShift = if (obj.has("baselineShift")) obj.optDouble("baselineShift", 0.0).toFloat().coerceIn(-100f, 100f) else null,
                    horizontalScale = if (obj.has("horizontalScale")) obj.optDouble("horizontalScale", 100.0).toFloat().coerceIn(25f, 300f) else null,
                    verticalScale = if (obj.has("verticalScale")) obj.optDouble("verticalScale", 100.0).toFloat().coerceIn(25f, 300f) else null,
                    caps = obj.optString("caps").takeIf { it.isNotBlank() },
                    baseline = obj.optString("baseline").takeIf { it.isNotBlank() }
            ))
        }
        out
    } catch (e: JSONException) {
        Log.w("TextEditHistory", "Geçersiz runsJson atlandı: ${e.message}")
        emptyList()
    }
}

internal fun parseTextVariationsJson(rawVars: String): Triple<Float?, Float?, Float?> {
    val trimmed = rawVars.trim()
    if (!trimmed.startsWith("{") || trimmed.length <= 2) return Triple(null, null, null)
    return try {
        val obj = JSONObject(trimmed)
        val wght = if (obj.has("wght")) obj.optDouble("wght", 0.0).toFloat().coerceIn(0f, 900f) else null
        val wdth = if (obj.has("wdth")) obj.optDouble("wdth", 0.0).toFloat().coerceIn(0f, 200f) else null
        val slnt = if (obj.has("slnt")) obj.optDouble("slnt", 0.0).toFloat().coerceIn(-20f, 20f) else null
        Triple(wght, wdth, slnt)
    } catch (e: JSONException) {
        Log.w("TextEditHistory", "Geçersiz variationsJson atlandı: ${e.message}")
        Triple(null, null, null)
    }
}

internal fun handleCanvasTwoFingerUndo(s: StudioSessionState, vm: EditorViewModel) {
    when (s.activePanel) {
        BottomPanel.PUPPET_WARP_EDIT -> if (s.puppetUndoStack.isNotEmpty()) {
            val prev = s.puppetUndoStack.last()
            s.puppetRedoStack = s.puppetRedoStack + listOf(s.puppetPins)
            s.puppetUndoStack = s.puppetUndoStack.dropLast(1)
            s.puppetPins = prev; s.puppetSelectedIdx = s.puppetSelectedIdx.coerceIn(-1, prev.lastIndex)
            if (prev.isEmpty() && !s.puppetShowMesh) vm.resetProxyPreview()
            else vm.updateProxyPuppetWarp(prev, s.puppetMode, s.puppetDensity, s.puppetExpansion, includeMesh = s.puppetShowMesh)
        }
        BottomPanel.TEXT_EDIT -> if (s.textUndoStack.isNotEmpty()) {
            val prev = s.textUndoStack.last()
            s.textRedoStack = (s.textRedoStack + s.snapshotTextEdit()).takeLast(30)
            s.textUndoStack = s.textUndoStack.dropLast(1)
            s.restoreTextEdit(prev); vm.showActionHud("Metin geri alındı")
        }
        else -> vm.undo()
    }
}

internal fun handleCanvasThreeFingerRedo(s: StudioSessionState, vm: EditorViewModel) {
    when (s.activePanel) {
        BottomPanel.PUPPET_WARP_EDIT -> if (s.puppetRedoStack.isNotEmpty()) {
            val next = s.puppetRedoStack.last()
            s.puppetUndoStack = s.puppetUndoStack + listOf(s.puppetPins)
            s.puppetRedoStack = s.puppetRedoStack.dropLast(1)
            s.puppetPins = next; s.puppetSelectedIdx = s.puppetSelectedIdx.coerceIn(-1, next.lastIndex)
            if (next.isEmpty() && !s.puppetShowMesh) vm.resetProxyPreview()
            else vm.updateProxyPuppetWarp(next, s.puppetMode, s.puppetDensity, s.puppetExpansion, includeMesh = s.puppetShowMesh)
        }
        BottomPanel.TEXT_EDIT -> if (s.textRedoStack.isNotEmpty()) {
            val next = s.textRedoStack.last()
            s.textUndoStack = (s.textUndoStack + s.snapshotTextEdit()).takeLast(30)
            s.textRedoStack = s.textRedoStack.dropLast(1)
            s.restoreTextEdit(next); vm.showActionHud("Metin ileri alındı")
        }
        else -> vm.redo()
    }
}
