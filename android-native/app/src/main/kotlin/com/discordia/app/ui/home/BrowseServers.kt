package com.discordia.app.ui.home

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.components.dashedBorder

private val HOST_ROW_HEIGHT = 68.dp

/** Six rows and the five gaps between them. */
private val HOST_LIST_MAX_HEIGHT = HOST_ROW_HEIGHT * 6 + 6.dp * 5

/** `BrowseTab`: every rendezvous's hosts, the ones that did not answer, and the globe of the hosts that said where. */
@Composable
fun BrowseServers(vm: HomeViewModel, rendezvous: List<String>) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val answers = vm.directory
    val (list, failed) = remember(answers) { merge(answers.orEmpty()) }
    val pickedRendezvous = vm.picked?.takeIf { it.code == vm.code.trim() }?.rendezvous
    val selected = remember(list, vm.code, pickedRendezvous) { selectedKey(list, vm.code, pickedRendezvous) }
    val pins = remember(list) { pinsOf(list) }
    val scroll = rememberScrollState()
    val rows = remember { HashMap<String, IntRange>() }
    var viewport by remember { mutableIntStateOf(0) }
    var reveal by remember { mutableStateOf<String?>(null) }

    // A pin can belong to a row scrolled out of the list's six.
    LaunchedEffect(reveal) {
        val span = reveal?.let { rows[it] } ?: return@LaunchedEffect
        when {
            span.first < scroll.value -> scroll.animateScrollTo(span.first)
            span.last > scroll.value + viewport -> scroll.animateScrollTo(span.last - viewport)
        }
        reveal = null
    }

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            ConnectLabel(t("Public servers"), Modifier.weight(1f))
            LinkButton(t("↻ Refresh"), onClick = vm::refreshDirectory)
        }
        when (directoryState(answers, rendezvous.size)) {
            DirectoryState.Loading -> StatusBox {
                Text(t("Loading…"), color = colors.textDim, fontSize = 12.5.sp, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth())
            }
            DirectoryState.Unreachable -> StatusBox {
                Text(t("Couldn't reach any server directory."), color = colors.danger, fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
                Text(t("A code from a friend still works, or create your own server."), color = colors.textDim, fontSize = 12.5.sp, modifier = Modifier.padding(top = 6.dp))
            }
            DirectoryState.Empty -> StatusBox(dashed = true) {
                Text(t("Nothing listed yet"), color = colors.textMuted, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth())
                Text(
                    t("A code from a friend works without one — or make your own from the Create tab."),
                    color = colors.textDim,
                    fontSize = 12.5.sp,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.fillMaxWidth().padding(top = 6.dp),
                )
            }
            DirectoryState.Listed -> Column(
                Modifier
                    .fillMaxWidth()
                    .heightIn(max = HOST_LIST_MAX_HEIGHT)
                    .onSizeChanged { viewport = it.height }
                    .verticalScroll(scroll),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                for (host in list) {
                    key(host.key) {
                        HostRow(
                            host,
                            selected = host.key == selected,
                            onPick = { vm.pick(host) },
                            onEnter = { vm.enter(host) },
                            modifier = Modifier.onGloballyPositioned { at ->
                                val top = at.positionInParent().y.toInt()
                                rows[host.key] = top..(top + at.size.height)
                            },
                        )
                    }
                }
            }
        }
        for ((url, error) in failed) {
            key(url) {
                Text(
                    buildAnnotatedString {
                        withStyle(SpanStyle(color = colors.danger)) { append(t("Unreachable: ")) }
                        withStyle(SpanStyle(fontFamily = MonoFamily)) { append(rendezvousLabel(url)) }
                    },
                    color = colors.textDim,
                    fontSize = 11.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.semantics { contentDescription = i18n.message(error) },
                )
            }
        }
        val frame = RoundedCornerShape(12.dp)
        Box(
            Modifier
                .fillMaxWidth()
                .clip(frame)
                .background(colors.panel)
                .border(1.dp, colors.edgeStrong, frame),
        ) {
            Globe(pins, selected, height = 260.dp, onPick = { code ->
                list.firstOrNull { it.key == code }?.let { host ->
                    vm.pick(host)
                    reveal = code
                }
            })
        }
        Text(
            t("Drag to spin. Click a pin to pick that server."),
            color = colors.textDim,
            fontSize = 11.sp,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun StatusBox(dashed: Boolean = false, content: @Composable () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .then(
                if (dashed) {
                    Modifier.background(colors.panel).dashedBorder(colors.edgeStrong, 12.dp)
                } else {
                    Modifier.border(1.dp, colors.edgeStrong, shape)
                },
            )
            .padding(horizontal = 24.dp, vertical = 20.dp),
    ) {
        content()
    }
}

/** `HostRow`: a stripe for how it is reached, two letters, the name, how fresh and where, and Enter. */
@Composable
private fun HostRow(host: Listed, selected: Boolean, onPick: () -> Unit, onEnter: () -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val entry = host.host
    val fresh = freshness(entry.idleSecs)
    val freshText = t(fresh.label, fresh.argument.orEmpty())
    val how = if (entry.direct) t("{0} · direct", freshText) else t("{0} · relayed", freshText)
    val place = entry.location?.let { GlobeGeometry.describe(it) }
    val via = t(" · via {0}", rendezvousLabel(host.rendezvous))
    val stripe = if (entry.direct) Color(0xFF8FB0FF) else colors.violet
    val shape = RoundedCornerShape(8.dp)
    Row(
        modifier
            .fillMaxWidth()
            .height(IntrinsicSize.Min)
            .heightIn(min = HOST_ROW_HEIGHT)
            .clip(shape)
            .background(if (selected) colors.accentSoft else Color.Transparent)
            .border(1.dp, if (selected) colors.accent else colors.border, shape),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.width(3.dp).fillMaxHeight().background(stripe))
        Row(
            Modifier
                .weight(1f)
                .clickable(role = Role.Button, onClick = onPick)
                .semantics { this.selected = selected }
                .padding(start = 10.dp, top = 8.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                Modifier.size(32.dp).border(1.dp, colors.border, RoundedCornerShape(8.dp)),
                contentAlignment = Alignment.Center,
            ) {
                Text(initials(host.title), color = colors.textMuted, fontSize = 11.sp)
            }
            Column(Modifier.weight(1f).padding(start = 12.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(host.title, color = colors.text, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                    if (entry.name != null) {
                        val proved = t("A reserved name, proved with the host's key")
                        Text(
                            "🔑",
                            fontSize = 9.sp,
                            modifier = Modifier.padding(start = 6.dp).semantics { contentDescription = proved },
                        )
                    }
                }
                Text(
                    buildAnnotatedString {
                        append(how.uppercase())
                        if (place != null) append(" · $place")
                        withStyle(SpanStyle(letterSpacing = 0.em)) { append(via) }
                    },
                    color = colors.textDim,
                    fontFamily = MonoFamily,
                    fontSize = 9.sp,
                    letterSpacing = 0.05.em,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                entry.description?.let {
                    Text(it, color = colors.textMuted, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
        val pill = RoundedCornerShape(6.dp)
        Box(
            Modifier
                .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
                .clickable(role = Role.Button, onClick = onEnter)
                .padding(end = 10.dp)
                .alpha(if (fresh.fresh) 1f else 0.6f),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                t("Enter"),
                color = colors.textMuted,
                fontSize = 11.sp,
                modifier = Modifier.border(1.dp, colors.border, pill).padding(horizontal = 12.dp, vertical = 4.dp),
            )
        }
    }
}
