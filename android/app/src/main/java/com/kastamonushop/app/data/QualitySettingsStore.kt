package com.kastamonushop.app.data

import android.content.Context
import java.io.File

enum class QualityProfile(
    val id: String,
    val labelTr: String,
    val subtitleTr: String,
    val proxyMaxDim: Int,
    val maxCanvasEdge: Int
) {
    HIGH(
        id = "high",
        labelTr = "Yüksek",
        subtitleTr = "1280px canlı önizleme · 4096px tuval · Detaylı rötuş & güçlü cihazlar",
        proxyMaxDim = 1280,
        maxCanvasEdge = 4096
    ),
    MEDIUM(
        id = "medium",
        labelTr = "Orta (Varsayılan)",
        subtitleTr = "768px canlı önizleme · 3072px tuval · Netlik ve hız dengesi",
        proxyMaxDim = 768,
        maxCanvasEdge = 3072
    ),
    LOW(
        id = "low",
        labelTr = "Düşük",
        subtitleTr = "512px canlı önizleme · 2048px tuval · Eski / orta-alt cihazlar",
        proxyMaxDim = 512,
        maxCanvasEdge = 2048
    ),
    POTATO(
        id = "potato",
        labelTr = "Patates",
        subtitleTr = "320px canlı önizleme · 1536px tuval · 2–3 GB RAM, minimum ısı & çökme koruması",
        proxyMaxDim = 320,
        maxCanvasEdge = 1536
    );

    companion object {
        fun fromId(id: String?): QualityProfile =
            entries.firstOrNull { it.id == id } ?: MEDIUM
    }
}

object QualitySettingsStore {
    private const val PREFS_NAME = "stonebridge_settings"
    private const val KEY_QUALITY = "quality_profile"

    fun load(context: Context): QualityProfile {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        return QualityProfile.fromId(prefs.getString(KEY_QUALITY, QualityProfile.MEDIUM.id))
    }

    fun save(context: Context, profile: QualityProfile) {
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .putString(KEY_QUALITY, profile.id)
            .apply()
    }
}

data class ProjectDraftItem(
    val file: File,
    val thumbFile: File?,
    val title: String,
    val updatedAtMs: Long,
    val sizeKb: Long
)

object ProjectDraftStore {
    private fun projectsDir(context: Context): File =
        File(context.filesDir, "pcraft_projects").apply { mkdirs() }

    private fun autosaveDir(context: Context): File =
        File(context.filesDir, "pcraft_autosave").apply { mkdirs() }

    fun autosaveFile(context: Context): File =
        File(autosaveDir(context), "autosave_latest.pcraft")

    fun autosaveThumbFile(context: Context): File =
        File(autosaveDir(context), "autosave_latest.png")

    fun hasAutosave(context: Context): Boolean {
        val f = autosaveFile(context)
        return f.exists() && f.length() > 32L
    }

    fun clearAutosave(context: Context) {
        runCatching { autosaveFile(context).delete() }
        runCatching { autosaveThumbFile(context).delete() }
    }

    fun writeAutosave(context: Context, pcraftBytes: ByteArray, thumbPng: ByteArray?): Boolean = runCatching {
        val target = autosaveFile(context)
        val tmp = File(target.parentFile, "autosave_latest.tmp")
        tmp.writeBytes(pcraftBytes)
        if (target.exists()) target.delete()
        tmp.renameTo(target)
        if (thumbPng != null && thumbPng.isNotEmpty()) {
            autosaveThumbFile(context).writeBytes(thumbPng)
        }
        true
    }.getOrDefault(false)

    fun saveProject(context: Context, rawTitle: String, pcraftBytes: ByteArray, thumbPng: ByteArray?): ProjectDraftItem? =
        runCatching {
            val safe = rawTitle.trim()
                .ifBlank { "Proje_${System.currentTimeMillis() / 1000}" }
                .replace(Regex("[^a-zA-Z0-9çğıöşüÇĞİÖŞÜ _-]"), "_")
                .take(40)
            val stamp = System.currentTimeMillis()
            val baseName = "${safe}_$stamp"
            val pFile = File(projectsDir(context), "$baseName.pcraft")
            pFile.writeBytes(pcraftBytes)
            val tFile = if (thumbPng != null && thumbPng.isNotEmpty()) {
                File(projectsDir(context), "$baseName.png").also { it.writeBytes(thumbPng) }
            } else {
                null
            }
            ProjectDraftItem(
                file = pFile,
                thumbFile = tFile,
                title = safe,
                updatedAtMs = pFile.lastModified(),
                sizeKb = (pFile.length() / 1024L).coerceAtLeast(1L)
            )
        }.getOrNull()

    fun listProjects(context: Context): List<ProjectDraftItem> {
        val dir = projectsDir(context)
        val files = dir.listFiles { f -> f.isFile && f.extension.equals("pcraft", ignoreCase = true) }
            ?: return emptyList()
        return files.sortedByDescending { it.lastModified() }.map { pf ->
            val stem = pf.nameWithoutExtension
            val tf = File(dir, "$stem.png").takeIf { it.exists() }
            val cleanTitle = stem.replace(Regex("_\\d{10,}$"), "").ifBlank { stem }
            ProjectDraftItem(
                file = pf,
                thumbFile = tf,
                title = cleanTitle,
                updatedAtMs = pf.lastModified(),
                sizeKb = (pf.length() / 1024L).coerceAtLeast(1L)
            )
        }
    }

    fun deleteProject(item: ProjectDraftItem) {
        runCatching { item.file.delete() }
        runCatching { item.thumbFile?.delete() }
    }
}
