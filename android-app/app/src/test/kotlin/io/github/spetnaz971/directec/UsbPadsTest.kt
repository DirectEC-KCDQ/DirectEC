// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Application
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.hardware.input.InputManager
import android.hardware.usb.UsbConfiguration
import android.hardware.usb.UsbConstants
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbEndpoint
import android.hardware.usb.UsbInterface
import android.hardware.usb.UsbManager
import android.os.Looper
import android.os.Parcelable
import androidx.test.core.app.ApplicationProvider
import io.github.spetnaz971.directec.data.RumbleTarget
import io.github.spetnaz971.directec.session.Controllers
import io.github.spetnaz971.directec.session.PadActivity
import io.github.spetnaz971.directec.session.PadListener
import io.github.spetnaz971.directec.session.PadSink
import io.github.spetnaz971.directec.session.UsbPads
import java.time.Duration
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.util.ReflectionHelpers
import org.robolectric.util.ReflectionHelpers.ClassParameter.from
import org.xmlpull.v1.XmlPullParser

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class UsbPadsTest {
    private val context = ApplicationProvider.getApplicationContext<Application>()
    private val usb = context.getSystemService(UsbManager::class.java)
    private val activity = ComponentName(context, PadActivity::class.java)

    private val listener = object : PadListener {
        override val use: PadListener.Use? = null
        override fun answer(button: Int) = Unit
        override fun key(keyCode: Int, isDown: Boolean, repeat: Int) = Unit
    }
    private val seen = mutableListOf<String>()
    private val sink = object : PadSink {
        override fun send(slot: Int, vendor: Int, product: Int, version: Int, buttons: Int, axes: ShortArray, name: String) {
            seen += name
        }

        override fun gone(slot: Int) = Unit
    }
    private val controllers = Controllers(context.getSystemService(InputManager::class.java), true, {}, {}, {}, sink)
    private val pads = UsbPads(context, controllers, listener)

    private fun controller(name: String): UsbDevice {
        val ends = listOf(0x81, 0x01).map { address ->
            ReflectionHelpers.callConstructor(
                UsbEndpoint::class.java, *Array(4) { from(Int::class.java, listOf(address, UsbConstants.USB_ENDPOINT_XFER_INT, 32, 4)[it]) },
            )
        }
        val number = Int::class.java
        val text = String::class.java
        val place = ReflectionHelpers.callConstructor(
            UsbInterface::class.java, from(number, 0), from(number, 0), from(text, null), from(number, 255), from(number, 93), from(number, 1),
        )
        ReflectionHelpers.callInstanceMethod<Unit>(place, "setEndpoints", from(Array<Parcelable>::class.java, ends.toTypedArray<Parcelable>()))
        val configuration = ReflectionHelpers.callConstructor(
            UsbConfiguration::class.java, from(number, 1), from(text, null), from(number, 0), from(number, 0),
        )
        ReflectionHelpers.callInstanceMethod<Unit>(configuration, "setInterfaces", from(Array<Parcelable>::class.java, arrayOf<Parcelable>(place)))
        val builder = ReflectionHelpers.callConstructor(
            Class.forName("android.hardware.usb.UsbDevice\$Builder"),
            from(String::class.java, name), from(Int::class.java, 0x045E), from(Int::class.java, 0x028E), from(Int::class.java, 255),
            from(Int::class.java, 255), from(Int::class.java, 255), from(String::class.java, "Maker"), from(String::class.java, "Controller"),
            from(String::class.java, "1.10"), from(Array<UsbConfiguration>::class.java, arrayOf(configuration)), from(String::class.java, "1"),
            *Array(5) { from(Boolean::class.java, false) },
        )
        val reader = Class.forName("android.hardware.usb.IUsbSerialReader")
        return ReflectionHelpers.callInstanceMethod(builder, "build", from(reader, ReflectionHelpers.createNullProxy(reader)))
    }

    private fun isOffered() = context.packageManager.queryIntentActivities(
        Intent(UsbManager.ACTION_USB_DEVICE_ATTACHED), PackageManager.GET_META_DATA,
    ).any { it.activityInfo.name == activity.className }

    private fun later(milliseconds: Long) = shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(milliseconds))

    private fun answer() {
        context.sendBroadcast(UsbPads.answer(context))
        later(0)
    }

    @Test
    fun `Android knows the controllers that can be given for good`() {
        val flags = PackageManager.MATCH_DISABLED_COMPONENTS or PackageManager.GET_META_DATA
        val info = context.packageManager.getActivityInfo(activity, flags)
        val filter = info.loadXmlMetaData(context.packageManager, UsbManager.ACTION_USB_DEVICE_ATTACHED)
        do {
            val part = filter.next()
        } while (part != XmlPullParser.START_TAG || filter.name != "usb-device")
        assertEquals(listOf("255", "93", "1"), listOf("class", "subclass", "protocol").map { filter.getAttributeValue(null, it) })
        assertFalse(isOffered())
    }

    @Test
    fun `the choice is offered with the question, and not after a refusal`() {
        val device = controller("/dev/bus/usb/001/002")
        shadowOf(usb).addOrUpdateUsbDevice(device, false)
        pads.start()
        pads.isWanted = true
        assertTrue(pads.canAsk)
        later(500)
        assertFalse(isOffered())
        later(600)
        assertTrue(isOffered())
        answer()
        assertFalse(isOffered())
        pads.look()
        later(2_000)
        assertFalse(isOffered())
        pads.askAgain()
        assertTrue(isOffered())
        shadowOf(usb).addOrUpdateUsbDevice(device, true)
        answer()
        assertTrue(isOffered())
        pads.stop()
    }

    @Test
    fun `a controller given for good is allowed without a question`() {
        val device = controller("/dev/bus/usb/001/003")
        shadowOf(usb).addOrUpdateUsbDevice(device, false)
        pads.start()
        pads.isWanted = true
        shadowOf(usb).addOrUpdateUsbDevice(device, true)
        later(2_000)
        assertFalse(isOffered())
        assertFalse(pads.canAsk)
        assertTrue(seen.isNotEmpty())
        pads.stop()
    }

    @Test
    fun `a controller stays with Android unless its motors are asked for`() {
        val device = controller("/dev/bus/usb/001/004")
        shadowOf(usb).addOrUpdateUsbDevice(device, true)
        pads.start()
        for (target in listOf(RumbleTarget.Auto, RumbleTarget.Phone, RumbleTarget.Off)) {
            pads.isWanted = target.takesController
            later(2_000)
            assertTrue("$target", seen.isEmpty())
        }
        pads.stop()
        for (target in listOf(RumbleTarget.Controller, RumbleTarget.Both)) {
            pads.isWanted = target.takesController
            pads.start()
            later(0)
            assertTrue("$target", seen.isNotEmpty())
            pads.stop()
            seen.clear()
        }
    }

    @Test
    fun `a player who changes their mind gets the controller back and no question`() {
        shadowOf(usb).addOrUpdateUsbDevice(controller("/dev/bus/usb/001/006"), true)
        pads.start()
        pads.isWanted = true
        later(0)
        assertTrue(seen.isNotEmpty())
        pads.isWanted = false
        seen.clear()
        pads.isWanted = true
        later(0)
        assertTrue(seen.isNotEmpty())
        pads.isWanted = false

        shadowOf(usb).addOrUpdateUsbDevice(controller("/dev/bus/usb/001/007"), false)
        pads.isWanted = true
        later(500)
        pads.isWanted = false
        later(2_000)
        assertFalse(isOffered())
        pads.stop()
    }

    @Test
    fun `a controller that was not allowed is not asked for without a need`() {
        shadowOf(usb).addOrUpdateUsbDevice(controller("/dev/bus/usb/001/005"), false)
        pads.start()
        later(2_000)
        assertFalse(isOffered())
        assertTrue(seen.isEmpty())
        pads.stop()
    }

    @Test
    fun `what Android opens shows nothing and tells the session`() {
        val opened = Robolectric.buildActivity(PadActivity::class.java).create().get()
        assertTrue(opened.isFinishing)
        assertTrue(shadowOf(context).broadcastIntents.any { it.filterEquals(UsbPads.answer(context as Context)) })
    }
}
