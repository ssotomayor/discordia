package com.gromi.app.ui.tools

import com.gromi.app.model.PollRules

fun charCount(text: String): Int = text.codePointCount(0, text.length)

/** The duration the form starts on: the core marks one, else the first. */
fun defaultDuration(rules: PollRules): Int =
    (rules.durations.firstOrNull { it.default } ?: rules.durations.firstOrNull())?.index ?: 0
