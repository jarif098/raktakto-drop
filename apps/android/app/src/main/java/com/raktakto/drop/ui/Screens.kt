package com.raktakto.drop.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.InsertDriveFile
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import com.raktakto.drop.core.*
import java.io.File

@Composable
fun UniversalScreen(
    state: RaktaktoUiState,
    vm: RaktaktoViewModel,
    onGoDevices: () -> Unit,
    onPreview: (UniversalDropItem) -> Unit
) {
    val ctx = LocalContext.current
    var textDraft by remember { mutableStateOf("") }
    var filter by remember { mutableStateOf("all") }

    val filePicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        if (uris.isNotEmpty()) vm.dropUniversalUris(ctx, uris)
    }

    val onlineCount = state.devices.count { it.status == "connected" }
    val filtered = remember(state.feed, filter) {
        state.feed.filter { item ->
            when (filter) {
                "files" -> item.kind != "text" && item.kind != "url"
                "images" -> item.kind == "image"
                "text" -> item.kind == "text" || item.kind == "url"
                else -> true
            }
        }
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        // Architectural Carbon Drop Deck with precision corner reticles & micro-dot matrix
        item {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(CarbonSurface)
                    .border(1.dp, LineDefault, RoundedCornerShape(14.dp))
            ) {
                Box(modifier = Modifier.fillMaxWidth()) {
                    // Subtle dot-grid + corner reticles
                    Canvas(modifier = Modifier.matchParentSize()) {
                        val step = 18.dp.toPx()
                        var x = step
                        while (x < size.width) {
                            var y = step
                            while (y < size.height) {
                                drawCircle(
                                    color = Color.White.copy(alpha = 0.045f),
                                    radius = 1.dp.toPx(),
                                    center = Offset(x, y)
                                )
                                y += step
                            }
                            x += step
                        }
                        val inset = 8.dp.toPx()
                        val arm = 9.dp.toPx()
                        val stroke = 1.4.dp.toPx()
                        val tickColor = SignalRed.copy(alpha = 0.7f)
                        // Top-left & Top-right corner reticles
                        drawLine(tickColor, Offset(inset, inset), Offset(inset + arm, inset), stroke)
                        drawLine(tickColor, Offset(inset, inset), Offset(inset, inset + arm), stroke)
                        drawLine(tickColor, Offset(size.width - inset, inset), Offset(size.width - inset - arm, inset), stroke)
                        drawLine(tickColor, Offset(size.width - inset, inset), Offset(size.width - inset, inset + arm), stroke)
                    }

                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 18.dp, vertical = 18.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(7.dp)
                        ) {
                            Box(Modifier.width(12.dp).height(2.dp).background(SignalRed))
                            Text(
                                text = if (onlineCount == 0) "UNIVERSAL DROP · READY ON LAN"
                                else "UNIVERSAL DROP · $onlineCount SYNCED",
                                fontFamily = FontFamily.Monospace,
                                fontSize = 10.sp,
                                fontWeight = FontWeight.Bold,
                                letterSpacing = 0.8.sp,
                                color = InkMuted
                            )
                        }

                        Text(
                            text = "Drop anything.\nIt's everywhere.",
                            fontSize = 23.sp,
                            fontWeight = FontWeight.ExtraBold,
                            lineHeight = 27.sp,
                            letterSpacing = (-0.6).sp,
                            color = Color.White
                        )

                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            SharpActionButton(
                                text = "Files",
                                primary = true,
                                onClick = { filePicker.launch(arrayOf("*/*")) },
                                leadingIcon = {
                                    Icon(Icons.Default.UploadFile, contentDescription = null, tint = Color.White, modifier = Modifier.size(15.dp))
                                }
                            )
                            SharpActionButton(
                                text = "Paste",
                                onClick = {
                                    val cm = ctx.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                                    val clip = cm.primaryClip?.getItemAt(0)?.coerceToText(ctx)?.toString()
                                    if (!clip.isNullOrBlank()) {
                                        vm.dropUniversalText(clip)
                                        vm.notify("Dropped clipboard")
                                    } else {
                                        vm.notify("Clipboard is empty")
                                    }
                                },
                                leadingIcon = {
                                    Icon(Icons.Default.ContentPaste, contentDescription = null, tint = InkSecondary, modifier = Modifier.size(15.dp))
                                }
                            )
                        }
                    }
                }

                // Integrated bottom `>` command composer
                HorizontalDivider(color = LineSubtle)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(Color(0xFF08080A))
                        .padding(start = 14.dp, end = 8.dp, top = 7.dp, bottom = 7.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Text(">", fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold, color = SignalRed, fontSize = 14.sp)
                    Box(modifier = Modifier.weight(1f)) {
                        if (textDraft.isEmpty()) {
                            Text("Drop text, code, or link...", color = InkMuted, fontSize = 13.sp)
                        }
                        BasicTextField(
                            value = textDraft,
                            onValueChange = { textDraft = it },
                            singleLine = true,
                            textStyle = TextStyle(color = InkPrimary, fontSize = 13.sp),
                            cursorBrush = SolidColor(SignalRed),
                            modifier = Modifier.fillMaxWidth()
                        )
                    }
                    SharpActionButton(
                        text = "Drop",
                        primary = true,
                        compact = true,
                        enabled = textDraft.isNotBlank(),
                        onClick = {
                            vm.dropUniversalText(textDraft)
                            textDraft = ""
                        }
                    )
                }
            }
        }

        // Live Upload / Active Transfer Progress Bar right below the Drop Deck
        val localUpload = state.uploadProgress
        val activeUniversal = state.transfers.filter {
            it.channel == "universal" && it.status == "transferring"
        }
        if (localUpload != null) {
            item {
                val pct = if (localUpload.totalBytes > 0) {
                    (localUpload.bytesDone.toFloat() / localUpload.totalBytes.toFloat()).coerceIn(0f, 1f)
                } else 0.5f
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(CarbonSurface)
                        .border(1.dp, SignalRedLine, RoundedCornerShape(10.dp))
                        .padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(7.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        StatusChip("UPLOADING", SignalRedTint, Color(0xFFFF6B72))
                        Text(
                            localUpload.title,
                            color = InkPrimary,
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 12.5.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f)
                        )
                        if (localUpload.totalBytes > 0) {
                            Text(
                                "${(pct * 100).toInt()}%",
                                fontFamily = FontFamily.Monospace,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.Bold,
                                color = Color.White
                            )
                        }
                    }
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(5.dp)
                            .background(CarbonHover, RoundedCornerShape(3.dp))
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth(pct)
                                .fillMaxHeight()
                                .background(SignalRed, RoundedCornerShape(3.dp))
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Text(
                            if (localUpload.totalBytes > 0)
                                "${localUpload.phase} · ${formatBytes(localUpload.bytesDone)} / ${formatBytes(localUpload.totalBytes)}"
                            else localUpload.phase,
                            fontFamily = FontFamily.Monospace,
                            fontSize = 10.5.sp,
                            color = InkSecondary
                        )
                        if (localUpload.speedBps > 0) {
                            Text(
                                "${formatBytes(localUpload.speedBps)}/s",
                                fontFamily = FontFamily.Monospace,
                                fontSize = 10.5.sp,
                                color = InkMuted
                            )
                        }
                    }
                }
            }
        }
        items(activeUniversal, key = { "active-${it.transferId}" }) { tx ->
            val pct = if (tx.totalBytes > 0) {
                (tx.bytesTransferred.toFloat() / tx.totalBytes.toFloat()).coerceIn(0f, 1f)
            } else 0f
            val isUpload = tx.direction == "send"
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(CarbonSurface)
                    .border(1.dp, if (isUpload) SignalRedLine else LineDefault, RoundedCornerShape(10.dp))
                    .padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(7.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    StatusChip(
                        if (isUpload) "UPLOADING" else "DOWNLOADING",
                        if (isUpload) SignalRedTint else StatusGreenTint,
                        if (isUpload) Color(0xFFFF6B72) else StatusGreen
                    )
                    Text(
                        tx.title,
                        color = InkPrimary,
                        fontWeight = FontWeight.SemiBold,
                        fontSize = 12.5.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f)
                    )
                    Text(
                        "${(pct * 100).toInt()}%",
                        fontFamily = FontFamily.Monospace,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        color = Color.White
                    )
                }
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(5.dp)
                        .background(CarbonHover, RoundedCornerShape(3.dp))
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth(pct)
                            .fillMaxHeight()
                            .background(SignalRed, RoundedCornerShape(3.dp))
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(
                        "${if (isUpload) "To" else "From"} ${tx.peerName} · ${formatBytes(tx.bytesTransferred)} / ${formatBytes(tx.totalBytes)}",
                        fontFamily = FontFamily.Monospace,
                        fontSize = 10.5.sp,
                        color = InkSecondary
                    )
                    Text(
                        "${formatBytes(tx.speedBytesPerSec)}/s",
                        fontFamily = FontFamily.Monospace,
                        fontSize = 10.5.sp,
                        color = InkMuted
                    )
                }
            }
        }

        // Underline filter strip
        item {
            Column {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    val tabs = listOf(
                        "all" to "All (${state.feed.size})",
                        "files" to "Files",
                        "images" to "Images",
                        "text" to "Text"
                    )
                    tabs.forEach { (key, label) ->
                        val active = filter == key
                        Column(
                            modifier = Modifier
                                .clickable { filter = key }
                                .padding(horizontal = 10.dp, vertical = 6.dp),
                            horizontalAlignment = Alignment.CenterHorizontally
                        ) {
                            Text(
                                text = label,
                                fontSize = 12.5.sp,
                                fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                                color = if (active) InkPrimary else InkMuted
                            )
                            Spacer(Modifier.height(6.dp))
                            Box(
                                modifier = Modifier
                                    .width(24.dp)
                                    .height(2.dp)
                                    .background(if (active) SignalRed else Color.Transparent)
                            )
                        }
                    }
                }
                HorizontalDivider(color = LineSubtle)
            }
        }

        if (filtered.isEmpty()) {
            item {
                QuietEmptyBlock(
                    title = if (state.feed.isEmpty()) "Nothing in the feed yet" else "No matching items",
                    subtitle = if (onlineCount == 0) "Open Raktakto Drop on another device on the same Wi-Fi — syncs automatically."
                    else "Drops from any device on your Wi-Fi appear here automatically."
                )
            }
        } else {
            items(filtered, key = { it.id }) { item ->
                val activeTx = state.transfers.firstOrNull {
                    it.channel == "universal" && it.itemId == item.id && it.status == "transferring"
                }
                UniversalRowCard(item, activeTx, ctx, vm, onPreview)
            }
        }
    }
}

