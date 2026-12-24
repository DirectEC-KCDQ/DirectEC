// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Advance
import io.github.spetnaz971.directec.data.Download
import io.github.spetnaz971.directec.data.DownloadState
import io.github.spetnaz971.directec.data.Order
import io.github.spetnaz971.directec.data.isActive
import io.github.spetnaz971.directec.data.steamKey
import io.github.spetnaz971.directec.session.SessionLaunch
import kotlinx.coroutines.delay

private const val LOOK_EVERY_MS = 3_000L

@Composable
fun DownloadsScreen(model: AppModel, start: (SessionLaunch) -> Unit) {
    val downloads by model.downloads.list.collectAsStateWithLifecycle()
    val steam by model.steam.collectAsStateWithLifecycle()
    val owner = LocalLifecycleOwner.current
    LaunchedEffect(owner) {
        owner.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                model.refreshSteam()
                delay(LOOK_EVERY_MS)
            }
        }
    }
    val known = downloads.map { it.order.key }
    val others = steam?.apps.orEmpty().filter { !it.app.isInstalled && it.app.bytesToDownload > 0 && steamKey(it.app.id) !in known }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item { ScreenTitle(tr("Téléchargements"), model::back) }
        if (downloads.isEmpty() && others.isEmpty()) {
            item(key = "nothing") {
                Panel(Modifier.fillMaxWidth(), tr("Aucun téléchargement")) {
                    Text(tr("Installe un jeu depuis « Plateformes » : sa progression s'affiche ici."))
                }
            }
        }
        items(downloads.sortedByDescending { it.state.isActive }, key = { it.order.key }) { DownloadPanel(model, it) }
        items(others, key = { "client-${it.app.id}" }) { entry ->
            val app = entry.app
            Transfer(
                model, app.name, entry.picture, tr("Par le client Steam. Continue quand il est ouvert."),
                listOf(Gauge(tr("Téléchargé"), app.bytesDownloaded, app.bytesToDownload)),
            ) {}
        }
        if (steam?.isInstalled == true) {
            item(key = "steam") { ActionButton(tr("Ouvrir ceux du client Steam"), { model.openSteam(false, "downloads", start) }) }
        }
    }
}

@Composable
private fun DownloadPanel(model: AppModel, download: Download) {
    val order = download.order
    val picture by produceState<String?>(null, order.key) {
        value = when (order) {
            Order.SteamClient -> null
            is Order.SteamFiles -> model.coverOf(order.game)
            is Order.EpicFiles -> model.coverOf(order.game)
        }?.path
    }
    val state = download.state
    val isChecking = state is DownloadState.Running && state.isChecking
    Transfer(model, download.order.name, picture, describe(download, isCounted = true), gaugesOf(download.advance, isChecking)) {
        DownloadActions(model, download)
    }
}

private class Gauge(val label: String, val part: Long, val whole: Long)

private fun gaugesOf(advance: Advance, isChecking: Boolean): List<Gauge> {
    val installed = Gauge(if (isChecking) tr("Vérifié") else tr("Installé"), advance.written, advance.toWrite)
    val received = Gauge(tr("Téléchargé"), advance.received, advance.toReceive)
    return (if (isChecking) listOf(installed) else listOf(received, installed)).filter { it.whole > 0 }
}

@Composable
private fun Transfer(
    model: AppModel,
    name: String,
    picture: String?,
    state: String,
    gauges: List<Gauge>,
    actions: @Composable () -> Unit,
) = Panel(Modifier.fillMaxWidth()) {
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
        FileCover(model.covers, name, picture, Modifier.width(56.dp).aspectRatio(COVER_RATIO).clip(MaterialTheme.shapes.small))
        Column(Modifier.weight(1f), Arrangement.spacedBy(4.dp)) {
            Text(name, style = MaterialTheme.typography.titleMedium)
            Help(state)
        }
        actions()
    }
    for (gauge in gauges) {
        Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(6.dp)) {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                Text(gauge.label, style = MaterialTheme.typography.titleSmall)
                Help(tr("{0} sur {1}", readableSize(gauge.part), readableSize(gauge.whole)), Modifier.weight(1f))
                Text(readableShare(gauge.part, gauge.whole), color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.titleMedium)
            }
            ProgressLine(shareOf(gauge.part, gauge.whole))
        }
    }
}
