package com.discordia.app.ui.components

import java.io.File

/** `Platform.pickDocument` copies into a folder of its own, which whoever picked removes. Blocking. */
fun discardPicked(path: String) {
    val folder = File(path).parentFile ?: return
    if (!folder.name.startsWith("document-") && !folder.name.startsWith("paste-")) return
    folder.deleteRecursively()
}
