// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.bigpicture.BigPictureActivity
import io.github.spetnaz971.directec.core.SteamApp
import io.github.spetnaz971.directec.core.SteamEntry
import io.github.spetnaz971.directec.core.SteamGame
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Download
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.Order
import io.github.spetnaz971.directec.data.SteamSpeed
import io.github.spetnaz971.directec.data.steamKey
import io.github.spetnaz971.directec.session.SessionLaunch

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
    val owned by model.steamAccount.games.collectAsStateWithLifecycle()
    val downloads by model.downloads.list.collectAsStateWithLifecycle()
    val searched = rememberTextFieldState()
    val search = searched.content
    val context = LocalContext.current
    LaunchedEffect(Unit) { model.refreshSteam() }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        header()
        val status = steam ?: return@LazyColumn
        val byKey = downloads.associateBy { it.order.key }
        if (!status.isInstalled) item { InstallSteam(model, start) }
        if (status.isInstalled) item {
            Panel(Modifier.fillMaxWidth()) {
                SteamLogo(28.dp, Modifier.padding(bottom = 6.dp))
                FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    ActionButton("Big Picture", { model.openBigPicture(start) { BigPictureActivity.open(context) } }, isMain = true, icon = R.drawable.ic_play)
                    ActionButton(tr("Fenêtre classique"), { model.openSteam(false, start = start) })
                    ActionButton(tr("Téléchargements"), { model.open(Screen.Downloads) })
                    ActionButton(tr("Boutique"), { model.openSteam(false, "store", start) })
                }
                byKey[Order.SteamClient.key]?.let {
                    Rule()
                    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
                        Column(Modifier.weight(1f), Arrangement.spacedBy(6.dp)) {
                            Text(tr("Préparation de Steam"), style = MaterialTheme.typography.titleMedium)
                            DownloadProgress(it)
                        }
                        DownloadActions(model, it)
                    }
                }
            }
        }
        if (status.isInstalled) item { SteamOptions(model) }
        if (status.isInstalled && status.apps.isEmpty()) item { Text(tr("Les jeux installés apparaissent ici et dans « Jeux ».")) }
        items(status.apps, key = { it.app.id }) { entry ->
            val app = entry.app
            SteamRow(model, entry, games.find { it.isFromSteam && it.steamApp == app.id }, owned.find { it.id == app.id }, byKey[steamKey(app.id)])
        }
        if (status.isInstalled) item { BigPictureOptions(model) }
        item(key = "account") { SteamAccountPanel(model) }
        val present = status.apps.map { it.app.id }.toSet()
        val others = owned.filter { it.id !in present && it.folder.isNotEmpty() }
        val found = others.filter { isFound(search, it.name) }.sortedBy { steamKey(it.id) !in byKey }
        if (others.isNotEmpty()) item(key = "library") { Text(tr("Bibliothèque"), style = MaterialTheme.typography.titleLarge) }
        if (others.size >= LONG_LIST) item(key = "search") { SearchField(searched) }
        if (others.isNotEmpty() && found.isEmpty()) item(key = "nothing") { NothingFound(search) }
        items(found, key = { steamKey(it.id) }) { game -> OwnedRow(model, game, byKey[steamKey(game.id)]) }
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
private fun BigPictureOptions(model: AppModel) {
    val options by model.preferences.options.collectAsStateWithLifecycle()
    Panel(Modifier.fillMaxWidth(), "Big Picture") {
        Choice(
            listOf(false to tr("Natif"), true to tr("Client Windows")), options.usesSteamClient,
            { isOn -> model.preferences.change { it.copy(usesSteamClient = isOn) } },
        )
        if (!options.usesSteamClient) {
            Help(tr("Ouverture rapide, avec la batterie, le réseau et la manette. Chaque jeu garde ses réglages."))
            return@Panel
        }
        Help(tr("Le client Steam complet, avec le Workshop et le chat vocal. Ouverture plus longue."))
        Choice(
            listOf(0 to tr("Écran"), 1080 to "1080p", 900 to "900p", 720 to "720p"), options.bigPictureLines,
            { lines -> model.preferences.change { it.copy(bigPictureLines = lines) } },
        )
        Help(tr("Résolution vue par les jeux lancés depuis Big Picture. Une valeur plus basse allège le GPU."))
    }
}

@Composable
private fun InstallSteam(model: AppModel, start: (SessionLaunch) -> Unit) {
    val received by model.steamDownload.collectAsStateWithLifecycle()
    InstallStore(
        { SteamLogo(28.dp, Modifier.padding(bottom = 6.dp)) },
        tr("Le client Steam officiel, téléchargé chez Valve, avec Big Picture et tes sauvegardes dans le cloud."),
        received, { model.installSteam(start) },
        tr("Facultatif. Steam n'est pas requis pour les autres jeux."),
    )
}

@Composable
private fun InstallStore(title: @Composable () -> Unit, text: String, received: Long?, install: () -> Unit, help: String) =
    Panel(Modifier.fillMaxWidth()) {
        title()
        Text(text)
        received?.let {
            Text(tr("{0} reçus", readableSize(it)))
            ProgressLine(null)
        }
        ActionButton(
            if (received == null) tr("Installer") else tr("Téléchargement…"),
            install, isMain = true, isEnabled = received == null,
        )
        Help(help)
    }

private val NARROW = 440.dp

@Composable
private fun SteamRow(model: AppModel, entry: SteamEntry, game: Game?, owned: SteamGame?, download: Download?) = Panel(Modifier.fillMaxWidth()) {
    val app = entry.app
    var isManaged by rememberSaveable { mutableStateOf(false) }
    if (isManaged) SteamGameDialog(model, app, owned) { isManaged = false }
    val actions = @Composable {
        if (game != null) ActionButton(tr("Ouvrir"), { model.open(Screen.GamePage(game.id)) })
        if (app.isInstalled) IconAction(R.drawable.ic_options, tr("Gérer {0}", app.name), { isManaged = true })
    }
    BoxWithConstraints {
        val isNarrow = maxWidth < NARROW
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
            FileCover(model.covers, app.name, entry.picture, Modifier.width(56.dp).aspectRatio(COVER_RATIO).clip(MaterialTheme.shapes.small))
            Column(Modifier.weight(1f), Arrangement.spacedBy(6.dp)) {
                Text(app.name, style = MaterialTheme.typography.titleMedium)
                if (download != null) DownloadProgress(download) else SteamFacts(app, owned)
                if (download == null && isNarrow) Row(Modifier.padding(top = 6.dp), Arrangement.spacedBy(12.dp)) { actions() }
            }
            when {
                download != null -> DownloadActions(model, download)
                !isNarrow -> actions()
            }
        }
    }
}

@Composable
private fun SteamFacts(app: SteamApp, owned: SteamGame?) {
    if (app.isInstalled) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            if (app.isAway) Badge(tr("Disque débranché"), true)
            cloudLabel(app.cloud)?.let { (label, isWarning) -> Badge(label, isWarning) }
            app.achievements?.let { Badge(tr("{0}/{1} succès", it.unlocked, it.total)) }
            if (hasUpdate(app, owned)) Badge(tr("Mise à jour disponible"))
        }
        Help(readableSize(app.bytes))
    } else if (app.bytesToDownload > 0) {
        Help(tr("{0} sur {1}, à finir dans Steam", readableSize(app.bytesDownloaded), readableSize(app.bytesToDownload)))
        ProgressLine(app.bytesDownloaded.toFloat() / app.bytesToDownload)
    } else {
        Help(tr("À finir d'installer dans Steam"))
    }
}
