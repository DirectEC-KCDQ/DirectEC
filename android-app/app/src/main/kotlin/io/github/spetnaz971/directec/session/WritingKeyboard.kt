// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.view.View
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

internal fun followKeyboard(view: View, follow: (Int) -> Unit) =
    ViewCompat.setOnApplyWindowInsetsListener(view) { _, insets ->
        val height = insets.getInsets(WindowInsetsCompat.Type.ime()).bottom
        view.post { follow(height) }
        insets
    }

internal const val SETTLE_MS = 250L

internal const val PATIENCE_FOR_POINTER_MS = 1_500L

class WritingKeyboard(private val later: (Long, () -> Unit) -> Unit, private val show: (Boolean) -> Unit) {
    private var isOverText = false
    private var clicks = 0
    private var isListening = false

    private var isOurs = false

    fun point(isOverText: Boolean) {
        if (isOverText == this.isOverText) return
        this.isOverText = isOverText
        if (isListening) follow()
    }

    fun click() {
        val click = ++clicks
        isListening = false
        later(SETTLE_MS) {
            if (click == clicks) {
                isListening = true
                follow()
            }
        }
        later(PATIENCE_FOR_POINTER_MS) { if (click == clicks) isListening = false }
    }

    private fun follow() {
        if (isOverText || isOurs) show(isOverText)
        isOurs = isOverText
    }
}
