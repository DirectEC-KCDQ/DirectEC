// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.graphics.Bitmap
import io.github.spetnaz971.directec.data.Covers
import java.io.File
import java.io.IOException
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assume.assumeFalse
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36])
class CoversTest {
    @get:Rule
    val folder = TemporaryFolder()

    private fun picture(width: Int, height: Int): File = folder.newFile().also { file ->
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        file.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    /** Robolectric only has the decoder of Android on the systems of the CI. */
    @Before
    fun hasDecoder() = assumeFalse(System.getProperty("os.name").orEmpty().startsWith("Windows"))

    @Test
    fun `huge pictures become small copies`() = runBlocking {
        val covers = Covers(File(folder.root, "covers"))
        val original = picture(2000, 3000)
        val name = covers.store("game", original.readBytes())
        original.delete()
        val copy = covers.load(name)!!
        assertEquals(720 to 1080, copy.width to copy.height)
        val small = covers.store("game", picture(64, 32).readBytes())
        assertEquals(64 to 32, covers.load(small)!!.let { it.width to it.height })
        // The first one stays until the game has the second one.
        assertNotNull(covers.load(name))
        covers.remove(name)
        assertNull(covers.load(name))
    }

    @Test
    fun `what is not a picture is refused and leaves nothing`() {
        val covers = Covers(File(folder.root, "covers"))
        val text = folder.newFile("cover.jpg").apply { writeText("hello") }
        assertThrows(IOException::class.java) {
            runBlocking { covers.store("game", text.readBytes()) }
        }
        assertEquals(0, File(folder.root, "covers").listFiles().orEmpty().size)
    }
}
