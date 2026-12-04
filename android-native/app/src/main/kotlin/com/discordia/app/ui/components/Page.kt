package com.discordia.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember

/** A tab's own title: the largest text on its screen. */
@Composable
fun ScreenTitle(text: String, modifier: Modifier = Modifier, trailing: @Composable RowScope.() -> Unit = {}) {
    Row(
        modifier.fillMaxWidth().heightIn(min = 56.dp).padding(start = 20.dp, end = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text,
            color = Ember.colors.text,
            fontFamily = DisplayFamily,
            letterSpacing = DisplayTracking,
            fontWeight = FontWeight.Bold,
            fontSize = 26.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).semantics { heading() },
        )
        trailing()
    }
}

/** The bar of a page reached from another: the way back, what this is, and its own actions. */
@Composable
fun PageHeader(
    title: String,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    backIcon: ImageVector = DxIcons.ArrowLeft,
    backLabel: String = t("Back"),
    trailing: @Composable RowScope.() -> Unit = {},
) {
    val colors = Ember.colors
    Row(
        modifier.fillMaxWidth().heightIn(min = 56.dp).padding(end = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconAction(backIcon, backLabel, onBack, tint = colors.text, iconSize = 24.dp)
        Column(Modifier.weight(1f).padding(vertical = 6.dp)) {
            Text(
                title,
                color = colors.text,
                fontFamily = DisplayFamily,
                letterSpacing = DisplayTracking,
                fontWeight = FontWeight.Bold,
                fontSize = 18.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.semantics { heading() },
            )
            if (subtitle != null) {
                Text(subtitle, color = colors.textDim, fontSize = 12.sp, lineHeight = 16.sp, maxLines = 4, overflow = TextOverflow.Ellipsis)
            }
        }
        trailing()
    }
}

/**
 * A page over everything under it: opaque, inside the safe area, above the keyboard. The caller
 * mounts it at a screen's root and registers its own Back.
 */
@Composable
fun FullPage(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    val colors = Ember.colors
    CoversChrome()
    Column(
        modifier
            .fillMaxSize()
            .background(colors.bgSolid)
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClick = {})
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .imePadding(),
        content = content,
    )
}

/** What stands under every tab: a count of the things now covering the screen, so its bar can step aside. */
class Chrome {
    var covers by mutableIntStateOf(0)
        internal set
}

val LocalChrome = staticCompositionLocalOf<Chrome?> { null }

/** Called by anything that takes the whole screen: an in-tree overlay cannot draw over a bar that is its sibling's. */
@Composable
fun CoversChrome() {
    val chrome = LocalChrome.current ?: return
    DisposableEffect(chrome) {
        chrome.covers++
        onDispose { chrome.covers-- }
    }
}