@Composable
private fun UniversalRowCard(
    item: UniversalDropItem,
    activeTx: TransferProgress?,
    ctx: Context,
    vm: RaktaktoViewModel,
    onPreview: (UniversalDropItem) -> Unit
) {
    val thumbBmp = remember(item.thumbnailDataUri) { QrCodeHelper.decodeDataUriBitmap(item.thumbnailDataUri) }
    val isText = item.kind == "text" || item.kind == "url"

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(10.dp))
            .background(CarbonSurface)
            .border(1.dp, LineSubtle, RoundedCornerShape(10.dp))
            .clickable { onPreview(item) }
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(9.dp)
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(RoundedCornerShape(7.dp))
                    .background(CarbonCanvas)
                    .border(1.dp, LineDefault, RoundedCornerShape(7.dp)),
                contentAlignment = Alignment.Center
            ) {
                if (thumbBmp != null) {
                    Image(
                        bitmap = thumbBmp.asImageBitmap(),
                        contentDescription = item.title,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier.fillMaxSize()
                    )
                } else {
                    val icon = when (item.kind) {
                        "image" -> Icons.Default.Image
                        "video" -> Icons.Default.Movie
                        "audio" -> Icons.Default.MusicNote
                        "folder" -> Icons.Default.Folder
                        "url" -> Icons.Default.Link
                        "text" -> Icons.Default.Description
                        else -> Icons.AutoMirrored.Filled.InsertDriveFile
                    }
                    Icon(icon, contentDescription = null, tint = InkSecondary, modifier = Modifier.size(19.dp))
                }
            }

            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(
                        text = item.title,
                        color = InkPrimary,
                        fontSize = 13.5.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false)
                    )
                    if (item.availableLocally && !isText) {
                        StatusChip("LOCAL", StatusGreenTint, StatusGreen)
                    }
                }
                Text(
                    text = "${formatBytes(item.totalSize)} · ${item.senderName} (${item.senderOs})",
                    fontFamily = FontFamily.Monospace,
                    fontSize = 11.sp,
                    color = InkMuted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }

        if (isText && !item.textContent.isNullOrBlank()) {
            Text(
                text = item.textContent,
                color = InkSecondary,
                fontSize = 12.5.sp,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis
            )
        }

        if (activeTx != null && activeTx.totalBytes > 0) {
            val pct = (activeTx.bytesTransferred.toFloat() / activeTx.totalBytes.toFloat()).coerceIn(0f, 1f)
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(3.dp)
                        .background(CarbonHover, RoundedCornerShape(2.dp))
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth(pct)
                            .fillMaxHeight()
                            .background(SignalRed, RoundedCornerShape(2.dp))
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(
                        "${formatBytes(activeTx.bytesTransferred)} / ${formatBytes(activeTx.totalBytes)}",
                        fontFamily = FontFamily.Monospace,
                        fontSize = 10.5.sp,
                        color = InkSecondary
                    )
                    Text(
                        "${formatBytes(activeTx.speedBytesPerSec)}/s",
                        fontFamily = FontFamily.Monospace,
                        fontSize = 10.5.sp,
                        color = InkMuted
                    )
                }
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            if (activeTx != null) {
                SharpActionButton(
                    text = "Cancel",
                    dangerOutline = true,
                    compact = true,
                    onClick = { vm.cancelTransfer(activeTx.transferId) }
                )
            } else if (isText) {
                SharpActionButton(
                    text = "Copy",
                    compact = true,
                    onClick = {
                        val cm = ctx.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                        cm.setPrimaryClip(ClipData.newPlainText("Raktakto Drop", item.textContent ?: item.title))
                        vm.notify("Copied")
                    }
                )
            } else if (!item.availableLocally) {
                SharpActionButton(
                    text = "Save",
                    primary = true,
                    compact = true,
                    onClick = { vm.downloadUniversalItem(item.id) }
                )
            } else if (!item.localPath.isNullOrBlank()) {
                SharpActionButton(
                    text = "Open",
                    compact = true,
                    onClick = { openLocalFile(ctx, item.localPath) }
                )
            }

            if (item.blake3 != null) {
                StatusChip("BLAKE3", CarbonElevated, InkMuted)
            }

            Spacer(Modifier.weight(1f))

            IconButton(
                onClick = { vm.deleteUniversalItem(item.id) },
                modifier = Modifier.size(28.dp)
            ) {
                Icon(Icons.Default.DeleteOutline, contentDescription = "Delete", tint = InkMuted, modifier = Modifier.size(16.dp))
            }
        }
    }
}

