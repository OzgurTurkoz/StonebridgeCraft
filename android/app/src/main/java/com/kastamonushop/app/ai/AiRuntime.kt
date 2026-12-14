package com.kastamonushop.app.ai

import ai.onnxruntime.OrtEnvironment
import ai.onnxruntime.OrtSession
import android.content.Context
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.security.MessageDigest

internal object AiRuntime {
    private const val MODEL_DIR_NAME = "ai_models"
    private const val U2NETP_ASSET_NAME = "u2netp.onnx"
    private const val U2NETP_EXPECTED_SIZE = 4_574_861L
    private const val U2NETP_EXPECTED_SHA256 =
        "309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8"

    private val lock = Any()

    @Volatile
    private var envRef: OrtEnvironment? = null

    @Volatile
    private var u2netpSession: OrtSession? = null

    fun environment(): OrtEnvironment {
        envRef?.let { return it }
        synchronized(lock) {
            return envRef ?: OrtEnvironment.getEnvironment().also { envRef = it }
        }
    }

    fun getOrCreateU2NetPSession(context: Context): OrtSession {
        u2netpSession?.let { return it }
        val appCtx = context.applicationContext
        synchronized(lock) {
            u2netpSession?.let { return it }
            val modelFile = ensureVerifiedModelFile(appCtx)
            val env = envRef ?: OrtEnvironment.getEnvironment().also { envRef = it }
            val opts = OrtSession.SessionOptions()
            try {
                opts.setOptimizationLevel(OrtSession.SessionOptions.OptLevel.ALL_OPT)
                val threads = (Runtime.getRuntime().availableProcessors() / 2).coerceIn(2, 4)
                opts.setIntraOpNumThreads(threads)
                runCatching { opts.addXnnpack(emptyMap()) }
                val session = env.createSession(modelFile.absolutePath, opts)
                u2netpSession = session
                return session
            } finally {
                runCatching { opts.close() }
            }
        }
    }

    fun releaseSessions() {
        synchronized(lock) {
            val s = u2netpSession
            u2netpSession = null
            runCatching { s?.close() }
        }
    }

    private fun ensureVerifiedModelFile(context: Context): File {
        val dir = File(context.filesDir, MODEL_DIR_NAME)
        if (!dir.exists()) {
            dir.mkdirs()
        }
        val target = File(dir, U2NETP_ASSET_NAME)
        if (isModelFileValid(target)) {
            return target
        }
        if (target.exists()) {
            target.delete()
        }
        val tmp = File(dir, "$U2NETP_ASSET_NAME.tmp")
        if (tmp.exists()) {
            tmp.delete()
        }
        context.assets.open(U2NETP_ASSET_NAME).use { input ->
            FileOutputStream(tmp).use { output ->
                val buf = ByteArray(16 * 1024)
                while (true) {
                    val read = input.read(buf)
                    if (read <= 0) break
                    output.write(buf, 0, read)
                }
                output.flush()
            }
        }
        if (!isModelFileValid(tmp)) {
            tmp.delete()
            error("AI model dosyası (u2netp.onnx) bütünlük doğrulamasından geçemedi.")
        }
        if (!tmp.renameTo(target)) {
            tmp.copyTo(target, overwrite = true)
            tmp.delete()
        }
        if (!isModelFileValid(target)) {
            target.delete()
            error("AI model dosyası (u2netp.onnx) kaydedilemedi.")
        }
        return target
    }

    private fun isModelFileValid(file: File): Boolean {
        if (!file.isFile || file.length() != U2NETP_EXPECTED_SIZE) {
            return false
        }
        val md = MessageDigest.getInstance("SHA-256")
        FileInputStream(file).use { fis ->
            val buf = ByteArray(16 * 1024)
            while (true) {
                val read = fis.read(buf)
                if (read <= 0) break
                md.update(buf, 0, read)
            }
        }
        val hex = buildString(64) {
            for (b in md.digest()) {
                val v = b.toInt() and 0xFF
                append(HEX_CHARS[v ushr 4])
                append(HEX_CHARS[v and 0x0F])
            }
        }
        return hex == U2NETP_EXPECTED_SHA256
    }

    private val HEX_CHARS = charArrayOf(
        '0', '1', '2', '3', '4', '5', '6', '7',
        '8', '9', 'a', 'b', 'c', 'd', 'e', 'f'
    )
}
