// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.SteamApp
import io.github.spetnaz971.directec.core.SteamGame
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Download
import io.github.spetnaz971.directec.data.DownloadState
import io.github.spetnaz971.directec.data.InstallPlace
import io.github.spetnaz971.directec.data.SignIn
import io.github.spetnaz971.directec.data.isActive
import io.github.spetnaz971.directec.data.isPending

@Composable
internal fun SteamAccountPanel(model: AppModel) {
    val state by model.steamAccount.state.collectAsStateWithLifecycle()
    val others by model.steamAccount.others.collectAsStateWithLifecycle()
    val account = (state as? SignIn.In)?.account
    Panel(Modifier.fillMaxWidth(), tr("Ton compte Steam")) {
        if (account == null) {
            Text(tr("Retrouve ta bibliothèque et installe tes jeux sans quitter DirectEC."))
            ActionButton(tr("Se connecter"), { model.open(Screen.SteamSignIn) }, isEnabled = state != SignIn.Unknown)
            Help(tr("• Mot de passe chiffré pour Steam, jamais gardé.\n• DirectEC garde une autorisation chiffrée sur ce téléphone.\n• Elle sert aussi au client Steam : une seule connexion suffit.\n• Tu peux l'annuler depuis ton compte Steam."))
        } else {
            FactRow(tr("Connecté"), account)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ActionButton(tr("Actualiser la bibliothèque"), { model.refreshSteamGames() })
                ActionButton(tr("Se déconnecter"), { model.leaveSteam() })
                ActionButton(tr("Ajouter un compte"), { model.open(Screen.SteamSignIn) })
            }
        }
        if (others.isNotEmpty()) {
            Rule()
            Text(tr("Autres comptes"), style = MaterialTheme.typography.titleMedium)
            for (other in others) OtherAccount(model, other)
            Help(tr("Un seul compte joue à la fois. Les jeux installés sont communs. Comme sur PC, certains jeux gardent leurs sauvegardes au même endroit pour tous les comptes."))
        }
    }
}

@Composable
private fun OtherAccount(model: AppModel, account: String) = Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
    Text(account)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ActionButton(tr("Utiliser"), { model.switchSteam(account) })
        ActionButton(tr("Retirer"), { model.forgetSteam(account) })
    }
}

@Composable
internal fun OwnedRow(model: AppModel, game: SteamGame, download: Download?) = Panel(Modifier.fillMaxWidth()) {
    val picture by produceState<String?>(null, game.id, game.cover) { value = model.coverOf(game)?.path }
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
        FileCover(model.covers, game.name, picture, Modifier.width(56.dp).aspectRatio(COVER_RATIO).clip(MaterialTheme.shapes.small))
        Column(Modifier.weight(1f), Arrangement.spacedBy(6.dp)) {
            Text(game.name, style = MaterialTheme.typography.titleMedium)
            if (game.isShared) Badge(tr("Partage familial"))
            if (download == null) Help(readableSize(game.bytes)) else DownloadProgress(download)
        }
        if (download == null) {
            SteamInstallButton(model, game) { who, on -> model.download(game, on = on, account = who) }
        } else DownloadActions(model, download)
    }
}

@Composable
private fun SteamInstallButton(model: AppModel, game: SteamGame, install: (String?, InstallPlace?) -> Unit) {
    var places by remember { mutableStateOf<List<InstallPlace>>(emptyList()) }
    var account by remember { mutableStateOf<String?>(null) }
    val options by model.preferences.options.collectAsStateWithLifecycle()
    ActionButton(tr("Installer"), {
        val who = model.steamAccount.player
        account = who
        model.askPlaces { if (it.size > 1) places = it else install(who, null) }
    })
    if (places.isNotEmpty()) PlaceDialog(game.name, game.bytes, places, options.lastPlace, { places = emptyList() }) {
        places = emptyList()
        install(account, it)
    }
}

@Composable
internal fun InstallButton(model: AppModel, name: String, bytes: Long?, install: (InstallPlace?) -> Unit) {
    var places by remember { mutableStateOf<List<InstallPlace>>(emptyList()) }
    val options by model.preferences.options.collectAsStateWithLifecycle()
    ActionButton(tr("Installer"), { model.askPlaces { if (it.size > 1) places = it else install(null) } })
    if (places.isNotEmpty()) PlaceDialog(name, bytes, places, options.lastPlace, { places = emptyList() }) {
        places = emptyList()
        install(it)
    }
}

