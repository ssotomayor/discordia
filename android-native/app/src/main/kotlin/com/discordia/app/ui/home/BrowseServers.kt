package com.discordia.app.ui.home

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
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
import com.discordia.app.ui.components.ButtonTone
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.FieldShape
import com.discordia.app.ui.components.GroupedList
import com.discordia.app.ui.components.GroupedRow
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.components.SegmentedControl
import com.discordia.app.ui.components.ToneButton
import com.discordia.app.ui.components.dashedBorder

private enum class BrowseView { List, Globe }

private const val HOSTS_SHOWN = 6

/** `BrowseTab`: every rendezvous's hosts as a list or on the globe, and the directories that did not answer. */
@Composable
fun BrowseServers(vm: HomeViewModel, rendezvous: List<String>) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val answers = vm.directory
    val (list, failed) = remember(answers) { merge(answers.orEmpty()) }
    val pickedRendezvous = vm.picked?.takeIf { it.code == vm.code.trim() }?.rendezvous
    val selected = remember(list, vm.code, pickedRendezvous) { selectedKey(list, vm.code, pickedRendezvous) }
    val pins = remember(list) { pinsOf(list) }
    val state = directoryState(answers, rendezvous.size)
    var view by rememberSaveable { mutableStateOf(BrowseView.List) }
    var all by rememberSaveable { mutableStateOf(false) }

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val title = if (state == DirectoryState.Listed) t("Public servers") + " · ${list.size}" else t("Public servers")
            SectionLabel(title, Modifier.weight(1f))
            if (state == DirectoryState.Listed) {
                SegmentedControl(
                    listOf(BrowseView.List to t("List"), BrowseView.Globe to t("Globe")),
                    selected = view,
                    onSelect = { view = it },
                )
            }
            if (state == DirectoryState.Unreachable) {
                LinkButton(t("Retry"), onClick = vm::refreshDirectory)
            } else {
                IconAction(DxIcons.Refresh, t("Refresh"), vm::refreshDirectory, iconSize = 21.dp)
            }
        }
        when (state) {
            DirectoryState.Loading -> StatusBox {
                Text(
                    t("Loading…"),
                    color = colors.textDim,
                    fontSize = 13.sp,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
                )
            }
            DirectoryState.Unreachable -> StatusBox {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Icon(DxIcons.Alert, contentDescription = null, tint = colors.danger, modifier = Modifier.size(20.dp))
                    Text(t("Couldn't reach any server directory."), color = colors.danger, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                }
                Text(t("A code from a friend can still work."), color = colors.textMuted, fontSize = 13.sp, lineHeight = 19.sp, modifier = Modifier.padding(top = 6.dp))
            }
            DirectoryState.Empty -> StatusBox(dashed = true) {
                Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Box(Modifier.size(48.dp).clip(FieldShape).background(colors.bg2), contentAlignment = Alignment.Center) {
                        Icon(DxIcons.Globe, contentDescription = null, tint = colors.textDim, modifier = Modifier.size(24.dp))
                    }
                    Text(t("Nothing listed yet"), color = colors.text, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center)
                    Text(
                        t("Public servers will show up here. You don't need one: a code from a friend works on its own."),
                        color = colors.textMuted,
                        fontSize = 13.sp,
                        lineHeight = 19.sp,
                        textAlign = TextAlign.Center,
                    )
                }
            }
            DirectoryState.Listed -> when (view) {
                BrowseView.List -> GroupedList(dividerInset = 62.dp) {
                    // A long directory must not bury what comes after it; the picked row stays in sight.
                    val shown = if (all) list else list.take(HOSTS_SHOWN).let { top ->
                        top + list.drop(HOSTS_SHOWN).filter { it.key == selected }
                    }
                    for (host in shown) {
                        key(host.key) {
                            HostRow(host, selected = host.key == selected, onPick = { vm.pick(host) }, onEnter = { vm.enter(host) })
                        }
                    }
                    if (list.size > shown.size) {
                        GroupedRow(t("Show all {0}", list.size.toString()), icon = DxIcons.ChevronDown, minHeight = 52.dp, onClick = { all = true })
                    }
                }
                BrowseView.Globe -> {
                    val frame = RoundedCornerShape(18.dp)
                    Box(
                        Modifier
                            .fillMaxWidth()
                            .clip(frame)
                            .background(colors.panel)
                            .border(1.dp, colors.edgeStrong, frame),
                    ) {
                        Globe(pins, selected, height = 300.dp, onPick = { code ->
                            list.firstOrNull { it.key == code }?.let(vm::pick)
                        })
                    }
                    list.firstOrNull { it.key == selected }?.let { host ->
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .clip(FieldShape)
                                .background(colors.accentSoft)
                                .border(1.dp, colors.accent, FieldShape),
                        ) {
                            HostRow(host, selected = false, onPick = { vm.pick(host) }, onEnter = { vm.enter(host) })
                        }
                    }
                    Text(
                        t("Drag to spin. Tap a pin to pick that server."),
                        color = colors.textDim,
                        fontSize = 12.sp,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        }
        for ((url, error) in failed) {
            key(url) {
                Text(
                    buildAnnotatedString {
                        withStyle(SpanStyle(color = colors.danger)) { append(t("Unreachable: ")) }
                        append(rendezvousLabel(url))
                    },
                    color = colors.textDim,
                    fontFamily = MonoFamily,
                    fontSize = 11.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.semantics { contentDescription = i18n.message(error) },
                )
            }
        }
    }
}

