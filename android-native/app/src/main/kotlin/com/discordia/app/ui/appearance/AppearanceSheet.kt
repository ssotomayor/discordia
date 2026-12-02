package com.discordia.app.ui.appearance

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.core.Core
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.StringKey
import com.discordia.app.i18n.t
import com.discordia.app.media.PictureSource
import com.discordia.app.model.Appearance
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.theme.EmberColors
import com.discordia.app.theme.THEMES
import com.discordia.app.theme.ThemeDef
import com.discordia.app.theme.colorMix
import com.discordia.app.theme.parseHexColor
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.settings.CheckRow
import com.discordia.app.ui.settings.SettingsSlider

/** `appearance::BACKGROUND_TILES`: id and label, drawn by [drawTile]. */
private val TILES = listOf(
    "grid" to StringKey("Grid"),
    "dots" to StringKey("Dots"),
    "aurora" to StringKey("Aurora"),
    "mesh" to StringKey("Mesh"),
    "sunset" to StringKey("Sunset"),
    "none" to StringKey("None"),
)

/** `SizeKind`: label, bounds, value and setter. */
private class SizeRow(val label: StringKey, val range: IntRange, val value: Int, val set: (Int) -> Unit)

/**
 * `AppearancePanel` without an anchor: a sheet above the bottom bar ([navReach]), every change
 * applied and saved at once, so the theme around it follows as it is picked.
 */
@Composable
fun AppearanceSheet(vm: AppearanceViewModel, navReach: Dp) {
    val core = vm.core
    val appearance by core.appearance.collectAsStateWithLifecycle()
    val colors = Ember.colors
    BackEntry(BackPriority.OVERLAY) { vm.show(false) }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        Box(
            Modifier
                .fillMaxSize()
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClickLabel = t("Close"),
                ) { vm.show(false) },
        )
        val shape = RoundedCornerShape(12.dp)
        Column(
            Modifier
                .align(Alignment.BottomCenter)
                .padding(start = 8.dp, end = 8.dp, bottom = navReach + 8.dp)
                .heightIn(max = maxHeight - navReach - 16.dp)
                .fillMaxWidth()
                .shadow(12.dp, shape)
                .clip(shape)
                .background(colors.panelSolid)
                .border(1.dp, colors.border, shape)
                .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {}
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
        ) {
            Text(t("Appearance"), color = colors.accent, fontSize = 14.sp, fontWeight = FontWeight.Medium, modifier = Modifier.padding(bottom = 12.dp))
            Sizes(appearance, core)
            Caption(t("Theme"))
            ThemeGrid(appearance.theme, core::setTheme)
            Caption(t("Background"))
            TileGrid(appearance, core::setPattern)
            Caption(t("Accent"))
            AccentRow(appearance.accent, onPick = { vm.showPalette(true) }, onReset = { core.setAccent(null) })
            CheckRow(t("Keep my accent everywhere"), appearance.keepMyAccent, core::setKeepMyAccent, size = 12f)
            Text(
                if (appearance.keepMyAccent) {
                    t("Guilds that set their own accent are ignored — you see this colour everywhere.")
                } else {
                    t("A guild that sets its own accent overrides this inside that guild. Your colour comes back in direct messages and on the home screen.")
                },
                color = colors.textDim,
                fontSize = 10.sp,
                modifier = Modifier.padding(bottom = 16.dp),
            )
            Caption(t("Custom image"))
            CustomImage(vm, appearance)
            vm.error?.let { Text(LocalI18n.current.message(it), color = colors.danger, fontSize = 10.sp, modifier = Modifier.padding(top = 8.dp)) }
            Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.End) {
                SmallButton(t("Done"), colors.accent, bordered = true) { vm.show(false) }
            }
        }
        if (vm.paletteOpen) {
            AccentPalette(
                initial = appearance.accent,
                onCancel = { vm.showPalette(false) },
                onApply = {
                    core.setAccent(it)
                    vm.showPalette(false)
                },
            )
        }
    }
}

@Composable
private fun Caption(text: String) {
    Text(text.uppercase(), color = Ember.colors.textMuted, fontSize = 10.sp, letterSpacing = 0.05.em, modifier = Modifier.padding(bottom = 6.dp))
}