@Composable
fun PrivateScreen(
    state: RaktaktoUiState,
    vm: RaktaktoViewModel,
    onGoDevices: () -> Unit
) {
    val ctx = LocalContext.current
    var selectedIds by remember { mutableStateOf(setOf<String>()) }
    var textDraft by remember { mutableStateOf("") }
    val online = state.devices.filter { it.trusted && it.status == "connected" }

    val filePicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        if (uris.isNotEmpty() && selectedIds.isNotEmpty()) {
            vm.sendPrivateUris(ctx, selectedIds.toList(), uris)
        }
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column {
                    Text("Private Drop", fontSize = 19.sp, fontWeight = FontWeight.Bold, color = InkPrimary)
                    Text("Requires pairing. Never shown in Universal Drop.", fontSize = 12.sp, color = InkMuted)
                }
                StatusChip("ISOLATED", SignalRedTint, Color(0xFFFF6B72))
            }
        }

        // Incoming offers queue
        if (state.pendingOffers.isNotEmpty()) {
            items(state.pendingOffers, key = { it.transferId }) { offer ->
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(SignalRedTint)
                        .border(1.dp, SignalRedLine, RoundedCornerShape(10.dp))
                        .padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    SectionEyebrow("Incoming Request", formatBytes(offer.totalSize))
                    Text(offer.title, color = Color.White, fontWeight = FontWeight.Bold, fontSize = 14.sp)
                    Text("From ${offer.senderName} (${offer.senderOs})", color = InkSecondary, fontSize = 12.sp)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        SharpActionButton(
                            text = "Accept",
                            primary = true,
                            compact = true,
                            onClick = { vm.respondPrivateOffer(offer.transferId, true) }
                        )
                        SharpActionButton(
                            text = "Decline",
                            compact = true,
                            onClick = { vm.respondPrivateOffer(offer.transferId, false) }
                        )
                    }
                }
            }
        }

        // Recipients selector card
        item {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(CarbonSurface)
                    .border(1.dp, LineSubtle, RoundedCornerShape(10.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                SectionEyebrow("Recipients", "${selectedIds.size} selected")
                if (online.isEmpty()) {
                    QuietEmptyBlock(
                        title = "No paired devices online",
                        subtitle = "Pair a device first to send privately.",
                        actionLabel = "Open Devices",
                        onAction = onGoDevices
                    )
                } else {
                    online.forEach { dev ->
                        val sel = dev.deviceId in selectedIds
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(8.dp))
                                .background(if (sel) SignalRedTint else CarbonCanvas)
                                .border(1.dp, if (sel) SignalRed else LineSubtle, RoundedCornerShape(8.dp))
                                .clickable {
                                    selectedIds = if (sel) selectedIds - dev.deviceId else selectedIds + dev.deviceId
                                }
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(dev.name, color = InkPrimary, fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp)
                                Text(
                                    "${dev.os} · ${dev.addresses.firstOrNull() ?: ""}",
                                    fontFamily = FontFamily.Monospace,
                                    fontSize = 11.sp,
                                    color = InkMuted
                                )
                            }
                            Box(
                                modifier = Modifier
                                    .size(18.dp)
                                    .clip(RoundedCornerShape(4.dp))
                                    .background(if (sel) SignalRed else Color.Transparent)
                                    .border(1.5.dp, if (sel) SignalRed else LineStrong, RoundedCornerShape(4.dp)),
                                contentAlignment = Alignment.Center
                            ) {
                                if (sel) Icon(Icons.Default.Check, contentDescription = null, tint = Color.White, modifier = Modifier.size(12.dp))
                            }
                        }
                    }

                    Spacer(Modifier.height(2.dp))
                    SharpActionButton(
                        text = "Send Files Privately",
                        primary = true,
                        enabled = selectedIds.isNotEmpty(),
                        onClick = { filePicker.launch(arrayOf("*/*")) },
                        modifier = Modifier.fillMaxWidth(),
                        leadingIcon = {
                            Icon(Icons.Default.UploadFile, contentDescription = null, tint = Color.White, modifier = Modifier.size(15.dp))
                        }
                    )

                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(8.dp))
                            .background(CarbonCanvas)
                            .border(1.dp, LineDefault, RoundedCornerShape(8.dp))
                            .padding(start = 12.dp, end = 6.dp, top = 5.dp, bottom = 5.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Box(modifier = Modifier.weight(1f)) {
                            if (textDraft.isEmpty()) {
                                Text("Private message...", color = InkMuted, fontSize = 13.sp)
                            }
                            BasicTextField(
                                value = textDraft,
                                onValueChange = { textDraft = it },
                                singleLine = true,
                                textStyle = TextStyle(color = InkPrimary, fontSize = 13.sp),
                                cursorBrush = SolidColor(SignalRed),
                                modifier = Modifier.fillMaxWidth()
                            )
                        }
                        SharpActionButton(
                            text = "Send",
                            primary = true,
                            compact = true,
                            enabled = selectedIds.isNotEmpty() && textDraft.isNotBlank(),
                            onClick = {
                                vm.sendPrivateText(selectedIds.toList(), textDraft)
                                textDraft = ""
                            }
                        )
                    }
                }
            }
        }

        // Private received messages
        if (state.privateTexts.isNotEmpty()) {
            items(state.privateTexts, key = { it.transferId }) { msg ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(CarbonSurface)
                        .border(1.dp, LineSubtle, RoundedCornerShape(10.dp))
                        .padding(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        Text(msg.senderName, fontFamily = FontFamily.Monospace, fontSize = 11.sp, color = SignalRedBright)
                        Text(msg.text, color = InkPrimary, fontSize = 13.sp)
                    }
                    SharpActionButton(
                        text = "Copy",
                        compact = true,
                        onClick = {
                            val cm = ctx.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                            cm.setPrimaryClip(ClipData.newPlainText("Private Drop", msg.text))
                            vm.notify("Copied")
                        }
                    )
                }
            }
        }

        // Active & recent private transfers
        items(state.transfers.filter { it.channel == "private" }, key = { it.transferId }) { tx ->
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(CarbonSurface)
                    .border(1.dp, LineSubtle, RoundedCornerShape(10.dp))
                    .padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    StatusChip(
                        if (tx.direction == "send") "OUT" else "IN",
                        if (tx.direction == "send") SignalRedTint else StatusGreenTint,
                        if (tx.direction == "send") Color(0xFFFF6B72) else StatusGreen
                    )
                    Text(tx.title, color = InkPrimary, fontWeight = FontWeight.SemiBold, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                    StatusChip(tx.status.replace("_", " ").uppercase())
                }
                Text(
                    "${tx.peerName} · ${formatBytes(tx.totalBytes)}",
                    fontFamily = FontFamily.Monospace,
                    fontSize = 11.sp,
                    color = InkMuted
                )
                if (tx.status == "transferring" && tx.totalBytes > 0) {
                    val pct = (tx.bytesTransferred.toFloat() / tx.totalBytes.toFloat()).coerceIn(0f, 1f)
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .height(5.dp)
                                .background(CarbonHover, RoundedCornerShape(3.dp))
                        ) {
                            Box(
                                Modifier
                                    .fillMaxWidth(pct)
                                    .fillMaxHeight()
                                    .background(SignalRed, RoundedCornerShape(3.dp))
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text(
                                "${formatBytes(tx.bytesTransferred)} / ${formatBytes(tx.totalBytes)} (${(pct * 100).toInt()}%)",
                                fontFamily = FontFamily.Monospace,
                                fontSize = 10.5.sp,
                                color = InkSecondary
                            )
                            Text(
                                "${formatBytes(tx.speedBytesPerSec)}/s",
                                fontFamily = FontFamily.Monospace,
                                fontSize = 10.5.sp,
                                color = InkMuted
                            )
                        }
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (tx.status == "transferring" || tx.status == "pending_approval") {
                        SharpActionButton("Cancel", dangerOutline = true, compact = true, onClick = { vm.cancelTransfer(tx.transferId) })
                    }
                    if (tx.direction == "send" && tx.status in listOf("failed", "cancelled", "declined")) {
                        SharpActionButton("Retry", compact = true, onClick = { vm.retryPrivateTransfer(tx.transferId) })
                    }
                }
            }
        }
    }
}

