// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.ContentValues
import android.content.Context
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.net.Uri
import android.os.Environment
import android.provider.MediaStore
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import io.github.spetnaz971.directec.core.tr
import java.io.IOException
import java.net.URLEncoder
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val NEW_ISSUE = "https://github.com/DirectEC-KCDQ/DirectEC/issues/new"

/** GitHub refuses longer addresses. */
private const val LONGEST_ADDRESS = 7_500
private const val LONGEST_TITLE = 80
private const val LARGEST_SIDE = 2_560
private const val QUALITY = 92

/** What the player tells the makers of DirectEC, in public. */
data class Feedback(
    val contact: String = "",
    val description: String = "",
    /** What is known of the phone, if the player agrees to tell it. */
    val device: String? = null,
    val pictures: Int = 0,
) {
    val title: String
        get() {
            val line = description.trim().lineSequence().first().trim()
            return if (line.length <= LONGEST_TITLE) line else line.take(LONGEST_TITLE - 1).trimEnd() + "…"
        }

    /** In Markdown, as GitHub shows it. */
    val text: String
        get() = listOfNotNull(
            "### Description du problème\n\n${description.trim()}",
            contact.trim().takeIf { it.isNotEmpty() }?.let { "### Coordonnées\n\n$it" },
            device?.let { "### Appareil\n\n```\n$it\n```" },
            if (pictures > 0) "### Captures\n\n<!-- $pictures à joindre ici, depuis l'album DirectEC. -->" else null,
        ).joinToString("\n\n")

    /** The form of GitHub, already filled in. The player still has to send it. */
    val address: String
        get() {
            val start = "$NEW_ISSUE?title=${encoded(title)}&body="
            if (start.length + encoded(text).length <= LONGEST_ADDRESS) return start + encoded(text)
            // The longest beginning that fits: an accent or an emoji takes many signs.
            val end = "\n\n(${tr("Message coupé : colle ici le texte complet, avec « Copier le message ».")})"
            val fits = { length: Int -> start.length + encoded(cut(text, length) + end).length <= LONGEST_ADDRESS }
            var (low, high) = 0 to text.length
            while (low < high) {
                val middle = (low + high + 1) / 2
                if (fits(middle)) low = middle else high = middle - 1
            }
            return start + encoded(cut(text, low) + end)
        }
}

/** Never in the middle of an emoji. */
private fun cut(text: String, length: Int): String {
    val isSplit = length in 1 until text.length && text[length - 1].isHighSurrogate()
    return text.take(if (isSplit) length - 1 else length)
}

private fun encoded(text: String): String = URLEncoder.encode(text, "UTF-8").replace("+", "%20")

/** A picture chosen by the player, and its copy in the album `DirectEC`. */
data class Capture(val uri: Uri, val preview: ImageBitmap)

/**
 * Copies [source] to the album `DirectEC`, where the form of GitHub finds it. The copy only
 * has the picture: not the place nor the phone cameras write in their files.
 */
suspend fun importCapture(context: Context, source: Uri): Capture = withContext(Dispatchers.IO) {
    val picture = ImageDecoder.decodeBitmap(ImageDecoder.createSource(context.contentResolver, source)) { decoder, info, _ ->
        decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        val largest = maxOf(info.size.width, info.size.height)
        if (largest > LARGEST_SIDE) {
            decoder.setTargetSize(info.size.width * LARGEST_SIDE / largest, info.size.height * LARGEST_SIDE / largest)
        }
    }
    val resolver = context.contentResolver
    val values = ContentValues().apply {
        put(MediaStore.Images.Media.DISPLAY_NAME, "DirectEC-${System.currentTimeMillis()}.jpg")
        put(MediaStore.Images.Media.MIME_TYPE, "image/jpeg")
        put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/DirectEC")
    }
    val copy = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values) ?: throw IOException("no album")
    try {
        val output = resolver.openOutputStream(copy) ?: throw IOException("unwritable picture")
        if (!output.use { picture.compress(Bitmap.CompressFormat.JPEG, QUALITY, it) }) throw IOException("unwritable picture")
    } catch (error: IOException) {
        resolver.delete(copy, null, null)
        throw error
    }
    Capture(copy, picture.asImageBitmap())
}
