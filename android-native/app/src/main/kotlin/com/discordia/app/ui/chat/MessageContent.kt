package com.discordia.app.ui.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.Placeholder
import androidx.compose.ui.text.PlaceholderVerticalAlign
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.model.MessageRow
import com.discordia.app.theme.BodyFamily
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxIcons

/** The inline content id of the clock an edit awaiting its echo shows after "(edited)". */
const val SAVING_ID = "saving"

/** `MessageContent`: the row's nodes, with [suffix] after the last line when that line is inline. */
@Composable
fun MessageContent(
    row: MessageRow,
    customEmoji: Set<String>,
    suffix: AnnotatedString?,
    onLink: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = Ember.colors
    val style = remember(colors) {
        MarkupStyle(colors.text, colors.textMuted, colors.textDim, colors.accent, colors.accentSoft, colors.panel2, MonoFamily)
    }
    val spoilerLabel = t("Spoiler, press to show")
    val link by rememberUpdatedState(onLink)
    var revealed by remember(row.id) { mutableStateOf(emptySet<Int>()) }
    val emojiEm = if (row.jumbo) JUMBO_EMOJI_EM else INLINE_EMOJI_EM
    val blocks = remember(row.nodes, customEmoji, row.spacedMentions, emojiEm, revealed, style, spoilerLabel) {
        render(
            row.nodes,
            MarkupContext(style, customEmoji, row.spacedMentions, emojiEm, revealed, spoilerLabel, { link(it) }, { revealed = revealed + it }),
        )
    }
    val base = TextStyle(
        color = colors.text,
        fontFamily = BodyFamily,
        fontSize = 14.sp,
        // A jumbo line must grow with its glyphs; leading-relaxed would clip them.
        lineHeight = if (row.jumbo) TextUnit.Unspecified else 1.625.em,
    )
    // In a markdown channel the content is a block, so the marker after it starts a line.
    val trailing = suffix != null && (row.markdown || blocks.lastOrNull() !is Rendered.Text)
    Column(modifier) {
        Blocks(blocks, base, emojiEm, suffix.takeUnless { trailing }, markdown = row.markdown)
        if (trailing && suffix != null) MarkupText(Rendered.Text(suffix, null, emptySet(), false, 0, false), base, emojiEm, null)
    }
}

@Composable
private fun Blocks(blocks: List<Rendered>, base: TextStyle, emojiEm: Float, suffix: AnnotatedString?, markdown: Boolean) {
    val colors = Ember.colors
    blocks.forEachIndexed { index, block ->
        val last = index == blocks.lastIndex
        val first = index == 0
        when (block) {
            is Rendered.Text -> MarkupText(
                block,
                base,
                emojiEm,
                if (last) suffix else null,
                Modifier.padding(top = if (first || !markdown) 0.dp else blockGap(block.heading), bottom = if (block.paragraph) 2.dp else 0.dp),
            )
            is Rendered.Quote -> Column(
                Modifier
                    .padding(vertical = 3.dp)
                    .drawBehind { drawRect(colors.borderStrong, size = Size(3.dp.toPx(), size.height)) }
                    .padding(start = 11.dp),
            ) {
                Blocks(block.children, base.copy(color = colors.textMuted), emojiEm, null, markdown)
            }
            is Rendered.Bullets -> Column(Modifier.padding(vertical = 2.dp)) {
                block.items.forEachIndexed { n, item ->
                    Row {
                        val marker = block.start?.let { "${it + n}." } ?: "•"
                        Text(
                            marker,
                            style = base,
                            modifier = Modifier.widthIn(min = if (block.start != null) 22.dp else 20.dp).padding(end = 6.dp),
                        )
                        Column(Modifier.weight(1f)) { Blocks(item, base, emojiEm, null, markdown) }
                    }
                }
            }
            is Rendered.Code -> CodeBlock(block.text, base)
            Rendered.Rule -> Box(
                Modifier
                    .padding(vertical = 7.dp)
                    .fillMaxWidth()
                    .height(1.dp)
                    .background(colors.border),
            )
        }
    }
}

/** `.dxf-md` h1–h3 margins, roughly, against the 14 px body. */
private fun blockGap(heading: Int) = when (heading) {
    1 -> 6.dp
    2 -> 5.dp
    3 -> 4.dp
    else -> 2.dp
}

@Composable
private fun MarkupText(block: Rendered.Text, base: TextStyle, emojiEm: Float, suffix: AnnotatedString?, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val style = when (block.heading) {
        1 -> base.copy(fontSize = 19.6.sp, fontWeight = FontWeight.Bold, lineHeight = 1.25.em)
        2 -> base.copy(fontSize = 16.8.sp, fontWeight = FontWeight.Bold, lineHeight = 1.3.em)
        3 -> base.copy(fontSize = 14.7.sp, fontWeight = FontWeight.Bold)
        else -> base
    }
    val text = if (suffix != null) block.text + suffix else block.text
    val inline = remember(block.emoji, block.veiled, emojiEm, colors) {
        val box = Placeholder(emojiEm.em, emojiEm.em, PlaceholderVerticalAlign.TextCenter)
        buildMap {
            for (code in block.emoji) {
                put(emojiContentId(code), InlineTextContent(box) { CustomEmojiSeam(code) })
            }
            if (block.veiled) {
                put(VEIL_ID, InlineTextContent(box) { Box(Modifier.fillMaxSize().background(colors.textDim)) })
            }
            put(
                SAVING_ID,
                InlineTextContent(Placeholder(1.1.em, 1.em, PlaceholderVerticalAlign.TextCenter)) {
                    Icon(DxIcons.Clock, contentDescription = null, tint = colors.textDim)
                },
            )
        }
    }
    val spoken = block.spoken
    Text(
        text,
        style = style,
        inlineContent = inline,
        modifier = if (spoken != null) modifier.semantics { contentDescription = spoken } else modifier,
    )
}

/** A custom emoji until the image pipeline draws its `media:` picture: a box of the emoji's size. */
@Composable
fun CustomEmojiSeam(code: String, modifier: Modifier = Modifier) {
    Box(
        modifier
            .fillMaxSize()
            .clip(RoundedCornerShape(3.dp))
            .background(Ember.colors.panel2)
            .semantics { contentDescription = ":$code:" },
    )
}

@Composable
private fun CodeBlock(text: String, base: TextStyle) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    Box(
        Modifier
            .padding(vertical = 3.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape)
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = 10.dp, vertical = 7.dp),
    ) {
        Text(
            text,
            style = base.copy(fontFamily = MonoFamily, fontSize = 12.6.sp),
            softWrap = false,
            overflow = TextOverflow.Visible,
        )
    }
}
