// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.SteamEntry
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.session.SessionLaunch

/** What the player should know about the saves of a game, and whether to worry. */
fun cloudLabel(state: String): Pair<String, Boolean>? = when (state) {
    "synchronized" -> "Sauvegardes à jour" to false
    "in-progress" -> "Synchronisation inachevée" to true
    "changes-in-cloud" -> "Plus récent dans le cloud" to false
    "changes-locally" -> "Pas encore envoyé au cloud" to true
    "conflict" -> "Conflit : Steam demandera laquelle garder" to true
    "disabled" -> "Cloud désactivé" to false
    else -> null
}

@Composable
fun SteamScreen(model: AppModel, start: (SessionLaunch) -> Unit) {
    val steam by model.steam.collectAsStateWithLifecycle()
    val games by model.library.games.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) { model.refreshSteam() }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item { ScreenTitle("Steam", onBack = null) }
        val status = steam ?: return@LazyColumn
        if (!status.isInstalled) {
            item { InstallSteam(model, start) }
            return@LazyColumn
        }
        item {
            Panel(Modifier.fillMaxWidth()) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    ActionButton("Big Picture", { model.openSteam(true, start) }, isMain = true, icon = R.drawable.ic_play)
                    ActionButton("Fenêtre classique", { model.openSteam(false, start) })
                }
                Help("La connexion se fait dans Steam : DirectEC ne voit ni ton compte, ni ton mot de passe.")
            }
        }
        if (status.apps.isEmpty()) item { Text("Installe un jeu depuis Big Picture : il apparaîtra ici et parmi tes jeux.") }
        items(status.apps, key = { it.app.id }) { entry ->
            SteamRow(model, entry, games.find { it.isFromSteam && it.steamApp == entry.app.id })
        }
    }
}

@Composable
private fun InstallSteam(model: AppModel, start: (SessionLaunch) -> Unit) {
    val received by model.steamDownload.collectAsStateWithLifecycle()
    Panel(Modifier.fillMaxWidth(), "Installer Steam") {
        Text("Le client Steam officiel, téléchargé chez Valve, avec Big Picture et tes sauvegardes dans le cloud.")
        received?.let {
            Text("${readableSize(it)} reçus")
            LinearProgressIndicator(Modifier.fillMaxWidth())
        }
        ActionButton(
            if (received == null) "Installer" else "Téléchargement…",
            { model.installSteam(start) },
            isMain = true,
            isEnabled = received == null,
            icon = R.drawable.ic_steam,
        )
        Help("Facultatif : DirectEC n'a pas besoin de Steam, ni d'un compte, pour tes autres jeux.")
    }
}

@Composable
private fun SteamRow(model: AppModel, entry: SteamEntry, game: Game?) = Panel(Modifier.fillMaxWidth()) {
    val app = entry.app
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
        FileCover(model.covers, app.name, entry.picture, Modifier.width(56.dp).aspectRatio(COVER_RATIO).clip(MaterialTheme.shapes.small))
        Column(Modifier.weight(1f), Arrangement.spacedBy(6.dp)) {
            Text(app.name, style = MaterialTheme.typography.titleMedium)
            if (app.isInstalled) {
                cloudLabel(app.cloud)?.let { (label, isWarning) -> Badge(label, isWarning) }
                Help(readableSize(app.bytes))
            } else if (app.bytesToDownload > 0) {
                Help("${readableSize(app.bytesDownloaded)} sur ${readableSize(app.bytesToDownload)}, à finir dans Steam")
                LinearProgressIndicator({ app.bytesDownloaded.toFloat() / app.bytesToDownload }, Modifier.fillMaxWidth())
            } else {
                Help("À finir d'installer dans Steam")
            }
        }
        if (game != null) ActionButton("Ouvrir", { model.open(Screen.GamePage(game.id)) })
    }
}