@Composable
fun DevicesScreen(state: RaktaktoUiState, vm: RaktaktoViewModel) {
    var manualIp by remember { mutableStateOf("") }
    var manualPin by remember { mutableStateOf("") }
    var showQr by remember { mutableStateOf(false) }

    val qrScanner = rememberLauncherForActivityResult(ScanContract()) { result ->
        result.contents?.let { uri -> vm.pairQr(uri) }
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column {
                    Text("Devices", fontSize = 19.sp, fontWeight = FontWeight.Bold, color = InkPrimary)
                    Text("Local network discovery and pairing.", fontSize = 12.sp, color = InkMuted)
                }
                SharpActionButton(
                    text = "Scan QR",
                    primary = true,
                    compact = true,
                    onClick = {
                        val opts = ScanOptions().apply {
                            setPrompt("Point at Raktakto Drop QR")
                            setBeepEnabled(false)
                            setOrientationLocked(false)
                        }
                        qrScanner.launch(opts)
                    },
                    leadingIcon = {
                        Icon(Icons.Default.QrCodeScanner, contentDescription = null, tint = Color.White, modifier = Modifier.size(14.dp))
                    }
                )
            }
        }

        // This device identity card
        state.localInfo?.let { info ->
            item {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(CarbonSurface)
                        .border(1.dp, LineDefault, RoundedCornerShape(10.dp))
                        .padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column {
                            SectionEyebrow("This Device")
                            Spacer(Modifier.height(2.dp))
                            Text(info.name, fontSize = 16.sp, fontWeight = FontWeight.Bold, color = Color.White)
                            Text(
                                "${info.localIps.firstOrNull() ?: "—"}:${info.port} · FP ${info.shortFingerprint}",
                                fontFamily = FontFamily.Monospace,
                                fontSize = 11.sp,
                                color = InkMuted
                            )
                        }
                        IconButton(onClick = { vm.rotatePin() }, modifier = Modifier.size(32.dp)) {
                            Icon(Icons.Default.Refresh, contentDescription = "Rotate PIN", tint = InkSecondary, modifier = Modifier.size(17.dp))
                        }
                    }

                    HorizontalDivider(color = LineSubtle)

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column {
                            Text("PAIRING PIN", fontFamily = FontFamily.Monospace, fontSize = 10.sp, color = InkMuted)
                            Text(
                                info.pairingPin,
                                fontFamily = FontFamily.Monospace,
                                fontSize = 22.sp,
                                fontWeight = FontWeight.ExtraBold,
                                letterSpacing = 4.sp,
                                color = Color.White
                            )
                        }
                        SharpActionButton(
                            text = if (showQr) "Hide QR" else "Show QR",
                            compact = true,
                            onClick = { showQr = !showQr }
                        )
                    }

                    if (showQr) {
                        val qrBmp = remember(info.pairingUri) { QrCodeHelper.generateQrBitmap(info.pairingUri) }
                        qrBmp?.let { bmp ->
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(top = 4.dp),
                                contentAlignment = Alignment.Center
                            ) {
                                Image(
                                    bitmap = bmp.asImageBitmap(),
                                    contentDescription = "Pairing QR",
                                    modifier = Modifier
                                        .size(204.dp)
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(Color.White)
                                        .padding(6.dp)
                                )
                            }
                        }
                    }
                }
            }
        }

        // Direct IP connect
        item {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(CarbonSurface)
                    .border(1.dp, LineSubtle, RoundedCornerShape(10.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                SectionEyebrow("Direct Connect")
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    CompactCarbonInput(
                        value = manualIp,
                        onValueChange = { manualIp = it },
                        placeholder = "192.168.10.x:47821",
                        mono = true,
                        modifier = Modifier.weight(1.5f)
                    )
                    CompactCarbonInput(
                        value = manualPin,
                        onValueChange = { manualPin = it },
                        placeholder = "PIN",
                        mono = true,
                        modifier = Modifier.weight(0.7f)
                    )
                }
                SharpActionButton(
                    text = "Connect & Pair",
                    primary = true,
                    enabled = manualIp.isNotBlank(),
                    onClick = {
                        vm.pairManual(manualIp.trim(), manualPin.trim().ifEmpty { null })
                        manualIp = ""
                        manualPin = ""
                    },
                    modifier = Modifier.fillMaxWidth()
                )
            }
        }

        // Discovered & trusted peers
        if (state.devices.isEmpty()) {
            item {
                QuietEmptyBlock(
                    title = "Listening on Wi-Fi",
                    subtitle = "Open Raktakto Drop on another device, or tap Scan QR."
                )
            }
        } else {
            item { SectionEyebrow("Network Peers", "${state.devices.size}") }
            items(state.devices, key = { it.deviceId }) { dev ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(CarbonSurface)
                        .border(1.dp, LineSubtle, RoundedCornerShape(10.dp))
                        .padding(12.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Box(
                        modifier = Modifier
                            .size(38.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(CarbonCanvas)
                            .border(1.dp, LineDefault, RoundedCornerShape(8.dp)),
                        contentAlignment = Alignment.Center
                    ) {
                        val icon = when (dev.os) {
                            "android", "ios" -> Icons.Default.Smartphone
                            else -> Icons.Default.Computer
                        }
                        Icon(
                            icon,
                            contentDescription = null,
                            tint = if (dev.status == "connected") SignalRedBright else InkMuted,
                            modifier = Modifier.size(18.dp)
                        )
                    }

                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                            Text(dev.name, color = InkPrimary, fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            StatusChip(
                                dev.status.uppercase(),
                                when (dev.status) {
                                    "connected" -> StatusGreenTint
                                    "discovered" -> StatusAmberTint
                                    else -> CarbonHover
                                },
                                when (dev.status) {
                                    "connected" -> StatusGreen
                                    "discovered" -> StatusAmber
                                    else -> InkMuted
                                }
                            )
                        }
                        Text(
                            "${dev.addresses.firstOrNull() ?: "—"}:${dev.port} · ${dev.shortFingerprint}",
                            fontFamily = FontFamily.Monospace,
                            fontSize = 10.5.sp,
                            color = InkMuted,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }

                    if (dev.trusted) {
                        SharpActionButton("Revoke", dangerOutline = true, compact = true, onClick = { vm.revokeDevice(dev.deviceId) })
                    } else {
                        SharpActionButton("Pair Private", primary = true, compact = true, onClick = { vm.pairDevice(dev.deviceId) })
                    }
                }
            }
        }
    }
}

