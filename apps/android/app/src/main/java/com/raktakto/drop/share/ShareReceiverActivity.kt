package com.raktakto.drop.share

import android.content.Intent
import android.graphics.Color as AndroidColor
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.lifecycleScope
import com.raktakto.drop.core.DeviceInfo
import com.raktakto.drop.core.NativeCore
import com.raktakto.drop.service.DropService
import com.raktakto.drop.ui.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileOutputStream

class ShareReceiverActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(AndroidColor.parseColor("#060606")),
            navigationBarStyle = SystemBarStyle.dark(AndroidColor.parseColor("#0F0F11"))
        )
        DropService.start(this)

        val sharedText = intent?.getStringExtra(Intent.EXTRA_TEXT)
        val sharedUris: List<Uri> = extractUris(intent)

        setContent {
            RaktaktoTheme {
                var onlinePeers by remember { mutableStateOf<List<DeviceInfo>>(emptyList()) }
                var selectedPeerIds by remember { mutableStateOf<Set<String>>(emptySet()) }
                var sending by remember { mutableStateOf(false) }
                var statusMsg by remember { mutableStateOf<String?>(null) }

                LaunchedEffect(Unit) {
                    NativeCore.ensureStarted(applicationContext)
                    val devs = NativeCore.listDevices().getOrDefault(emptyList())
                    onlinePeers = devs.filter { it.trusted && it.status == "connected" }
                }

                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(Color.Black.copy(alpha = 0.72f))
                        .clickable { finish() },
                    contentAlignment = Alignment.BottomCenter
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(topStart = 18.dp, topEnd = 18.dp))
                            .background(CarbonSurface)
                            .border(1.dp, LineDefault, RoundedCornerShape(topStart = 18.dp, topEnd = 18.dp))
                            .clickable(enabled = false) {}
                            .navigationBarsPadding()
                            .padding(20.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp)
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            RaktaktoBrandMark(size = 24.dp)
                            Column {
                                Text("Raktakto Drop", fontSize = 16.sp, fontWeight = FontWeight.Bold, color = Color.White)
                                Text(
                                    text = when {
                                        sharedUris.isNotEmpty() -> "${sharedUris.size} item${if (sharedUris.size == 1) "" else "s"} ready"
                                        !sharedText.isNullOrBlank() -> sharedText.take(64)
                                        else -> "Nothing selected"
                                    },
                                    fontFamily = FontFamily.Monospace,
                                    fontSize = 11.5.sp,
                                    color = InkMuted,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                        }

                        SharpActionButton(
                            text = if (sending) "Dropping..." else "Universal Drop (Everywhere)",
                            primary = true,
                            enabled = !sending && (sharedUris.isNotEmpty() || !sharedText.isNullOrBlank()),
                            onClick = {
                                sending = true
                                lifecycleScope.launch {
                                    val ok = performDrop(sharedText, sharedUris, null)
                                    sending = false
                                    if (ok) {
                                        Toast.makeText(this@ShareReceiverActivity, "Dropped everywhere", Toast.LENGTH_SHORT).show()
                                        finish()
                                    } else {
                                        statusMsg = "Could not read shared item"
                                    }
                                }
                            },
                            modifier = Modifier.fillMaxWidth()
                        )

                        if (onlinePeers.isNotEmpty()) {
                            HorizontalDivider(color = LineSubtle)
                            SectionEyebrow("Private Drop", "${selectedPeerIds.size} selected")
                            onlinePeers.forEach { dev ->
                                val selected = dev.deviceId in selectedPeerIds
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(8.dp))
                                        .background(if (selected) SignalRedTint else CarbonCanvas)
                                        .border(1.dp, if (selected) SignalRed else LineSubtle, RoundedCornerShape(8.dp))
                                        .clickable {
                                            selectedPeerIds = if (selected) selectedPeerIds - dev.deviceId else selectedPeerIds + dev.deviceId
                                        }
                                        .padding(horizontal = 12.dp, vertical = 10.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Text(dev.name, color = InkPrimary, fontWeight = FontWeight.Medium, fontSize = 13.5.sp)
                                    Box(
                                        modifier = Modifier
                                            .size(18.dp)
                                            .clip(RoundedCornerShape(4.dp))
                                            .background(if (selected) SignalRed else Color.Transparent)
                                            .border(1.5.dp, if (selected) SignalRed else LineStrong, RoundedCornerShape(4.dp)),
                                        contentAlignment = Alignment.Center
                                    ) {
                                        if (selected) Icon(Icons.Default.Check, contentDescription = null, tint = Color.White, modifier = Modifier.size(12.dp))
                                    }
                                }
                            }
                            SharpActionButton(
                                text = "Send Privately (${selectedPeerIds.size})",
                                enabled = !sending && selectedPeerIds.isNotEmpty(),
                                onClick = {
                                    sending = true
                                    lifecycleScope.launch {
                                        val ok = performDrop(sharedText, sharedUris, selectedPeerIds.toList())
                                        sending = false
                                        if (ok) {
                                            Toast.makeText(this@ShareReceiverActivity, "Sent privately", Toast.LENGTH_SHORT).show()
                                            finish()
                                        } else {
                                            statusMsg = "Private send failed"
                                        }
                                    }
                                },
                                modifier = Modifier.fillMaxWidth()
                            )
                        }

                        statusMsg?.let { Text(it, color = Color(0xFFFF6B72), fontSize = 12.sp) }

                        SharpActionButton(
                            text = "Cancel",
                            compact = true,
                            onClick = { finish() },
                            modifier = Modifier.align(Alignment.End)
                        )
                    }
                }
            }
        }
    }

    private suspend fun performDrop(text: String?, uris: List<Uri>, privatePeerIds: List<String>?): Boolean {
        return try {
            if (uris.isNotEmpty()) {
                val staged = withContext(Dispatchers.IO) { uris.mapNotNull { stageContentUri(it) } }
                if (staged.isEmpty()) return false
                if (privatePeerIds == null) NativeCore.dropUniversalPaths(staged).isSuccess
                else NativeCore.sendPrivatePaths(privatePeerIds, staged).isSuccess
            } else if (!text.isNullOrBlank()) {
                if (privatePeerIds == null) NativeCore.dropUniversalText(text).isSuccess
                else NativeCore.sendPrivateText(privatePeerIds, text).isSuccess
            } else {
                false
            }
        } catch (_: Throwable) {
            false
        }
    }

    private fun stageContentUri(uri: Uri): String? {
        val name = queryDisplayName(uri) ?: "shared_${System.currentTimeMillis()}"
        val safeName = name.replace(Regex("[\\\\/:*?\"<>|]"), "_")
        val stageDir = File(cacheDir, "shared_drop").apply { mkdirs() }
        val outFile = File(stageDir, safeName)
        contentResolver.openInputStream(uri)?.use { input ->
            FileOutputStream(outFile).use { output ->
                val buf = ByteArray(256 * 1024)
                while (true) {
                    val n = input.read(buf)
                    if (n <= 0) break
                    output.write(buf, 0, n)
                }
            }
        } ?: return null
        return outFile.absolutePath
    }

    private fun queryDisplayName(uri: Uri): String? {
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) return c.getString(0)
        }
        return uri.lastPathSegment
    }

    @Suppress("DEPRECATION")
    private fun extractUris(intent: Intent?): List<Uri> {
        if (intent == null) return emptyList()
        return when (intent.action) {
            Intent.ACTION_SEND -> {
                val u = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
                } else {
                    intent.getParcelableExtra(Intent.EXTRA_STREAM)
                }
                listOfNotNull(u)
            }
            Intent.ACTION_SEND_MULTIPLE -> {
                val list = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java)
                } else {
                    intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM)
                }
                list ?: emptyList()
            }
            else -> emptyList()
        }
    }
}
