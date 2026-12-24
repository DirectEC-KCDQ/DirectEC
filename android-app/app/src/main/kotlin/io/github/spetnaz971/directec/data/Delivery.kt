// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.ContentResolver
import android.net.Uri
import java.io.IOException
import java.io.InputStream
import java.text.Normalizer

fun ContentResolver.deliver(target: Uri, content: () -> InputStream) {
    val output = openOutputStream(target, "wt") ?: throw IOException("unwritable file")
    output.use { content().use { input -> input.copyTo(it) } }
    val copy = openInputStream(target) ?: throw IOException("unreadable copy")
    if (!copy.buffered().use { content().buffered().use { expected -> isSame(expected, it) } }) throw IOException("damaged copy")
}

private fun isSame(one: InputStream, other: InputStream): Boolean {
    while (true) {
        val expected = one.read()
        if (expected != other.read()) return false
        if (expected < 0) return true
    }
}

fun fileNameOf(name: String): String = Normalizer.normalize(name, Normalizer.Form.NFD)
    .lowercase()
    .replace(Regex("\\p{Mn}+"), "")
    .replace(Regex("[^a-z0-9]+"), "-")
    .trim('-')
    .take(80)
    .trimEnd('-')
    .ifEmpty { "directec" }