@Composable
private fun Sizes(appearance: Appearance, core: Core) {
    val colors = Ember.colors
    val rows = listOf(
        SizeRow(StringKey("Text size"), 80..140, appearance.textSizePercent.coerceIn(80, 140), core::setTextSize),
        SizeRow(StringKey("Chat emoji size"), 50..250, appearance.emojiSizePercent.coerceIn(50, 250), core::setEmojiSize),
        SizeRow(StringKey("Reaction emoji size"), 50..250, appearance.reactionSizePercent.coerceIn(50, 250), core::setReactionSize),
    )
    for (row in rows) {
        val label = t(row.label)
        Row(Modifier.fillMaxWidth().padding(bottom = 4.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(label, color = colors.text, fontSize = 12.sp, modifier = Modifier.weight(1f))
            SettingsSlider(label, row.value, row.range, "${row.value}%", row.set, Modifier.width(120.dp), step = 10)
            Text("${row.value}%", color = colors.text, fontSize = 12.sp, modifier = Modifier.width(40.dp))
        }
    }
    Box(
        Modifier
            .padding(bottom = 16.dp)
            .heightIn(min = TouchTarget)
            .clickable(role = Role.Button) {
                core.setTextSize(100)
                core.setEmojiSize(100)
                core.setReactionSize(100)
            },
        contentAlignment = Alignment.CenterStart,
    ) {
        Text(t("Reset sizes"), color = colors.accent, fontSize = 12.sp)
    }
}

/** `.dxf-theme-grid`: five across, each tile its theme's ground under its swatch. */
@Composable
private fun ThemeGrid(current: String, onPick: (String) -> Unit) {
    Column(Modifier.padding(bottom = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (row in THEMES.chunked(5)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (theme in row) ThemeTile(theme, theme.id == current, Modifier.weight(1f)) { onPick(theme.id) }
                repeat(5 - row.size) { Box(Modifier.weight(1f)) }
            }
        }
    }
}

@Composable
private fun ThemeTile(theme: ThemeDef, selected: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val colors = Ember.colors
    val name = t(theme.label)
    Column(
        modifier
            .clickable(role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) {
                contentDescription = name
                this.selected = selected
            },
        verticalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Selectable(selected, RoundedCornerShape(8.dp)) {
            Canvas(Modifier.fillMaxWidth().height(44.dp)) {
                drawRect(theme.colors.bg)
                drawRect(gradient(150.0, listOf(0f to theme.swatch, 0.78f to Color.Transparent)))
            }
        }
        Text(name, color = colors.textMuted, fontSize = 10.sp, lineHeight = 13.sp, modifier = Modifier.heightIn(min = 26.dp))
    }
}

/** A ring two points out for the chosen one (`ring-2 ring-offset-2`), else the edge. */
@Composable
private fun Selectable(selected: Boolean, shape: RoundedCornerShape, content: @Composable () -> Unit) {
    val colors = Ember.colors
    val ring = if (selected) {
        Modifier.border(2.dp, colors.accent, shape).padding(4.dp)
    } else {
        Modifier.padding(4.dp)
    }
    Box(ring) {
        Box(Modifier.clip(shape).then(if (selected) Modifier else Modifier.border(1.dp, colors.edge, shape))) { content() }
    }
}

/** `BACKGROUND_TILES`: three across, each a small copy of its pattern on Ember's ground. */
@Composable
private fun TileGrid(appearance: Appearance, onPick: (String) -> Unit) {
    val colors = Ember.colors
    Column(Modifier.padding(bottom = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (row in TILES.chunked(3)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for ((id, label) in row) {
                    val selected = appearance.pattern == id && appearance.background == null
                    val name = t(label)
                    Box(
                        Modifier
                            .weight(1f)
                            .clickable(role = Role.Button) { onPick(id) }
                            .semantics { this.selected = selected },
                    ) {
                        Selectable(selected, RoundedCornerShape(8.dp)) {
                            Box(Modifier.fillMaxWidth().height(56.dp), contentAlignment = Alignment.Center) {
                                Canvas(Modifier.fillMaxSize()) { drawTile(id, colors) }
                                Text(name, color = colors.text, fontSize = 12.sp, fontWeight = FontWeight.Medium, textAlign = TextAlign.Center)
                            }
                        }
                    }
                }
            }
        }
    }
}

private val TILE_GROUND = Color(0xFF121110)

/** A tile's own CSS from `BACKGROUND_TILES`: smaller steps and stronger glows than the full layer. */
private fun DrawScope.drawTile(id: String, colors: EmberColors) {
    drawRect(TILE_GROUND)
    when (id) {
        "grid" -> {
            val step = 12.dp.toPx()
            var at = 0f
            while (at < size.width || at < size.height) {
                drawRect(colors.edge, Offset(0f, at), size.copy(height = 1.dp.toPx()))
                drawRect(colors.edge, Offset(at, 0f), size.copy(width = 1.dp.toPx()))
                at += step
            }
        }
        "dots" -> {
            val step = 10.dp.toPx()
            var y = step / 2
            while (y < size.height) {
                var x = step / 2
                while (x < size.width) {
                    drawCircle(colors.edge, 1.4.dp.toPx(), Offset(x, y))
                    x += step
                }
                y += step
            }
        }
        "aurora" -> {
            glow(0.25f, 0.30f, colorMix(colors.accent, 0.30f, Color.Transparent, 0f), 0.55f)
            glow(0.75f, 0.70f, colorMix(colors.violet, 0.24f, Color.Transparent, 0f), 0.55f)
        }
        "mesh" -> {
            glow(0.20f, 0.20f, colors.accentSoft, 0.45f)
            glow(0.85f, 0.80f, colorMix(colors.violet, 0.10f, Color.Transparent, 0f), 0.45f)
        }
        "sunset" -> drawRect(gradient(160.0, listOf(0f to colorMix(colors.accent, 0.16f, TILE_GROUND, 0.84f), 0.6f to TILE_GROUND)))
    }
}

private fun DrawScope.glow(fx: Float, fy: Float, color: Color, stop: Float) {
    val centre = Offset(size.width * fx, size.height * fy)
    val reach = maxOf(
        Offset(centre.x, centre.y).getDistance(),
        Offset(size.width - centre.x, centre.y).getDistance(),
        Offset(centre.x, size.height - centre.y).getDistance(),
        Offset(size.width - centre.x, size.height - centre.y).getDistance(),
    )
    if (reach > 0f) drawRect(Brush.radialGradient(0f to color, stop to Color.Transparent, center = centre, radius = reach))
}

/** CSS `linear-gradient(<deg>, …)` across this scope. */
private fun DrawScope.gradient(degrees: Double, stops: List<Pair<Float, Color>>): Brush {
    val angle = Math.toRadians(degrees)
    val dx = kotlin.math.sin(angle).toFloat()
    val dy = -kotlin.math.cos(angle).toFloat()
    val length = kotlin.math.abs(size.width * dx) + kotlin.math.abs(size.height * dy)
    val centre = Offset(size.width / 2, size.height / 2)
    val half = Offset(dx * length / 2, dy * length / 2)
    return Brush.linearGradient(*stops.toTypedArray(), start = centre - half, end = centre + half)
}

@Composable
private fun AccentRow(accent: String?, onPick: () -> Unit, onReset: () -> Unit) {
    val colors = Ember.colors
    val swatch = accent?.let(::parseHexColor) ?: parseHexColor("#e0a06a") ?: colors.accent
    val label = t("Accent")
    Row(Modifier.padding(bottom = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Box(
            Modifier
                .size(TouchTarget)
                .clickable(role = Role.Button, onClickLabel = label, onClick = onPick)
                .semantics { contentDescription = label },
            contentAlignment = Alignment.Center,
        ) {
            Box(Modifier.size(32.dp).clip(RoundedCornerShape(4.dp)).background(swatch).border(1.dp, colors.border, RoundedCornerShape(4.dp)))
        }
        Text(
            if (accent != null) t("Custom accent") else t("Theme default"),
            color = colors.textMuted,
            fontSize = 12.sp,
            modifier = Modifier.weight(1f),
        )
        if (accent != null) SmallButton(t("Reset"), colors.textDim, bordered = false, onClick = onReset)
    }
}

@Composable
private fun CustomImage(vm: AppearanceViewModel, appearance: Appearance) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    val picture = appearance.background
    Box(
        Modifier
            .padding(bottom = 8.dp)
            .fillMaxWidth()
            .height(80.dp)
            .clip(shape)
            .background(colors.accentSoft)
            .border(1.dp, colors.border, shape),
        contentAlignment = Alignment.Center,
    ) {
        if (picture != null) {
            Picture(PictureSource.Local(picture), t("background preview"), Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        } else {
            Text(t("no background"), color = colors.textDim, fontSize = 12.sp)
        }
    }
    Row(Modifier.padding(bottom = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        SmallButton(t("Choose image"), colors.accent, bordered = true, onClick = vm::chooseImage)
        if (picture != null) SmallButton(t("Remove"), colors.textDim, bordered = false, onClick = vm.core::removeBackgroundImage)
    }
    if (picture != null) {
        val dim = t("Dim")
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(dim.uppercase(), color = colors.textMuted, fontSize = 10.sp, letterSpacing = 0.05.em, modifier = Modifier.width(40.dp))
            SettingsSlider(dim, appearance.backgroundDim, 0..90, "${appearance.backgroundDim}%", vm.core::setBackgroundDim, Modifier.weight(1f))
            Text("${appearance.backgroundDim}%", color = colors.textDim, fontSize = 10.sp, textAlign = TextAlign.End, modifier = Modifier.width(32.dp))
        }
    }
}

/** The panel's uppercase text buttons. */
@Composable
private fun SmallButton(text: String, color: Color, bordered: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    Box(
        Modifier
            .heightIn(min = TouchTarget)
            .clickable(role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text.uppercase(),
            color = color,
            fontSize = 10.sp,
            letterSpacing = 0.05.em,
            modifier = Modifier
                .then(if (bordered) Modifier.border(1.dp, colors.border, shape) else Modifier)
                .padding(horizontal = 12.dp, vertical = 6.dp),
        )
    }
}