@Composable
private fun StatusBox(dashed: Boolean = false, content: @Composable () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(18.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .then(if (dashed) Modifier.dashedBorder(colors.borderStrong, 18.dp) else Modifier.border(1.dp, colors.edgeStrong, shape))
            .padding(horizontal = 22.dp, vertical = if (dashed) 30.dp else 18.dp),
    ) {
        content()
    }
}

/** `HostRow`: two letters, the name, how fresh, how it is reached and where, and Enter. */
@Composable
private fun HostRow(host: Listed, selected: Boolean, onPick: () -> Unit, onEnter: () -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val entry = host.host
    val fresh = freshness(entry.idleSecs)
    val freshText = t(fresh.label, fresh.argument.orEmpty())
    val how = if (entry.direct) t("{0} · direct", freshText) else t("{0} · relayed", freshText)
    val place = entry.location?.let { GlobeGeometry.describe(it) }
    val via = t(" · via {0}", rendezvousLabel(host.rendezvous))
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = 68.dp)
            .background(if (selected) colors.accentSoft else Color.Transparent),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            Modifier
                .weight(1f)
                .heightIn(min = 68.dp)
                .clickable(role = Role.Button, onClick = onPick)
                .semantics { this.selected = selected }
                .padding(start = 12.dp, top = 8.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(
                Modifier.size(38.dp).border(1.dp, colors.border, RoundedCornerShape(10.dp)),
                contentAlignment = Alignment.Center,
            ) {
                Text(initials(host.title), color = colors.textMuted, fontFamily = MonoFamily, fontSize = 11.sp, fontWeight = FontWeight.Medium)
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                    Text(
                        host.title,
                        color = colors.text,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    if (entry.name != null) {
                        Icon(
                            DxIcons.Key,
                            contentDescription = t("A reserved name, proved with the host's key"),
                            tint = colors.accent,
                            modifier = Modifier.size(14.dp),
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
                    fontSize = 9.5.sp,
                    fontWeight = FontWeight.Medium,
                    letterSpacing = 0.05.em,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                entry.description?.let {
                    Text(it, color = colors.textMuted, fontSize = 11.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
        ToneButton(
            t("Enter"),
            onEnter,
            modifier = Modifier.padding(horizontal = 8.dp).alpha(if (fresh.fresh) 1f else 0.6f),
            tone = ButtonTone.Outline,
        )
    }
}