@Composable
fun HistoryScreen(state: RaktaktoUiState, vm: RaktaktoViewModel) {
    val ctx = LocalContext.current
    var channel by remember { mutableStateOf("all") }
    val filtered = remember(state.history, channel) {
        if (channel == "all") state.history else state.history.filter { it.channel == channel }
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column {
                    Text("Transfer History", fontSize = 19.sp, fontWeight = FontWeight.Bold, color = InkPrimary)
                    Text("Completed and active transfers.", fontSize = 12.sp, color = InkMuted)
                }
                if (state.history.isNotEmpty()) {
                    SharpActionButton("Clear", dangerOutline = true, compact = true, onClick = { vm.clearHistory() })
                }
            }
        }

        item {
            Column {
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    listOf("all" to "All", "universal" to "Universal", "private" to "Private").forEach { (k, label) ->
                        val active = channel == k
                        Column(
                            modifier = Modifier
                                .clickable { channel = k }
                                .padding(horizontal = 10.dp, vertical = 6.dp),
                            horizontalAlignment = Alignment.CenterHorizontally
                        ) {
                            Text(label, fontSize = 12.5.sp, fontWeight = if (active) FontWeight.Bold else FontWeight.Medium, color = if (active) InkPrimary else InkMuted)
                            Spacer(Modifier.height(6.dp))
                            Box(Modifier.width(24.dp).height(2.dp).background(if (active) SignalRed else Color.Transparent))
                        }
                    }
                }
                HorizontalDivider(color = LineSubtle)
            }
        }

        if (filtered.isEmpty()) {
            item {
                QuietEmptyBlock(
                    title = "No transfers recorded",
                    subtitle = "Downloads and private sends appear here with BLAKE3 status."
                )
            }
        } else {
            items(filtered, key = { it.id }) { h ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(CarbonSurface)
                        .border(1.dp, LineSubtle, RoundedCornerShape(10.dp))
                        .padding(12.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Icon(
                        if (h.direction == "send") Icons.Default.NorthEast else Icons.Default.SouthWest,
                        contentDescription = null,
                        tint = if (h.direction == "send") SignalRedBright else StatusGreen,
                        modifier = Modifier.size(16.dp)
                    )
                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                            Text(h.title, color = InkPrimary, fontWeight = FontWeight.SemiBold, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                            StatusChip(h.channel.uppercase(), if (h.channel == "private") SignalRedTint else CarbonHover, if (h.channel == "private") Color(0xFFFF6B72) else InkSecondary)
                        }
                        Text(
                            "${h.peerName} · ${formatBytes(h.totalBytes)} · ${h.status}" + if (h.blake3Verified) " · BLAKE3" else "",
                            fontFamily = FontFamily.Monospace,
                            fontSize = 10.5.sp,
                            color = InkMuted
                        )
                    }
                    if (!h.localPath.isNullOrBlank() && h.status == "completed") {
                        SharpActionButton("Open", compact = true, onClick = { openLocalFile(ctx, h.localPath) })
                    }
                }
            }
        }
    }
}

