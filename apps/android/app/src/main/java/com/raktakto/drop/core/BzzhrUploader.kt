package com.raktakto.drop.core

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Base64
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import java.io.FileInputStream
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.util.concurrent.atomic.AtomicBoolean

@Serializable
data class BzzhrLinkEntry(
    val fileId: String,
    val url: String,
    val filename: String,
    val size: Long,
    val note: String? = null,
    val createdAt: Long
)

data class BzzhrActiveUpload(
    val uploadId: String,
    val filename: String,
    val uploaded: Long,
    val total: Long,
    val speedBps: Long
)

object BzzhrUploader {
    private const val UPLOAD_BASE = "https://w.bzzhr.co"
    private const val PUBLIC_BASE = "https://bzzhr.co"
    private const val PREFS_NAME = "raktakto_bzzhr"
    private const val PREFS_KEY = "links_json"

    fun loadLinks(context: Context): List<BzzhrLinkEntry> {
        return try {
            val raw = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
                .getString(PREFS_KEY, null) ?: return emptyList()
            NativeCore.json.decodeFromString(raw)
        } catch (_: Throwable) {
            emptyList()
        }
    }

    fun saveLinks(context: Context, links: List<BzzhrLinkEntry>) {
        try {
            val raw = NativeCore.json.encodeToString(links.take(100))
            context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
                .edit()
                .putString(PREFS_KEY, raw)
                .apply()
        } catch (_: Throwable) {
        }
    }

    private fun parseFileId(body: String): String? {
        try {
            val root = NativeCore.json.parseToJsonElement(body).jsonObject
            val dataId = root["data"]?.jsonObject?.get("id")?.jsonPrimitive?.content
            if (!dataId.isNullOrBlank()) return dataId.trim()
            val directId = root["id"]?.jsonPrimitive?.content
            if (!directId.isNullOrBlank()) return directId.trim()
        } catch (_: Throwable) {
        }
        val trimmed = body.trim()
        if (trimmed.startsWith("http://") || trimmed.startsWith("https://")) {
            val last = trimmed.substringAfterLast('/')
            if (last.isNotBlank()) return last
        }
        return null
    }

    private fun buildUploadUrl(filename: String, note: String?): String {
        val encName = URLEncoder.encode(filename, "UTF-8").replace("+", "%20")
        val cleanNote = note?.trim()?.take(500)?.takeIf { it.isNotEmpty() }
        return if (cleanNote != null) {
            val b64 = Base64.encodeToString(cleanNote.toByteArray(Charsets.UTF_8), Base64.NO_WRAP)
            val encNote = URLEncoder.encode(b64, "UTF-8")
            "$UPLOAD_BASE/$encName?note=$encNote"
        } else {
            "$UPLOAD_BASE/$encName"
        }
    }

    suspend fun uploadLocalFile(
        file: File,
        note: String? = null,
        cancelFlag: AtomicBoolean,
        onProgress: (uploaded: Long, total: Long, speedBps: Long) -> Unit
    ): Result<BzzhrLinkEntry> = withContext(Dispatchers.IO) {
        runCatching {
            if (!file.exists() || !file.isFile) throw RuntimeException("File not found")
            val total = file.length()
            val filename = file.name
            val url = buildUploadUrl(filename, note)
            val conn = (URL(url).openConnection() as HttpURLConnection).apply {
                requestMethod = "PUT"
                doOutput = true
                connectTimeout = 15_000
                readTimeout = 120_000
                setRequestProperty("User-Agent", "raktakto-drop-android/0.2.1")
                if (total > 0) setFixedLengthStreamingMode(total)
                else setChunkedStreamingMode(256 * 1024)
            }
            val started = System.currentTimeMillis()
            var uploaded = 0L
            var lastEmit = 0L
            FileInputStream(file).use { input ->
                conn.outputStream.use { output ->
                    val buf = ByteArray(256 * 1024)
                    while (true) {
                        if (cancelFlag.get()) {
                            conn.disconnect()
                            throw RuntimeException("Upload cancelled")
                        }
                        val n = input.read(buf)
                        if (n <= 0) break
                        output.write(buf, 0, n)
                        uploaded += n
                        val now = System.currentTimeMillis()
                        if (now - lastEmit >= 100 || (total > 0 && uploaded >= total)) {
                            lastEmit = now
                            val elapsed = ((now - started).coerceAtLeast(1L)) / 1000.0
                            onProgress(uploaded, total, (uploaded / elapsed).toLong())
                        }
                    }
                    output.flush()
                }
            }
            val code = conn.responseCode
            val stream = if (code in 200..299) conn.inputStream else conn.errorStream
            val body = stream?.bufferedReader()?.use { it.readText() } ?: ""
            conn.disconnect()
            if (code !in 200..299) throw RuntimeException("bzzhr HTTP $code: ${body.take(180)}")
            val fileId = parseFileId(body) ?: throw RuntimeException("Unexpected bzzhr response: ${body.take(180)}")
            BzzhrLinkEntry(
                fileId = fileId,
                url = "$PUBLIC_BASE/$fileId",
                filename = filename,
                size = total,
                note = note?.trim()?.takeIf { it.isNotEmpty() },
                createdAt = System.currentTimeMillis()
            )
        }
    }

