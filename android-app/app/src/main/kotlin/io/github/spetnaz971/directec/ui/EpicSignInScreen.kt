// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.view.ViewGroup.LayoutParams
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.webkit.CookieManager
import android.webkit.RenderProcessGoneDetail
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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.net.toUri
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.EPIC_SIGN_IN
import io.github.spetnaz971.directec.data.epicCodeOf
import io.github.spetnaz971.directec.data.isEndOfEpicSignIn
import io.github.spetnaz971.directec.data.pastedEpicCode

@Composable
fun EpicSignInScreen(model: AppModel) = Column(Modifier.fillMaxSize()) {
    var isLoading by remember { mutableStateOf(true) }
    var host by remember { mutableStateOf(EPIC_SIGN_IN.toUri().host) }
    var isOutside by rememberSaveable { mutableStateOf(false) }
    Row(
        Modifier.fillMaxWidth().padding(start = 20.dp, end = 24.dp, top = 12.dp, bottom = 12.dp),
        Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
    ) {
        IconAction(R.drawable.ic_back, tr("Retour"), model::back)
        EpicLogo(44.dp)
        Column(Modifier.weight(1f)) {
            Text("Epic Games", style = MaterialTheme.typography.titleLarge)
            if (!isOutside) Help(host.orEmpty())
        }
        if (!isOutside) ActionButton(tr("Navigateur"), { isOutside = true })
    }
    if (isOutside) return@Column ByBrowser(model)
    Box(Modifier.fillMaxWidth().weight(1f)) {
        AndroidView(
            factory = { context ->
                pageOf(context, onLoading = { isLoading = it }, onHost = { host = it }, onCode = model::signInToEpic, onGone = { isOutside = true })
            },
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

@Composable
private fun ByBrowser(model: AppModel) = Column(
    Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 28.dp, vertical = 12.dp),
    Arrangement.spacedBy(16.dp), Alignment.CenterHorizontally,
) {
    val context = LocalContext.current
    val pasted = remember { TextFieldState() }
    var isMissing by remember { mutableStateOf(false) }
    val code = pastedEpicCode(pasted.content)
    val signIn = { if (code != null) model.signInToEpic(code) }
    Column(Modifier.widthIn(max = 420.dp).fillMaxWidth(), Arrangement.spacedBy(16.dp)) {
        Text(tr("Connecte-toi dans ton navigateur, puis copie tout le texte de la dernière page."))
        ActionButton(tr("Ouvrir le navigateur"), { isMissing = !context.show(EPIC_SIGN_IN) }, Modifier.fillMaxWidth(), isMain = code == null)
        if (isMissing) Help(tr("Aucun navigateur n'est installé sur ce téléphone."))
        Named(tr("Texte copié")) {
            Field(pasted, it, keyboard = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Done), onDone = signIn)
        }
        if (code == null && pasted.text.isNotBlank()) Help(tr("Ce texte ne contient pas de code d'Epic Games."))
        ActionButton(tr("Se connecter"), signIn, Modifier.fillMaxWidth(), isMain = code != null, isEnabled = code != null)
        Help(tr("Ce code sert une seule fois, pendant quelques minutes. Ne le donne à personne."))
    }
}

@SuppressLint("SetJavaScriptEnabled")
internal fun pageOf(
    context: Context,
    onLoading: (Boolean) -> Unit,
    onHost: (String?) -> Unit,
    onCode: (String) -> Unit,
    onGone: () -> Unit = {},
) = WebView(context).apply {
    layoutParams = LayoutParams(MATCH_PARENT, MATCH_PARENT)
    settings.javaScriptEnabled = true
    settings.domStorageEnabled = true
    settings.allowFileAccess = false
    settings.allowContentAccess = false
    webViewClient = object : WebViewClient() {
        private var isOver = false

        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean = request.url.scheme != "https"

        override fun onPageStarted(view: WebView, url: String, icon: Bitmap?) {
            if (isEndOfEpicSignIn(url)) view.visibility = WebView.INVISIBLE
            onHost(url.toUri().host)
            onLoading(true)
        }

        override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
            onGone()
            return true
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
