// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import androidx.compose.ui.graphics.asAndroidBitmap
import io.github.spetnaz971.directec.data.Covers
import io.github.spetnaz971.directec.data.withoutClearEdges
import java.io.File
import java.io.IOException
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assume.assumeFalse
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

    private fun needsDecoder() = assumeFalse(System.getProperty("os.name").orEmpty().startsWith("Windows"))

    @Test
    fun `huge pictures become small copies`() = runBlocking {
        needsDecoder()
        val covers = Covers(File(folder.root, "covers"))
        val original = picture(2000, 3000)
        val name = covers.store("game", original.readBytes())
        original.delete()
        val copy = covers.load(name)!!
        assertEquals(720 to 1080, copy.width to copy.height)
        val small = covers.store("game", picture(64, 32).readBytes())
        assertEquals(64 to 32, covers.load(small)!!.let { it.width to it.height })
        assertNotNull(covers.load(name))
        covers.remove(name)
        assertNull(covers.load(name))
    }

    @Test
    fun `the empty edge of an icon is cut`() = runBlocking {
        val icon = Bitmap.createBitmap(256, 256, Bitmap.Config.ARGB_8888)
        Canvas(icon).drawRect(1f, 1f, 256f, 255f, Paint().apply { color = Color.BLUE })
        val covers = Covers(folder.root) { icon }
        val shown = covers.read(folder.newFile())!!
        assertEquals(255 to 254, shown.width to shown.height)
        assertEquals(Color.BLUE, shown.asAndroidBitmap().getPixel(0, 0))
        val blue = Bitmap.createBitmap(4, 8, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.BLUE) }
        assertEquals(4 to 8, withoutClearEdges(blue).let { it.width to it.height })
        val clear = Bitmap.createBitmap(4, 8, Bitmap.Config.ARGB_8888)
        assertEquals(4 to 8, withoutClearEdges(clear).let { it.width to it.height })
    }

    @Test
    fun `what is not a picture is refused and leaves nothing`() {
        needsDecoder()
        val covers = Covers(File(folder.root, "covers"))
        val text = folder.newFile("cover.jpg").apply { writeText("hello") }
        assertThrows(IOException::class.java) {
            runBlocking { covers.store("game", text.readBytes()) }
        }
        assertEquals(0, File(folder.root, "covers").listFiles().orEmpty().size)
    }
}
