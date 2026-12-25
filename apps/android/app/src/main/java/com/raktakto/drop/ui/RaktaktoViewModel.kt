package com.raktakto.drop.ui

import android.app.Application
import android.content.Context
import android.media.MediaScannerConnection
import android.net.Uri
import android.provider.OpenableColumns
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.raktakto.drop.core.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import java.io.FileOutputStream

data class LocalUploadProgress(
    val title: String,
    val bytesDone: Long,
    val totalBytes: Long,
    val speedBps: Long = 0L,
    val phase: String = "Preparing upload..."
)

data class RaktaktoUiState(
    val localInfo: LocalNodeInfo? = null,
    val devices: List<DeviceInfo> = emptyList(),
    val feed: List<UniversalDropItem> = emptyList(),
    val transfers: List<TransferProgress> = emptyList(),
    val history: List<HistoryEntry> = emptyList(),
    val pendingOffers: List<PrivateOfferRequest> = emptyList(),
    val pendingPairs: List<PairingRequestPrompt> = emptyList(),
    val privateTexts: List<PrivateTextMsg> = emptyList(),
    val settings: AppSettings? = null,
    val hasStorageAccess: Boolean = false,
    val uploadProgress: LocalUploadProgress? = null,
    val updateInfo: AndroidUpdateInfo? = null,
    val updateDownloading: Boolean = false,
    val updateDownloadBytes: Long = 0L,
    val updateTotalBytes: Long = 0L,
    val checkingUpdate: Boolean = false,
    val bzzhrUpload: BzzhrActiveUpload? = null,
    val bzzhrLinks: List<BzzhrLinkEntry> = emptyList(),
    val statusBanner: String? = null
)

class RaktaktoViewModel(application: Application) : AndroidViewModel(application) {
    private val _state = MutableStateFlow(
        RaktaktoUiState(
            hasStorageAccess = NativeCore.hasAllFilesAccess(application),
            bzzhrLinks = BzzhrUploader.loadLinks(application)
        )
    )
    val state: StateFlow<RaktaktoUiState> = _state.asStateFlow()
    private var bzzhrCancel = java.util.concurrent.atomic.AtomicBoolean(false)

    init {
        viewModelScope.launch {
            NativeCore.ensureStarted(getApplication()).onSuccess { info ->
                _state.update {
                    it.copy(
                        localInfo = info,
                        hasStorageAccess = NativeCore.hasAllFilesAccess(getApplication())
                    )
                }
                refreshAll()
            }.onFailure { err ->
                notify("Engine start failed: ${err.message}")
            }
        }
        viewModelScope.launch {
            NativeCore.events.collect { raw ->
                handleNativeEvent(raw)
            }
        }
        viewModelScope.launch {
            kotlinx.coroutines.delay(2500)
            checkForUpdates(manual = false)
        }
    }

    fun checkForUpdates(manual: Boolean = true) = viewModelScope.launch {
        if (manual) _state.update { it.copy(checkingUpdate = true) }
        UpdateChecker.checkLatestRelease(getApplication())
            .onSuccess { info ->
                _state.update { it.copy(updateInfo = info, checkingUpdate = false) }
                if (manual) {
                    if (info.updateAvailable) {
                        notify("Update v${info.latestVersion} available")
                    } else {
                        notify("Up to date (v${info.currentVersion})")
                    }
                }
            }
            .onFailure { err ->
                _state.update { it.copy(checkingUpdate = false) }
                if (manual) notify("Update check failed: ${err.message}")
            }
    }

    fun downloadAndInstallUpdate(context: Context) = viewModelScope.launch {
        val info = _state.value.updateInfo ?: return@launch
        val url = info.downloadUrl
        if (url.isNullOrBlank()) {
            notify("No APK asset found in release v${info.latestVersion}")
            return@launch
        }
        _state.update {
            it.copy(
                updateDownloading = true,
                updateDownloadBytes = 0L,
                updateTotalBytes = info.assetSize
            )
        }
        UpdateChecker.downloadApk(context, url, info.assetSize) { done, total ->
            _state.update {
                it.copy(updateDownloadBytes = done, updateTotalBytes = total)
            }
        }.onSuccess { apkFile ->
            _state.update { it.copy(updateDownloading = false) }
            val launched = UpdateChecker.installApk(context, apkFile)
            if (!launched) {
                notify("Allow 'Install unknown apps' for Raktakto Drop, then tap Update again")
            }
        }.onFailure { err ->
            _state.update { it.copy(updateDownloading = false) }
            notify("Update download failed: ${err.message}")
        }
    }

