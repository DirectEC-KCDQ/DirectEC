// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.content.ContentProvider
import android.content.ContentValues
import android.net.Uri
import android.os.ParcelFileDescriptor
import androidx.test.core.app.ApplicationProvider
import io.github.spetnaz971.directec.data.deliver
import io.github.spetnaz971.directec.data.fileNameOf
import java.io.File
import java.io.IOException
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

private const val AUTHORITY = "documents.test"

class Documents : ContentProvider() {
    var isFull = false
    val folder by lazy { File(context!!.cacheDir, "documents").apply { mkdirs() } }

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        val file = File(folder, uri.lastPathSegment!!)
        if (mode == "r" && isFull) file.writeBytes(file.readBytes().dropLast(1).toByteArray())
        val flags = when (mode) {
            "r" -> ParcelFileDescriptor.MODE_READ_ONLY
            "w" -> ParcelFileDescriptor.MODE_WRITE_ONLY or ParcelFileDescriptor.MODE_CREATE
            "wt" -> ParcelFileDescriptor.MODE_WRITE_ONLY or ParcelFileDescriptor.MODE_CREATE or ParcelFileDescriptor.MODE_TRUNCATE
            else -> throw IllegalArgumentException(mode)
        }
        return ParcelFileDescriptor.open(file, flags)
    }

    override fun onCreate() = true
    override fun query(uri: Uri, projection: Array<String>?, selection: String?, arguments: Array<String>?, order: String?) = null
    override fun getType(uri: Uri) = null
    override fun insert(uri: Uri, values: ContentValues?) = null
    override fun delete(uri: Uri, selection: String?, arguments: Array<String>?) = 0
    override fun update(uri: Uri, values: ContentValues?, selection: String?, arguments: Array<String>?) = 0
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class DeliveryTest {
    private val documents = Robolectric.setupContentProvider(Documents::class.java, AUTHORITY)
    private val resolver = ApplicationProvider.getApplicationContext<android.app.Application>().contentResolver
    private val target = Uri.parse("content://$AUTHORITY/shaders.zip")
    private val file = File(documents.folder, "shaders.zip")

    @Test
    fun `nothing of a longer file stays after the new one`() {
        file.writeBytes(ByteArray(300_000) { 7 })
        val content = ByteArray(200_000) { it.toByte() }
        resolver.deliver(target) { content.inputStream() }
        assertArrayEquals(content, file.readBytes())
        resolver.deliver(target) { byteArrayOf().inputStream() }
        assertEquals(0, file.length())
    }

    @Test
    fun `a damaged copy is told`() {
        documents.isFull = true
        for (size in listOf(1, 65_536, 65_537)) {
            assertThrows(IOException::class.java) { resolver.deliver(target) { ByteArray(size).inputStream() } }
        }
    }

    @Test
    fun `names are kept by every site`() {
        assertEquals("devil-may-cry-4-special-edition", fileNameOf("DEVIL MAY CRY 4 Special Edition"))
        assertEquals("pokemon-l-ete", fileNameOf("Pokémon : l'Été !"))
        assertEquals("directec", fileNameOf("鬼滅の刃"))
        assertEquals("a".repeat(80), fileNameOf("a".repeat(200)))
    }
}
