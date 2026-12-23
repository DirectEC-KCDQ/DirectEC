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
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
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
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.EpicApp
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.session.SessionLaunch

private enum class Store(val label: String) {
    Steam("Steam"),
    Epic("Epic Games"),
}

/** Both are optional, and each has its own Windows. */
@Composable
fun StoresScreen(model: AppModel, start: (SessionLaunch) -> Unit) {
    var store by rememberSaveable { mutableStateOf(Store.Steam) }
    val header: LazyListScope.() -> Unit = {
        item { ScreenTitle(tr("Boutiques"), onBack = null) }
        item { Choice(Store.entries.map { it to it.label }, store, { store = it }) }
    }
    when (store) {
        Store.Steam -> SteamList(model, start, header)
        Store.Epic -> EpicList(model, start, header)
    }
}

@Composable
private fun EpicList(model: AppModel, start: (SessionLaunch) -> Unit, header: LazyListScope.() -> Unit) {
    val epic by model.epic.collectAsStateWithLifecycle()
    val received by model.epicDownload.collectAsStateWithLifecycle()
    val games by model.library.games.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) { model.refreshEpic() }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        header()
        val status = epic ?: return@LazyColumn
        if (!status.isInstalled) {
            item {
                InstallStore(
                    tr("Installer Epic Games"),
                    tr("Le lanceur officiel, téléchargé chez Epic : environ 265 Mo, puis ses mises à jour."),
                    received, R.drawable.ic_store, { model.installEpic(start) },
                    tr("Facultatif : DirectEC n'a pas besoin d'Epic Games, ni d'un compte, pour tes autres jeux."),
                )
            }
            return@LazyColumn
        }
        item {
            Panel(Modifier.fillMaxWidth()) {
                ActionButton(tr("Ouvrir Epic Games"), { model.openEpic(start) }, isMain = true, icon = R.drawable.ic_play)
                Help(tr("La connexion se fait dans Epic Games : DirectEC ne voit ni ton compte, ni ton mot de passe."))
            }
        }
        if (status.apps.isEmpty()) item { Text(tr("Installe un jeu depuis Epic Games : il apparaîtra ici et parmi tes jeux.")) }
        items(status.apps, key = { it.id }) { app -> EpicRow(model, app, games.find { it.epic?.id == app.id }) }
    }
}

@Composable
private fun EpicRow(model: AppModel, app: EpicApp, game: Game?) = Panel(Modifier.fillMaxWidth()) {
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
        val shape = Modifier.width(56.dp).aspectRatio(COVER_RATIO).clip(MaterialTheme.shapes.small)
        if (game != null) GameCover(model.covers, game, shape) else FileCover(model.covers, app.name, null, shape)
        Column(Modifier.weight(1f), Arrangement.spacedBy(6.dp)) {
            Text(app.name, style = MaterialTheme.typography.titleMedium)
            Help(if (app.isInstalled) readableSize(app.bytes) else tr("À finir d'installer dans Epic Games"))
        }
        if (game != null) ActionButton(tr("Ouvrir"), { model.open(Screen.GamePage(game.id)) })
    }
}
