package com.gromi.app.ui.tools

import com.gromi.app.model.SavedGroup

/** The picked conversation while it still has bookmarks, else the first. */
fun activeGroup(groups: List<SavedGroup>, selected: String?): String? =
    selected?.takeIf { key -> groups.any { it.key == key } } ?: groups.firstOrNull()?.key