    fun syncStorageAccess(context: Context) {
        val granted = NativeCore.hasAllFilesAccess(context)
        val wasGranted = _state.value.hasStorageAccess
        _state.update { it.copy(hasStorageAccess = granted) }
        if (granted) {
            viewModelScope.launch {
                NativeCore.syncPublicDownloadDirIfPermitted(context)
                val cfg = NativeCore.getSettings().getOrNull()
                if (cfg != null) {
                    _state.update { it.copy(settings = cfg) }
                }
                if (!wasGranted) {
                    notify("Saving to ${NativeCore.publicDownloadDir().absolutePath}")
                }
            }
        }
    }

    fun refreshAll() {
        viewModelScope.launch {
            val info = NativeCore.localInfo().getOrNull()
            val devs = NativeCore.listDevices().getOrDefault(emptyList())
            val feed = NativeCore.listUniversalFeed().getOrDefault(emptyList())
            val txs = NativeCore.listActiveTransfers().getOrDefault(emptyList())
            val hist = NativeCore.listHistory().getOrDefault(emptyList())
            val offers = NativeCore.listPendingPrivateOffers().getOrDefault(emptyList())
            val pairs = NativeCore.listPendingPairRequests().getOrDefault(emptyList())
            val cfg = NativeCore.getSettings().getOrNull()
            _state.update {
                it.copy(
                    localInfo = info ?: it.localInfo,
                    devices = devs,
                    feed = feed,
                    transfers = txs,
                    history = hist,
                    pendingOffers = offers,
                    pendingPairs = pairs,
                    settings = cfg ?: it.settings
                )
            }
        }
    }

    private fun handleNativeEvent(rawJson: String) {
        try {
            val obj = NativeCore.json.parseToJsonElement(rawJson).jsonObject
            val type = obj["type"]?.jsonPrimitive?.content ?: return
            val payload = obj["payload"] ?: return
            when (type) {
                "node_ready" -> {
                    val info = NativeCore.json.decodeFromJsonElement<LocalNodeInfo>(payload)
                    _state.update { it.copy(localInfo = info) }
                }
                "device_updated" -> {
                    val dev = NativeCore.json.decodeFromJsonElement<DeviceInfo>(payload)
                    _state.update { s ->
                        val next = s.devices.toMutableList()
                        val idx = next.indexOfFirst { it.deviceId == dev.deviceId }
                        if (idx >= 0) next[idx] = dev else next.add(0, dev)
                        s.copy(devices = next)
                    }
                }
                "device_removed" -> {
                    val id = payload.jsonObject["device_id"]?.jsonPrimitive?.content ?: return
                    _state.update { s -> s.copy(devices = s.devices.filterNot { it.deviceId == id }) }
                }
                "universal_item_added" -> {
                    val item = NativeCore.json.decodeFromJsonElement<UniversalDropItem>(payload)
                    _state.update { s ->
                        if (s.feed.any { it.id == item.id }) s else s.copy(feed = listOf(item) + s.feed)
                    }
                }
                "universal_item_updated" -> {
                    val item = NativeCore.json.decodeFromJsonElement<UniversalDropItem>(payload)
                    _state.update { s ->
                        s.copy(feed = s.feed.map { if (it.id == item.id) item else it })
                    }
                }
                "universal_item_removed" -> {
                    val id = payload.jsonObject["item_id"]?.jsonPrimitive?.content ?: return
                    _state.update { s -> s.copy(feed = s.feed.filterNot { it.id == id }) }
                }
                "universal_feed_synced" -> {
                    viewModelScope.launch {
                        val feed = NativeCore.listUniversalFeed().getOrDefault(emptyList())
                        _state.update { it.copy(feed = feed) }
                    }
                }
                "transfer_updated" -> {
                    val tx = NativeCore.json.decodeFromJsonElement<TransferProgress>(payload)
                    _state.update { s ->
                        val next = s.transfers.toMutableList()
                        val idx = next.indexOfFirst { it.transferId == tx.transferId }
                        if (idx >= 0) next[idx] = tx else next.add(0, tx)
                        s.copy(
                            transfers = next,
                            pendingOffers = s.pendingOffers.filterNot { it.transferId == tx.transferId }
                        )
                    }
                    if (tx.status == "completed" && tx.direction == "receive" && !tx.localPath.isNullOrBlank()) {
                        try {
                            MediaScannerConnection.scanFile(
                                getApplication(),
                                arrayOf(tx.localPath),
                                null,
                                null
                            )
                        } catch (_: Throwable) {
                        }
                    }
                    if (tx.status in listOf("completed", "failed", "cancelled", "declined")) {
                        viewModelScope.launch {
                            val hist = NativeCore.listHistory().getOrDefault(emptyList())
                            _state.update { it.copy(history = hist) }
                        }
                    }
                }
                "private_offer_received" -> {
                    val offer = NativeCore.json.decodeFromJsonElement<PrivateOfferRequest>(payload)
                    _state.update { s ->
                        if (s.pendingOffers.any { it.transferId == offer.transferId }) s
                        else s.copy(pendingOffers = listOf(offer) + s.pendingOffers)
                    }
                }
                "private_text_received" -> {
                    val msg = NativeCore.json.decodeFromJsonElement<PrivateTextMsg>(payload)
                    _state.update { s ->
                        s.copy(
                            privateTexts = listOf(msg) + s.privateTexts,
                            pendingOffers = s.pendingOffers.filterNot { it.transferId == msg.transferId }
                        )
                    }
                    notify("Private message from ${msg.senderName}")
                    viewModelScope.launch {
                        val hist = NativeCore.listHistory().getOrDefault(emptyList())
                        _state.update { it.copy(history = hist) }
                    }
                }
                "pairing_requested" -> {
                    val req = NativeCore.json.decodeFromJsonElement<PairingRequestPrompt>(payload)
                    _state.update { s -> s.copy(pendingPairs = s.pendingPairs + req) }
                }
                "pairing_completed" -> {
                    val name = payload.jsonObject["device_name"]?.jsonPrimitive?.content ?: "Device"
                    notify("Paired with $name")
                }
                "settings_updated" -> {
                    val cfg = NativeCore.json.decodeFromJsonElement<AppSettings>(payload)
                    _state.update { it.copy(settings = cfg) }
                }
            }
        } catch (_: Throwable) {
        }
    }