    suspend fun uploadUri(
        context: Context,
        uri: Uri,
        note: String? = null,
        cancelFlag: AtomicBoolean,
        onProgress: (filename: String, uploaded: Long, total: Long, speedBps: Long) -> Unit
    ): Result<BzzhrLinkEntry> = withContext(Dispatchers.IO) {
        runCatching {
            var name = "file_${System.currentTimeMillis()}"
            var size = -1L
            context.contentResolver
                .query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)
                ?.use { c ->
                    if (c.moveToFirst()) {
                        if (!c.isNull(0)) name = c.getString(0)
                        if (!c.isNull(1)) size = c.getLong(1)
                    }
                }
            val url = buildUploadUrl(name, note)
            val conn = (URL(url).openConnection() as HttpURLConnection).apply {
                requestMethod = "PUT"
                doOutput = true
                connectTimeout = 15_000
                readTimeout = 120_000
                setRequestProperty("User-Agent", "raktakto-drop-android/0.2.1")
                if (size > 0) setFixedLengthStreamingMode(size)
                else setChunkedStreamingMode(256 * 1024)
            }
            val total = size.coerceAtLeast(0L)
            val started = System.currentTimeMillis()
            var uploaded = 0L
            var lastEmit = 0L
            context.contentResolver.openInputStream(uri)?.use { input ->
                conn.outputStream.use { output ->
                    val buf = ByteArray(256 * 1024)
                    while (true) {
                        if (cancelFlag.get()) {
                            conn.disconnect()
                            throw RuntimeException("Upload cancelled")
                        }
                        val n = input.read(buf)
                        if (n <= 0) break
                        output.write(buf, 0, n)
                        uploaded += n
                        val now = System.currentTimeMillis()
                        if (now - lastEmit >= 100 || (total > 0 && uploaded >= total)) {
                            lastEmit = now
                            val elapsed = ((now - started).coerceAtLeast(1L)) / 1000.0
                            onProgress(name, uploaded, total.coerceAtLeast(uploaded), (uploaded / elapsed).toLong())
                        }
                    }
                    output.flush()
                }
            } ?: throw RuntimeException("Cannot open selected file")

            val code = conn.responseCode
            val stream = if (code in 200..299) conn.inputStream else conn.errorStream
            val body = stream?.bufferedReader()?.use { it.readText() } ?: ""
            conn.disconnect()
            if (code !in 200..299) throw RuntimeException("bzzhr HTTP $code: ${body.take(180)}")
            val fileId = parseFileId(body) ?: throw RuntimeException("Unexpected bzzhr response: ${body.take(180)}")
            BzzhrLinkEntry(
                fileId = fileId,
                url = "$PUBLIC_BASE/$fileId",
                filename = name,
                size = uploaded,
                note = note?.trim()?.takeIf { it.isNotEmpty() },
                createdAt = System.currentTimeMillis()
            )
        }
    }
}