@Composable
fun SettingsScreen(state: RaktaktoUiState, vm: RaktaktoViewModel) {
    val ctx = LocalContext.current
    val cfg = state.settings ?: return
    var name by remember(cfg) { mutableStateOf(cfg.deviceName) }
    var downloadDir by remember(cfg) { mutableStateOf(cfg.downloadDir) }
    var policy by remember(cfg) { mutableStateOf(cfg.incomingPolicy) }
    var mdns by remember(cfg) { mutableStateOf(cfg.enableMdns) }
    var udp by remember(cfg) { mutableStateOf(cfg.enableUdpBeacon) }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column {
                    Text("Settings", fontSize = 19.sp, fontWeight = FontWeight.Bold, color = InkPrimary)
                    Text("Device, storage, and transfer rules.", fontSize = 12.sp, color = InkMuted)
                }
                SharpActionButton(
                    text = "Save",
                    primary = true,
                    compact = true,
                    onClick = {
                        vm.updateSettings(
                            cfg.copy(
                                deviceName = name.trim().ifEmpty { cfg.deviceName },
                                downloadDir = downloadDir.trim().ifEmpty { cfg.downloadDir },
                                incomingPolicy = policy,
                                enableMdns = mdns,
                                enableUdpBeacon = udp
                            )
                        )
                    }
                )
            }
        }

        // Device name
        item {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(CarbonSurface)
                    .border(1.dp, LineSubtle, RoundedCornerShape(10.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                SectionEyebrow("Device Name")
                CompactCarbonInput(value = name, onValueChange = { name = it }, placeholder = "Device name")
            }
        }

        // Save location
        item {
            val publicPath = remember { NativeCore.publicDownloadDir().absolutePath }
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(CarbonSurface)
                    .border(1.dp, LineSubtle, RoundedCornerShape(10.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    SectionEyebrow("Save Folder")
                    StatusChip(
                        if (state.hasStorageAccess) "GRANTED" else "NEEDS ACCESS",
                        if (state.hasStorageAccess) StatusGreenTint else SignalRedTint,
                        if (state.hasStorageAccess) StatusGreen else Color(0xFFFF6B72)
                    )
                }
                CompactCarbonInput(
                    value = downloadDir,
                    onValueChange = { downloadDir = it },
                    placeholder = publicPath,
                    mono = true
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (!state.hasStorageAccess) {
                        SharpActionButton(
                            text = "Allow Storage",
                            primary = true,
                            compact = true,
                            onClick = { requestStorageAccess(ctx) }
                        )
                    }
                    if (downloadDir != publicPath) {
                        SharpActionButton(
                            text = "Use /Raktakto Drop",
                            compact = true,
                            onClick = { downloadDir = publicPath }
                        )
                    }
                }
            }
        }

        // Incoming private policy
        item {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(CarbonSurface)
                    .border(1.dp, LineSubtle, RoundedCornerShape(10.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                SectionEyebrow("Incoming Private Transfers")
                val policies = listOf(
                    "always_ask" to "Always ask",
                    "auto_accept_trusted" to "Auto-accept from trusted devices",
                    "reject_all" to "Reject all"
                )
                policies.forEach { (key, label) ->
                    val selected = policy == key
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(7.dp))
                            .background(if (selected) SignalRedTint else CarbonCanvas)
                            .border(1.dp, if (selected) SignalRed else LineSubtle, RoundedCornerShape(7.dp))
                            .clickable { policy = key }
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(label, color = if (selected) Color.White else InkSecondary, fontSize = 13.sp, fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal)
                        Box(
                            modifier = Modifier
                                .size(10.dp)
                                .clip(CircleShape)
                                .background(if (selected) SignalRed else Color.Transparent)
                                .border(1.5.dp, if (selected) SignalRed else LineStrong, CircleShape)
                        )
                    }
                }
            }
        }

        // Discovery toggles
        item {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(CarbonSurface)
                    .border(1.dp, LineSubtle, RoundedCornerShape(10.dp))
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("mDNS Discovery", color = InkPrimary, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                        Text("_raktakto-drop._udp.local.", fontFamily = FontFamily.Monospace, fontSize = 11.sp, color = InkMuted)
                    }
                    CarbonToggle(checked = mdns, onToggle = { mdns = !mdns })
                }
                HorizontalDivider(color = LineSubtle)
                Row(
                    modifier = Modifier.fillMaxWidth().padding(14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("UDP LAN Broadcast", color = InkPrimary, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                        Text("Fallback when multicast is blocked.", fontSize = 11.5.sp, color = InkMuted)
                    }
                    CarbonToggle(checked = udp, onToggle = { udp = !udp })
                }
            }
        }

        // Identity & cleanup
        state.localInfo?.let { info ->
            item {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(CarbonSurface)
                        .border(1.dp, LineSubtle, RoundedCornerShape(10.dp))
                        .padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    SectionEyebrow("Certificate Fingerprint (Ed25519 · BLAKE3)")
                    Text(info.fingerprint, fontFamily = FontFamily.Monospace, fontSize = 11.sp, color = InkSecondary)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        SharpActionButton("Rotate PIN", compact = true, onClick = { vm.rotatePin() })
                        SharpActionButton("Clear Feed", dangerOutline = true, compact = true, onClick = { vm.clearUniversalFeed() })
                    }
                }
            }
        }

        // App Updates (GitHub Releases)
        item {
            val currentVer = remember { UpdateChecker.currentVersionName(ctx) }
            val upd = state.updateInfo
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(CarbonSurface)
                    .border(1.dp, LineSubtle, RoundedCornerShape(10.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                SectionEyebrow("App Updates · v$currentVer")
                Text(
                    text = when {
                        state.updateDownloading -> "Downloading v${upd?.latestVersion}… ${formatBytes(state.updateDownloadBytes)} / ${formatBytes(state.updateTotalBytes)}"
                        upd?.updateAvailable == true -> "v${upd.latestVersion} is ready to install from GitHub Releases."
                        else -> "Checks GitHub Releases (jarif098/raktakto-drop) automatically."
                    },
                    fontSize = 12.sp,
                    color = InkSecondary
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (upd?.updateAvailable == true && !state.updateDownloading) {
                        SharpActionButton(
                            text = "Install v${upd.latestVersion}",
                            primary = true,
                            compact = true,
                            onClick = { vm.downloadAndInstallUpdate(ctx) }
                        )
                    }
                    SharpActionButton(
                        text = if (state.checkingUpdate) "Checking..." else "Check for Updates",
                        compact = true,
                        enabled = !state.checkingUpdate && !state.updateDownloading,
                        onClick = { vm.checkForUpdates(manual = true) }
                    )
                }
            }
        }
    }
}

