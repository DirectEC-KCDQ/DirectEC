// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.Manifest
import android.content.ComponentName
import android.content.Context
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.Settings
import androidx.test.core.app.ApplicationProvider
import io.github.spetnaz971.directec.session.FluxProvider
import io.github.spetnaz971.directec.session.copyLive
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileNotFoundException
import java.io.RandomAccessFile
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class FluxTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val address = Uri.parse("content://${context.packageName}.flux")
    private val provider = Robolectric.setupContentProvider(FluxProvider::class.java)

    @Before
    fun aSessionWrote() {
        val folder = File(context.filesDir, "logs/flux").apply { mkdirs() }
        File(folder, "000000000000002.jsonl").writeText("one\ntwo\n")
        File(folder, "000000000000001.jsonl").writeText("zero\n")
        File(folder, "private.txt").writeText("no")
        File(folder, "game.jsonl").writeText("no")
        File(context.filesDir, "logs/session.log").writeText("no")
    }

    private fun openOptions(isOpen: Boolean) =
        Settings.Global.putInt(context.contentResolver, Settings.Global.DEVELOPMENT_SETTINGS_ENABLED, if (isOpen) 1 else 0)

    private fun read(path: String) =
        ParcelFileDescriptor.AutoCloseInputStream(provider.openFile(Uri.withAppendedPath(address, path), "r")).reader().readText()

    @Test
    fun aComputerGoesOnWhereItWas() {
        openOptions(true)
        val names = provider.query(address, null, null, null, null).use { rows ->
            generateSequence { if (rows.moveToNext()) rows.getString(0) to rows.getLong(1) else null }.toList()
        }
        assertEquals(listOf("000000000000001.jsonl" to 5L, "000000000000002.jsonl" to 8L), names)
        assertEquals("one\ntwo\n", read("000000000000002.jsonl/0"))
        assertEquals("two\n", read("000000000000002.jsonl/4"))
        assertEquals("", read("000000000000002.jsonl/8"))
    }

    @Test
    fun whatIsWrittenNextFollows() {
        val stream = File(context.filesDir, "logs/flux/000000000000002.jsonl")
        val added = ArrayDeque(listOf("three\n", "", "four\n"))
        val copy = ByteArrayOutputStream()
        RandomAccessFile(stream, "r").use { file ->
            file.seek(4)
            copyLive(file, copy) {
                val next = added.removeFirst()
                stream.appendText(next)
                added.isNotEmpty()
            }
        }
        assertEquals("two\nthree\nfour\n", copy.toString())
    }

    @Test
    fun nothingIsGivenWhileTheOptionsAreClosed() {
        openOptions(false)
        assertEquals(0, provider.query(address, null, null, null, null).use { it.count })
        assertThrows(FileNotFoundException::class.java) { read("000000000000002.jsonl/0") }
    }

    @Test
    fun nothingElseIsGiven() {
        openOptions(true)
        for (path in listOf("private.txt/0", "game.jsonl/0", "..%2Fsession.log/0", "000000000000002.jsonl", "000000000000002.jsonl/-1", "000000000000002.jsonl/x")) {
            assertThrows(path, FileNotFoundException::class.java) { read(path) }
        }
        val whole = Uri.withAppendedPath(address, "000000000000002.jsonl/0")
        assertThrows(FileNotFoundException::class.java) { provider.openFile(whole, "rw") }
    }

    @Test
    fun onlyTheShellOfAndroidMayAsk() {
        val about = context.packageManager.getProviderInfo(ComponentName(context, FluxProvider::class.java), 0)
        assertTrue(about.exported)
        assertEquals(Manifest.permission.DUMP, about.readPermission)
        assertEquals(Manifest.permission.DUMP, about.writePermission)
    }
}
