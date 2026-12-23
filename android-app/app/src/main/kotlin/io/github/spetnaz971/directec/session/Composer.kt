// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

class Composer(private val erase: (Int) -> Unit, private val type: (String) -> Unit) {
    private var word = ""

    fun compose(text: String) {
        val kept = word.commonPrefixWith(text)
        val wrong = word.substring(kept.length)
        if (wrong.isNotEmpty()) erase(wrong.codePointCount(0, wrong.length))
        if (text.length > kept.length) type(text.substring(kept.length))
        word = text
    }

    fun shorten(count: Int) {
        erase(count)
        word = word.dropLast(count)
    }

    fun finish() {
        word = ""
    }
}