    fun notify(msg: String) {
        _state.update { it.copy(statusBanner = msg) }
    }

    fun clearBanner() {
        _state.update { it.copy(statusBanner = null) }
    }

    fun uploadFileToBzzhr(context: Context, path: String, note: String? = null) = viewModelScope.launch {
        val file = File(path)
        val uid = "bz-${System.currentTimeMillis()}"
        bzzhrCancel = java.util.concurrent.atomic.AtomicBoolean(false)
        _state.update {
            it.copy(bzzhrUpload = BzzhrActiveUpload(uid, file.name, 0L, file.length(), 0L))
        }
        BzzhrUploader.uploadLocalFile(file, note, bzzhrCancel) { done, total, speed ->
            _state.update {
                it.copy(bzzhrUpload = BzzhrActiveUpload(uid, file.name, done, total, speed))
            }
        }.onSuccess { entry ->
            val next = (listOf(entry) + _state.value.bzzhrLinks.filterNot { it.fileId == entry.fileId }).take(100)
            BzzhrUploader.saveLinks(context, next)
            _state.update { it.copy(bzzhrUpload = null, bzzhrLinks = next) }
            val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
            cm.setPrimaryClip(android.content.ClipData.newPlainText("bzzhr link", entry.url))
            notify("bzzhr link copied: ${entry.url}")
        }.onFailure { err ->
            _state.update { it.copy(bzzhrUpload = null) }
            notify(err.message ?: "bzzhr upload failed")
        }
    }

    fun uploadUriToBzzhr(context: Context, uri: Uri, note: String? = null) = viewModelScope.launch {
        val uid = "bz-${System.currentTimeMillis()}"
        bzzhrCancel = java.util.concurrent.atomic.AtomicBoolean(false)
        _state.update {
            it.copy(bzzhrUpload = BzzhrActiveUpload(uid, "Preparing...", 0L, 0L, 0L))
        }
        BzzhrUploader.uploadUri(context, uri, note, bzzhrCancel) { name, done, total, speed ->
            _state.update {
                it.copy(bzzhrUpload = BzzhrActiveUpload(uid, name, done, total, speed))
            }
        }.onSuccess { entry ->
            val next = (listOf(entry) + _state.value.bzzhrLinks.filterNot { it.fileId == entry.fileId }).take(100)
            BzzhrUploader.saveLinks(context, next)
            _state.update { it.copy(bzzhrUpload = null, bzzhrLinks = next) }
            val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
            cm.setPrimaryClip(android.content.ClipData.newPlainText("bzzhr link", entry.url))
            notify("bzzhr link copied: ${entry.url}")
        }.onFailure { err ->
            _state.update { it.copy(bzzhrUpload = null) }
            notify(err.message ?: "bzzhr upload failed")
        }
    }

