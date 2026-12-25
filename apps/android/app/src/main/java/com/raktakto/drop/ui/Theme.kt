package com.raktakto.drop.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

// Tactical Matte Charcoal + Volt Lime / Emerald / Amber Operations Palette
val CarbonCanvas = Color(0xFF0F100F)
val CarbonRail = Color(0xFF131413)
val CarbonSurface = Color(0xFF171817)
val CarbonElevated = Color(0xFF202220)
val CarbonHover = Color(0xFF282B28)
val CarbonWell = Color(0xFF0C0D0C)

val LineSubtle = Color(0x12FFFFFF)
val LineDefault = Color(0x1CFFFFFF)
val LineStrong = Color(0x2DFFFFFF)

val VoltLime = Color(0xFFE2F870)
val VoltLimeDim = Color(0xFFB8D94B)
val VoltLimeTint = Color(0x1FE2F870)
val VoltLimeLine = Color(0x55E2F870)

val WhitePill = Color(0xFFF4F4F2)
val WhitePillInk = Color(0xFF111211)

val StatusGreen = Color(0xFF4ADE80)
val StatusGreenSolid = Color(0xFF3CCB6E)
val StatusGreenTint = Color(0x224ADE80)

val StatusAmber = Color(0xFFF59E0B)
val StatusAmberTint = Color(0x1CF59E0B)
val StatusAmberLine = Color(0x4DF59E0B)

val AlertCoral = Color(0xFFE5484D)
val AlertCoralTint = Color(0x22E5484D)
val AlertCoralLine = Color(0x60E5484D)

// Semantic aliases so all existing screens stay source-compatible
val SignalRed = VoltLime
val SignalRedBright = VoltLime
val SignalRedTint = StatusAmberTint
val SignalRedLine = StatusAmberLine

val InkPrimary = Color(0xFFF2F3F1)
val InkSecondary = Color(0xFFA5A8A3)
val InkMuted = Color(0xFF6F736E)
val InkFaint = Color(0xFF4B4F4A)

// Backwards-compatible aliases
val ObsidianBg = CarbonCanvas
val ObsidianSurface = CarbonSurface
val ObsidianSurface2 = CarbonElevated
val Crimson = VoltLime
val CrimsonBright = VoltLime
val TextPrimary = InkPrimary
val TextSecondary = InkSecondary
val Emerald = StatusGreen

private val RaktaktoDarkScheme = darkColorScheme(
    primary = VoltLime,
    onPrimary = WhitePillInk,
    secondary = StatusGreen,
    background = CarbonCanvas,
    surface = CarbonSurface,
    surfaceVariant = CarbonElevated,
    onBackground = InkPrimary,
    onSurface = InkPrimary,
    onSurfaceVariant = InkSecondary,
    outline = LineDefault,
    error = AlertCoral
)

@Composable
fun RaktaktoTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = RaktaktoDarkScheme,
        content = content
    )
}

/** Custom geometric Raktakto Drop bisected-droplet mark in Volt Lime. */
@Composable
fun RaktaktoBrandMark(size: Dp = 24.dp) {
    Canvas(modifier = Modifier.size(size)) {
        val w = this.size.width
        val h = this.size.height
        val drop = Path().apply {
            moveTo(w * 0.50f, h * 0.10f)
            cubicTo(w * 0.50f, h * 0.10f, w * 0.22f, h * 0.42f, w * 0.22f, h * 0.62f)
            cubicTo(w * 0.22f, h * 0.78f, w * 0.34f, h * 0.90f, w * 0.50f, h * 0.90f)
            cubicTo(w * 0.66f, h * 0.90f, w * 0.78f, h * 0.78f, w * 0.78f, h * 0.62f)
            cubicTo(w * 0.78f, h * 0.42f, w * 0.50f, h * 0.10f, w * 0.50f, h * 0.10f)
            close()
        }
        drawPath(drop, color = VoltLime)
        drawLine(
            color = CarbonRail,
            start = Offset(w * 0.14f, h * 0.80f),
            end = Offset(w * 0.84f, h * 0.36f),
            strokeWidth = w * 0.105f
        )
    }
}

