// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

/**
 * Keyboards of phones hold a word until it is finished, and may change it meanwhile. A game
 * wants each letter when it is typed: what differs from the word so far is erased, then typed.
 */
class Composer(private val erase: (Int) -> Unit, private val type: (String) -> Unit) {
    private var word = ""

    /** The word is now [text]. */
    fun compose(text: String) {
        val kept = word.commonPrefixWith(text)
        val wrong = word.substring(kept.length)
        if (wrong.isNotEmpty()) erase(wrong.codePointCount(0, wrong.length))
        if (text.length > kept.length) type(text.substring(kept.length))
        word = text
    }

    /** The keyboard takes back the last [count] characters, of this word or of those before. */
    fun shorten(count: Int) {
        erase(count)
        word = word.dropLast(count)
    }

    /** It will no longer change. */
    fun finish() {
        word = ""
    }
}
