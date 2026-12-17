package com.gromi.app.ui.components

import androidx.compose.foundation.Image
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import com.gromi.app.R
import com.gromi.app.theme.Ember

enum class MarkKind(val light: Int, val dark: Int) {
    /** The head alone, for 16–32dp. */
    Small(R.drawable.gromi_mark_small, R.drawable.gromi_mark_small_on_dark),
    /** The head with headphones, for 64dp and up. */
    Full(R.drawable.gromi_mark, R.drawable.gromi_mark_on_dark),
    /** The full mark over the wordmark. */
    Lockup(R.drawable.gromi_lockup, R.drawable.gromi_lockup_on_dark),
}

/** `GromiMark` in `app.rs`: the logo in the colouring the theme's ground calls for. */
@Composable
fun GromiMark(kind: MarkKind, modifier: Modifier = Modifier) {
    Image(painterResource(if (Ember.light) kind.light else kind.dark), contentDescription = null, modifier = modifier)
}
