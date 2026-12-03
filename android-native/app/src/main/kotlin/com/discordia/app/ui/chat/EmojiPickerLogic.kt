package com.discordia.app.ui.chat

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.CustomEmoji
import com.discordia.app.model.EmojiGroup
import com.discordia.app.model.UnicodeEmoji
import java.util.Locale

/** `.dxf-platform-mobile .dxf-emoji-grid`: six to a row on a phone. */
const val PICKER_COLUMNS = 6

/** `emoji_group_label`. */
fun groupLabel(group: EmojiGroup): StringKey = when (group) {
    EmojiGroup.SmileysAndEmotion -> StringKey("Smileys & emotion")
    EmojiGroup.PeopleAndBody -> StringKey("People & body")
    EmojiGroup.AnimalsAndNature -> StringKey("Animals & nature")
    EmojiGroup.FoodAndDrink -> StringKey("Food & drink")
    EmojiGroup.TravelAndPlaces -> StringKey("Travel & places")
    EmojiGroup.Activities -> StringKey("Activities")
    EmojiGroup.Objects -> StringKey("Objects")
    EmojiGroup.Symbols -> StringKey("Symbols")
    EmojiGroup.Flags -> StringKey("Flags")
}

/** `emoji_group_glyph`: what the rail shows for a group. */
fun groupGlyph(group: EmojiGroup): String = when (group) {
    EmojiGroup.SmileysAndEmotion -> "😀"
    EmojiGroup.PeopleAndBody -> "👋"
    EmojiGroup.AnimalsAndNature -> "🐻"
    EmojiGroup.FoodAndDrink -> "🍔"
    EmojiGroup.TravelAndPlaces -> "🚗"
    EmojiGroup.Activities -> "⚽"
    EmojiGroup.Objects -> "💡"
    EmojiGroup.Symbols -> "🔣"
    EmojiGroup.Flags -> "🏁"
}

/** `EMOJI_GROUPS`: each group's run, in the order the list holds them. */
fun emojiGroups(unicode: List<UnicodeEmoji>): List<Pair<EmojiGroup, List<UnicodeEmoji>>> {
    val out = mutableListOf<Pair<EmojiGroup, MutableList<UnicodeEmoji>>>()
    for (emoji in unicode) {
        val last = out.lastOrNull()
        if (last != null && last.first == emoji.group) last.second.add(emoji) else out.add(emoji.group to mutableListOf(emoji))
    }
    return out
}

/** `emoji_matches`: `:fi` and `fi` both find `fire`. */
fun emojiMatches(query: String, name: String): Boolean {
    val q = query.trim().trim(':').lowercase(Locale.ROOT)
    return q.isEmpty() || q in name.lowercase(Locale.ROOT)
}

/** `recent_picks`: the recent ones this conversation can still send; a picture from elsewhere has no place here. */
fun recentPicks(recent: List<String>, custom: List<CustomEmoji>, unicode: List<UnicodeEmoji>): List<Suggestion> =
    recent.mapNotNull { emoji ->
        val code = emoji.takeIf { it.length >= 2 && it.startsWith(":") && it.endsWith(":") }?.let { it.substring(1, it.length - 1) }
        if (code != null) {
            custom.firstOrNull { it.shortcode == code }?.let { Suggestion.Custom(it.shortcode, it.media) }
        } else {
            unicode.firstOrNull { it.glyph == emoji }?.let { Suggestion.Unicode(it.glyph, it.name) }
        }
    }

enum class SectionKind { Recent, Custom, Group, Found }

/** A run of cells; [key] is what the rail jumps to, `g{n}` for the n-th group as `EMOJI_RAIL_JS` names it. */
data class PickerSection(val key: String, val kind: SectionKind, val group: EmojiGroup?, val cells: List<Suggestion>)

data class RailEntry(val key: String, val kind: SectionKind, val group: EmojiGroup?)

