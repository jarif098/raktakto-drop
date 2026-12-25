package com.raktakto.drop.core

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL

data class AndroidUpdateInfo(
    val updateAvailable: Boolean,
    val currentVersion: String,
    val latestVersion: String,
    val releaseUrl: String,
    val downloadUrl: String?,
    val assetName: String?,
    val assetSize: Long
)

object UpdateChecker {
    private const val LATEST_RELEASE_API =
        "https://api.github.com/repos/jarif098/raktakto-drop/releases/latest"

    fun currentVersionName(context: Context): String {
        return try {
            val info = context.packageManager.getPackageInfo(context.packageName, 0)
            info.versionName ?: "0.1.0"
        } catch (_: Throwable) {
            "0.1.0"
        }
    }

    private fun parseSemver(v: String): Triple<Long, Long, Long> {
        val core = v.trim().trimStart('v', 'V').split('-', '+').firstOrNull() ?: "0.0.0"
        val parts = core.split('.').map { it.toLongOrNull() ?: 0L }
        return Triple(
            parts.getOrElse(0) { 0L },
            parts.getOrElse(1) { 0L },
            parts.getOrElse(2) { 0L }
        )
    }

    private fun isNewer(latest: String, current: String): Boolean {
        val a = parseSemver(latest)
        val b = parseSemver(current)
        if (a.first != b.first) return a.first > b.first
        if (a.second != b.second) return a.second > b.second
        return a.third > b.third
    }

    suspend fun checkLatestRelease(context: Context): Result<AndroidUpdateInfo> =
        withContext(Dispatchers.IO) {
            runCatching {
                val current = currentVersionName(context)
                val conn = (URL(LATEST_RELEASE_API).openConnection() as HttpURLConnection).apply {
                    requestMethod = "GET"
                    connectTimeout = 10_000
                    readTimeout = 12_000
                    setRequestProperty("Accept", "application/vnd.github+json")
                    setRequestProperty("User-Agent", "raktakto-drop-android/$current")
                }
                val code = conn.responseCode
                if (code !in 200..299) {
                    throw RuntimeException("GitHub API HTTP $code")
                }
                val body = conn.inputStream.bufferedReader().use { it.readText() }
                conn.disconnect()

                val root = NativeCore.json.parseToJsonElement(body).jsonObject
                val tag = root["tag_name"]?.jsonPrimitive?.content ?: "0.1.0"
                val latestClean = tag.trimStart('v', 'V')
                val htmlUrl = root["html_url"]?.jsonPrimitive?.content
                    ?: "https://github.com/jarif098/raktakto-drop/releases/latest"
                val assets = root["assets"]?.jsonArray ?: emptyList()

                var apkUrl: String? = null
                var apkName: String? = null
                var apkSize = 0L
                for (el in assets) {
                    val obj = el.jsonObject
                    val name = obj["name"]?.jsonPrimitive?.content ?: continue
                    if (name.lowercase().endsWith(".apk")) {
                        apkName = name
                        apkUrl = obj["browser_download_url"]?.jsonPrimitive?.content
                        apkSize = obj["size"]?.jsonPrimitive?.longOrNull ?: 0L
                        break
                    }
                }

                AndroidUpdateInfo(
                    updateAvailable = isNewer(latestClean, current),
                    currentVersion = current,
                    latestVersion = latestClean,
                    releaseUrl = htmlUrl,
                    downloadUrl = apkUrl,
                    assetName = apkName,
                    assetSize = apkSize
                )
            }
        }

    suspend fun downloadApk(
        context: Context,
        downloadUrl: String,
        expectedSize: Long,
        onProgress: (downloaded: Long, total: Long) -> Unit
    ): Result<File> = withContext(Dispatchers.IO) {
        runCatching {
            val current = currentVersionName(context)
            val updatesDir = File(context.cacheDir, "updates").apply { mkdirs() }
            val dest = File(updatesDir, "RaktaktoDrop-update.apk")
            if (dest.exists()) dest.delete()

            val conn = (URL(downloadUrl).openConnection() as HttpURLConnection).apply {
                instanceFollowRedirects = true
                connectTimeout = 15_000
                readTimeout = 30_000
                setRequestProperty("User-Agent", "raktakto-drop-android/$current")
            }
            val code = conn.responseCode
            if (code !in 200..299) {
                throw RuntimeException("APK download HTTP $code")
            }
            val total = conn.contentLengthLong.takeIf { it > 0 } ?: expectedSize
            var downloaded = 0L
            var lastEmit = 0L

            conn.inputStream.use { input ->
                FileOutputStream(dest).use { output ->
                    val buf = ByteArray(128 * 1024)
                    while (true) {
                        val n = input.read(buf)
                        if (n <= 0) break
                        output.write(buf, 0, n)
                        downloaded += n
                        val now = System.currentTimeMillis()
                        if (now - lastEmit >= 100 || (total > 0 && downloaded >= total)) {
                            lastEmit = now
                            onProgress(downloaded, total)
                        }
                    }
                }
            }
            conn.disconnect()
            onProgress(downloaded, total.coerceAtLeast(downloaded))
            dest
        }
    }

    fun installApk(context: Context, apkFile: File): Boolean {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
            !context.packageManager.canRequestPackageInstalls()
        ) {
            val permIntent = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${context.packageName}")
            ).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(permIntent)
            return false
        }

        val uri = FileProvider.getUriForFile(
            context,
            "${context.packageName}.fileprovider",
            apkFile
        )
        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(intent)
        return true
    }
}
