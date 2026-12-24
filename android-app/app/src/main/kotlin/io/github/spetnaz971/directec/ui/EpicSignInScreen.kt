// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.EPIC_SIGN_IN
import io.github.spetnaz971.directec.data.epicCodeOf
import io.github.spetnaz971.directec.data.isEndOfEpicSignIn

@Composable
fun EpicSignInScreen(model: AppModel) = Column(Modifier.fillMaxSize()) {
    var isLoading by remember { mutableStateOf(true) }
    Row(
        Modifier.fillMaxWidth().padding(start = 20.dp, end = 24.dp, top = 12.dp, bottom = 12.dp),
        Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
    ) {
        IconAction(R.drawable.ic_back, tr("Retour"), model::back)
        Column(Modifier.weight(1f)) {
            Text("Epic Games", style = MaterialTheme.typography.titleLarge)
            Help("epicgames.com")
        }
    }
    Box(Modifier.fillMaxWidth().weight(1f)) {
        AndroidView(
            factory = { context -> pageOf(context, onLoading = { isLoading = it }, onCode = model::signInToEpic) },
            modifier = Modifier.fillMaxSize(),
            onRelease = { page ->
                page.destroy()
                CookieManager.getInstance().removeAllCookies(null)
                WebStorage.getInstance().deleteAllData()
            },
        )
        if (isLoading) ProgressLine(null)
    }
}

@SuppressLint("SetJavaScriptEnabled")
private fun pageOf(context: Context, onLoading: (Boolean) -> Unit, onCode: (String) -> Unit) = WebView(context).apply {
    settings.javaScriptEnabled = true
    settings.domStorageEnabled = true
    settings.allowFileAccess = false
    settings.allowContentAccess = false
    webViewClient = object : WebViewClient() {
        private var isOver = false

        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean = request.url.scheme != "https"

        override fun onPageStarted(view: WebView, url: String, icon: Bitmap?) {
            if (isEndOfEpicSignIn(url)) view.visibility = WebView.INVISIBLE
            onLoading(true)
        }

        override fun onPageFinished(view: WebView, url: String) {
            if (isOver) return
            if (!isEndOfEpicSignIn(url)) return onLoading(false)
            view.evaluateJavascript("document.body.innerText") { text ->
                val code = epicCodeOf(text)
                if (code != null && !isOver) {
                    isOver = true
                    onCode(code)
                } else if (code == null) {
                    view.visibility = WebView.VISIBLE
                    view.loadUrl(EPIC_SIGN_IN)
                }
            }
        }
    }
    loadUrl(EPIC_SIGN_IN)
}
