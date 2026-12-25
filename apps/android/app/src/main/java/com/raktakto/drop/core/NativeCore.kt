package com.raktakto.drop.core

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Environment
import androidx.core.content.ContextCompat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File

/**
 * Direct JNI bridge into the shared Rust `raktakto-core` engine (`libraktakto_ffi.so`).
 */
object NativeCore {
    init {
        System.loadLibrary("raktakto_ffi")
    }

    interface EventListener {
        fun onNativeEvent(eventJson: String)
    }

    @JvmStatic
    private external fun nativeStart(configJson: String, listener: EventListener): String

    @JvmStatic
    private external fun nativeCommand(commandJson: String): String

    @JvmStatic
    private external fun nativeShutdown()

    val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    private val _events = MutableSharedFlow<String>(extraBufferCapacity = 256)
    val events: SharedFlow<String> = _events

    @Volatile
    private var started = false
    private val startMutex = Mutex()

    private val jniListener = object : EventListener {
        override fun onNativeEvent(eventJson: String) {
            _events.tryEmit(eventJson)
        }
    }

    const val PUBLIC_FOLDER_NAME = "Raktakto Drop"

    /** Public internal-storage root folder: `/storage/emulated/0/Raktakto Drop`. */
    fun publicDownloadDir(): File =
        File(Environment.getExternalStorageDirectory(), PUBLIC_FOLDER_NAME)

