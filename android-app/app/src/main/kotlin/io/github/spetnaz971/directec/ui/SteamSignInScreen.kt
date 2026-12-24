// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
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
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(screenPadding), Arrangement.spacedBy(16.dp)) {
        ScreenTitle(tr("Connexion à Steam"), model::back)
        val waiting = state as? SignIn.Waiting
        if (waiting != null && waiting.address == null) {
            Confirmation(model, waiting)
        } else if (isWide) {
            Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                ByApplication(model, state, Modifier.weight(1f))
                ByPassword(model, state, Modifier.weight(1f))
            }
        } else {
            ByApplication(model, state, Modifier.fillMaxWidth())
            ByPassword(model, state, Modifier.fillMaxWidth())
        }
        Help(tr("Le mot de passe est chiffré pour Steam et jamais gardé. DirectEC garde une autorisation, chiffrée sur ce téléphone, et la partage avec le client Steam : une seule connexion suffit. Tu peux l'annuler depuis ton compte Steam."))
    }
}

@Composable
private fun ByApplication(model: AppModel, state: SignIn, modifier: Modifier) = Panel(modifier, tr("Avec l'application Steam")) {
    val context = LocalContext.current
    val waiting = state as? SignIn.Waiting
    val address = waiting?.address
    var isMissing by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(20.dp), Alignment.CenterVertically) {
        Box(Modifier.size(168.dp), Alignment.Center) {
            when {
                address != null -> QrCode(waiting.code, Modifier.fillMaxSize())
                state is SignIn.Out -> ActionButton(tr("Nouveau code"), { model.signInToSteam() })
                else -> ProgressLine(null)
            }
        }
        Text(
            if (waiting?.isSeen == true) tr("Confirme la connexion dans l'application Steam.")
            else tr("Scanne ce code avec l'application Steam d'un autre appareil."),
            Modifier.weight(1f),
        )
    }
    ActionButton(
        tr("Ouvrir l'application Steam"), { isMissing = !context.show(address.orEmpty()) },
        isEnabled = address != null, icon = R.drawable.ic_steam,
    )
    if (isMissing) Help(tr("L'application Steam n'est pas installée sur ce téléphone."))
}

private fun Context.show(address: String): Boolean = try {
    startActivity(Intent(Intent.ACTION_VIEW, address.toUri()))
    true
} catch (_: ActivityNotFoundException) {
    false
}

@Composable
private fun QrCode(lines: List<String>, modifier: Modifier) = Surface(modifier, RoundedCornerShape(16.dp), Color.White) {
    val description = tr("Code à scanner")
    Canvas(Modifier.padding(14.dp).semantics { contentDescription = description }) {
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
private fun ByPassword(model: AppModel, state: SignIn, modifier: Modifier) = Panel(modifier, tr("Avec un mot de passe")) {
    val account = rememberTextFieldState()
    val password = remember { TextFieldState() }
    val isReady = account.text.isNotBlank() && password.text.isNotEmpty() && state !is SignIn.Asking
    val signIn = {
        if (isReady) {
            model.signInToSteam(account.content, password.content)
            password.clearText()
        }
    }
    Field(account, Modifier.fillMaxWidth(), tr("Nom de compte"), keyboard = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Next))
    SecretField(password, tr("Mot de passe"), Modifier.fillMaxWidth(), signIn)
    ActionButton(tr("Se connecter"), signIn, isMain = true, isEnabled = isReady)
}

@Composable
private fun Confirmation(model: AppModel, waiting: SignIn.Waiting) = Panel(Modifier.fillMaxWidth(), tr("Confirmation")) {
    val asked = waiting.guards.find { it.kind != "approval" }
    if (waiting.guards.any { it.kind == "approval" }) Text(tr("Confirme la connexion dans l'application Steam."))
    if (asked != null) {
        val code = rememberTextFieldState()
        val send = { if (code.text.isNotBlank()) model.confirmSteam(asked, code.content) }
        Text(labelOf(asked))
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Field(
                code, Modifier.weight(1f), tr("Code"),
                keyboard = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Done), onDone = send,
            )
            ActionButton(tr("Valider"), send, isMain = true, isEnabled = code.text.isNotBlank())
        }
    }
    ProgressLine(null)
}

private fun labelOf(guard: SignInGuard): String = when {
    guard.kind == "application" -> tr("Écris le code affiché par l'application Steam.")
    guard.detail.isEmpty() -> tr("Écris le code reçu par e-mail.")
    else -> tr("Écris le code reçu par e-mail à {0}.", guard.detail)
}
