package com.discordia.app.theme

import androidx.compose.material3.Typography
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.R

// Variable fonts, decompressed from client/assets/fonts; each weight names its point on the wght axis.
@OptIn(ExperimentalTextApi::class)
private fun variable(resId: Int, vararg weights: FontWeight): FontFamily = FontFamily(
    weights.map { weight ->
        Font(resId, weight, variationSettings = FontVariation.Settings(FontVariation.weight(weight.weight)))
    },
)

/** Space Grotesk, the body face (300–700). */
val BodyFamily = variable(
    R.font.space_grotesk,
    FontWeight.Light, FontWeight.Normal, FontWeight.Medium, FontWeight.SemiBold, FontWeight.Bold,
)

/** Bricolage Grotesque, `.dxf-display` (400–800). */
val DisplayFamily = variable(
    R.font.bricolage_grotesque,
    FontWeight.Normal, FontWeight.Medium, FontWeight.SemiBold, FontWeight.Bold, FontWeight.ExtraBold,
)

/** JetBrains Mono, `.font-mono` (400–700). */
val MonoFamily = variable(
    R.font.jetbrains_mono,
    FontWeight.Normal, FontWeight.Medium, FontWeight.SemiBold, FontWeight.Bold,
)

/** `.dxf-display`'s tracking. */
val DisplayTracking = (-0.015).em

private val body = TextStyle(fontFamily = BodyFamily)
private val display = TextStyle(fontFamily = DisplayFamily, letterSpacing = DisplayTracking)

val EmberTypography = Typography(
    displaySmall = display.copy(fontWeight = FontWeight.ExtraBold, fontSize = 36.sp),
    headlineSmall = display.copy(fontWeight = FontWeight.Bold, fontSize = 24.sp),
    titleLarge = display.copy(fontWeight = FontWeight.Bold, fontSize = 22.sp),
    titleMedium = display.copy(fontWeight = FontWeight.SemiBold, fontSize = 16.sp),
    titleSmall = body.copy(fontWeight = FontWeight.Medium, fontSize = 14.sp),
    bodyLarge = body.copy(fontSize = 15.sp, lineHeight = 22.sp),
    bodyMedium = body.copy(fontSize = 14.sp, lineHeight = 20.sp),
    bodySmall = body.copy(fontSize = 12.sp, lineHeight = 16.sp),
    labelLarge = body.copy(fontWeight = FontWeight.SemiBold, fontSize = 14.sp),
    labelMedium = body.copy(fontWeight = FontWeight.Medium, fontSize = 12.sp),
    labelSmall = body.copy(fontWeight = FontWeight.SemiBold, fontSize = 10.sp, letterSpacing = 0.05.em),
)
