// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.bigpicture

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Color
import android.os.Build
import android.util.Log
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.webkit.CookieManager
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.ProfileStore
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.PageFile
import java.io.Closeable
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URI
import java.util.concurrent.ConcurrentHashMap
import java.util.zip.ZipFile

private const val PROFILE = "steam"

fun canShowPages(context: Context): Boolean = WebViewCompat.getCurrentWebViewPackage(context) != null &&
    WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER) &&
    WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)

internal fun WebView.listen(port: String, origins: Set<String>, hear: (String?, JavaScriptReplyProxy) -> Unit) {
    if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
        WebViewCompat.addWebMessageListener(this, port, origins) { _, message, _, isMain, answer ->
            if (isMain) hear(message.data, answer)
        }
    }
}

internal fun WebView.runFirst(script: String, origins: Set<String>) {
    if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
        WebViewCompat.addDocumentStartJavaScript(this, script, origins)
    }
}

internal fun JavaScriptReplyProxy.tell(text: String) {
    if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) postMessage(text)
}

internal fun steamCookies(): CookieManager = if (WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) {
    ProfileStore.getInstance().getOrCreateProfile(PROFILE).cookieManager
} else {
    CookieManager.getInstance()
}

internal fun agentOf(usual: String, name: String, version: Long): String = usual
    .replaceFirst(Regex("\\([^)]*\\)"), "(Linux; Android ${Build.VERSION.RELEASE}; $name/$version; )")
    .replace(" Version/4.0", "")
    .replace(" Mobile ", " ")

@SuppressLint("SetJavaScriptEnabled", "ViewConstructor")
internal class SteamPage(context: Context, agent: String, version: Long) : WebView(context) {
    var usesPhoneKeyboard = false

    init {
        if (WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)) WebViewCompat.setProfile(this, PROFILE)
        settings.run {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            mediaPlaybackRequiresUserGesture = false
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            useWideViewPort = true
            loadWithOverviewMode = true
            textZoom = 100
            userAgentString = agentOf(userAgentString, agent, version)
        }
        steamCookies().setAcceptThirdPartyCookies(this, true)
        isVerticalScrollBarEnabled = false
        isHorizontalScrollBarEnabled = false
        overScrollMode = OVER_SCROLL_NEVER
        setBackgroundColor(Color.TRANSPARENT)
        setRendererPriorityPolicy(RENDERER_PRIORITY_IMPORTANT, true)
    }

    override fun onCheckIsTextEditor(): Boolean = usesPhoneKeyboard && super.onCheckIsTextEditor()

    override fun onCreateInputConnection(attributes: EditorInfo): InputConnection? =
        if (usesPhoneKeyboard) super.onCreateInputConnection(attributes) else null
}

internal class PageFiles(private val core: Core) : Closeable {
    private val archives = ConcurrentHashMap<String, ZipFile>()

    fun open(address: String): Pair<PageFile, InputStream>? = try {
        core.fileOfBigPicture(address)?.let { file -> streamOf(file)?.let { file to it } }
    } catch (error: CoreException) {
        unreadable(address, error)
    } catch (error: IOException) {
        unreadable(address, error)
    }

    private fun unreadable(address: String, error: Exception): Pair<PageFile, InputStream>? {
        Log.w("BigPicture", "${address.substringBefore('?')}: ${error.message}")
        return null
    }

    private fun streamOf(place: PageFile): InputStream? {
        place.text?.let { return it.byteInputStream() }
        val file = place.file ?: return null
        val entry = place.entry ?: return File(file).inputStream()
        val archive = archives.getOrPut(file) { ZipFile(file) }
        return archive.getEntry(entry)?.let(archive::getInputStream)
    }

    override fun close() {
        archives.values.forEach(ZipFile::close)
        archives.clear()
    }
}

private const val AVATARS = "https://avatars.akamai.steamstatic.com/"
private val AVATAR = Regex("/clientassets/avatars/([0-9a-f]{40}(?:_medium|_full)?\\.(?:jpg|png|gif))")

internal fun avatarOf(path: String?): String? = path?.let { AVATAR.matchEntire(it)?.groupValues?.get(1) }

internal class Avatars(private val folder: File) {
    fun open(name: String): InputStream? = try {
        val file = File(folder, name)
        if (!file.isFile) fetch(name, file)
        file.inputStream()
    } catch (error: IOException) {
        Log.w("BigPicture", "a picture of a player: ${error.message?.substringBefore("http")}")
        null
    }

    private fun fetch(name: String, file: File) {
        folder.mkdirs()
        val connection = URI(AVATARS + name).toURL().openConnection() as HttpURLConnection
        connection.connectTimeout = TIMEOUT_MS
        connection.readTimeout = TIMEOUT_MS
        val new = File.createTempFile("avatar", null, folder)
        try {
            connection.inputStream.use { source -> new.outputStream().use { source.copyTo(it) } }
            if (!new.renameTo(file)) throw IOException("cannot be kept")
        } finally {
            new.delete()
            connection.disconnect()
        }
    }

    private companion object {
        const val TIMEOUT_MS = 8_000
    }
}

internal class PageClient(
    private val origin: String,
    private val files: PageFiles,
    private val avatars: Avatars,
    private val onGone: () -> Unit,
) : WebViewClient() {
    override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
        val address = request.url.toString()
        if (!address.startsWith("$origin/")) return null
        avatarOf(request.url.path)?.let { name ->
            val picture = avatars.open(name) ?: return missing()
            return WebResourceResponse("image/${name.substringAfterLast('.').replace("jpg", "jpeg")}", null, picture)
        }
        val (file, content) = files.open(address) ?: return missing()
        val charset = "utf-8".takeIf { file.kind.startsWith("text/") || file.kind.endsWith("json") || file.kind.endsWith("javascript") }
        return WebResourceResponse(file.kind, charset, content)
    }

    override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
        !request.url.toString().startsWith("$origin/")

    override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
        onGone()
        return true
    }

    private fun missing() = WebResourceResponse("text/plain", "utf-8", 404, "Not Found", emptyMap(), "".byteInputStream())
}
