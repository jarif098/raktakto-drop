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

// Pure Carbon & Signal Blood-Red palette (zero bluish slate, zero neon pink)
val CarbonCanvas = Color(0xFF060606)
val CarbonRail = Color(0xFF0A0A0B)
val CarbonSurface = Color(0xFF0F0F11)
val CarbonElevated = Color(0xFF161619)
val CarbonHover = Color(0xFF1E1E22)

val LineSubtle = Color(0xFF1D1D21)
val LineDefault = Color(0xFF28282E)
val LineStrong = Color(0xFF383840)

val SignalRed = Color(0xFFDC1E28)
val SignalRedBright = Color(0xFFEF2D36)
val SignalRedTint = Color(0x1EDC1E28)
val SignalRedLine = Color(0x6BDC1E28)

val InkPrimary = Color(0xFFF4F4F5)
val InkSecondary = Color(0xFFA1A1AA)
val InkMuted = Color(0xFF686872)
val InkFaint = Color(0xFF42424A)

val StatusGreen = Color(0xFF22C55E)
val StatusGreenTint = Color(0x1E22C55E)
val StatusAmber = Color(0xFFEAB308)
val StatusAmberTint = Color(0x1EEAB308)

// Backwards-compatible aliases
val ObsidianBg = CarbonCanvas
val ObsidianSurface = CarbonSurface
val ObsidianSurface2 = CarbonElevated
val Crimson = SignalRed
val CrimsonBright = SignalRedBright
val TextPrimary = InkPrimary
val TextSecondary = InkSecondary
val Emerald = StatusGreen

private val RaktaktoDarkScheme = darkColorScheme(
    primary = SignalRed,
    onPrimary = Color.White,
    secondary = SignalRedBright,
    background = CarbonCanvas,
    surface = CarbonSurface,
    surfaceVariant = CarbonElevated,
    onBackground = InkPrimary,
    onSurface = InkPrimary,
    onSurfaceVariant = InkSecondary,
    outline = LineDefault,
    error = Color(0xFFFF6B72)
)

@Composable
fun RaktaktoTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = RaktaktoDarkScheme,
        content = content
    )
}

/** Custom geometric Raktakto Drop bisected-droplet mark matching flagship logo & desktop app. */
@Composable
fun RaktaktoBrandMark(size: Dp = 24.dp) {
    Canvas(modifier = Modifier.size(size)) {
        val w = this.size.width
        val h = this.size.height
        drawRoundRect(
            color = Color(0xFF101012),
            cornerRadius = androidx.compose.ui.geometry.CornerRadius(w * 0.22f, h * 0.22f)
        )
        drawRoundRect(
            color = Color(0xFF28282E),
            cornerRadius = androidx.compose.ui.geometry.CornerRadius(w * 0.22f, h * 0.22f),
            style = androidx.compose.ui.graphics.drawscope.Stroke(width = w * 0.045f)
        )
        val drop = Path().apply {
            moveTo(w * 0.50f, h * 0.17f)
            cubicTo(w * 0.50f, h * 0.17f, w * 0.28f, h * 0.44f, w * 0.28f, h * 0.60f)
            cubicTo(w * 0.28f, h * 0.72f, w * 0.38f, h * 0.81f, w * 0.50f, h * 0.81f)
            cubicTo(w * 0.62f, h * 0.81f, w * 0.72f, h * 0.72f, w * 0.72f, h * 0.60f)
            cubicTo(w * 0.72f, h * 0.44f, w * 0.50f, h * 0.17f, w * 0.50f, h * 0.17f)
            close()
        }
        drawPath(drop, color = SignalRed)
        // Diagonal negative-space transfer slash matching anodized emblem
        drawLine(
            color = Color(0xFF101012),
            start = Offset(w * 0.24f, h * 0.77f),
            end = Offset(w * 0.74f, h * 0.40f),
            strokeWidth = w * 0.085f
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
            .background(bg, RoundedCornerShape(4.dp))
            .padding(horizontal = 6.dp, vertical = 2.dp)
    ) {
        Text(
            text = label,
            fontFamily = FontFamily.Monospace,
            fontSize = 10.sp,
            fontWeight = FontWeight.SemiBold,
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
        primary -> SignalRed
        dangerOutline -> Color.Transparent
        else -> CarbonElevated
    }
    val border = when {
        !enabled -> LineSubtle
        primary -> SignalRed
        dangerOutline -> SignalRedLine
        else -> LineDefault
    }
    val fg = when {
        !enabled -> InkMuted
        primary -> Color.White
        dangerOutline -> Color(0xFFFF6B72)
        else -> InkPrimary
    }

    Row(
        modifier = modifier
            .height(if (compact) 30.dp else 38.dp)
            .clip(RoundedCornerShape(if (compact) 6.dp else 8.dp))
            .background(bg)
            .border(1.dp, border, RoundedCornerShape(if (compact) 6.dp else 8.dp))
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = if (compact) 10.dp else 14.dp),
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
            fontSize = if (compact) 12.sp else 13.sp,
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
            .background(if (checked) SignalRed else CarbonHover)
            .border(1.dp, if (checked) SignalRed else LineStrong, CircleShape)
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
            fontSize = 10.5.sp,
            fontWeight = FontWeight.Bold,
            letterSpacing = 1.sp,
            color = InkMuted
        )
        if (trailing != null) {
            Text(
                text = trailing,
                fontFamily = FontFamily.Monospace,
                fontSize = 10.5.sp,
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
            .padding(vertical = 36.dp, horizontal = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        Text(title, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, color = InkSecondary)
        Text(subtitle, fontSize = 12.5.sp, color = InkMuted)
        if (actionLabel != null && onAction != null) {
            Spacer(Modifier.height(6.dp))
            SharpActionButton(text = actionLabel, onClick = onAction, compact = true)
        }
    }
}
