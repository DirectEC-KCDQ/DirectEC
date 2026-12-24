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
import androidx.compose.runtime.produceState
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
import io.github.spetnaz971.directec.data.SignIn
import io.github.spetnaz971.directec.data.isPending

@Composable
internal fun SteamAccountPanel(model: AppModel) {
    val state by model.steamAccount.state.collectAsStateWithLifecycle()
    val account = (state as? SignIn.In)?.account
    Panel(Modifier.fillMaxWidth(), tr("Ton compte Steam")) {
        if (account == null) {
            Text(tr("Retrouve ta bibliothèque et installe tes jeux sans quitter DirectEC."))
            ActionButton(tr("Se connecter"), { model.open(Screen.SteamSignIn) }, isEnabled = state != SignIn.Unknown, icon = R.drawable.ic_steam)
        } else {
            FactRow(tr("Connecté"), account)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ActionButton(tr("Actualiser la bibliothèque"), { model.refreshSteamGames() })
                ActionButton(tr("Se déconnecter"), { model.leaveSteam() })
            }
        }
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
            if (download == null) Help(readableSize(game.bytes)) else DownloadProgress(download.state)
        }
        if (download == null) ActionButton(tr("Installer"), { model.download(game) }) else DownloadActions(model, download)
    }
}

@Composable
internal fun DownloadProgress(state: DownloadState) = Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(6.dp)) {
    Help(describe(state))
    when (state) {
        is DownloadState.Running -> ProgressLine(state.bytes.toFloat() / state.total)
        DownloadState.Preparing, DownloadState.Offline -> ProgressLine(null)
        else -> {}
    }
}

private fun describe(state: DownloadState): String = when (state) {
    DownloadState.Waiting -> tr("En attente")
    DownloadState.Preparing -> tr("Préparation…")
    DownloadState.Offline -> tr("En attente du réseau")
    DownloadState.Paused -> tr("En pause")
    is DownloadState.Failed -> state.message
    is DownloadState.Running -> {
        val done = tr("{0} sur {1}", readableSize(state.bytes), readableSize(state.total))
        when {
            state.isChecking -> tr("Vérification : {0}", done)
            state.speed <= 0 -> done
            else -> {
                val left = readableDuration((state.total - state.bytes) / state.speed)
                listOf(done, tr("{0}/s", readableSize(state.speed)), left).joinToString("  ·  ")
            }
        }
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