    fun cancelBzzhrUpload() {
        bzzhrCancel.set(true)
        _state.update { it.copy(bzzhrUpload = null) }
    }

    fun removeBzzhrLink(context: Context, fileId: String) {
        val next = _state.value.bzzhrLinks.filterNot { it.fileId == fileId }
        BzzhrUploader.saveLinks(context, next)
        _state.update { it.copy(bzzhrLinks = next) }
    }

    fun dropUniversalText(text: String) = viewModelScope.launch {
        NativeCore.dropUniversalText(text)
            .onSuccess {
                if (_state.value.devices.none { it.status == "connected" }) {
                    notify("Dropped locally — waiting for other devices on Wi-Fi")
                }
            }
            .onFailure { notify(it.message ?: "Drop failed") }
    }

    fun dropUniversalUris(context: Context, uris: List<Uri>) = viewModelScope.launch {
        try {
            val paths = stageUris(context, uris)
            if (paths.isNotEmpty()) {
                _state.update { s ->
                    s.copy(
                        uploadProgress = s.uploadProgress?.copy(phase = "Hashing & syncing to LAN...")
                            ?: LocalUploadProgress(
                                title = if (paths.size == 1) File(paths[0]).name else "${paths.size} files",
                                bytesDone = 0L,
                                totalBytes = 0L,
                                phase = "Hashing & syncing to LAN..."
                            )
                    )
                }
                NativeCore.dropUniversalPaths(paths)
                    .onSuccess {
                        if (_state.value.devices.none { d -> d.status == "connected" }) {
                            notify("Dropped locally — waiting for other devices on Wi-Fi")
                        } else {
                            notify("Dropped ${it.title} everywhere")
                        }
                    }
                    .onFailure { notify(it.message ?: "Drop failed") }
            }
        } finally {
            _state.update { it.copy(uploadProgress = null) }
        }
    }

    fun downloadUniversalItem(itemId: String) = viewModelScope.launch {
        NativeCore.downloadUniversalItem(itemId)
            .onSuccess { notify("Saved ${it.title}") }
            .onFailure { notify("Download failed: ${it.message}") }
    }

    fun deleteUniversalItem(itemId: String) = viewModelScope.launch {
        NativeCore.deleteUniversalItem(itemId)
    }

    fun sendPrivateText(peerIds: List<String>, text: String) = viewModelScope.launch {
        NativeCore.sendPrivateText(peerIds, text)
            .onSuccess { notify("Sent privately to ${peerIds.size} device(s)") }
            .onFailure { notify("Send failed: ${it.message}") }
    }

    fun sendPrivateUris(context: Context, peerIds: List<String>, uris: List<Uri>) = viewModelScope.launch {
        try {
            val paths = stageUris(context, uris)
            if (paths.isNotEmpty()) {
                _state.update { s ->
                    s.copy(
                        uploadProgress = s.uploadProgress?.copy(phase = "Starting private upload...")
                    )
                }
                NativeCore.sendPrivatePaths(peerIds, paths)
                    .onFailure { notify("Private send failed: ${it.message}") }
            }
        } finally {
            _state.update { it.copy(uploadProgress = null) }
        }
    }

    fun respondPrivateOffer(transferId: String, accept: Boolean) = viewModelScope.launch {
        NativeCore.respondPrivateOffer(transferId, accept)
        _state.update { s -> s.copy(pendingOffers = s.pendingOffers.filterNot { it.transferId == transferId }) }
    }

    fun cancelTransfer(transferId: String) = viewModelScope.launch {
        NativeCore.cancelTransfer(transferId)
    }

    fun retryPrivateTransfer(transferId: String) = viewModelScope.launch {
        NativeCore.retryPrivateTransfer(transferId)
    }

    fun pairQr(uri: String) = viewModelScope.launch {
        notify("Connecting via QR...")
        NativeCore.pairQr(uri)
            .onSuccess {
                refreshAll()
                notify("Paired with ${it.name}")
            }
            .onFailure { notify("QR pairing failed: ${it.message}") }
    }

