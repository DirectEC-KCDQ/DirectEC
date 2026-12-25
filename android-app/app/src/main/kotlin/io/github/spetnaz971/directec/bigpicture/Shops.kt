// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.bigpicture

import android.graphics.Bitmap
import android.graphics.Color
import android.view.View
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.core.graphics.createBitmap
import androidx.core.net.toUri
import androidx.core.view.isVisible
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebViewCompat
import io.github.spetnaz971.directec.core.BigPictureOpening
import io.github.spetnaz971.directec.core.json
import kotlin.math.roundToInt
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonArrayBuilder
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

private const val PORT = "directecShop"

internal const val BLANK = "data:text/html,%3Cbody%3E%3C%2Fbody%3E"

internal interface ShopEars {
    fun hear(id: Int, name: String, values: JsonArray)

    fun follow(address: String)
}

private val JsonElement?.text: String get() = (this as? JsonPrimitive)?.contentOrNull.orEmpty()
private val JsonElement?.number: Double get() = (this as? JsonPrimitive)?.doubleOrNull ?: 0.0
private val JsonElement?.isTrue: Boolean get() = (this as? JsonPrimitive)?.booleanOrNull == true

internal class Shops(private val room: FrameLayout, private val opening: BigPictureOpening, private val ears: ShopEars) {
    private inner class Shop(val id: Int, agent: String) {
        var reply: JavaScriptReplyProxy? = null
        val page = SteamPage(room.context, agent, opening.version)

        init {
            page.isVisible = false
            page.setBackgroundColor(Color.BLACK)
            page.webViewClient = Client(this)
            page.webChromeClient = object : WebChromeClient() {
                override fun onReceivedTitle(view: WebView, title: String?) = tell("set-title") { add(title.orEmpty()) }

                override fun getDefaultVideoPoster(): Bitmap = createBitmap(1, 1)
            }
            val sites = opening.sites.toSet()
            WebViewCompat.addWebMessageListener(page, PORT, sites) { _, message, _, isMain, answer ->
                if (!isMain) return@addWebMessageListener
                reply = answer
                val (name, text) = message.data?.let { json.parseToJsonElement(it).jsonArray } ?: return@addWebMessageListener
                if (name.text.isNotEmpty()) tell("message") { add(name); add(text); add(page.url.orEmpty()) }
            }
            WebViewCompat.addDocumentStartJavaScript(page, opening.shop, sites)
        }

        fun tell(name: String, values: JsonArrayBuilder.() -> Unit) = ears.hear(id, name, buildJsonArray(values))

        private var known: JsonObject? = null

        fun tellHistory() {
            val list = page.copyBackForwardList()
            val history = buildJsonObject {
                put("index", list.currentIndex.coerceAtLeast(0))
                putJsonArray("entries") {
                    if (list.size == 0) addJsonObject { put("url", BLANK) }
                    for (at in 0 until list.size) addJsonObject { put("url", list.getItemAtIndex(at).url) }
                }
            }
            if (history == known) return
            known = history
            tell("history-changed") { add(history) }
            tell("can-go-back-forward-changed") { add(page.canGoBack()); add(page.canGoForward()) }
        }

        fun send(name: String, text: String) {
            reply?.postMessage(buildJsonArray { add(name); add(text) }.toString())
        }
    }

    private val shops = mutableMapOf<Int, Shop>()

    var scale = 1f

    fun under(x: Float, y: Float): View? = shops.values.map { it.page }.find { page ->
        page.isVisible && x >= page.x && y >= page.y && x < page.x + page.width && y < page.y + page.height
    }

    fun call(id: Int, call: String, values: JsonArray) {
        val first = values.firstOrNull()
        if (call == "Create") return create(id, (first as? JsonObject)?.get("strUserAgentIdentifier").text)
        val shop = shops[id] ?: return
        val page = shop.page
        when (call) {
            "Destroy" -> remove(id)
            "SetVisible" -> page.isVisible = first.isTrue
            "SetBounds" -> place(page, values.map { it.number })
            "SetFocus" -> if (first.isTrue) page.requestFocus() else page.clearFocus()
            "LoadURL" -> load(page, first.text)
            "Reload" -> page.reload()
            "GoBack" -> page.goBack()
            "GoForward" -> page.goForward()
            "PostMessage" -> shop.send(first.text, values.getOrNull(1).text)
            "Type" -> shop.send("Type", first.text)
            "FindInPage" -> page.findAllAsync(first.text)
            "StopFindInPage" -> page.clearMatches()
        }
    }

    private fun create(id: Int, agent: String) {
        val shop = Shop(id, agent)
        shops[id] = shop
        room.addView(shop.page, 0, FrameLayout.LayoutParams(1, 1))
        shop.page.loadUrl(BLANK)
        shop.tellHistory()
    }

    private fun place(page: View, bounds: List<Double>) {
        if (bounds.size < 4) return
        val (x, y, width, height) = bounds.map { (it * scale).roundToInt() }
        page.layoutParams = FrameLayout.LayoutParams(width.coerceAtLeast(1), height.coerceAtLeast(1)).apply {
            leftMargin = x
            topMargin = y
        }
    }

    private fun load(page: WebView, address: String) {
        if (address.startsWith("https://") || address.startsWith("data:text/html,")) page.loadUrl(address)
    }

    private fun remove(id: Int) {
        val shop = shops.remove(id) ?: return
        room.removeView(shop.page)
        shop.page.destroy()
    }

    fun close() = shops.keys.toList().forEach(::remove)

    fun pause() = shops.values.forEach { it.page.onPause() }

    fun resume() = shops.values.forEach { it.page.onResume() }

    private fun isValve(address: String?): Boolean {
        val place = address?.toUri() ?: return false
        return "${place.scheme}://${place.host}" in opening.sites
    }

    private inner class Client(private val shop: Shop) : WebViewClient() {
        private var hasFailed = false

        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean = when (request.url.scheme) {
            "https" -> false
            "steam" -> {
                if (isValve(view.url)) ears.follow(request.url.toString())
                true
            }
            else -> true
        }

        override fun onPageStarted(view: WebView, url: String, icon: Bitmap?) {
            hasFailed = false
            shop.page.usesPhoneKeyboard = !isValve(url)
            if (!isValve(url)) shop.reply = null
            shop.tell("start-request") { add(url) }
            shop.tell("start-loading") { add(url) }
        }

        override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) = shop.tellHistory()

        override fun onPageFinished(view: WebView, url: String) {
            if (!hasFailed) shop.tell("finished-request") { add(url); add(view.title.orEmpty()) }
            shop.tellHistory()
        }

        override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
            if (!request.isForMainFrame) return
            hasFailed = true
            shop.tell("load-error") { add(error.errorCode); add(request.url.toString()); add(error.description.toString()) }
        }

        override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
            shop.tell("before-close") {}
            remove(shop.id)
            return true
        }
    }
}