@Composable
fun StatusChip(
    label: String,
    bg: Color = CarbonHover,
    fg: Color = InkSecondary
) {
    Box(
        modifier = Modifier
            .background(bg, CircleShape)
            .padding(horizontal = 7.dp, vertical = 2.dp)
    ) {
        Text(
            text = label,
            fontFamily = FontFamily.Monospace,
            fontSize = 9.5.sp,
            fontWeight = FontWeight.Bold,
            color = fg
        )
    }
}

@Composable
fun SharpActionButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    primary: Boolean = false,
    dangerOutline: Boolean = false,
    enabled: Boolean = true,
    compact: Boolean = false,
    leadingIcon: (@Composable () -> Unit)? = null
) {
    val bg = when {
        !enabled -> CarbonElevated.copy(alpha = 0.5f)
        primary -> VoltLime
        dangerOutline -> Color.Transparent
        else -> CarbonElevated
    }
    val border = when {
        !enabled -> LineSubtle
        primary -> VoltLime
        dangerOutline -> AlertCoralLine
        else -> LineDefault
    }
    val fg = when {
        !enabled -> InkMuted
        primary -> WhitePillInk
        dangerOutline -> Color(0xFFFF7C80)
        else -> InkPrimary
    }

    Row(
        modifier = modifier
            .height(if (compact) 30.dp else 38.dp)
            .clip(CircleShape)
            .background(bg)
            .border(1.dp, border, CircleShape)
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = if (compact) 12.dp else 16.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (leadingIcon != null) {
            leadingIcon()
            Spacer(Modifier.width(6.dp))
        }
        Text(
            text = text,
            color = fg,
            fontSize = if (compact) 11.5.sp else 12.5.sp,
            fontWeight = FontWeight.SemiBold
        )
    }
}

@Composable
fun CarbonToggle(
    checked: Boolean,
    onToggle: () -> Unit
) {
    val interaction = remember { MutableInteractionSource() }
    Box(
        modifier = Modifier
            .width(40.dp)
            .height(22.dp)
            .clip(CircleShape)
            .background(if (checked) StatusGreenSolid else CarbonHover)
            .border(1.dp, if (checked) StatusGreenSolid else LineDefault, CircleShape)
            .clickable(interactionSource = interaction, indication = null, onClick = onToggle)
            .padding(3.dp),
        contentAlignment = if (checked) Alignment.CenterEnd else Alignment.CenterStart
    ) {
        Box(
            modifier = Modifier
                .size(16.dp)
                .clip(CircleShape)
                .background(if (checked) Color.White else InkSecondary)
        )
    }
}

@Composable
fun SectionEyebrow(
    text: String,
    trailing: String? = null
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            text = text.uppercase(),
            fontFamily = FontFamily.Monospace,
            fontSize = 10.sp,
            fontWeight = FontWeight.Bold,
            letterSpacing = 1.sp,
            color = InkMuted
        )
        if (trailing != null) {
            Text(
                text = trailing,
                fontFamily = FontFamily.Monospace,
                fontSize = 10.sp,
                color = InkMuted
            )
        }
    }
}

@Composable
fun QuietEmptyBlock(
    title: String,
    subtitle: String,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(CarbonSurface)
            .border(1.dp, LineSubtle, RoundedCornerShape(16.dp))
            .padding(vertical = 28.dp, horizontal = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        Text(title, fontSize = 13.5.sp, fontWeight = FontWeight.SemiBold, color = InkSecondary)
        Text(subtitle, fontSize = 12.sp, color = InkMuted)
        if (actionLabel != null && onAction != null) {
            Spacer(Modifier.height(6.dp))
            SharpActionButton(text = actionLabel, onClick = onAction, compact = true)
        }
    }
}
