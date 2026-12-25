package com.raktakto.drop.ui

import android.Manifest
import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Color as AndroidColor
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import com.raktakto.drop.core.*
import com.raktakto.drop.service.DropService

class MainActivity : ComponentActivity() {
    private val vm: RaktaktoViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(AndroidColor.parseColor("#060606")),
            navigationBarStyle = SystemBarStyle.dark(AndroidColor.parseColor("#0A0A0B"))
        )
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            requestPermissions(arrayOf(android.Manifest.permission.POST_NOTIFICATIONS), 101)
        }
        DropService.start(this)

        setContent {
            RaktaktoTheme {
                RaktaktoMobileShell(vm)
            }
        }
    }

    override fun onResume() {
        super.onResume()
        vm.syncStorageAccess(this)
        vm.refreshAll()
    }
}

fun requestStorageAccess(context: Context) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
        try {
            val intent = Intent(
                Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                Uri.parse("package:${context.packageName}")
            ).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(intent)
        } catch (_: Throwable) {
            try {
                val fallback = Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION).apply {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                context.startActivity(fallback)
            } catch (_: Throwable) {
            }
        }
    } else if (context is Activity) {
        context.requestPermissions(
            arrayOf(
                Manifest.permission.WRITE_EXTERNAL_STORAGE,
                Manifest.permission.READ_EXTERNAL_STORAGE
            ),
            102
        )
    }
}

private enum class NavTab(val label: String, val icon: ImageVector) {
    Universal("Universal", Icons.Default.Public),
    Private("Private", Icons.Default.Lock),
    Devices("Devices", Icons.Default.Devices),
    History("History", Icons.Default.History),
    Settings("Settings", Icons.Default.Tune)
}

