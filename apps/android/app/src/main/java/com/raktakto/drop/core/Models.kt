package com.raktakto.drop.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class ManifestFileEntry(
    @SerialName("rel_path") val relPath: String,
    val size: Long,
    @SerialName("mime_type") val mimeType: String,
    val blake3: String? = null
)

@Serializable
data class DeviceInfo(
    @SerialName("device_id") val deviceId: String,
    val name: String,
    val os: String,
    val fingerprint: String,
    @SerialName("short_fingerprint") val shortFingerprint: String,
    val addresses: List<String> = emptyList(),
    val port: Int,
    val status: String,
    val trusted: Boolean,
    @SerialName("last_seen") val lastSeen: Long,
    @SerialName("rtt_ms") val rttMs: Int? = null
)

@Serializable
data class LocalNodeInfo(
    @SerialName("device_id") val deviceId: String,
    val name: String,
    val os: String,
    val fingerprint: String,
    @SerialName("short_fingerprint") val shortFingerprint: String,
    @SerialName("local_ips") val localIps: List<String> = emptyList(),
    val port: Int,
    @SerialName("pairing_pin") val pairingPin: String,
    @SerialName("pairing_uri") val pairingUri: String,
    @SerialName("qr_svg") val qrSvg: String = ""
)

@Serializable
data class UniversalDropItem(
    val id: String,
    @SerialName("sender_id") val senderId: String,
    @SerialName("sender_name") val senderName: String,
    @SerialName("sender_os") val senderOs: String,
    val kind: String,
    val title: String,
    @SerialName("mime_type") val mimeType: String,
    @SerialName("total_size") val totalSize: Long,
    @SerialName("file_count") val fileCount: Int,
    val files: List<ManifestFileEntry> = emptyList(),
    @SerialName("text_content") val textContent: String? = null,
    @SerialName("thumbnail_data_uri") val thumbnailDataUri: String? = null,
    val blake3: String? = null,
    @SerialName("created_at") val createdAt: Long,
    @SerialName("local_path") val localPath: String? = null,
    @SerialName("available_locally") val availableLocally: Boolean = false,
    @SerialName("is_local_origin") val isLocalOrigin: Boolean = false
)

@Serializable
data class TransferProgress(
    @SerialName("transfer_id") val transferId: String,
    val channel: String,
    val direction: String,
    @SerialName("item_id") val itemId: String? = null,
    @SerialName("peer_id") val peerId: String,
    @SerialName("peer_name") val peerName: String,
    val title: String,
    val kind: String,
    val status: String,
    @SerialName("bytes_transferred") val bytesTransferred: Long,
    @SerialName("total_bytes") val totalBytes: Long,
    @SerialName("files_completed") val filesCompleted: Int,
    @SerialName("total_files") val totalFiles: Int,
    @SerialName("speed_bytes_per_sec") val speedBytesPerSec: Long,
    @SerialName("eta_seconds") val etaSeconds: Long? = null,
    @SerialName("blake3_verified") val blake3Verified: Boolean = false,
    @SerialName("blake3_hash") val blake3Hash: String? = null,
    @SerialName("local_path") val localPath: String? = null,
    val error: String? = null,
    @SerialName("created_at") val createdAt: Long,
    @SerialName("updated_at") val updatedAt: Long
)

@Serializable
data class PrivateOfferRequest(
    @SerialName("transfer_id") val transferId: String,
    @SerialName("sender_id") val senderId: String,
    @SerialName("sender_name") val senderName: String,
    @SerialName("sender_os") val senderOs: String,
    val kind: String,
    val title: String,
    @SerialName("mime_type") val mimeType: String,
    @SerialName("total_size") val totalSize: Long,
    @SerialName("file_count") val fileCount: Int,
    @SerialName("text_preview") val textPreview: String? = null,
    @SerialName("created_at") val createdAt: Long
)

@Serializable
data class PairingRequestPrompt(
    @SerialName("request_id") val requestId: String,
    @SerialName("device_id") val deviceId: String,
    @SerialName("device_name") val deviceName: String,
    val os: String,
    val fingerprint: String,
    @SerialName("short_fingerprint") val shortFingerprint: String,
    @SerialName("verification_code") val verificationCode: String,
    @SerialName("remote_addr") val remoteAddr: String
)

@Serializable
data class HistoryEntry(
    val id: String,
    val channel: String,
    val direction: String,
    @SerialName("peer_id") val peerId: String,
    @SerialName("peer_name") val peerName: String,
    val title: String,
    val kind: String,
    @SerialName("total_bytes") val totalBytes: Long,
    val status: String,
    @SerialName("blake3_hash") val blake3Hash: String? = null,
    @SerialName("blake3_verified") val blake3Verified: Boolean = false,
    @SerialName("local_path") val localPath: String? = null,
    @SerialName("text_content") val textContent: String? = null,
    val error: String? = null,
    @SerialName("avg_speed_bps") val avgSpeedBps: Long = 0,
    @SerialName("created_at") val createdAt: Long,
    @SerialName("completed_at") val completedAt: Long? = null
)

@Serializable
data class AppSettings(
    @SerialName("device_name") val deviceName: String,
    @SerialName("download_dir") val downloadDir: String,
    @SerialName("incoming_policy") val incomingPolicy: String,
    @SerialName("auto_accept_threshold_mb") val autoAcceptThresholdMb: Long = 50,
    @SerialName("auto_download_small_images") val autoDownloadSmallImages: Boolean = false,
    @SerialName("enable_mdns") val enableMdns: Boolean = true,
    @SerialName("enable_udp_beacon") val enableUdpBeacon: Boolean = true,
    @SerialName("listen_port") val listenPort: Int = 47821
)

@Serializable
data class PrivateTextMsg(
    @SerialName("transfer_id") val transferId: String,
    @SerialName("sender_id") val senderId: String,
    @SerialName("sender_name") val senderName: String,
    val text: String,
    @SerialName("created_at") val createdAt: Long
)

fun formatBytes(bytes: Long): String {
    if (bytes <= 0L) return "0 B"
    val units = arrayOf("B", "KB", "MB", "GB", "TB")
    var v = bytes.toDouble()
    var i = 0
    while (v >= 1024.0 && i < units.lastIndex) {
        v /= 1024.0
        i++
    }
    return if (i == 0) "${bytes} B" else String.format("%.1f %s", v, units[i])
}