@Composable
internal fun PlaceDialog(name: String, bytes: Long?, places: List<InstallPlace>, last: String?, onClose: () -> Unit, onChoice: (InstallPlace) -> Unit) = Window(
    onDismissRequest = onClose,
    title = { Text(tr("Où l'installer ?")) },
    text = {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(listOfNotNull(name, bytes?.let(::readableSize)).joinToString("  ·  "))
            for (place in places) {
                val hasRoom = place.free > (bytes ?: 0)
                ActionButton(
                    place.name, { onChoice(place) }, Modifier.fillMaxWidth(), isMain = place.volume == last, isEnabled = hasRoom,
                    detail = if (hasRoom) tr("{0} libres", readableSize(place.free)) else tr("{0} libres, pas assez", readableSize(place.free)),
                )
            }
        }
    },
    confirmButton = { ActionButton(tr("Annuler"), onClose) },
)

@Composable
internal fun DownloadProgress(download: Download) = Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(6.dp)) {
    val (received, toReceive, written, toWrite) = download.advance
    val state = download.state
    val isChecking = state is DownloadState.Running && state.isChecking
    val share = when {
        toReceive <= 0 -> null
        isChecking -> readableShare(written, toWrite)
        else -> readableShare(received, toReceive)
    }
    Help(listOfNotNull(share, describe(download)).joinToString("  ·  "))
    when {
        share != null -> ProgressLine(if (isChecking) shareOf(written, toWrite) else shareOf(received, toReceive))
        state.isActive || state == DownloadState.Offline -> ProgressLine(null)
    }
}

internal fun describe(download: Download, isCounted: Boolean = false): String = when (val state = download.state) {
    DownloadState.Waiting -> tr("En attente")
    DownloadState.Preparing -> tr("Préparation…")
    DownloadState.Offline -> tr("En attente du réseau")
    DownloadState.Paused -> tr("En pause")
    is DownloadState.Failed -> state.message
    is DownloadState.Running -> {
        val (received, toReceive, written, toWrite) = download.advance
        val left = if (state.isChecking) toWrite - written else toReceive - received
        listOfNotNull(
            when {
                state.isChecking -> tr("Vérification des fichiers")
                left <= 0 -> tr("Fin de l'installation")
                isCounted -> tr("Téléchargement…")
                else -> tr("{0} sur {1}", readableSize(received), readableSize(toReceive))
            },
            tr("{0}/s", readableSize(state.speed)).takeIf { state.speed > 0 && left > 0 },
            if (state.speed > 0 && left > 0) readableDuration(left / state.speed) else null,
        ).joinToString("  ·  ")
    }
}

@Composable
internal fun DownloadActions(model: AppModel, download: Download) = Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
    if (download.state.isPending) {
        IconAction(R.drawable.ic_pause, tr("Pause"), { model.downloads.pause(download.order.key) })
    } else {
        IconAction(R.drawable.ic_play, tr("Reprendre"), { model.downloads.start(download.order) })
        IconAction(R.drawable.ic_delete, tr("Abandonner"), { model.abandon(download.order) })
    }
}

internal fun hasUpdate(app: SteamApp, owned: SteamGame?) = owned != null && app.build > 0 && owned.build > app.build

@Composable
internal fun SteamGameDialog(model: AppModel, app: SteamApp, owned: SteamGame?, onClose: () -> Unit) = Window(
    onDismissRequest = onClose,
    title = { Text(app.name) },
    text = {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (owned != null) {
                if (hasUpdate(app, owned)) {
                    ActionButton(
                        tr("Mettre à jour"),
                        {
                            model.download(owned)
                            onClose()
                        },
                        Modifier.fillMaxWidth(), isMain = true,
                    )
                }
                ActionButton(
                    tr("Vérifier les fichiers"),
                    {
                        model.download(owned, isRepair = true)
                        onClose()
                    },
                    Modifier.fillMaxWidth(),
                )
                Help(tr("Relit tout le jeu et remplace les fichiers endommagés."))
            }
            ActionButton(
                tr("Désinstaller"),
                {
                    model.uninstall(app)
                    onClose()
                },
                Modifier.fillMaxWidth(),
                icon = R.drawable.ic_delete,
            )
            Help(tr("Libère {0}. Les sauvegardes du cloud restent chez Steam.", readableSize(app.bytes)))
        }
    },
    confirmButton = { ActionButton(tr("Fermer"), onClose) },
)