    fun pairManual(address: String, pin: String?) = viewModelScope.launch {
        notify("Connecting to $address...")
        NativeCore.pairManual(address, pin)
            .onSuccess {
                refreshAll()
                notify("Connected to ${it.name}")
            }
            .onFailure { notify("Pair failed: ${it.message}") }
    }

    fun pairDevice(deviceId: String) = viewModelScope.launch {
        notify("Sending pair request...")
        NativeCore.pairDevice(deviceId)
            .onSuccess {
                refreshAll()
                notify("Paired with ${it.name}")
            }
            .onFailure { notify("Pair failed: ${it.message}") }
    }

    fun respondPair(requestId: String, accept: Boolean) = viewModelScope.launch {
        NativeCore.respondPair(requestId, accept)
        _state.update { s -> s.copy(pendingPairs = s.pendingPairs.filterNot { it.requestId == requestId }) }
        if (accept) {
            kotlinx.coroutines.delay(350)
            refreshAll()
        }
    }

    fun revokeDevice(deviceId: String) = viewModelScope.launch {
        NativeCore.revokeDevice(deviceId)
        refreshAll()
    }

    fun rotatePin() = viewModelScope.launch {
        NativeCore.rotatePin().onSuccess { info ->
            _state.update { it.copy(localInfo = info) }
            notify("Rotated pairing PIN")
        }
    }

    fun updateSettings(settings: AppSettings) = viewModelScope.launch {
        NativeCore.updateSettings(settings)
            .onSuccess { s ->
                _state.update { it.copy(settings = s) }
                notify("Settings saved")
            }
            .onFailure { notify(it.message ?: "Save failed") }
    }

    fun clearHistory() = viewModelScope.launch {
        NativeCore.clearHistory()
        _state.update { it.copy(history = emptyList()) }
    }

    fun clearUniversalFeed() = viewModelScope.launch {
        NativeCore.clearUniversalFeed()
        _state.update { it.copy(feed = emptyList()) }
    }

    private suspend fun stageUris(context: Context, uris: List<Uri>): List<String> =
        withContext(Dispatchers.IO) {
            val out = mutableListOf<String>()
            val stageDir = File(context.cacheDir, "picked_drop").apply { mkdirs() }

            val meta = uris.map { uri ->
                var name: String? = null
                var size = 0L
                context.contentResolver
                    .query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)
                    ?.use { c ->
                        if (c.moveToFirst()) {
                            name = c.getString(0)
                            if (!c.isNull(1)) size = c.getLong(1)
                        }
                    }
                Triple(uri, name ?: "file_${System.currentTimeMillis()}", size.coerceAtLeast(0L))
            }

            val grandTotal = meta.sumOf { it.third }
            val titleLabel = if (meta.size == 1) meta[0].second else "${meta.size} files"
            var copiedTotal = 0L
            val startedAt = System.currentTimeMillis()
            var lastEmit = 0L

            _state.update {
                it.copy(
                    uploadProgress = LocalUploadProgress(
                        title = titleLabel,
                        bytesDone = 0L,
                        totalBytes = grandTotal,
                        speedBps = 0L,
                        phase = "Preparing upload..."
                    )
                )
            }

            for ((uri, name, _) in meta) {
                val safe = name.replace(Regex("[\\\\/:*?\"<>|]"), "_")
                val dest = File(stageDir, safe)
                context.contentResolver.openInputStream(uri)?.use { input ->
                    FileOutputStream(dest).use { output ->
                        val buf = ByteArray(256 * 1024)
                        while (true) {
                            val n = input.read(buf)
                            if (n <= 0) break
                            output.write(buf, 0, n)
                            copiedTotal += n
                            val now = System.currentTimeMillis()
                            if (now - lastEmit >= 80 || (grandTotal > 0 && copiedTotal >= grandTotal)) {
                                lastEmit = now
                                val elapsedSec = ((now - startedAt).coerceAtLeast(1L)) / 1000.0
                                val speed = (copiedTotal / elapsedSec).toLong()
                                _state.update {
                                    it.copy(
                                        uploadProgress = LocalUploadProgress(
                                            title = name,
                                            bytesDone = copiedTotal,
                                            totalBytes = grandTotal.coerceAtLeast(copiedTotal),
                                            speedBps = speed,
                                            phase = "Preparing upload..."
                                        )
                                    )
                                }
                            }
                        }
                    }
                    out.add(dest.absolutePath)
                }
            }
            out
        }
}