@Composable
private fun RaktaktoMobileShell(vm: RaktaktoViewModel) {
    val state by vm.state.collectAsState()
    var activeTab by remember { mutableStateOf(NavTab.Universal) }
    var showQuickQr by remember { mutableStateOf(false) }
    var previewItem by remember { mutableStateOf<UniversalDropItem?>(null) }
    val snackbarHostState = remember { SnackbarHostState() }
    val ctx = LocalContext.current

    LaunchedEffect(state.statusBanner) {
        state.statusBanner?.let { msg ->
            snackbarHostState.showSnackbar(msg, duration = SnackbarDuration.Short)
            vm.clearBanner()
        }
    }

    // Universal Drop connects automatically to every device on the same Wi-Fi (no pairing needed).
    val onlineCount = state.devices.count { it.status == "connected" }

    Scaffold(
        containerColor = CarbonCanvas,
        snackbarHost = {
            SnackbarHost(snackbarHostState) { data ->
                Box(
                    modifier = Modifier
                        .padding(horizontal = 16.dp, vertical = 10.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(CarbonElevated)
                        .border(1.dp, LineStrong, RoundedCornerShape(8.dp))
                        .padding(horizontal = 14.dp, vertical = 10.dp)
                ) {
                    Text(data.visuals.message, color = InkPrimary, fontSize = 13.sp)
                }
            }
        },
        topBar = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(CarbonRail)
                    .statusBarsPadding()
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(52.dp)
                        .padding(horizontal = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                        modifier = Modifier.weight(1f)
                    ) {
                        RaktaktoBrandMark(size = 24.dp)
                        Column {
                            Text(
                                "Raktakto Drop",
                                fontSize = 14.5.sp,
                                fontWeight = FontWeight.Bold,
                                color = InkPrimary,
                                letterSpacing = (-0.2).sp
                            )
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(5.dp)
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(6.dp)
                                        .clip(CircleShape)
                                        .background(if (onlineCount > 0) StatusGreen else InkMuted)
                                )
                                Text(
                                    text = "${state.localInfo?.localIps?.firstOrNull() ?: "LAN"} · ${if (onlineCount == 0) "scanning" else "$onlineCount online"}",
                                    fontFamily = FontFamily.Monospace,
                                    fontSize = 10.5.sp,
                                    color = InkMuted,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                        }
                    }

                    IconButton(
                        onClick = { showQuickQr = true },
                        modifier = Modifier
                            .size(34.dp)
                            .clip(RoundedCornerShape(7.dp))
                            .background(CarbonElevated)
                            .border(1.dp, LineDefault, RoundedCornerShape(7.dp))
                    ) {
                        Icon(Icons.Default.QrCode2, contentDescription = "Show QR", tint = InkPrimary, modifier = Modifier.size(18.dp))
                    }
                }
                HorizontalDivider(color = LineSubtle)
                if (!state.hasStorageAccess) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(SignalRedTint)
                            .padding(horizontal = 16.dp, vertical = 8.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                "Save to /storage/emulated/0/Raktakto Drop",
                                fontSize = 11.5.sp,
                                fontWeight = FontWeight.SemiBold,
                                color = Color.White,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            Text(
                                "Allow file access to save directly in internal storage.",
                                fontSize = 10.5.sp,
                                color = InkSecondary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                        SharpActionButton(
                            text = "Allow",
                            primary = true,
                            compact = true,
                            onClick = { requestStorageAccess(ctx) }
                        )
                    }
                    HorizontalDivider(color = SignalRedLine)
                }
                val upd = state.updateInfo
                if (upd != null && upd.updateAvailable) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(CarbonSurface)
                            .padding(horizontal = 16.dp, vertical = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = if (state.updateDownloading) {
                                        val pct = if (state.updateTotalBytes > 0) {
                                            ((state.updateDownloadBytes * 100) / state.updateTotalBytes).toInt()
                                        } else 0
                                        "Downloading v${upd.latestVersion} · $pct%"
                                    } else {
                                        "Update v${upd.latestVersion} available"
                                    },
                                    fontSize = 11.5.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    color = Color.White,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                                Text(
                                    text = if (state.updateDownloading) {
                                        "${formatBytes(state.updateDownloadBytes)} / ${formatBytes(state.updateTotalBytes)}"
                                    } else {
                                        "Current v${upd.currentVersion} · Tap to install from GitHub"
                                    },
                                    fontFamily = FontFamily.Monospace,
                                    fontSize = 10.sp,
                                    color = InkSecondary,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                            if (!state.updateDownloading) {
                                SharpActionButton(
                                    text = "Update",
                                    primary = true,
                                    compact = true,
                                    onClick = { vm.downloadAndInstallUpdate(ctx) }
                                )
                            }
                        }
                        if (state.updateDownloading && state.updateTotalBytes > 0) {
                            val pct = (state.updateDownloadBytes.toFloat() / state.updateTotalBytes.toFloat()).coerceIn(0f, 1f)
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(4.dp)
                                    .background(CarbonHover, RoundedCornerShape(2.dp))
                            ) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth(pct)
                                        .fillMaxHeight()
                                        .background(SignalRed, RoundedCornerShape(2.dp))
                                )
                            }
                        }
                    }
                    HorizontalDivider(color = LineSubtle)
                }
            }
        },
        bottomBar = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(CarbonRail)
                    .navigationBarsPadding()
            ) {
                HorizontalDivider(color = LineSubtle)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(58.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    NavTab.entries.forEach { tab ->
                        val selected = activeTab == tab
                        val hasAlert = tab == NavTab.Private && state.pendingOffers.isNotEmpty()
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxHeight()
                                .clickable { activeTab = tab },
                            horizontalAlignment = Alignment.CenterHorizontally
                        ) {
                            // Top 2dp crimson indicator bar (zero Material pill blob)
                            Box(
                                modifier = Modifier
                                    .width(26.dp)
                                    .height(2.dp)
                                    .background(if (selected) SignalRed else Color.Transparent)
                            )
                            Spacer(Modifier.weight(1f))
                            Box {
                                Icon(
                                    tab.icon,
                                    contentDescription = tab.label,
                                    tint = if (selected) SignalRedBright else InkMuted,
                                    modifier = Modifier.size(20.dp)
                                )
                                if (hasAlert) {
                                    Box(
                                        modifier = Modifier
                                            .size(7.dp)
                                            .align(Alignment.TopEnd)
                                            .clip(CircleShape)
                                            .background(SignalRed)
                                    )
                                }
                            }
                            Spacer(Modifier.height(3.dp))
                            Text(
                                text = tab.label,
                                fontSize = 10.sp,
                                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                                color = if (selected) InkPrimary else InkMuted
                            )
                            Spacer(Modifier.height(6.dp))
                        }
                    }
                }
            }
        }
    ) { padding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
        ) {
            when (activeTab) {
                NavTab.Universal -> UniversalScreen(
                    state = state,
                    vm = vm,
                    onGoDevices = { activeTab = NavTab.Devices },
                    onPreview = { previewItem = it }
                )
                NavTab.Private -> PrivateScreen(
                    state = state,
                    vm = vm,
                    onGoDevices = { activeTab = NavTab.Devices }
                )
                NavTab.Devices -> DevicesScreen(state = state, vm = vm)
                NavTab.History -> HistoryScreen(state = state, vm = vm)
                NavTab.Settings -> SettingsScreen(state = state, vm = vm)
            }
        }
    }

    // Quick QR Modal (one-tap from header)
    if (showQuickQr) {
        state.localInfo?.let { info ->
            Dialog(onDismissRequest = { showQuickQr = false }) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(14.dp))
                        .background(CarbonSurface)
                        .border(1.dp, LineStrong, RoundedCornerShape(14.dp))
                        .padding(18.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    SectionEyebrow("Pair with ${info.name}")
                    val qrBmp = remember(info.pairingUri) { QrCodeHelper.generateQrBitmap(info.pairingUri) }
                    qrBmp?.let { bmp ->
                        Image(
                            bitmap = bmp.asImageBitmap(),
                            contentDescription = "Pairing QR",
                            modifier = Modifier
                                .size(224.dp)
                                .clip(RoundedCornerShape(10.dp))
                                .background(Color.White)
                                .padding(6.dp)
                        )
                    }
                    Text(
                        "${info.localIps.firstOrNull() ?: "—"}:${info.port}",
                        fontFamily = FontFamily.Monospace,
                        fontSize = 12.sp,
                        color = InkSecondary
                    )
                    Text(
                        info.pairingPin,
                        fontFamily = FontFamily.Monospace,
                        fontSize = 24.sp,
                        fontWeight = FontWeight.ExtraBold,
                        letterSpacing = 5.sp,
                        color = Color.White
                    )
                    SharpActionButton(
                        text = "Close",
                        compact = true,
                        onClick = { showQuickQr = false },
                        modifier = Modifier.fillMaxWidth()
                    )
                }
            }
        }
    }

    // Item Preview Modal
    previewItem?.let { item ->
        Dialog(onDismissRequest = { previewItem = null }) {
            val bmp = remember(item.thumbnailDataUri) { QrCodeHelper.decodeDataUriBitmap(item.thumbnailDataUri) }
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(CarbonSurface)
                    .border(1.dp, LineStrong, RoundedCornerShape(14.dp))
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Text(item.title, fontSize = 15.sp, fontWeight = FontWeight.Bold, color = InkPrimary, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(
                    "${formatBytes(item.totalSize)} · ${item.senderName} (${item.senderOs})",
                    fontFamily = FontFamily.Monospace,
                    fontSize = 11.sp,
                    color = InkMuted
                )
                if (bmp != null) {
                    Image(
                        bitmap = bmp.asImageBitmap(),
                        contentDescription = item.title,
                        contentScale = ContentScale.Fit,
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 280.dp)
                            .clip(RoundedCornerShape(8.dp))
                    )
                }
                if (!item.textContent.isNullOrBlank()) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 240.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(CarbonCanvas)
                            .border(1.dp, LineSubtle, RoundedCornerShape(8.dp))
                            .verticalScroll(rememberScrollState())
                            .padding(12.dp)
                    ) {
                        Text(item.textContent, fontFamily = FontFamily.Monospace, fontSize = 12.sp, color = InkPrimary)
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (!item.textContent.isNullOrBlank()) {
                        SharpActionButton("Copy", primary = true, compact = true, onClick = {
                            val cm = ctx.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                            cm.setPrimaryClip(ClipData.newPlainText("Raktakto Drop", item.textContent))
                            vm.notify("Copied")
                            previewItem = null
                        })
                    } else if (!item.availableLocally) {
                        SharpActionButton("Save", primary = true, compact = true, onClick = {
                            vm.downloadUniversalItem(item.id)
                            previewItem = null
                        })
                    } else if (!item.localPath.isNullOrBlank()) {
                        SharpActionButton("Open", primary = true, compact = true, onClick = {
                            openLocalFile(ctx, item.localPath)
                            previewItem = null
                        })
                    }
                    Spacer(Modifier.weight(1f))
                    SharpActionButton("Close", compact = true, onClick = { previewItem = null })
                }
            }
        }
    }

    // Pairing approval modal
    state.pendingPairs.firstOrNull()?.let { req ->
        Dialog(onDismissRequest = { vm.respondPair(req.requestId, false) }) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(CarbonSurface)
                    .border(1.dp, SignalRedLine, RoundedCornerShape(14.dp))
                    .padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                SectionEyebrow("Pair Request")
                Column {
                    Text(req.deviceName, fontSize = 16.sp, fontWeight = FontWeight.Bold, color = Color.White)
                    Text("${req.os} · ${req.remoteAddr}", fontFamily = FontFamily.Monospace, fontSize = 11.5.sp, color = InkSecondary)
                    Text("FP ${req.shortFingerprint}", fontFamily = FontFamily.Monospace, fontSize = 11.sp, color = InkMuted)
                }
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(CarbonCanvas)
                        .border(1.dp, SignalRedLine, RoundedCornerShape(8.dp))
                        .padding(vertical = 14.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        req.verificationCode,
                        fontFamily = FontFamily.Monospace,
                        fontSize = 26.sp,
                        fontWeight = FontWeight.ExtraBold,
                        letterSpacing = 6.sp,
                        color = Color.White
                    )
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    SharpActionButton("Deny", dangerOutline = true, onClick = { vm.respondPair(req.requestId, false) }, modifier = Modifier.weight(1f))
                    SharpActionButton("Trust", primary = true, onClick = { vm.respondPair(req.requestId, true) }, modifier = Modifier.weight(1f))
                }
            }
        }
    }
}
