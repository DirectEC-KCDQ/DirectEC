// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.SignInGuard
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.SignIn
import kotlin.math.floor

@Composable
fun SteamSignInScreen(model: AppModel, isWide: Boolean) {
    val state by model.steamAccount.state.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) { if (model.steamAccount.state.value !is SignIn.Waiting) model.signInToSteam() }
    Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        Column(
            Modifier.fillMaxWidth()
                .padding(start = 28.dp, end = 28.dp, top = if (isWide) 36.dp else 92.dp, bottom = 24.dp),
            Arrangement.spacedBy(if (isWide) 32.dp else 40.dp),
            Alignment.CenterHorizontally,
        ) {
            SteamLogo(if (isWide) 38.dp else 44.dp)
            val waiting = state as? SignIn.Waiting
            if (waiting != null && waiting.address == null) {
                Confirmation(model, waiting)
            } else if (isWide) {
                Row(Modifier.height(IntrinsicSize.Min), Arrangement.spacedBy(56.dp), Alignment.CenterVertically) {
                    ByPassword(model, state, Modifier.width(320.dp))
                    Box(Modifier.width(1.dp).fillMaxHeight().background(MaterialTheme.colorScheme.surfaceContainerHigh))
                    ByApplication(model, state, 142.dp, Modifier.width(260.dp))
                }
            } else {
                ByPassword(model, state, Modifier.fillMaxWidth())
                ByApplication(model, state, 190.dp, Modifier.fillMaxWidth())
            }
        }
        Box(Modifier.padding(start = 20.dp, top = 12.dp)) { IconAction(R.drawable.ic_back, tr("Retour"), model::back) }
    }
}

@Composable
private fun ByApplication(model: AppModel, state: SignIn, side: Dp, modifier: Modifier) =
    Column(modifier, Arrangement.spacedBy(12.dp), Alignment.CenterHorizontally) {
        val context = LocalContext.current
        val waiting = state as? SignIn.Waiting
        val address = waiting?.address
        var isMissing by remember { mutableStateOf(false) }
        Box(Modifier.size(side), Alignment.Center) {
            when {
                address != null -> QrCode(waiting.code, Modifier.fillMaxSize())
                state is SignIn.Out || state is SignIn.In -> ActionButton(tr("Nouveau code"), { model.signInToSteam() })
                else -> ProgressLine(null)
            }
        }
        Text(
            if (waiting?.isSeen == true) tr("Confirme la connexion dans l'application Steam.") else tr("Ou scanne avec l'application Steam"),
            textAlign = TextAlign.Center,
        )
        ActionButton(tr("Ouvrir l'application Steam"), { isMissing = !context.show(address.orEmpty()) }, isEnabled = address != null)
        if (isMissing) Help(tr("L'application Steam n'est pas installée sur ce téléphone."))
    }

internal fun Context.show(address: String): Boolean = try {
    startActivity(Intent(Intent.ACTION_VIEW, address.toUri()))
    true
} catch (_: ActivityNotFoundException) {
    false
}

@Composable
private fun QrCode(lines: List<String>, modifier: Modifier) = Surface(modifier, RoundedCornerShape(14.dp), Color.White) {
    val description = tr("Code à scanner")
    Canvas(Modifier.padding(10.dp).semantics { contentDescription = description }) {
        if (lines.isEmpty()) return@Canvas
        val side = floor(size.minDimension / lines.size)
        val edge = floor((size.minDimension - side * lines.size) / 2)
        lines.forEachIndexed { y, line ->
            line.forEachIndexed { x, dot ->
                if (dot == '1') drawRect(Color.Black, Offset(edge + x * side, edge + y * side), Size(side, side))
            }
        }
    }
}

@Composable
private fun ByPassword(model: AppModel, state: SignIn, modifier: Modifier) = Column(modifier, Arrangement.spacedBy(14.dp)) {
    val account = rememberTextFieldState()
    val password = remember { TextFieldState() }
    val isReady = account.text.isNotBlank() && password.text.isNotEmpty() && state !is SignIn.Asking
    val signIn = {
        if (isReady) {
            model.signInToSteam(account.content, password.content)
            password.clearText()
        }
    }
    Named(tr("Nom de compte")) {
        Field(account, it, keyboard = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Next))
    }
    Named(tr("Mot de passe")) { SecretField(password, it, signIn) }
    ActionButton(tr("Se connecter"), signIn, Modifier.fillMaxWidth(), isMain = true, isEnabled = isReady)
}

@Composable
internal fun Named(name: String, field: @Composable (Modifier) -> Unit) = Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
    Text(
        name, Modifier.clearAndSetSemantics {}, color = MaterialTheme.colorScheme.onSurfaceVariant,
        style = MaterialTheme.typography.bodySmall,
    )
    field(Modifier.fillMaxWidth().semantics { contentDescription = name })
}

@Composable
private fun Confirmation(model: AppModel, waiting: SignIn.Waiting) = Column(
    Modifier.widthIn(max = 420.dp).fillMaxWidth(), Arrangement.spacedBy(16.dp), Alignment.CenterHorizontally,
) {
    val asked = waiting.guards.find { it.kind != "approval" }
    if (waiting.guards.any { it.kind == "approval" }) {
        Text(tr("Confirme la connexion dans l'application Steam."), textAlign = TextAlign.Center)
    }
    if (asked != null) {
        val code = rememberTextFieldState()
        val send = { if (code.text.isNotBlank()) model.confirmSteam(asked, code.content) }
        Named(labelOf(asked)) {
            Field(code, it, keyboard = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Done), onDone = send)
        }
        ActionButton(tr("Valider"), send, Modifier.fillMaxWidth(), isMain = true, isEnabled = code.text.isNotBlank())
    }
    ProgressLine(null)
}

private fun labelOf(guard: SignInGuard): String = when {
    guard.kind == "application" -> tr("Écris le code affiché par l'application Steam.")
    guard.detail.isEmpty() -> tr("Écris le code reçu par e-mail.")
    else -> tr("Écris le code reçu par e-mail à {0}.", guard.detail)
}