    fun hasAllFilesAccess(context: Context): Boolean {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Environment.isExternalStorageManager()
        } else {
            ContextCompat.checkSelfPermission(
                context,
                Manifest.permission.WRITE_EXTERNAL_STORAGE
            ) == PackageManager.PERMISSION_GRANTED
        }
    }

    fun resolveDownloadDir(context: Context): File {
        if (hasAllFilesAccess(context)) {
            val publicDir = publicDownloadDir()
            if (publicDir.exists() || publicDir.mkdirs()) {
                return publicDir
            }
        }
        val dlBase = context.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS)
            ?: File(context.filesDir, "downloads")
        return File(dlBase, PUBLIC_FOLDER_NAME).apply { mkdirs() }
    }

    /**
     * Once All Files Access is granted, ensure `/storage/emulated/0/Raktakto Drop` exists
     * and migrate any app-private default `download_dir` stored in SQLite to it.
     */
    suspend fun syncPublicDownloadDirIfPermitted(context: Context) {
        if (!started || !hasAllFilesAccess(context)) return
        val publicDir = publicDownloadDir()
        withContext(Dispatchers.IO) {
            if (!publicDir.exists()) publicDir.mkdirs()
        }
        val current = getSettings().getOrNull() ?: return
        val curPath = current.downloadDir
        val isAppPrivate = curPath.contains("/Android/data/") || curPath.startsWith(context.filesDir.absolutePath)
        if (isAppPrivate || curPath.isBlank()) {
            updateSettings(current.copy(downloadDir = publicDir.absolutePath))
        }
    }

    suspend fun ensureStarted(context: Context): Result<LocalNodeInfo> = withContext(Dispatchers.IO) {
        startMutex.withLock {
            if (started) {
                return@withContext localInfo()
            }
            val dataDir = File(context.filesDir, "raktakto_core").apply { mkdirs() }
            val downloadDir = resolveDownloadDir(context)
            val deviceName = "${Build.MANUFACTURER.replaceFirstChar { it.uppercase() }} ${Build.MODEL}"

            val cfg = buildJsonObject {
                put("data_dir", JsonPrimitive(dataDir.absolutePath))
                put("download_dir", JsonPrimitive(downloadDir.absolutePath))
                put("device_name", JsonPrimitive(deviceName))
                put("os", JsonPrimitive("android"))
            }.toString()

            val raw = nativeStart(cfg, jniListener)
            val parsed = unwrap<LocalNodeInfo>(raw)
            if (parsed.isSuccess) {
                started = true
                syncPublicDownloadDirIfPermitted(context)
            }
            parsed
        }
    }

    fun shutdown() {
        started = false
        nativeShutdown()
    }

    private inline fun <reified T> unwrap(rawJson: String): Result<T> {
        return try {
            val root = json.parseToJsonElement(rawJson).jsonObject
            val ok = root["ok"]?.jsonPrimitive?.boolean ?: false
            if (ok) {
                val dataEl: JsonElement = root["data"]
                    ?: return Result.failure(IllegalStateException("Missing data payload"))
                Result.success(json.decodeFromJsonElement(dataEl))
            } else {
                val msg = root["error"]?.jsonPrimitive?.content ?: "Unknown Rust core error"
                Result.failure(RuntimeException(msg))
            }
        } catch (t: Throwable) {
            Result.failure(t)
        }
    }

    private suspend inline fun <reified T> exec(cmd: JsonObject): Result<T> =
        withContext(Dispatchers.IO) {
            unwrap(nativeCommand(cmd.toString()))
        }

    suspend fun localInfo(): Result<LocalNodeInfo> =
        exec(buildJsonObject { put("op", JsonPrimitive("local_info")) })

    suspend fun rotatePin(): Result<LocalNodeInfo> =
        exec(buildJsonObject { put("op", JsonPrimitive("rotate_pin")) })

    suspend fun listDevices(): Result<List<DeviceInfo>> =
        exec(buildJsonObject { put("op", JsonPrimitive("list_devices")) })

    suspend fun listUniversalFeed(): Result<List<UniversalDropItem>> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("list_universal_feed"))
            put("limit", JsonPrimitive(200))
        })

    suspend fun listHistory(channel: String? = null): Result<List<HistoryEntry>> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("list_history"))
            if (channel != null) put("channel", JsonPrimitive(channel))
            put("limit", JsonPrimitive(200))
        })

    suspend fun listActiveTransfers(): Result<List<TransferProgress>> =
        exec(buildJsonObject { put("op", JsonPrimitive("list_active_transfers")) })

    suspend fun listPendingPrivateOffers(): Result<List<PrivateOfferRequest>> =
        exec(buildJsonObject { put("op", JsonPrimitive("list_pending_private_offers")) })

    suspend fun listPendingPairRequests(): Result<List<PairingRequestPrompt>> =
        exec(buildJsonObject { put("op", JsonPrimitive("list_pending_pair_requests")) })

    suspend fun getSettings(): Result<AppSettings> =
        exec(buildJsonObject { put("op", JsonPrimitive("get_settings")) })

    suspend fun updateSettings(settings: AppSettings): Result<AppSettings> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("update_settings"))
            put("settings", json.encodeToJsonElement(settings))
        })

    suspend fun pairQr(uri: String): Result<DeviceInfo> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("pair_qr"))
            put("uri", JsonPrimitive(uri))
        })

    suspend fun pairManual(address: String, pin: String?): Result<DeviceInfo> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("pair_manual"))
            put("address", JsonPrimitive(address))
            if (!pin.isNullOrBlank()) put("pin", JsonPrimitive(pin))
        })

    suspend fun pairDevice(deviceId: String, pin: String? = null): Result<DeviceInfo> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("pair_device"))
            put("device_id", JsonPrimitive(deviceId))
            if (!pin.isNullOrBlank()) put("pin", JsonPrimitive(pin))
        })

    suspend fun respondPair(requestId: String, accept: Boolean): Result<Boolean> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("respond_pair"))
            put("request_id", JsonPrimitive(requestId))
            put("accept", JsonPrimitive(accept))
        })

    suspend fun revokeDevice(deviceId: String): Result<Boolean> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("revoke_device"))
            put("device_id", JsonPrimitive(deviceId))
        })

    suspend fun dropUniversalText(text: String): Result<UniversalDropItem> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("drop_universal_text"))
            put("text", JsonPrimitive(text))
        })

    suspend fun dropUniversalPaths(paths: List<String>): Result<UniversalDropItem> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("drop_universal_paths"))
            put("paths", JsonArray(paths.map { JsonPrimitive(it) }))
        })

    suspend fun deleteUniversalItem(itemId: String): Result<Boolean> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("delete_universal_item"))
            put("item_id", JsonPrimitive(itemId))
        })

    suspend fun downloadUniversalItem(itemId: String): Result<TransferProgress> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("download_universal_item"))
            put("item_id", JsonPrimitive(itemId))
        })

    suspend fun sendPrivatePaths(peerIds: List<String>, paths: List<String>): Result<List<TransferProgress>> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("send_private_paths"))
            put("peer_ids", JsonArray(peerIds.map { JsonPrimitive(it) }))
            put("paths", JsonArray(paths.map { JsonPrimitive(it) }))
        })

    suspend fun sendPrivateText(peerIds: List<String>, text: String): Result<List<TransferProgress>> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("send_private_text"))
            put("peer_ids", JsonArray(peerIds.map { JsonPrimitive(it) }))
            put("text", JsonPrimitive(text))
        })

    suspend fun respondPrivateOffer(transferId: String, accept: Boolean): Result<Boolean> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("respond_private_offer"))
            put("transfer_id", JsonPrimitive(transferId))
            put("accept", JsonPrimitive(accept))
        })

    suspend fun cancelTransfer(transferId: String): Result<Boolean> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("cancel_transfer"))
            put("transfer_id", JsonPrimitive(transferId))
        })

    suspend fun retryPrivateTransfer(transferId: String): Result<TransferProgress> =
        exec(buildJsonObject {
            put("op", JsonPrimitive("retry_private_transfer"))
            put("transfer_id", JsonPrimitive(transferId))
        })

    suspend fun clearUniversalFeed(): Result<Boolean> =
        exec(buildJsonObject { put("op", JsonPrimitive("clear_universal_feed")) })

    suspend fun clearHistory(): Result<Boolean> =
        exec(buildJsonObject { put("op", JsonPrimitive("clear_history")) })
}
