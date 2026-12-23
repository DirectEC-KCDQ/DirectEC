// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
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
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.SteamSpeed
import io.github.spetnaz971.directec.session.SessionLaunch

/** What the player should know about the saves of a game, and whether to worry. */
fun cloudLabel(state: String): Pair<String, Boolean>? = when (state) {
    "synchronized" -> tr("Sauvegardes à jour") to false
    "in-progress" -> tr("Synchronisation inachevée") to true
    "changes-in-cloud" -> tr("Plus récent dans le cloud") to false
    "changes-locally" -> tr("Pas encore envoyé au cloud") to true
    "conflict" -> tr("Conflit : Steam demandera laquelle garder") to true
    "disabled" -> tr("Cloud désactivé") to false
    else -> null
}

@Composable
internal fun SteamList(model: AppModel, start: (SessionLaunch) -> Unit, header: LazyListScope.() -> Unit) {
    val steam by model.steam.collectAsStateWithLifecycle()
    val games by model.library.games.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) { model.refreshSteam() }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        header()
        val status = steam ?: return@LazyColumn
        if (!status.isInstalled) {
            item { InstallSteam(model, start) }
            return@LazyColumn
        }
        item {
            Panel(Modifier.fillMaxWidth()) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    ActionButton("Big Picture", { model.openSteam(true, start = start) }, isMain = true, icon = R.drawable.ic_play)
                    ActionButton(tr("Fenêtre classique"), { model.openSteam(false, start = start) })
                    ActionButton(tr("Téléchargements"), { model.openSteam(false, "downloads", start) })
                    ActionButton(tr("Boutique"), { model.openSteam(false, "store", start) })
                }
                Help(tr("La connexion se fait dans Steam : DirectEC ne voit ni ton compte, ni ton mot de passe."))
            }
        }
        item { SteamOptions(model) }
        if (status.apps.isEmpty()) item { Text(tr("Installe un jeu depuis Big Picture : il apparaîtra ici et parmi tes jeux.")) }
        items(status.apps, key = { it.app.id }) { entry ->
            SteamRow(model, entry, games.find { it.isFromSteam && it.steamApp == entry.app.id })
        }
    }
}

@Composable
private fun SteamOptions(model: AppModel) {
    val options by model.preferences.options.collectAsStateWithLifecycle()
    Panel(Modifier.fillMaxWidth(), tr("Vitesse de téléchargement")) {
        Choice(SteamSpeed.entries.map { it to it.label }, options.steamSpeed, model::chooseSteamSpeed)
        Help(options.steamSpeed.help)
        Help(tr("Prend effet à la prochaine ouverture de Steam."))
        SwitchRow(
            tr("Annoncer les succès"), options.announcesAchievements,
            { isOn -> model.preferences.change { it.copy(announcesAchievements = isOn) } },
            tr("Pendant la partie, pour les jeux lancés depuis DirectEC."),
        )
    }
}

@Composable
private fun InstallSteam(model: AppModel, start: (SessionLaunch) -> Unit) {
    val received by model.steamDownload.collectAsStateWithLifecycle()
    InstallStore(
        tr("Installer Steam"),
        tr("Le client Steam officiel, téléchargé chez Valve, avec Big Picture et tes sauvegardes dans le cloud."),
        received, R.drawable.ic_steam, { model.installSteam(start) },
        tr("Facultatif : DirectEC n'a pas besoin de Steam, ni d'un compte, pour tes autres jeux."),
    )
}

/** [received] is null when nothing is downloaded. */
@Composable
internal fun InstallStore(title: String, text: String, received: Long?, @DrawableRes icon: Int, install: () -> Unit, help: String) =
    Panel(Modifier.fillMaxWidth(), title) {
        Text(text)
        received?.let {
            Text(tr("{0} reçus", readableSize(it)))
            LinearProgressIndicator(Modifier.fillMaxWidth())
        }
        ActionButton(
            if (received == null) tr("Installer") else tr("Téléchargement…"),
            install, isMain = true, isEnabled = received == null, icon = icon,
        )
        Help(help)
    }

@Composable
private fun SteamRow(model: AppModel, entry: SteamEntry, game: Game?) = Panel(Modifier.fillMaxWidth()) {
    val app = entry.app
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
        FileCover(model.covers, app.name, entry.picture, Modifier.width(56.dp).aspectRatio(COVER_RATIO).clip(MaterialTheme.shapes.small))
        Column(Modifier.weight(1f), Arrangement.spacedBy(6.dp)) {
            Text(app.name, style = MaterialTheme.typography.titleMedium)
            if (app.isInstalled) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    cloudLabel(app.cloud)?.let { (label, isWarning) -> Badge(label, isWarning) }
                    app.achievements?.let { Badge(tr("{0}/{1} succès", it.unlocked, it.total)) }
                }
                Help(readableSize(app.bytes))
            } else if (app.bytesToDownload > 0) {
                Help(tr("{0} sur {1}, à finir dans Steam", readableSize(app.bytesDownloaded), readableSize(app.bytesToDownload)))
                LinearProgressIndicator({ app.bytesDownloaded.toFloat() / app.bytesToDownload }, Modifier.fillMaxWidth())
            } else {
                Help(tr("À finir d'installer dans Steam"))
            }
        }
        if (game != null) ActionButton(tr("Ouvrir"), { model.open(Screen.GamePage(game.id)) })
    }
}