@Composable
fun CompactCarbonInput(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    mono: Boolean = false
) {
    Box(
        modifier = modifier
            .height(38.dp)
            .clip(RoundedCornerShape(7.dp))
            .background(CarbonCanvas)
            .border(1.dp, LineDefault, RoundedCornerShape(7.dp))
            .padding(horizontal = 11.dp),
        contentAlignment = Alignment.CenterStart
    ) {
        if (value.isEmpty()) {
            Text(
                text = placeholder,
                color = InkMuted,
                fontSize = 12.5.sp,
                fontFamily = if (mono) FontFamily.Monospace else FontFamily.Default
            )
        }
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            singleLine = true,
            textStyle = TextStyle(
                color = InkPrimary,
                fontSize = 13.sp,
                fontFamily = if (mono) FontFamily.Monospace else FontFamily.Default
            ),
            cursorBrush = SolidColor(SignalRed),
            modifier = Modifier.fillMaxWidth()
        )
    }
}

fun openLocalFile(ctx: Context, path: String) {
    try {
        val file = File(path)
        if (!file.exists()) return
        val uri = FileProvider.getUriForFile(ctx, "${ctx.packageName}.fileprovider", file)
        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "*/*")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        ctx.startActivity(Intent.createChooser(intent, "Open with"))
    } catch (_: Throwable) {
    }
}
