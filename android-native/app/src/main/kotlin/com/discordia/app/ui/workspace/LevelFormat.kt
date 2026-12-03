package com.discordia.app.ui.workspace

import com.discordia.app.i18n.I18n
import com.discordia.app.model.GlobalXp
import com.discordia.app.model.LevelProgress
import com.discordia.app.model.levelProgress

/** `Progress::label`: the rank's name, else `Lv N`. */
fun levelLabel(progress: LevelProgress, i18n: I18n): String = progress.rank ?: i18n.t("Lv {0}", progress.level.toString())

/** The card's count beside the bar: toward the target, or the bare total past the last rank. */
fun xpCount(progress: LevelProgress, i18n: I18n): String = when (val target = progress.target) {
    null -> i18n.t("{0} XP", progress.xp.toString())
    else -> i18n.t("{0}/{1} XP", progress.xp.toString(), target.toString())
}

/** The line under the bar: how far to the next step, which a rank names and a level numbers. */
fun xpNext(progress: LevelProgress, i18n: I18n): String {
    val target = progress.target
    val next = progress.nextRank ?: progress.nextLevel?.let { i18n.t("Lv {0}", it.toString()) }
    return if (target != null && next != null) {
        i18n.t("{0} XP to {1}", (target - progress.xp).toString(), next)
    } else {
        i18n.t("Highest rank")
    }
}

/** `leveling::global_label`: one server is not worth saying. */
fun globalLabel(total: GlobalXp, i18n: I18n): String {
    val level = levelProgress(total.xp).level.toString()
    return if (total.servers <= 1) i18n.t("Lv {0}", level) else i18n.t("Lv {0} · {1} servers", level, total.servers.toString())
}