/** [first] is what Enter picks; [nothing] shows "No emoji match your search." */
data class PickerContent(val sections: List<PickerSection>, val rail: List<RailEntry>, val first: Suggestion?, val nothing: Boolean)

/**
 * `EmojiPicker`: recent, then this conversation's own, then every group, under one search. A search
 * hides recent and the groups' headings; the rail keeps every section so a press there can clear it.
 */
fun pickerContent(
    query: String,
    recent: List<String>,
    custom: List<CustomEmoji>,
    groups: List<Pair<EmojiGroup, List<UnicodeEmoji>>>,
): PickerContent {
    val searching = query.trim().trim(':').isNotEmpty()
    val allRecent = recentPicks(recent, custom, groups.flatMap { it.second })
    val customShown = custom.filter { emojiMatches(query, it.shortcode) }.map { Suggestion.Custom(it.shortcode, it.media) }
    val found = if (searching) {
        groups.flatMap { it.second }.filter { emojiMatches(query, it.name) }.map { Suggestion.Unicode(it.glyph, it.name) }
    } else {
        emptyList()
    }
    val sections = buildList<PickerSection> {
        if (!searching && allRecent.isNotEmpty()) add(PickerSection(RECENT, SectionKind.Recent, null, allRecent))
        if (customShown.isNotEmpty()) add(PickerSection(CUSTOM, SectionKind.Custom, null, customShown))
        if (searching) {
            if (found.isNotEmpty()) add(PickerSection(FOUND, SectionKind.Found, null, found))
        } else {
            groups.forEachIndexed { index, (group, emoji) ->
                add(PickerSection("g$index", SectionKind.Group, group, emoji.map { Suggestion.Unicode(it.glyph, it.name) }))
            }
        }
    }
    val rail = buildList<RailEntry> {
        if (allRecent.isNotEmpty()) add(RailEntry(RECENT, SectionKind.Recent, null))
        if (custom.isNotEmpty()) add(RailEntry(CUSTOM, SectionKind.Custom, null))
        groups.forEachIndexed { index, (group, _) -> add(RailEntry("g$index", SectionKind.Group, group)) }
    }
    val first = customShown.firstOrNull() ?: found.firstOrNull()
    return PickerContent(sections, rail, first, searching && first == null)
}

private const val RECENT = "recent"
private const val CUSTOM = "custom"
private const val FOUND = "found"

/** One line of the picker's list: a section's heading, or up to [PICKER_COLUMNS] of its cells. */
sealed interface PickerLine {
    val section: String

    data class Heading(override val section: String, val kind: SectionKind, val group: EmojiGroup?) : PickerLine
    data class Cells(override val section: String, val row: Int, val cells: List<Suggestion>) : PickerLine
}

/** The found list has no heading of its own, as the search grid has none. */
fun pickerLines(sections: List<PickerSection>, columns: Int = PICKER_COLUMNS): List<PickerLine> = buildList<PickerLine> {
    for (section in sections) {
        if (section.kind != SectionKind.Found) add(PickerLine.Heading(section.key, section.kind, section.group))
        section.cells.chunked(columns).forEachIndexed { row, cells -> add(PickerLine.Cells(section.key, row, cells)) }
    }
}

/** Where each section's first line is: the rail's jump targets. */
fun sectionStarts(lines: List<PickerLine>): Map<String, Int> {
    val out = LinkedHashMap<String, Int>()
    lines.forEachIndexed { index, line -> out.getOrPut(line.section) { index } }
    return out
}

/** `EMOJI_RAIL_JS` `mark`: the section whose start is the last at or above the top of the list. */
fun activeSection(starts: Map<String, Int>, firstVisible: Int): String? =
    starts.entries.lastOrNull { it.value <= firstVisible }?.key ?: starts.keys.firstOrNull()

/** A custom emoji's picture for a pick from this conversation's list; null for a glyph. */
fun customOf(pick: Suggestion, custom: List<CustomEmoji>): CustomEmoji? =
    (pick as? Suggestion.Custom)?.let { found -> custom.firstOrNull { it.shortcode == found.code } }
